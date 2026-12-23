use std::collections::BTreeMap;

use utopia_core::PageId;
use utopia_doc::Frontier;
use utopia_store::Store;

use crate::{cursor_key, Cursor, CursorSpace, Failure, Incoming, Result, SyncError, Transport};

#[derive(Debug, Clone)]
pub struct QueuedSnapshot {
    pub page: PageId,
    pub covers_seq: u64,
    pub space: CursorSpace,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotFate {
    Sent,
    Foreign,
    Refused,
}

#[derive(Debug, Default)]
pub(crate) struct SnapshotQueue {
    queued: Vec<QueuedSnapshot>,
    refused: BTreeMap<PageId, (CursorSpace, u64)>,
}

impl SnapshotQueue {
    pub(crate) fn outgoing(&self) -> Vec<QueuedSnapshot> {
        self.queued.clone()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.queued.is_empty()
    }

    pub(crate) fn settle(&mut self, fates: &[(PageId, u64, SnapshotFate)], space: &CursorSpace) {
        for (page, covers_seq, fate) in fates {
            self.queued
                .retain(|q| !(&q.page == page && q.covers_seq == *covers_seq));
            if *fate == SnapshotFate::Refused {
                self.refused
                    .insert(page.clone(), (space.clone(), *covers_seq));
            }
        }
    }

    pub(crate) fn offer(
        &mut self,
        store: &mut Store,
        compact: Vec<(PageId, u64)>,
        space: &CursorSpace,
    ) -> Result<()> {
        for (page, head) in compact {
            let local = store
                .sync_get(&cursor_key(&page))?
                .and_then(|raw| Cursor::decode(&raw));
            if !local.is_some_and(|c| c.covers(space, head)) {
                continue;
            }
            if self
                .refused
                .get(&page)
                .is_some_and(|(s, seq)| s == space && *seq == head)
            {
                continue;
            }
            if !store.page_exists(&page)? || store.has_waiting(&page)? {
                continue;
            }
            let payload = store.export_since(&page, &Frontier::default())?;
            self.queued.retain(|q| q.page != page);
            self.queued.push(QueuedSnapshot {
                page,
                covers_seq: head,
                space: space.clone(),
                payload,
            });
        }
        Ok(())
    }
}

pub(crate) fn send<T: Transport + ?Sized>(
    t: &mut T,
    snapshots: Vec<QueuedSnapshot>,
    space: &CursorSpace,
    inc: &mut Incoming,
) -> Result<()> {
    for snap in snapshots {
        let page = snap.page;
        let covers_seq = snap.covers_seq;
        if &snap.space != space {
            inc.snapshot_fates
                .push((page, covers_seq, SnapshotFate::Foreign));
            continue;
        }
        match t.put_snapshot(&page, covers_seq, snap.payload) {
            Ok(()) => {
                inc.snapshots_sent += 1;
                inc.snapshot_fates
                    .push((page, covers_seq, SnapshotFate::Sent));
            }
            Err(e) => {
                let f = Failure::page(&page, &e);
                if f.is_terminal() {
                    return Err(e);
                }
                if matches!(e, SyncError::Refused { .. }) {
                    inc.snapshot_fates
                        .push((page, covers_seq, SnapshotFate::Refused));
                }
                inc.failed.push(f);
            }
        }
    }
    Ok(())
}
