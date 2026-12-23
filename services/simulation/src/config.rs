use std::env;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use thiserror::Error;
use uuid::Uuid;

pub const MIN_PRODUCTION_SESSION_SECRET_LEN: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnv {
    Development,
    Production,
}

impl AppEnv {
    pub fn is_production(self) -> bool {
        matches!(self, AppEnv::Production)
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("APP_ACCESS_CODE must be set and non-empty")]
    MissingAccessCode,
    #[error(
        "SESSION_SECRET must be set and at least {MIN_PRODUCTION_SESSION_SECRET_LEN} characters long in production"
    )]
    WeakOrMissingSessionSecret,
    #[error("COOKIE_SECURE cannot be false in production")]
    InsecureCookieInProduction,
    #[error("MEMORY_WAL_PATH must be explicitly set to a persistent path in production")]
    MissingWalPathInProduction,
    #[error("MEMORY_WAL_PATH cannot point inside a temporary directory in production")]
    TemporaryWalPathInProduction,
}

/// Returns true if `path` resides inside the OS temporary directory (`/tmp`, `/var/tmp`, or `std::env::temp_dir()`).
pub fn is_temporary_wal_path(path: &Path) -> bool {
    let tmp = std::env::temp_dir();
    path.starts_with(&tmp)
        || path.starts_with(Path::new("/tmp"))
        || path.starts_with(Path::new("/var/tmp"))
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub app_env: AppEnv,
    pub host: String,
    pub port: u16,
    pub database_url: String,
    /// Conventional pre-fall starting date for Shiganshina District (ISO-8601 local datetime).
    /// Stored in configuration so it is never hard-coded as an unverified canonical date.
    pub default_start_date: String,
    pub default_map_width: u32,
    pub default_map_height: u32,
    pub base_game_minutes_per_real_second: f64,
    pub autosave_interval_seconds: u64,
    /// Server-side access code verified by POST /api/v1/auth/login (never exposed to frontend).
    pub app_access_code: String,
    /// HMAC-SHA256 key used to sign HttpOnly session cookies (server-only).
    pub session_secret: String,
    /// Whether the session cookie sets the `Secure` attribute (must be true in production HTTPS).
    pub cookie_secure: bool,
    /// Explicit allowlist of origins for CORS, CSRF Origin check, and WebSocket Origin check.
    pub cors_allowed_origins: Vec<String>,
    /// Explicit allowlist of reverse proxy IP addresses permitted to supply X-Forwarded-For.
    pub trusted_proxies: Vec<IpAddr>,
    pub static_dir: Option<String>,
    /// Explicit path to durable NPC memory WAL file (mandatory persistent path in production).
    pub memory_wal_path: Option<PathBuf>,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|key| env::var(key).ok())
    }

    pub fn from_lookup<F>(get: F) -> Result<Self, ConfigError>
    where
        F: Fn(&str) -> Option<String>,
    {
        // Fail closed: default to Production unless explicitly marked as development/local/test.
        let raw_env = get("APP_ENV")
            .or_else(|| get("RUST_ENV"))
            .or_else(|| get("NODE_ENV"))
            .unwrap_or_else(|| "production".to_string());
        let app_env = match raw_env.trim().to_ascii_lowercase().as_str() {
            "development" | "dev" | "local" | "test" => AppEnv::Development,
            _ => AppEnv::Production,
        };

        let host = get("HOST").unwrap_or_else(|| "0.0.0.0".to_string());
        let port = get("PORT")
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(8080);
        let database_url = get("DATABASE_URL").unwrap_or_else(|| {
            "postgres://postgres:postgres@127.0.0.1:5432/living_world".to_string()
        });
        let default_start_date =
            get("WORLD_START_DATE").unwrap_or_else(|| "0844-04-01T08:00:00".to_string());
        let default_map_width = get("MAP_WIDTH")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(crate::domain::expanded_map::DEFAULT_SIZE);
        let default_map_height = get("MAP_HEIGHT")
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(crate::domain::expanded_map::DEFAULT_SIZE);
        let base_game_minutes_per_real_second = get("BASE_GAME_MINUTES_PER_REAL_SECOND")
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| *v > 0.0)
            .unwrap_or(1.0);
        let autosave_interval_seconds = get("AUTOSAVE_INTERVAL_SECONDS")
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|v| *v >= 5)
            .unwrap_or(30);

        // No hardcoded fallback access code in any environment.
        let app_access_code = get("APP_ACCESS_CODE")
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .ok_or(ConfigError::MissingAccessCode)?;

        // Never silently generate SESSION_SECRET in production; enforce minimum length.
        let session_secret = match get("SESSION_SECRET").map(|v| v.trim().to_string()) {
            Some(secret) if secret.len() >= MIN_PRODUCTION_SESSION_SECRET_LEN => secret,
            Some(secret) if !app_env.is_production() && secret.len() >= 16 => secret,
            Some(_) | None if app_env.is_production() => {
                return Err(ConfigError::WeakOrMissingSessionSecret);
            }
            Some(_) | None => {
                // Convenient ephemeral secret strictly for non-production local runs.
                format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
            }
        };

        let cookie_secure = match get("COOKIE_SECURE") {
            Some(v) => matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"),
            None => app_env.is_production(),
        };
        if app_env.is_production() && !cookie_secure {
            return Err(ConfigError::InsecureCookieInProduction);
        }

        // Never allow wildcard "*" when credentials/cookies are enabled
        let cors_allowed_origins: Vec<String> = get("CORS_ALLOWED_ORIGINS")
            .unwrap_or_else(|| {
                if app_env.is_production() {
                    String::new()
                } else {
                    "http://localhost:5173,http://127.0.0.1:5173,http://localhost:8080".to_string()
                }
            })
            .split(',')
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty() && s != "*")
            .collect();

        let trusted_proxies: Vec<IpAddr> = get("TRUSTED_PROXIES")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<IpAddr>().ok())
            .filter(|ip| !ip.is_unspecified())
            .collect();

        let static_dir = get("STATIC_DIR").filter(|v| !v.trim().is_empty());
        let memory_wal_path = get("MEMORY_WAL_PATH")
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        if app_env.is_production() {
            match &memory_wal_path {
                None => return Err(ConfigError::MissingWalPathInProduction),
                Some(p) if is_temporary_wal_path(p) => {
                    return Err(ConfigError::TemporaryWalPathInProduction);
                }
                Some(_) => {}
            }
        }

        Ok(Self {
            app_env,
            host,
            port,
            database_url,
            default_start_date,
            default_map_width,
            default_map_height,
            base_game_minutes_per_real_second,
            autosave_interval_seconds,
            app_access_code,
            session_secret,
            cookie_secure,
            cors_allowed_origins,
            trusted_proxies,
            static_dir,
            memory_wal_path,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn lookup_from(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |k| map.get(k).cloned()
    }

    #[test]
    fn production_rejects_missing_access_code() {
        let res = AppConfig::from_lookup(lookup_from(&[
            ("APP_ENV", "production"),
            ("SESSION_SECRET", "0123456789abcdef0123456789abcdef"),
        ]));
        assert_eq!(res.unwrap_err(), ConfigError::MissingAccessCode);
    }

    #[test]
    fn production_rejects_missing_or_short_session_secret() {
        let missing = AppConfig::from_lookup(lookup_from(&[
            ("APP_ENV", "production"),
            ("APP_ACCESS_CODE", "strong-prod-code"),
        ]));
        assert_eq!(
            missing.unwrap_err(),
            ConfigError::WeakOrMissingSessionSecret
        );

        let short = AppConfig::from_lookup(lookup_from(&[
            ("APP_ENV", "production"),
            ("APP_ACCESS_CODE", "strong-prod-code"),
            ("SESSION_SECRET", "too-short-secret"),
        ]));
        assert_eq!(short.unwrap_err(), ConfigError::WeakOrMissingSessionSecret);
    }

    #[test]
    fn production_rejects_insecure_cookie_and_accepts_valid_config() {
        let insecure = AppConfig::from_lookup(lookup_from(&[
            ("APP_ENV", "production"),
            ("APP_ACCESS_CODE", "strong-prod-code"),
            ("SESSION_SECRET", "0123456789abcdef0123456789abcdef"),
            ("COOKIE_SECURE", "false"),
        ]));
        assert_eq!(
            insecure.unwrap_err(),
            ConfigError::InsecureCookieInProduction
        );

        let ok = AppConfig::from_lookup(lookup_from(&[
            ("APP_ACCESS_CODE", "strong-prod-code"),
            ("SESSION_SECRET", "0123456789abcdef0123456789abcdef"),
            ("MEMORY_WAL_PATH", "/var/lib/living-world/memory_wal.jsonl"),
            ("CORS_ALLOWED_ORIGINS", "https://living-world.example, *"),
        ]))
        .expect("default env is production and valid config succeeds");
        assert!(ok.app_env.is_production());
        assert!(ok.cookie_secure);
        assert_eq!(
            ok.cors_allowed_origins,
            vec!["https://living-world.example".to_string()]
        );
    }

    #[test]
    fn development_allows_http_cookie_and_requires_explicit_access_code() {
        let missing = AppConfig::from_lookup(lookup_from(&[("APP_ENV", "development")]));
        assert_eq!(missing.unwrap_err(), ConfigError::MissingAccessCode);

        let ok = AppConfig::from_lookup(lookup_from(&[
            ("APP_ENV", "development"),
            ("APP_ACCESS_CODE", "my-local-dev-pass"),
            ("COOKIE_SECURE", "false"),
        ]))
        .expect("dev config succeeds");
        assert!(!ok.app_env.is_production());
        assert!(!ok.cookie_secure);
        assert!(ok.session_secret.len() >= 32);
    }

    #[test]
    fn wal_03_production_rejects_missing_or_temporary_wal_path() {
        let missing = AppConfig::from_lookup(lookup_from(&[
            ("APP_ENV", "production"),
            ("APP_ACCESS_CODE", "strong-prod-code"),
            ("SESSION_SECRET", "0123456789abcdef0123456789abcdef"),
        ]));
        assert_eq!(
            missing.unwrap_err(),
            ConfigError::MissingWalPathInProduction
        );

        let tmp_wal = std::env::temp_dir()
            .join("living_world_bad.jsonl")
            .to_string_lossy()
            .to_string();
        let temp_res = AppConfig::from_lookup(lookup_from(&[
            ("APP_ENV", "production"),
            ("APP_ACCESS_CODE", "strong-prod-code"),
            ("SESSION_SECRET", "0123456789abcdef0123456789abcdef"),
            ("MEMORY_WAL_PATH", &tmp_wal),
        ]));
        assert_eq!(
            temp_res.unwrap_err(),
            ConfigError::TemporaryWalPathInProduction
        );
    }
}
