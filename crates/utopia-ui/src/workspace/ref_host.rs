use gpui::{Context, Window};
use utopia_core::{BlockId, BlockKind, PageId};

use super::Workspace;

impl crate::reference::RefRowHost for Workspace {
    fn open_reference(
        &mut self,
        page: PageId,
        block: BlockId,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_shifted(page, None, Some(block), shift, window, cx);
    }

    fn open_reference_page(
        &mut self,
        page: PageId,
        block: Option<BlockId>,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_shifted(page, None, block, shift, window, cx);
    }

    fn follow_reference(
        &mut self,
        target: crate::rich::LinkTarget,
        shift: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.follow_link(target, shift, window, cx);
    }

    fn tick_reference(
        &mut self,
        page: PageId,
        block: BlockId,
        checked: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hits = self.inspector.incoming.iter_mut();
        hits.flat_map(|g| g.hits.iter_mut())
            .filter(|h| h.block == block)
            .for_each(|h| h.checked = checked);
        self.app.update(cx, |app, cx| {
            app.set_block_kind(&page, &block, BlockKind::Todo, checked, cx)
        });
        cx.notify();
    }
}

impl Workspace {
    pub fn open_task_count(&self) -> usize {
        self.sidebar.open_tasks
    }
}
