use gpui::{Context, Window};

use super::PageView;

impl PageView {
    pub(crate) fn export_graph(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Export".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(dir) = paths.into_iter().next() else {
                return;
            };
            let snapshot = match this
                .update_in(cx, |this, _, cx| {
                    this.app.update(cx, |app, _| app.store.export_snapshot())
                })
                .ok()
            {
                Some(Ok(snapshot)) => snapshot,
                Some(Err(e)) => {
                    let _ = this.update_in(cx, |this, _, cx| {
                        this.app.update(cx, |app, cx| {
                            app.last_error = Some(e.to_string());
                            cx.notify();
                        });
                    });
                    return;
                }
                None => return,
            };
            let exported = cx
                .background_executor()
                .spawn(async move { utopia_store::write_export(&snapshot, &dir).map(|n| (n, dir)) })
                .await;
            let _ = this.update_in(cx, |this, _, cx| {
                this.app.update(cx, |app, cx| {
                    let dir = exported.as_ref().ok().map(|(_, d)| d.clone());
                    if let Some(n) = app.report(exported.map(|(n, _)| n)) {
                        if let Some(dir) = dir {
                            app.notice = Some(format!("Exported {n} pages to {}", dir.display()));
                        }
                    }
                    app.changed(Vec::new(), false, cx);
                });
            });
        })
        .detach();
    }

    pub(crate) fn import_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Import".into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else {
                return;
            };
            let Some(dir) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update_in(cx, |this, _, cx| {
                this.app.update(cx, |app, cx| app.import_folder(dir, cx));
            });
        })
        .detach();
    }
}
