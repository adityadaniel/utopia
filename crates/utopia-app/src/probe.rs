use std::sync::OnceLock;
use std::time::{Duration, Instant};

use gpui::{App, AsyncWindowContext, Entity, EntityInputHandler, Window};
use utopia_core::{BlockId, BlockKind, Command, PageId};
use utopia_store::EditOpts;
use utopia_ui::app_state::AppState;
use utopia_ui::workspace::Workspace;

use crate::hotkey;

pub static START: OnceLock<Instant> = OnceLock::new();

const STARTUP_KEYS: usize = 80;
const PACED_KEYS: usize = 60;
const KEY_GAP: Duration = Duration::from_millis(100);
const EDITED_FLUSHES: usize = 10;
const NEW_REFERENCE_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Startup,
    References(String),
}

impl Kind {
    pub fn parse(value: &str) -> Kind {
        match value.strip_prefix("refs:").map(str::trim) {
            Some(title) if !title.is_empty() => Kind::References(title.to_string()),
            _ => Kind::Startup,
        }
    }
}

pub fn run(kind: Kind, ws: Entity<Workspace>, window: &mut Window) {
    match kind {
        Kind::Startup => startup(ws, window),
        Kind::References(title) => references(ws, title, window),
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn percentile(samples: &mut [Duration], q: f64) -> f64 {
    samples.sort();
    ms(samples[((samples.len() - 1) as f64 * q).round() as usize])
}

fn startup(ws: Entity<Workspace>, window: &mut Window) {
    window.on_next_frame(move |window, cx| {
        let first_frame = START.get().map_or(Duration::ZERO, |s| s.elapsed());
        let editor = ws.read(cx).editor();
        let mut samples = Vec::new();
        for _ in 0..STARTUP_KEYS {
            let t = Instant::now();
            editor.update(cx, |e, cx| e.replace_text_in_range(None, "x", window, cx));
            window.draw(cx).clear();
            samples.push(t.elapsed());
        }
        println!(
            "probe first_frame_ms={:.1} key_to_frame_p50_ms={:.2} key_to_frame_p95_ms={:.2} hotkey={}",
            ms(first_frame),
            percentile(&mut samples, 0.5),
            percentile(&mut samples, 0.95),
            u8::from(hotkey::register())
        );
        cx.quit();
    });
}

fn references(ws: Entity<Workspace>, title: String, window: &mut Window) {
    window.on_next_frame(move |window, cx| {
        window
            .spawn(cx, async move |cx| {
                let line = match measure(&ws, &title, cx).await {
                    Ok(line) => line,
                    Err(e) => format!("probe_refs error={e}"),
                };
                println!("{line}");
                let _ = cx.update(|_, cx| cx.quit());
            })
            .detach();
    });
}

fn closed(_: anyhow::Error) -> String {
    "the window closed".to_string()
}

fn app_of(ws: &Entity<Workspace>, cx: &App) -> Entity<AppState> {
    ws.read(cx).app().clone()
}

async fn measure(
    ws: &Entity<Workspace>,
    title: &str,
    cx: &mut AsyncWindowContext,
) -> Result<String, String> {
    let page = cx
        .update(|_, cx| app_of(ws, cx).read(cx).store.find_page(title))
        .map_err(closed)?
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("no page titled {title}"))?;
    let panel = open_page(ws, page, cx)?;
    let hit = edit_first_reference(ws, cx)?;

    let mut keys = Vec::new();
    let mut late = Vec::new();
    for _ in 0..PACED_KEYS {
        let due = Instant::now() + KEY_GAP;
        cx.background_executor().timer(KEY_GAP).await;
        late.push(Instant::now().saturating_duration_since(due));
        keys.push(key_to_paint(ws, cx)?);
    }

    let mut edited_panel = Vec::new();
    for _ in 0..EDITED_FLUSHES {
        edited_panel.push(rebuild_after_local_flush(ws, cx)?);
    }

    let new_reference = new_reference(ws, title, cx).await?;
    let typed = still_editing(ws, &hit, cx)?;

    Ok(format!(
        "probe_refs panel_ms={:.1} edited_panel_p95_ms={:.1} new_ref_ms={:.1} key_p50_ms={:.2} key_p95_ms={:.2} key_max_ms={:.2} late_max_ms={:.2} keys={} typed={}",
        ms(panel),
        percentile(&mut edited_panel, 0.95),
        ms(new_reference),
        percentile(&mut keys, 0.5),
        percentile(&mut keys, 0.95),
        percentile(&mut keys, 1.0),
        percentile(&mut late, 1.0),
        keys.len(),
        typed
    ))
}

fn draw(cx: &mut AsyncWindowContext) -> Result<(), String> {
    cx.update(|window, cx| window.draw(cx).clear())
        .map_err(closed)
}

fn open_page(
    ws: &Entity<Workspace>,
    page: PageId,
    cx: &mut AsyncWindowContext,
) -> Result<Duration, String> {
    let t = Instant::now();
    cx.update(|window, cx| ws.update(cx, |w, cx| w.open(page, None, None, false, window, cx)))
        .map_err(closed)?;
    draw(cx)?;
    Ok(t.elapsed())
}

fn edit_first_reference(
    ws: &Entity<Workspace>,
    cx: &mut AsyncWindowContext,
) -> Result<BlockId, String> {
    let started = cx
        .update(|window, cx| {
            let view = ws.read(cx).main_view();
            let hit = view.read(cx).shown_references().into_iter().next()?;
            view.update(cx, |v, cx| v.edit_shown_reference(&hit, None, window, cx))
                .then_some(hit)
        })
        .map_err(closed)?;
    let hit = started.ok_or("no reference edit started on the page")?;
    draw(cx)?;
    Ok(hit)
}

fn key_to_paint(ws: &Entity<Workspace>, cx: &mut AsyncWindowContext) -> Result<Duration, String> {
    let t = Instant::now();
    cx.update(|window, cx| {
        let editor = ws.read(cx).editor();
        editor.update(cx, |e, cx| e.replace_text_in_range(None, "x", window, cx));
    })
    .map_err(closed)?;
    draw(cx)?;
    Ok(t.elapsed())
}

fn rebuild_after_local_flush(
    ws: &Entity<Workspace>,
    cx: &mut AsyncWindowContext,
) -> Result<Duration, String> {
    key_to_paint(ws, cx)?;
    let (app, before) = cx
        .update(|_, cx| {
            let app = app_of(ws, cx);
            let before = app.read(cx).refs_version;
            let durable = app.update(cx, |a, _| {
                a.store.flush()?;
                a.store.write_ticket().wait()
            });
            (app, before, durable)
        })
        .map(|(app, before, durable)| durable.map(|()| (app, before)))
        .map_err(closed)?
        .map_err(|e| e.to_string())?;
    let t = Instant::now();
    cx.update(|_, cx| app.update(cx, |a, cx| a.flush_now(cx)))
        .map_err(closed)?;
    draw(cx)?;
    let d = t.elapsed();
    let after = cx
        .update(|_, cx| app.read(cx).refs_version)
        .map_err(closed)?;
    if after == before {
        return Err("a local flush did not update the index".into());
    }
    Ok(d)
}

async fn new_reference(
    ws: &Entity<Workspace>,
    title: &str,
    cx: &mut AsyncWindowContext,
) -> Result<Duration, String> {
    let source_title = format!("{title} probe source {}", std::process::id());
    let source = cx
        .update(|_, cx| {
            app_of(ws, cx).update(cx, |a, cx| {
                let page = a.store.create_page(&source_title)?;
                a.store.sync_index()?;
                a.changed(vec![page.clone()], true, cx);
                Ok::<_, utopia_store::StoreError>(page)
            })
        })
        .map_err(closed)?
        .map_err(|e| e.to_string())?;
    let block = BlockId::new();
    let t = Instant::now();
    cx.update(|_, cx| {
        app_of(ws, cx).update(cx, |a, cx| {
            let r = a.store.execute(
                &source,
                vec![Command::InsertBlock {
                    id: block.clone(),
                    parent: None,
                    after: None,
                    text: format!("a new note on [[{title}]]"),
                    kind: BlockKind::Bullet,
                }],
                EditOpts::default(),
            );
            a.changed(vec![source.clone()], true, cx);
            r
        })
    })
    .map_err(closed)?
    .map_err(|e| e.to_string())?;

    loop {
        let shown = cx
            .update(|_, cx| {
                let view = ws.read(cx).main_view();
                let shown = view.read(cx).shown_references().contains(&block);
                shown
            })
            .map_err(closed)?;
        if shown {
            break;
        }
        if t.elapsed() > NEW_REFERENCE_TIMEOUT {
            return Err("the new reference did not appear in the panel".into());
        }
        cx.background_executor()
            .timer(Duration::from_millis(1))
            .await;
    }
    draw(cx)?;
    Ok(t.elapsed())
}

fn still_editing(
    ws: &Entity<Workspace>,
    hit: &BlockId,
    cx: &mut AsyncWindowContext,
) -> Result<usize, String> {
    cx.update(|_, cx| {
        let target = ws.read(cx).editor().read(cx).target().cloned();
        let target = target.ok_or("the reference edit ended")?;
        if &target.block != hit {
            return Err("the editor left the edited reference".to_string());
        }
        let text = app_of(ws, cx)
            .update(cx, |a, _| a.store.page_state(&target.page).cloned())
            .map_err(|e| e.to_string())?
            .block(hit)
            .map(|b| b.text.clone())
            .ok_or("the edited reference is gone")?;
        Ok(text.len() - text.trim_end_matches('x').len())
    })
    .map_err(closed)?
}
