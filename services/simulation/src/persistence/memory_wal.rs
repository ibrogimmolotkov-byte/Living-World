use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use tracing::warn;
use uuid::Uuid;

use crate::domain::memory::MemoryEntry;

/// Upper bound on durable WAL entries per world so prolonged outages cannot exhaust disk.
/// When full, WAL NEVER silently drops or evicts uncommitted entries: it returns
/// `Err(WalError::CapacityFull { .. })` with the rejected entries intact for explicit backpressure.
pub const MAX_WAL_ENTRIES_PER_WORLD: usize = 2048;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WalMemoryRecord {
    pub world_id: Uuid,
    pub npc_id: Uuid,
    pub entry: MemoryEntry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalIoStage {
    Open,
    Write,
    Flush,
    Sync,
    Rename,
    DirSync,
    Compaction,
}

#[derive(Debug, Error)]
pub enum WalError {
    #[error(
        "WAL capacity reached for world {world_id} (limit={limit}, rejected={})",
        rejected.len()
    )]
    CapacityFull {
        world_id: Uuid,
        limit: usize,
        /// Entries that could not be accepted; returned intact for explicit caller retry/backpressure.
        rejected: Vec<(Uuid, Uuid, MemoryEntry)>,
    },
    #[error("WAL I/O failure at stage {stage:?}: {message}")]
    Io {
        stage: WalIoStage,
        message: String,
        /// Entries that were NOT committed to disk; in-memory WAL state remains unchanged.
        failed_entries: Vec<(Uuid, Uuid, MemoryEntry)>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WalMetrics {
    pub accepted_count: u64,
    pub rejected_count: u64,
    pub retried_count: u64,
    pub removed_committed_count: u64,
    pub corrupt_lines_skipped: u64,
    pub orphaned_tmp_cleaned: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalWriteReport {
    pub accepted: usize,
    pub deduplicated: usize,
}

/// Abstract filesystem operations used by `MemoryRetrySpool` so production uses real `std::fs`
/// with `sync_all()` + parent directory `sync_all()`, while fault-injection tests can deterministically
/// fail at `Open`, `Write`, `Flush`, `Sync`, `Rename`, or `DirSync`.
pub trait WalFileSystem: Send + Sync + std::fmt::Debug {
    fn append_lines_durable(
        &self,
        path: &Path,
        lines: &[String],
    ) -> Result<(), (WalIoStage, String)>;
    fn rewrite_atomic_durable(
        &self,
        path: &Path,
        lines: &[String],
    ) -> Result<(), (WalIoStage, String)>;
}

/// Standard IEEE 802.3 CRC32 (dependency-free) used to detect torn or bit-flipped WAL lines.
pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Frames a serialized JSON WAL record with an IEEE CRC32 integrity prefix: `v1:<8-hex>|<json>`.
pub fn frame_wal_line(json: &str) -> String {
    format!("v1:{:08x}|{json}", crc32_ieee(json.as_bytes()))
}

/// Parses a WAL line, enforcing CRC32 verification for `v1:` framed lines while remaining
/// backward-compatible with legacy plain-JSONL lines.
pub fn parse_wal_line(trimmed: &str) -> Result<WalMemoryRecord, String> {
    if let Some(rest) = trimmed.strip_prefix("v1:") {
        let Some((hex_crc, json_part)) = rest.split_once('|') else {
            return Err("missing CRC32 delimiter in v1 WAL frame".to_string());
        };
        if hex_crc.len() != 8 {
            return Err(format!("invalid CRC32 length ({})", hex_crc.len()));
        }
        let expected =
            u32::from_str_radix(hex_crc, 16).map_err(|e| format!("invalid CRC32 hex: {e}"))?;
        let actual = crc32_ieee(json_part.as_bytes());
        if expected != actual {
            return Err(format!(
                "CRC32 mismatch (expected {expected:08x}, got {actual:08x})"
            ));
        }
        serde_json::from_str::<WalMemoryRecord>(json_part)
            .map_err(|e| format!("invalid JSON inside v1 frame: {e}"))
    } else {
        serde_json::from_str::<WalMemoryRecord>(trimmed)
            .map_err(|e| format!("invalid legacy JSON WAL line: {e}"))
    }
}

#[derive(Debug, Default)]
pub struct RealWalFileSystem;

impl RealWalFileSystem {
    fn sync_parent_dir(path: &Path) -> Result<(), (WalIoStage, String)> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                let dir = File::open(parent)
                    .map_err(|e| (WalIoStage::DirSync, format!("open parent dir: {e}")))?;
                dir.sync_all()
                    .map_err(|e| (WalIoStage::DirSync, format!("sync parent dir: {e}")))?;
            }
        }
        Ok(())
    }
}

