use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::Context;
use utopia_store::{MarkdownImport, MarkdownReport};

use crate::app_state::AppState;

const STEP: Duration = Duration::from_millis(8);
const PROGRESS_EVERY: Duration = Duration::from_millis(250);

fn finished(report: &MarkdownReport, dir: &Path) -> String {
    let pages = report.notes();
    let mut out = format!(
        "Imported {pages} page{} from {}",
        if pages == 1 { "" } else { "s" },
        dir.display()
    );
    if let Some((file, why)) = report.problems.first() {
        out.push_str(&format!(". Not fully mapped: {file}: {why}"));
        if report.problems.len() > 1 {
            out.push_str(&format!(" (and {} more)", report.problems.len() - 1));
        }
    }
    out
}

impl AppState {
    pub fn import_folder(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        if self.importing {
            self.notice = Some("An import is already running".into());
            cx.notify();
            return;
        }
        self.importing = true;
        self.notice = Some(format!("Reading {}…", dir.display()));
        cx.notify();
        let reader = self.store.vault_reader();
        cx.spawn(async move |this, cx| {
            let from = dir.clone();
            let read = cx
                .background_executor()
                .spawn(async move { reader.read(&from).map(MarkdownImport::new) })
                .await;
            let mut import = match read {
                Ok(import) => import,
                Err(e) => {
                    let _ = this.update(cx, |app, cx| {
                        app.importing = false;
                        app.notice = None;
                        app.report::<()>(Err(e));
                        cx.notify();
                    });
                    return;
                }
            };
            let mut shown: Option<Instant> = None;
            loop {
                let Ok(ticket) = this.update(cx, |app, _| app.store.write_ticket()) else {
                    return;
                };
                let _ = cx
                    .background_executor()
                    .spawn(async move { ticket.wait() })
                    .await;
                let stepped = this.update(cx, |app, cx| {
                    let step = app.store.import_step(&mut import, STEP);
                    if shown.is_none_or(|at| at.elapsed() >= PROGRESS_EVERY) {
                        shown = Some(Instant::now());
                        let (done, all) = import.progress();
                        app.notice = Some(format!("Importing {done} of {all} pages…"));
                        cx.notify();
                    }
                    step
                });
                match stepped {
                    Ok(Ok(false)) => {}
                    Ok(done) => {
                        let _ = this.update(cx, |app, cx| {
                            app.importing = false;
                            let report = import.finish();
                            app.notice = app.report(done).map(|_| finished(&report, &dir));
                            app.changed(report.pages, true, cx);
                        });
                        return;
                    }
                    Err(_) => return,
                }
            }
        })
        .detach();
    }
}
