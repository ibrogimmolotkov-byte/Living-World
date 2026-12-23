use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{broadcast, RwLock};
use uuid::Uuid;

use crate::domain::events::WorldStreamEvent;

#[derive(Clone, Default)]
pub struct WorldBroadcaster {
    channels: Arc<RwLock<HashMap<Uuid, broadcast::Sender<WorldStreamEvent>>>>,
}

impl WorldBroadcaster {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn subscribe(&self, world_id: Uuid) -> broadcast::Receiver<WorldStreamEvent> {
        let mut guard = self.channels.write().await;
        let sender = guard
            .entry(world_id)
            .or_insert_with(|| broadcast::channel(256).0);
        sender.subscribe()
    }

    pub async fn publish(&self, world_id: Uuid, event: WorldStreamEvent) {
        let guard = self.channels.read().await;
        if let Some(sender) = guard.get(&world_id) {
            let _ = sender.send(event);
        }
    }
}