impl RealWalFileSystem {
    /// Executes an append operation against `file` starting at `original_len`; on ANY write,
    /// flush, or sync error, truncates the file back to `original_len` and syncs so no partial
    /// bytes or torn batch remains on disk.
    pub fn execute_append_with_rollback<F>(
        file: &mut File,
        original_len: u64,
        op: F,
    ) -> Result<(), (WalIoStage, String)>
    where
        F: FnOnce(&mut File) -> Result<(), (WalIoStage, String)>,
    {
        let res = (|| {
            file.seek(SeekFrom::End(0))
                .map_err(|e| (WalIoStage::Write, format!("seek end: {e}")))?;
            op(file)?;
            file.flush()
                .map_err(|e| (WalIoStage::Flush, e.to_string()))?;
            file.sync_all()
                .map_err(|e| (WalIoStage::Sync, e.to_string()))?;
            Ok(())
        })();

        if res.is_err() {
            let _ = file.set_len(original_len);
            let _ = file.sync_all();
        }
        res
    }

    fn build_framed_payload(lines: &[String]) -> Vec<u8> {
        let mut payload = Vec::new();
        for line in lines {
            let framed = frame_wal_line(line);
            payload.extend_from_slice(framed.as_bytes());
            payload.push(b'\n');
        }
        payload
    }
}

impl WalFileSystem for RealWalFileSystem {
    fn append_lines_durable(
        &self,
        path: &Path,
        lines: &[String],
    ) -> Result<(), (WalIoStage, String)> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| (WalIoStage::Open, format!("create_dir_all: {e}")))?;
            }
        }
        let existed_before = path.exists();
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)
            .map_err(|e| (WalIoStage::Open, e.to_string()))?;

        let original_len = file
            .metadata()
            .map_err(|e| (WalIoStage::Open, format!("metadata: {e}")))?
            .len();
        let payload = Self::build_framed_payload(lines);

        Self::execute_append_with_rollback(&mut file, original_len, |f| {
            f.write_all(&payload)
                .map_err(|e| (WalIoStage::Write, e.to_string()))
        })?;

        if !existed_before {
            Self::sync_parent_dir(path)?;
        }
        Ok(())
    }

    fn rewrite_atomic_durable(
        &self,
        path: &Path,
        lines: &[String],
    ) -> Result<(), (WalIoStage, String)> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| (WalIoStage::Open, format!("create_dir_all: {e}")))?;
            }
        }
        let tmp_path = path.with_extension(format!("wal.tmp.{}", Uuid::new_v4().simple()));
        let payload = Self::build_framed_payload(lines);
        let write_res: Result<(), (WalIoStage, String)> = (|| {
            let mut tmp_file = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&tmp_path)
                .map_err(|e| (WalIoStage::Open, e.to_string()))?;
            tmp_file
                .write_all(&payload)
                .map_err(|e| (WalIoStage::Write, e.to_string()))?;
            tmp_file
                .flush()
                .map_err(|e| (WalIoStage::Flush, e.to_string()))?;
            tmp_file
                .sync_all()
                .map_err(|e| (WalIoStage::Sync, e.to_string()))?;
            Ok(())
        })();

        if let Err(err) = write_res {
            let _ = fs::remove_file(&tmp_path);
            return Err(err);
        }

        if let Err(e) = fs::rename(&tmp_path, path) {
            let _ = fs::remove_file(&tmp_path);
            return Err((WalIoStage::Rename, e.to_string()));
        }

        Self::sync_parent_dir(path)?;
        Ok(())
    }
}

#[derive(Debug)]
struct SpoolInner {
    path: PathBuf,
    fs: Arc<dyn WalFileSystem>,
    records: Vec<WalMemoryRecord>,
    known_ids: HashSet<Uuid>,
    metrics: WalMetrics,
}

/// Durable local Write-Ahead Log (JSONL + `sync_all()` + atomic rename + parent dir `sync_all()`)
/// for unpersisted and overflowed NPC long-term memories.
///
/// Strict atomicity invariants:
/// - In-memory `records` and `known_ids` are NEVER mutated before disk operations succeed.
/// - Capacity overflow (`MAX_WAL_ENTRIES_PER_WORLD = 2048`) NEVER silently drops or evicts
///   uncommitted records; it returns explicit `Err(WalError::CapacityFull { rejected, .. })`.
/// - Records are removed ONLY after explicit PostgreSQL COMMIT confirmation via
///   `mark_committed_ids()` / `remove_persisted()`.
#[derive(Debug, Clone)]
pub struct MemoryRetrySpool {
    inner: Arc<Mutex<SpoolInner>>,
}

