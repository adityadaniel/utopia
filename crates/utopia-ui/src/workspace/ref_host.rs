use gpui::{Context, Window};
use utopia_core::{BlockId, PageId};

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
        _checked: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_shifted(page, None, Some(block), false, window, cx);
    }
}
