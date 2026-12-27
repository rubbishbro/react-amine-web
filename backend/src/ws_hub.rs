use chrono::{NaiveDateTime, Utc};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{RwLock, mpsc};
use uuid::Uuid;

const MAX_CONNS_PER_USER: usize = 6;

type UserConnections = Vec<(Uuid, mpsc::UnboundedSender<String>)>;

#[derive(Clone, Default)]
pub struct DmHub {
    connections: Arc<RwLock<HashMap<i32, UserConnections>>>,
    last_seen: Arc<RwLock<HashMap<i32, NaiveDateTime>>>,
}

impl DmHub {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a new socket sender for `user_id`. Returns `None` if user already reached max connections.
    pub async fn register(&self, user_id: i32) -> Option<(Uuid, mpsc::UnboundedReceiver<String>)> {
        let (id, rx, _) = self.register_with_presence(user_id).await?;
        Some((id, rx))
    }

    /// Registers a new socket sender and reports whether `user_id` just transitioned from offline to online.
    /// If the user exceeds `MAX_CONNS_PER_USER` open tabs, the oldest connection is evicted so the active tab always succeeds.
    pub async fn register_with_presence(
        &self,
        user_id: i32,
    ) -> Option<(Uuid, mpsc::UnboundedReceiver<String>, bool)> {
        let mut map = self.connections.write().await;
        let list = map.entry(user_id).or_default();
        list.retain(|(_, tx)| !tx.is_closed());
        let became_online = list.is_empty();
        while list.len() >= MAX_CONNS_PER_USER {
            list.remove(0);
        }
        let id = Uuid::new_v4();
        let (tx, rx) = mpsc::unbounded_channel();
        list.push((id, tx));
        Some((id, rx, became_online))
    }

    /// Removes a socket connection. Returns `true` if the user just went offline (0 active sockets).
    pub async fn unregister(&self, user_id: i32, conn_id: Uuid) -> bool {
        let went_offline = {
            let mut map = self.connections.write().await;
            if let Some(list) = map.get_mut(&user_id) {
                list.retain(|(id, _)| *id != conn_id);
                if list.is_empty() {
                    map.remove(&user_id);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };
        if went_offline {
            self.last_seen
                .write()
                .await
                .insert(user_id, Utc::now().naive_utc());
        }
        went_offline
    }

    pub async fn disconnect_user(&self, user_id: i32) {
        let removed = self.connections.write().await.remove(&user_id).is_some();
        if removed {
            self.last_seen
                .write()
                .await
                .insert(user_id, Utc::now().naive_utc());
        }
    }

    pub async fn is_online(&self, user_id: i32) -> bool {
        let map = self.connections.read().await;
        map.get(&user_id)
            .is_some_and(|list| list.iter().any(|(_, tx)| !tx.is_closed()))
    }

    pub async fn online_user_ids(&self) -> Vec<i32> {
        let map = self.connections.read().await;
        let mut ids: Vec<i32> = map
            .iter()
            .filter_map(|(&uid, list)| list.iter().any(|(_, tx)| !tx.is_closed()).then_some(uid))
            .collect();
        ids.sort_unstable();
        ids
    }

    pub async fn last_seen(&self, user_id: i32) -> Option<NaiveDateTime> {
        self.last_seen.read().await.get(&user_id).copied()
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

    pub async fn broadcast_json(&self, payload: &serde_json::Value) {
        let Ok(text) = serde_json::to_string(payload) else {
            return;
        };
        let map = self.connections.read().await;
        for list in map.values() {
            for (_, tx) in list {
                let _ = tx.send(text.clone());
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
        let mut ids = Vec::new();
        let mut rxs = Vec::new();
        for i in 0..MAX_CONNS_PER_USER {
            let (id, rx, became_online) = hub.register_with_presence(9).await.unwrap();
            assert_eq!(became_online, i == 0);
            ids.push(id);
            rxs.push(rx);
        }
        // Exceeding MAX_CONNS_PER_USER evicts the oldest socket (ids[0]) cleanly
        let (newest_id, mut newest_rx, became_online) =
            hub.register_with_presence(9).await.unwrap();
        assert!(!became_online);
        assert!(hub.is_online(9).await);
        assert_eq!(hub.online_user_ids().await, vec![9]);

        // Oldest receiver closed, active receivers still fan out
        assert!(rxs[0].recv().await.is_none());
        hub.send_json(9, &serde_json::json!({"event": "pong"}))
            .await;
        assert_eq!(rxs[1].recv().await.unwrap(), r#"{"event":"pong"}"#);
        assert_eq!(newest_rx.recv().await.unwrap(), r#"{"event":"pong"}"#);

        for id in ids.into_iter().skip(1) {
            assert!(!hub.unregister(9, id).await);
        }
        assert!(hub.unregister(9, newest_id).await);
        assert!(!hub.is_online(9).await);
        assert!(hub.last_seen(9).await.is_some());
    }
}