impl MemoryRetrySpool {
    /// Acquires the inner mutex, safely recovering if a previous `spawn_blocking` task panicked
    /// during disk I/O (safe because strict disk-before-RAM ensures `records` and `known_ids` are
    /// never partially mutated prior to I/O completion).
    fn lock_inner(&self) -> std::sync::MutexGuard<'_, SpoolInner> {
        self.inner.lock().unwrap_or_else(|poisoned| {
            warn!("Recovering MemoryRetrySpool mutex after prior panic (disk-before-RAM state intact)");
            poisoned.into_inner()
        })
    }

    pub fn open(path: impl Into<PathBuf>) -> std::io::Result<Self> {
        Self::open_with_fs(path, Arc::new(RealWalFileSystem))
    }

    pub fn open_with_fs(
        path: impl Into<PathBuf>,
        wal_fs: Arc<dyn WalFileSystem>,
    ) -> std::io::Result<Self> {
        let path = path.into();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        let mut records = Vec::new();
        let mut known_ids = HashSet::new();
        let mut metrics = WalMetrics::default();

        // Clean up any orphaned temp files left behind by a crash during atomic compaction
        if let (Some(parent), Some(stem)) = (path.parent(), path.file_stem()) {
            let tmp_prefix = format!("{}.wal.tmp.", stem.to_string_lossy());
            if let Ok(entries) = fs::read_dir(parent) {
                for entry in entries.flatten() {
                    let fname = entry.file_name().to_string_lossy().to_string();
                    if fname.starts_with(&tmp_prefix) && fs::remove_file(entry.path()).is_ok() {
                        metrics.orphaned_tmp_cleaned += 1;
                    }
                }
            }
        }

        if path.exists() {
            let file = File::open(&path)?;
            let reader = BufReader::new(file);
            for (line_idx, line_res) in reader.lines().enumerate() {
                let line = match line_res {
                    Ok(l) => l,
                    Err(err) => {
                        metrics.corrupt_lines_skipped += 1;
                        warn!(
                            path = %path.display(),
                            line = line_idx + 1,
                            error = %err,
                            "Skipping unreadable WAL line during crash recovery"
                        );
                        continue;
                    }
                };
                let trimmed = line.trim();
                if trimmed.is_empty() {
                    continue;
                }
                match parse_wal_line(trimmed) {
                    Ok(mut rec) => {
                        rec.entry.persisted = false;
                        if known_ids.insert(rec.entry.id) {
                            records.push(rec);
                        } else if let Some(existing) =
                            records.iter_mut().find(|r| r.entry.id == rec.entry.id)
                        {
                            *existing = rec;
                        }
                    }
                    Err(err) => {
                        metrics.corrupt_lines_skipped += 1;
                        warn!(
                            path = %path.display(),
                            line = line_idx + 1,
                            error = %err,
                            "Skipping corrupt WAL JSONL line during crash recovery"
                        );
                    }
                }
            }
        }

        Ok(Self {
            inner: Arc::new(Mutex::new(SpoolInner {
                path,
                fs: wal_fs,
                records,
                known_ids,
                metrics,
            })),
        })
    }

    pub fn path(&self) -> PathBuf {
        self.inner
            .lock()
            .expect("MemoryRetrySpool mutex poisoned")
            .path
            .clone()
    }

    pub fn metrics(&self) -> WalMetrics {
        self.inner
            .lock()
            .expect("MemoryRetrySpool mutex poisoned")
            .metrics
            .clone()
    }

    pub fn record_retry_attempt(&self, count: u64) {
        let mut guard = self.lock_inner();
        guard.metrics.retried_count = guard.metrics.retried_count.saturating_add(count);
    }

    /// Atomically appends uncommitted memory records to disk FIRST, and updates in-memory
    /// `records` / `known_ids` ONLY AFTER `append_lines_durable()` succeeds.
    ///
    /// - Deduplicates by exact `entry.id` (never deduplicates distinct events with different IDs).
    /// - Enforces `MAX_WAL_ENTRIES_PER_WORLD = 2048` strictly WITHOUT evicting uncommitted records
    ///   and WITHOUT silently dropping entries: returns `Err(WalError::CapacityFull { rejected, .. })`.
    /// - On any disk error, leaves internal `records` and `known_ids` 100% unchanged and returns
    ///   `Err(WalError::Io { stage, failed_entries, .. })`.
    pub fn record_entries(
        &self,
        items: &[(Uuid, Uuid, MemoryEntry)],
    ) -> Result<WalWriteReport, WalError> {
        if items.is_empty() {
            return Ok(WalWriteReport {
                accepted: 0,
                deduplicated: 0,
            });
        }

        let mut guard = self.lock_inner();

        // Stage 1: Validate deduplication & strict per-world capacity WITHOUT mutating guard state.
        let mut staged_records: Vec<WalMemoryRecord> = Vec::new();
        let mut staged_ids: HashSet<Uuid> = HashSet::new();
        let mut staged_counts_by_world: std::collections::HashMap<Uuid, usize> =
            std::collections::HashMap::new();
        let mut deduplicated = 0usize;
        let mut rejected_overflow: Vec<(Uuid, Uuid, MemoryEntry)> = Vec::new();
        let mut overflow_world_id: Option<Uuid> = None;

        for (world_id, npc_id, entry) in items {
            if guard.known_ids.contains(&entry.id) || staged_ids.contains(&entry.id) {
                deduplicated += 1;
                continue;
            }
            let current_world_count =
                *staged_counts_by_world.entry(*world_id).or_insert_with(|| {
                    guard
                        .records
                        .iter()
                        .filter(|r| r.world_id == *world_id)
                        .count()
                });
            if current_world_count >= MAX_WAL_ENTRIES_PER_WORLD {
                overflow_world_id.get_or_insert(*world_id);
                let mut clean_rejected = entry.clone();
                clean_rejected.persisted = false;
                rejected_overflow.push((*world_id, *npc_id, clean_rejected));
                continue;
            }
            *staged_counts_by_world.get_mut(world_id).unwrap() += 1;
            let mut clean_entry = entry.clone();
            clean_entry.persisted = false;
            staged_ids.insert(clean_entry.id);
            staged_records.push(WalMemoryRecord {
                world_id: *world_id,
                npc_id: *npc_id,
                entry: clean_entry,
            });
        }

        // Serialize staged records before touching disk
        let mut serialized_lines: Vec<String> = Vec::with_capacity(staged_records.len());
        for rec in &staged_records {
            let line = serde_json::to_string(rec).map_err(|e| WalError::Io {
                stage: WalIoStage::Write,
                message: e.to_string(),
                failed_entries: items.to_vec(),
            })?;
            serialized_lines.push(line);
        }

        // Stage 2: Durable disk write FIRST (open -> write -> flush -> sync_all -> dir sync_all).
        // If this fails, guard.records and guard.known_ids remain completely untouched!
        if !serialized_lines.is_empty() {
            if let Err((stage, message)) = guard
                .fs
                .append_lines_durable(&guard.path, &serialized_lines)
            {
                let mut failed: Vec<(Uuid, Uuid, MemoryEntry)> = staged_records
                    .into_iter()
                    .map(|r| (r.world_id, r.npc_id, r.entry))
                    .collect();
                failed.extend(rejected_overflow);
                guard.metrics.rejected_count = guard
                    .metrics
                    .rejected_count
                    .saturating_add(failed.len() as u64);
                return Err(WalError::Io {
                    stage,
                    message,
                    failed_entries: failed,
                });
            }

            // Stage 3: Disk write succeeded -> now commit staged records to in-memory state.
            let accepted_now = staged_records.len();
            for rec in staged_records {
                guard.known_ids.insert(rec.entry.id);
                guard.records.push(rec);
            }
            guard.metrics.accepted_count = guard
                .metrics
                .accepted_count
                .saturating_add(accepted_now as u64);
        }

        if !rejected_overflow.is_empty() {
            guard.metrics.rejected_count = guard
                .metrics
                .rejected_count
                .saturating_add(rejected_overflow.len() as u64);
            return Err(WalError::CapacityFull {
                world_id: overflow_world_id.unwrap(),
                limit: MAX_WAL_ENTRIES_PER_WORLD,
                rejected: rejected_overflow,
            });
        }

        Ok(WalWriteReport {
            accepted: serialized_lines.len(),
            deduplicated,
        })
    }

    /// Returns all uncommitted WAL entries for a given world in chronological insertion order.
    pub fn entries_for_world(&self, world_id: Uuid) -> Vec<(Uuid, MemoryEntry)> {
        let guard = self.lock_inner();
        guard
            .records
            .iter()
            .filter(|r| r.world_id == world_id)
            .map(|r| (r.npc_id, r.entry.clone()))
            .collect()
    }

    /// Removes ONLY the exact memory IDs confirmed committed in PostgreSQL.
    /// Rewrites and syncs the compacted WAL file on disk FIRST, and updates in-memory state
    /// ONLY AFTER atomic rename + parent dir sync succeed.
    pub fn mark_committed_ids(
        &self,
        world_id: Uuid,
        committed_ids: &[Uuid],
    ) -> Result<usize, WalError> {
        self.remove_persisted(world_id, committed_ids)
    }

    /// Alias for `mark_committed_ids`: removes only confirmed PostgreSQL-committed IDs atomically.
    pub fn remove_persisted(
        &self,
        world_id: Uuid,
        committed_ids: &[Uuid],
    ) -> Result<usize, WalError> {
        if committed_ids.is_empty() {
            return Ok(0);
        }
        let id_set: HashSet<Uuid> = committed_ids.iter().copied().collect();
        let mut guard = self.lock_inner();

        let candidate_records: Vec<WalMemoryRecord> = guard
            .records
            .iter()
            .filter(|r| !(r.world_id == world_id && id_set.contains(&r.entry.id)))
            .cloned()
            .collect();
        let removed = guard.records.len().saturating_sub(candidate_records.len());
        if removed == 0 {
            return Ok(0);
        }

        let lines = serialize_records(&candidate_records).map_err(|e| WalError::Io {
            stage: WalIoStage::Compaction,
            message: e,
            failed_entries: Vec::new(),
        })?;

        // Write compacted WAL to disk FIRST; if anything fails, in-memory state is untouched!
        if let Err((stage, message)) = guard.fs.rewrite_atomic_durable(&guard.path, &lines) {
            return Err(WalError::Io {
                stage,
                message,
                failed_entries: Vec::new(),
            });
        }

        // Disk compaction & rename succeeded -> commit new in-memory state
        let candidate_known_ids: HashSet<Uuid> =
            candidate_records.iter().map(|r| r.entry.id).collect();
        guard.records = candidate_records;
        guard.known_ids = candidate_known_ids;
        guard.metrics.removed_committed_count = guard
            .metrics
            .removed_committed_count
            .saturating_add(removed as u64);
        Ok(removed)
    }

    /// Explicitly compacts the on-disk WAL file to match current confirmed uncommitted records
    /// atomically (temp file -> flush -> sync_all -> rename -> parent dir sync_all).
    pub fn compact(&self) -> Result<usize, WalError> {
        let guard = self.lock_inner();
        let lines = serialize_records(&guard.records).map_err(|e| WalError::Io {
            stage: WalIoStage::Compaction,
            message: e,
            failed_entries: Vec::new(),
        })?;
        if let Err((stage, message)) = guard.fs.rewrite_atomic_durable(&guard.path, &lines) {
            return Err(WalError::Io {
                stage: if matches!(stage, WalIoStage::Open | WalIoStage::Write) {
                    WalIoStage::Compaction
                } else {
                    stage
                },
                message,
                failed_entries: Vec::new(),
            });
        }
        Ok(guard.records.len())
    }

    pub fn count_for_world(&self, world_id: Uuid) -> usize {
        let guard = self.lock_inner();
        guard
            .records
            .iter()
            .filter(|r| r.world_id == world_id)
            .count()
    }

    pub fn total_len(&self) -> usize {
        self.inner
            .lock()
            .expect("MemoryRetrySpool mutex poisoned")
            .records
            .len()
    }

    pub fn contains_id(&self, id: Uuid) -> bool {
        self.inner
            .lock()
            .expect("MemoryRetrySpool mutex poisoned")
            .known_ids
            .contains(&id)
    }
}

