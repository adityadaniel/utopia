use utopia_core::BlockId;

use crate::Store;

impl Store {
    pub fn set_clock(&mut self, now_ms: Option<i64>) {
        self.clock = now_ms;
    }

    pub fn now(&self) -> i64 {
        self.clock.unwrap_or_else(utopia_core::now_ms)
    }

    pub fn new_block_id(&self) -> BlockId {
        match self.clock {
            Some(ms) => BlockId::at(ms),
            None => BlockId::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use utopia_core::{BlockKind, Command, PageId};

    use crate::{EditOpts, Store};

    #[test]
    fn e4_a_block_minted_under_a_fixed_clock_was_created_at_that_time() {
        let dir = tempfile::tempdir().unwrap();
        let graph = dir.path().join("g.utopia");
        let at = 1_798_794_600_000;
        let (page, id): (PageId, _) = {
            let mut s = Store::open(&graph).unwrap();
            let page = s.create_page("Day log").unwrap();
            s.set_clock(Some(at));
            let id = s.new_block_id();
            s.execute(
                &page,
                vec![Command::InsertBlock {
                    id: id.clone(),
                    parent: None,
                    after: None,
                    text: "Call the bank".into(),
                    kind: BlockKind::Todo,
                }],
                EditOpts::default(),
            )
            .unwrap();
            s.set_clock(None);
            assert_ne!(s.new_block_id().timestamp_ms(), Some(at));
            (page, id)
        };
        let mut s = Store::open(&graph).unwrap();
        let st = s.page_state(&page).unwrap();
        assert_eq!(st.block(&id).map(|b| b.created_at), Some(at));
    }
}
