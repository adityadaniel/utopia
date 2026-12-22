use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use axum::extract::ws::{Message, WebSocket};
use tokio::sync::broadcast;

type Channels = HashMap<String, broadcast::Sender<String>>;

#[derive(Clone, Default)]
pub struct Events {
    channels: Arc<Mutex<Channels>>,
    tasks: Arc<AtomicUsize>,
}

impl Events {
    fn channels(&self) -> MutexGuard<'_, Channels> {
        self.channels.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn graphs(&self) -> usize {
        self.channels().len()
    }

    pub fn tasks(&self) -> usize {
        self.tasks.load(Ordering::SeqCst)
    }

    pub(crate) fn subscribe(&self, gid: &str) -> Subscription {
        let rx = self
            .channels()
            .entry(gid.to_string())
            .or_insert_with(|| broadcast::channel(256).0)
            .subscribe();
        Subscription {
            rx: Some(rx),
            gid: gid.to_string(),
            events: self.clone(),
        }
    }

    pub(crate) fn notify(&self, gid: &str, pid: &str, head: u64) {
        if let Some(tx) = self.channels().get(gid) {
            let msg = serde_json::json!({ "page_id": pid, "head_seq": head }).to_string();
            let _ = tx.send(msg);
        }
    }
}

pub(crate) struct Subscription {
    rx: Option<broadcast::Receiver<String>>,
    gid: String,
    events: Events,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.rx.take();
        let mut channels = self.events.channels();
        if channels
            .get(&self.gid)
            .is_some_and(|tx| tx.receiver_count() == 0)
        {
            channels.remove(&self.gid);
        }
    }
}

struct Running(Arc<AtomicUsize>);

impl Running {
    fn start(tasks: &Arc<AtomicUsize>) -> Self {
        tasks.fetch_add(1, Ordering::SeqCst);
        Self(tasks.clone())
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

pub(crate) async fn forward(mut socket: WebSocket, mut sub: Subscription) {
    let _running = Running::start(&sub.events.tasks);
    let Some(rx) = sub.rx.as_mut() else {
        return;
    };
    loop {
        tokio::select! {
            notice = rx.recv() => match notice {
                Ok(msg) => {
                    if socket.send(Message::Text(msg.into())).await.is_err() {
                        return;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => return,
            },
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => {}
            },
        }
    }
}