fn serialize_records(records: &[WalMemoryRecord]) -> Result<Vec<String>, String> {
    let mut lines = Vec::with_capacity(records.len());
    for rec in records {
        let line = serde_json::to_string(rec).map_err(|e| e.to_string())?;
        lines.push(line);
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::memory::{MemoryCategory, MemoryLayer};
    use std::sync::atomic::{AtomicBool, Ordering};

    #[derive(Debug)]
    struct FaultInjectingFs {
        inner: RealWalFileSystem,
        fail_append_stage: Mutex<Option<WalIoStage>>,
        fail_rewrite_stage: Mutex<Option<WalIoStage>>,
    }

    impl FaultInjectingFs {
        fn new() -> Self {
            Self {
                inner: RealWalFileSystem,
                fail_append_stage: Mutex::new(None),
                fail_rewrite_stage: Mutex::new(None),
            }
        }

        fn set_append_fault(&self, stage: Option<WalIoStage>) {
            *self.fail_append_stage.lock().unwrap() = stage;
        }

        fn set_rewrite_fault(&self, stage: Option<WalIoStage>) {
            *self.fail_rewrite_stage.lock().unwrap() = stage;
        }
    }

    impl WalFileSystem for FaultInjectingFs {
        fn append_lines_durable(
            &self,
            path: &Path,
            lines: &[String],
        ) -> Result<(), (WalIoStage, String)> {
            if let Some(stage) = *self.fail_append_stage.lock().unwrap() {
                return Err((stage, format!("injected append fault at {stage:?}")));
            }
            self.inner.append_lines_durable(path, lines)
        }

        fn rewrite_atomic_durable(
            &self,
            path: &Path,
            lines: &[String],
        ) -> Result<(), (WalIoStage, String)> {
            if let Some(stage) = *self.fail_rewrite_stage.lock().unwrap() {
                return Err((stage, format!("injected rewrite fault at {stage:?}")));
            }
            self.inner.rewrite_atomic_durable(path, lines)
        }
    }

    fn temp_wal_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "living_world_wal_test_{tag}_{}.jsonl",
            Uuid::new_v4().simple()
        ))
    }

    fn sample_entry(label: &str, importance: f32) -> MemoryEntry {
        MemoryEntry {
            id: Uuid::new_v4(),
            world_time: "0844-04-07T09:00:00Z".to_string(),
            category: MemoryCategory::Achievement,
            summary: label.to_string(),
            other_npc_id: None,
            importance,
            emotional_impact: 0.70,
            persisted: false,
            layer: MemoryLayer::Episodic,
            tags: vec!["wal_test".to_string()],
            location: Some("Сигансина".to_string()),
            strength: 1.0,
            reinforcement_count: 1,
            last_recalled_time: None,
        }
    }

    /// WAL Tests 1, 2, 3: Open, Write, Flush, and Sync faults leave internal records & known_ids
    /// completely unchanged and return the original entry for retry.
    #[test]
    fn wal_faults_open_write_flush_sync_preserve_internal_state() {
        let path = temp_wal_path("io_faults");
        let fs = Arc::new(FaultInjectingFs::new());
        let spool = MemoryRetrySpool::open_with_fs(&path, fs.clone()).unwrap();
        let wid = Uuid::new_v4();
        let nid = Uuid::new_v4();

        for stage in [
            WalIoStage::Open,
            WalIoStage::Write,
            WalIoStage::Flush,
            WalIoStage::Sync,
        ] {
            fs.set_append_fault(Some(stage));
            let entry = sample_entry(&format!("Сбой {stage:?}"), 0.90);
            let orig_id = entry.id;
            let err = spool
                .record_entries(&[(wid, nid, entry)])
                .expect_err("fault must return explicit WalError::Io");
            match err {
                WalError::Io {
                    stage: got_stage,
                    failed_entries,
                    ..
                } => {
                    assert_eq!(got_stage, stage);
                    assert_eq!(failed_entries.len(), 1);
                    assert_eq!(failed_entries[0].2.id, orig_id);
                }
                other => panic!("expected WalError::Io, got {other:?}"),
            }
            assert!(
                !spool.contains_id(orig_id),
                "failed write at {stage:?} must NOT pollute known_ids"
            );
            assert_eq!(spool.total_len(), 0);
        }

        // Clear fault -> retry succeeds and persists to disk
        fs.set_append_fault(None);
        let recovered_entry = sample_entry("Успешный повтор", 0.90);
        let ok_id = recovered_entry.id;
        let report = spool
            .record_entries(&[(wid, nid, recovered_entry)])
            .unwrap();
        assert_eq!(report.accepted, 1);
        assert!(spool.contains_id(ok_id));
        assert_eq!(spool.metrics().accepted_count, 1);
        assert_eq!(spool.metrics().rejected_count, 4);
        let _ = fs::remove_file(&path);
    }

    /// WAL Tests 4 & 5: Rename and Compaction faults preserve all in-memory & on-disk records.
    #[test]
    fn wal_faults_rename_and_compaction_preserve_records() {
        let path = temp_wal_path("rename_compact_fault");
        let fs = Arc::new(FaultInjectingFs::new());
        let spool = MemoryRetrySpool::open_with_fs(&path, fs.clone()).unwrap();
        let wid = Uuid::new_v4();
        let nid = Uuid::new_v4();
        let e1 = sample_entry("Запись 1", 0.85);
        let e2 = sample_entry("Запись 2", 0.85);
        let id1 = e1.id;
        let id2 = e2.id;
        spool
            .record_entries(&[(wid, nid, e1), (wid, nid, e2)])
            .unwrap();

        // Inject Rename fault during remove_persisted(id1)
        fs.set_rewrite_fault(Some(WalIoStage::Rename));
        let err_rename = spool
            .remove_persisted(wid, &[id1])
            .expect_err("rename fault must fail remove_persisted");
        assert!(matches!(
            err_rename,
            WalError::Io {
                stage: WalIoStage::Rename,
                ..
            }
        ));
        // Both records MUST still exist in memory AND on disk
        assert!(spool.contains_id(id1));
        assert!(spool.contains_id(id2));
        assert_eq!(spool.total_len(), 2);

        // Inject Compaction fault during compact()
        fs.set_rewrite_fault(Some(WalIoStage::Compaction));
        let err_compact = spool
            .compact()
            .expect_err("compaction fault must fail compact()");
        assert!(matches!(
            err_compact,
            WalError::Io {
                stage: WalIoStage::Compaction,
                ..
            }
        ));
        assert_eq!(spool.total_len(), 2);

        // Clear fault -> remove_persisted(id1) succeeds cleanly
        fs.set_rewrite_fault(None);
        assert_eq!(spool.remove_persisted(wid, &[id1]).unwrap(), 1);
        assert!(!spool.contains_id(id1));
        assert!(spool.contains_id(id2));
        assert_eq!(spool.metrics().removed_committed_count, 1);

        let reopened = MemoryRetrySpool::open(&path).unwrap();
        assert!(!reopened.contains_id(id1));
        assert!(reopened.contains_id(id2));
        let _ = fs::remove_file(&path);
    }

    /// WAL Tests 6, 7, 8, 9, 10: Crash during write, crash during compaction (orphaned .tmp),
    /// corrupt trailing JSONL line, corrupt middle JSONL line, and empty WAL file.
    #[test]
    fn wal_crash_and_corruption_recovery_scenarios() {
        // Test 10: Empty WAL file opens cleanly
        let empty_path = temp_wal_path("empty");
        fs::write(&empty_path, "").unwrap();
        let empty_spool = MemoryRetrySpool::open(&empty_path).unwrap();
        assert_eq!(empty_spool.total_len(), 0);
        let _ = fs::remove_file(&empty_path);

        // Tests 6 & 8: Crash during write leaving partial/corrupt trailing JSONL line
        let trail_path = temp_wal_path("trailing_corrupt");
        let wid = Uuid::new_v4();
        let nid = Uuid::new_v4();
        let e1 = sample_entry("До сбоя #1", 0.90);
        let e2 = sample_entry("До сбоя #2", 0.92);
        let id1 = e1.id;
        let id2 = e2.id;
        {
            let spool = MemoryRetrySpool::open(&trail_path).unwrap();
            spool
                .record_entries(&[(wid, nid, e1), (wid, nid, e2)])
                .unwrap();
        }
        // Simulate abrupt power loss mid-write at tail
        let mut f = OpenOptions::new().append(true).open(&trail_path).unwrap();
        f.write_all(b"{\"worldId\":\"broken-partial-json-without-newline")
            .unwrap();
        f.sync_all().unwrap();
        drop(f);

        let recovered_trail = MemoryRetrySpool::open(&trail_path).unwrap();
        assert_eq!(recovered_trail.total_len(), 2);
        assert!(recovered_trail.contains_id(id1));
        assert!(recovered_trail.contains_id(id2));
        assert_eq!(recovered_trail.metrics().corrupt_lines_skipped, 1);
        let _ = fs::remove_file(&trail_path);

        // Test 9: Corrupt line in the MIDDLE of WAL -> surrounding valid records still recover
        let mid_path = temp_wal_path("middle_corrupt");
        let m1 = sample_entry("До повреждения", 0.88);
        let m2 = sample_entry("После повреждения", 0.91);
        let mid1 = m1.id;
        let mid2 = m2.id;
        let line1 = serde_json::to_string(&WalMemoryRecord {
            world_id: wid,
            npc_id: nid,
            entry: m1,
        })
        .unwrap();
        let line2 = serde_json::to_string(&WalMemoryRecord {
            world_id: wid,
            npc_id: nid,
            entry: m2,
        })
        .unwrap();
        fs::write(
            &mid_path,
            format!("{line1}\n{{CORRUPT_MID_LINE}}\n{line2}\n"),
        )
        .unwrap();

        let recovered_mid = MemoryRetrySpool::open(&mid_path).unwrap();
        assert_eq!(recovered_mid.total_len(), 2);
        assert!(recovered_mid.contains_id(mid1));
        assert!(recovered_mid.contains_id(mid2));
        assert_eq!(recovered_mid.metrics().corrupt_lines_skipped, 1);
        let _ = fs::remove_file(&mid_path);

        // Test 7: Crash during compaction leaves orphaned `.wal.tmp.*` file alongside intact WAL
        let comp_path = temp_wal_path("crash_compaction");
        let c1 = sample_entry("Целая запись до compaction", 0.95);
        let cid1 = c1.id;
        {
            let spool = MemoryRetrySpool::open(&comp_path).unwrap();
            spool.record_entries(&[(wid, nid, c1)]).unwrap();
        }
        let orphan_tmp = comp_path.with_extension("wal.tmp.aborted123");
        fs::write(&orphan_tmp, "partial tmp file").unwrap();
        assert!(orphan_tmp.exists());

        let recovered_comp = MemoryRetrySpool::open(&comp_path).unwrap();
        assert!(recovered_comp.contains_id(cid1));
        assert!(
            !orphan_tmp.exists(),
            "orphaned compaction temp file must be cleaned up on recovery"
        );
        assert_eq!(recovered_comp.metrics().orphaned_tmp_cleaned, 1);
        let _ = fs::remove_file(&comp_path);
    }

    /// WAL Tests 11, 12, 13, 14: Exact 2048 fill, 2049th important entry returns explicit
    /// WalError::CapacityFull with entry intact, ZERO silent drops or uncommitted evictions,
    /// and removal ONLY after explicit PostgreSQL COMMIT (`remove_persisted`).
    #[test]
    fn wal_capacity_2048_explicit_backpressure_no_silent_drop_and_commit_removal() {
        let path = temp_wal_path("cap_2048");
        let spool = MemoryRetrySpool::open(&path).unwrap();
        let wid = Uuid::new_v4();
        let nid = Uuid::new_v4();

        let mut first_2048_ids = Vec::with_capacity(MAX_WAL_ENTRIES_PER_WORLD);
        let mut batch = Vec::with_capacity(MAX_WAL_ENTRIES_PER_WORLD);
        for i in 0..MAX_WAL_ENTRIES_PER_WORLD {
            let e = sample_entry(&format!("WAL #{i}"), 0.85);
            first_2048_ids.push(e.id);
            batch.push((wid, nid, e));
        }
        let report = spool.record_entries(&batch).unwrap();
        assert_eq!(report.accepted, MAX_WAL_ENTRIES_PER_WORLD);
        assert_eq!(spool.count_for_world(wid), MAX_WAL_ENTRIES_PER_WORLD);

        // 2049th important entry MUST return explicit WalError::CapacityFull with the entry intact
        let entry_2049 = sample_entry("2049-я критическая запись", 0.99);
        let id_2049 = entry_2049.id;
        let err = spool
            .record_entries(&[(wid, nid, entry_2049)])
            .expect_err("2049th entry must return explicit CapacityFull, never silently drop");
        let returned_entry = match err {
            WalError::CapacityFull {
                world_id,
                limit,
                mut rejected,
            } => {
                assert_eq!(world_id, wid);
                assert_eq!(limit, MAX_WAL_ENTRIES_PER_WORLD);
                assert_eq!(rejected.len(), 1);
                assert_eq!(rejected[0].2.id, id_2049);
                rejected.pop().unwrap().2
            }
            other => panic!("expected CapacityFull, got {other:?}"),
        };

        // Verify ALL 2048 existing uncommitted entries are untouched (no eviction!)
        assert_eq!(spool.count_for_world(wid), MAX_WAL_ENTRIES_PER_WORLD);
        assert!(spool.contains_id(first_2048_ids[0]));
        assert!(spool.contains_id(first_2048_ids[MAX_WAL_ENTRIES_PER_WORLD - 1]));
        assert_eq!(spool.metrics().rejected_count, 1);

        // Only after PostgreSQL COMMIT confirms id[0], remove_persisted frees 1 slot -> retry succeeds!
        assert_eq!(
            spool.remove_persisted(wid, &[first_2048_ids[0]]).unwrap(),
            1
        );
        assert_eq!(spool.count_for_world(wid), MAX_WAL_ENTRIES_PER_WORLD - 1);
        let retry_report = spool.record_entries(&[(wid, nid, returned_entry)]).unwrap();
        assert_eq!(retry_report.accepted, 1);
        assert!(spool.contains_id(id_2049));
        assert_eq!(spool.count_for_world(wid), MAX_WAL_ENTRIES_PER_WORLD);

        let _ = fs::remove_file(&path);
    }

    /// WAL Test 15: Concurrent writes + compaction preserve 100% of uncommitted records with no races.
    #[test]
    fn wal_concurrent_writes_and_compaction_preserve_all_uncommitted() {
        let path = temp_wal_path("concurrent_compact");
        let spool = MemoryRetrySpool::open(&path).unwrap();
        let wid = Uuid::new_v4();
        let nid = Uuid::new_v4();

        let done = Arc::new(AtomicBool::new(false));
        let compactor_spool = spool.clone();
        let compactor_done = done.clone();
        let compactor = std::thread::spawn(move || {
            while !compactor_done.load(Ordering::Acquire) {
                let _ = compactor_spool.compact();
                std::thread::yield_now();
            }
        });

        let mut all_ids = Vec::new();
        let mut writers = Vec::new();
        for t in 0..4 {
            let s = spool.clone();
            writers.push(std::thread::spawn(move || {
                let mut ids = Vec::new();
                for i in 0..25 {
                    let e = sample_entry(&format!("T{t} #{i}"), 0.85);
                    ids.push(e.id);
                    s.record_entries(&[(wid, nid, e)]).unwrap();
                }
                ids
            }));
        }

        for w in writers {
            all_ids.extend(w.join().unwrap());
        }
        done.store(true, Ordering::Release);
        compactor.join().unwrap();

        assert_eq!(spool.count_for_world(wid), 100);
        let reopened = MemoryRetrySpool::open(&path).unwrap();
        assert_eq!(reopened.count_for_world(wid), 100);
        for id in &all_ids {
            assert!(reopened.contains_id(*id));
        }
        let _ = fs::remove_file(&path);
    }

    /// WAL-01: Partial write rollback restores exact original file length with zero torn bytes,
    /// and CRC32 framing rejects bit-flipped or truncated lines during crash recovery while
    /// preserving all valid records.
    #[test]
    fn wal_01_partial_write_rollback_and_crc32_corruption_recovery() {
        let path = temp_wal_path("wal01_partial_crc");
        let wid = Uuid::new_v4();
        let nid = Uuid::new_v4();

        let spool = MemoryRetrySpool::open(&path).unwrap();
        let e1 = sample_entry("WAL-01 valid #1", 0.90);
        let e2 = sample_entry("WAL-01 valid #2", 0.85);
        spool
            .record_entries(&[(wid, nid, e1.clone()), (wid, nid, e2.clone())])
            .unwrap();
        let original_len = fs::metadata(&path).unwrap().len();
        assert!(original_len > 0);

        // Simulate a partial write (half a framed record written, then I/O failure)
        {
            let mut f = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&path)
                .unwrap();
            let err =
                RealWalFileSystem::execute_append_with_rollback(&mut f, original_len, |file| {
                    file.write_all(b"v1:deadbeef|{\"world_id\":\"torn-half-line")
                        .map_err(|e| (WalIoStage::Write, e.to_string()))?;
                    Err((
                        WalIoStage::Write,
                        "simulated mid-batch disk full".to_string(),
                    ))
                })
                .expect_err("partial write must fail");
            assert_eq!(err.0, WalIoStage::Write);
        }
        // File length MUST be rolled back to exact original_len (no torn tail bytes)
        assert_eq!(
            fs::metadata(&path).unwrap().len(),
            original_len,
            "partial write rollback must truncate WAL back to original_len"
        );

        // Now simulate a power-loss crash leaving a bit-flipped CRC32 line + truncated v1 frame
        {
            let mut f = OpenOptions::new().append(true).open(&path).unwrap();
            let e3 = sample_entry("WAL-01 tampered", 0.92);
            let rec_json = serde_json::to_string(&WalMemoryRecord {
                world_id: wid,
                npc_id: nid,
                entry: e3,
            })
            .unwrap();
            writeln!(f, "v1:00000000|{rec_json}").unwrap(); // wrong CRC32
            writeln!(f, "v1:12345678|{{\"truncated\":").unwrap(); // torn frame
            f.sync_all().unwrap();
        }

        let reopened = MemoryRetrySpool::open(&path).unwrap();
        assert_eq!(reopened.count_for_world(wid), 2);
        assert!(reopened.contains_id(e1.id));
        assert!(reopened.contains_id(e2.id));
        assert_eq!(reopened.metrics().corrupt_lines_skipped, 2);

        let _ = fs::remove_file(&path);
    }
}
