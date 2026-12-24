use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{RwLock, mpsc};
use uuid::Uuid;

const MAX_CONNS_PER_USER: usize = 3;

type UserConnections = Vec<(Uuid, mpsc::UnboundedSender<String>)>;

#[derive(Clone, Default)]
pub struct DmHub {
    connections: Arc<RwLock<HashMap<i32, UserConnections>>>,
}

impl DmHub {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a new socket sender for `user_id`. Returns `None` if user already reached max connections.
    pub async fn register(&self, user_id: i32) -> Option<(Uuid, mpsc::UnboundedReceiver<String>)> {
        let mut map = self.connections.write().await;
        let list = map.entry(user_id).or_default();
        list.retain(|(_, tx)| !tx.is_closed());
        if list.len() >= MAX_CONNS_PER_USER {
            return None;
        }
        let id = Uuid::new_v4();
        let (tx, rx) = mpsc::unbounded_channel();
        list.push((id, tx));
        Some((id, rx))
    }

    pub async fn unregister(&self, user_id: i32, conn_id: Uuid) {
        let mut map = self.connections.write().await;
        if let Some(list) = map.get_mut(&user_id) {
            list.retain(|(id, _)| *id != conn_id);
            if list.is_empty() {
                map.remove(&user_id);
            }
        }
    }

    pub async fn disconnect_user(&self, user_id: i32) {
        self.connections.write().await.remove(&user_id);
    }

    pub async fn send_json(&self, user_id: i32, payload: &serde_json::Value) {
        let Ok(text) = serde_json::to_string(payload) else {
            return;
        };
        let mut dead = false;
        {
            let map = self.connections.read().await;
            if let Some(list) = map.get(&user_id) {
                for (_, tx) in list {
                    if tx.send(text.clone()).is_err() {
                        dead = true;
                    }
                }
            }
        }
        if dead {
            let mut map = self.connections.write().await;
            if let Some(list) = map.get_mut(&user_id) {
                list.retain(|(_, tx)| !tx.is_closed());
                if list.is_empty() {
                    map.remove(&user_id);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hub_fans_out_and_caps_connections_per_user() {
        let hub = DmHub::new();
        let (id1, mut rx1) = hub.register(9).await.unwrap();
        let (_id2, mut rx2) = hub.register(9).await.unwrap();
        let (_id3, _rx3) = hub.register(9).await.unwrap();
        // 4th connection must be rejected
        assert!(hub.register(9).await.is_none());

        hub.send_json(9, &serde_json::json!({"event": "pong"}))
            .await;
        assert_eq!(rx1.recv().await.unwrap(), r#"{"event":"pong"}"#);
        assert_eq!(rx2.recv().await.unwrap(), r#"{"event":"pong"}"#);

        hub.unregister(9, id1).await;
        assert!(hub.register(9).await.is_some());
    }
}
