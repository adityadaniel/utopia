use gpui::{Context, Window};
use utopia_core::markdown::typed_marker;
use utopia_core::outline::typed_marker_plan;
use utopia_core::undo::Caret;

use super::BlockEditor;

impl BlockEditor {
    pub(super) fn type_block_marker(
        &mut self,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(t) = self.target().cloned().filter(|t| !t.property) else {
            return false;
        };
        let Some(before) = self.field.text.get(..at) else {
            return false;
        };
        if typed_marker(&format!("{before} ")).is_none() {
            return false;
        }
        let caret = at + 1;
        self.field.replace(at..at, " ");
        self.field.move_to(caret);
        self.after_edit(window, cx);
        let converted = self.app.update(cx, |app, cx| {
            let plan = app
                .store
                .page_state(&t.page)
                .ok()
                .and_then(|st| typed_marker_plan(st, &t.block, caret))?;
            let before = Caret {
                page: t.page.clone(),
                block: t.block.clone(),
                offset: caret,
            };
            let r = app.store.execute_plan(&t.page, plan, Some(before));
            let done = app.report(r).flatten();
            app.changed(vec![t.page.clone()], true, cx);
            done
        });
        if converted.is_some() {
            let rest = self.field.text.get(caret..).unwrap_or("").to_string();
            self.field.set_text(&rest, 0);
            self.refresh_autocomplete(cx);
        }
        cx.notify();
        true
    }
}
