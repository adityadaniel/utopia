use chrono::TimeZone;
use gpui::{div, prelude::*, px, ClipboardItem, Context, Entity, Global, SharedString, Window};
use serde_json::Value;
use utopia_sync::log::SyncLog;

use crate::settings::{appearance_row, card_top, CONTENT_WIDTH};
use crate::theme::{quiet_control, theme, Theme};

pub const ROWS: usize = 20;

pub const INTRO: &str = "The last 20 sync rounds of this graph, newest first. A round that changes nothing is not listed. The log holds no note text, titles or secrets, so you can share a copy.";
pub const EMPTY: &str = "No sync rounds yet.";
pub const LOADING: &str = "Loading…";

pub struct SyncLogPanel(pub Entity<SyncLogView>);
impl Global for SyncLogPanel {}

pub enum Lines {
    Loading,
    Loaded(Vec<Value>),
    Unreadable(String),
}

pub struct SyncLogView {
    log: SyncLog,
    lines: Lines,
    reads_started: u64,
    reading: bool,
    arrived_while_reading: Vec<Value>,
    copied: bool,
}

impl SyncLogView {
    pub fn new(log: SyncLog) -> Self {
        Self {
            log,
            lines: Lines::Loading,
            reads_started: 0,
            reading: false,
            arrived_while_reading: Vec::new(),
            copied: false,
        }
    }

    pub fn lines(&self) -> &Lines {
        &self.lines
    }

    pub fn copied(&self) -> bool {
        self.copied
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.reads_started += 1;
        let this_read = self.reads_started;
        self.reading = true;
        self.copied = false;
        let log = self.log.clone();
        let read = cx
            .background_executor()
            .spawn(async move { log.recent_lines_newest_first(ROWS) });
        cx.spawn(async move |this, cx| {
            let result = read.await;
            let _ = this.update(cx, |this, cx| {
                if this.reads_started == this_read {
                    this.read_finished(result, cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn read_finished(&mut self, result: std::io::Result<Vec<Value>>, cx: &mut Context<Self>) {
        self.reading = false;
        let arrived = std::mem::take(&mut self.arrived_while_reading);
        self.lines = match result {
            Ok(mut newest_first) => {
                for line in arrived {
                    if !newest_first.contains(&line) {
                        newest_first.insert(0, line);
                    }
                }
                newest_first.truncate(ROWS);
                Lines::Loaded(newest_first)
            }
            Err(e) => Lines::Unreadable(e.to_string()),
        };
        cx.notify();
    }

    pub fn push(&mut self, line: Value, cx: &mut Context<Self>) {
        if self.reading {
            self.arrived_while_reading.push(line.clone());
        }
        if let Lines::Loaded(newest_first) = &mut self.lines {
            newest_first.insert(0, line);
            newest_first.truncate(ROWS);
            self.copied = false;
            cx.notify();
        }
    }

    pub fn copy(&mut self, cx: &mut Context<Self>) {
        let Lines::Loaded(newest_first) = &self.lines else {
            return;
        };
        if newest_first.is_empty() {
            return;
        }
        let oldest_first: Vec<String> = newest_first.iter().rev().map(Value::to_string).collect();
        cx.write_to_clipboard(ClipboardItem::new_string(oldest_first.join("\n")));
        self.copied = true;
        cx.notify();
    }
}

pub fn reload(cx: &mut gpui::App) {
    if let Some(panel) = cx.try_global::<SyncLogPanel>() {
        let view = panel.0.clone();
        view.update(cx, |view, cx| view.reload(cx));
    }
}

pub fn push(line: &Value, cx: &mut gpui::App) {
    if let Some(panel) = cx.try_global::<SyncLogPanel>() {
        let view = panel.0.clone();
        let line = line.clone();
        view.update(cx, |view, cx| view.push(line, cx));
    }
}

pub fn is_problem(outcome: &str) -> bool {
    outcome != "synced"
}

pub fn outcome_word(outcome: &str) -> &str {
    match outcome {
        "synced" => "Synced",
        "partial" => "Partly synced",
        "offline" => "Offline",
        "local_error" => "Local error",
        "needs_auth" => "Sign-in required",
        "unsupported" => "Relay protocol unsupported",
        other => other,
    }
}

fn counted(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn details(line: &Value) -> String {
    let n = |key: &str| line[key].as_u64().unwrap_or(0);
    let listed = |key: &str| line[key].as_array().map_or(0, Vec::len) as u64;
    let mut parts = Vec::new();
    if listed("failed") > 0 {
        parts.push(format!(
            "{} could not sync",
            counted(listed("failed"), "page", "pages")
        ));
    }
    if n("pushed") > 0 {
        parts.push(format!(
            "{} sent",
            counted(n("pushed"), "change", "changes")
        ));
    }
    if n("pulled_pages") > 0 {
        parts.push(format!(
            "{} received",
            counted(n("pulled_pages"), "page", "pages")
        ));
    }
    if n("blobs_up") > 0 {
        parts.push(format!("{} sent", counted(n("blobs_up"), "file", "files")));
    }
    if n("blobs_down") > 0 {
        parts.push(format!(
            "{} received",
            counted(n("blobs_down"), "file", "files")
        ));
    }
    if listed("waiting") > 0 {
        let pages = listed("waiting");
        let verb = if pages == 1 { "waits" } else { "wait" };
        parts.push(format!(
            "{} {verb} for another device",
            counted(pages, "page", "pages")
        ));
    }
    if n("queued") > 0 {
        parts.push(format!(
            "{} queued",
            counted(n("queued"), "change", "changes")
        ));
    }
    match line["source"].as_str() {
        Some("cli") => parts.push("from the command line".into()),
        Some("daemon") => parts.push("from the sync daemon".into()),
        _ => {}
    }
    parts.join(" · ")
}

pub fn error_text(line: &Value) -> Option<String> {
    if let Some(error) = line["error"].as_str() {
        return Some(error.to_string());
    }
    let mut kinds: Vec<&str> = line["failed"]
        .as_array()?
        .iter()
        .filter_map(|f| f["kind"].as_str())
        .collect();
    kinds.dedup();
    (!kinds.is_empty()).then(|| kinds.join("; "))
}

pub fn hint(outcome: &str, error: Option<&str>) -> Option<&'static str> {
    let error = error.unwrap_or_default().to_lowercase();
    if outcome == "needs_auth" || error.contains("unauthorized") {
        Some("The relay did not accept the token. Enter it again above, then Apply.")
    } else if outcome == "unsupported" || error.contains("protocol version") {
        Some("The relay uses a different protocol version. Update the app or the relay.")
    } else if error.contains("certificate") && error.contains("not valid for name") {
        Some("A different server answered for this address. A network filter or a DNS block can cause this. Try a different network, or put the relay on a domain of your own.")
    } else if error.contains("dns") {
        Some("The relay address did not resolve. Check the network and the relay URL.")
    } else if error.contains("timed out") || error.contains("timeout") {
        Some("The relay did not answer in time.")
    } else {
        None
    }
}

pub fn when(ts_ms: i64) -> String {
    chrono::Local
        .timestamp_millis_opt(ts_ms)
        .single()
        .map(|t| t.format("%b %-d %H:%M:%S").to_string())
        .unwrap_or_default()
}

pub fn summary(outcome: &str, details: &str) -> String {
    if details.is_empty() {
        outcome_word(outcome).to_string()
    } else {
        format!("{} · {details}", outcome_word(outcome))
    }
}

fn summary_text(outcome: &str, details: &str, th: &Theme) -> gpui::StyledText {
    let outcome_color = if is_problem(outcome) {
        th.danger
    } else {
        th.ink
    };
    let outcome_end = outcome_word(outcome).len();
    gpui::StyledText::new(summary(outcome, details)).with_highlights([(
        0..outcome_end,
        gpui::HighlightStyle {
            color: Some(outcome_color),
            ..Default::default()
        },
    )])
}

fn round_row(i: usize, line: &Value, th: &Theme) -> gpui::Div {
    let outcome = line["outcome"].as_str().unwrap_or_default();
    let details = details(line);
    let error = error_text(line);
    let hint = hint(outcome, error.as_deref());
    div()
        .debug_selector(move || format!("settings-sync-log-row-{i}"))
        .child(
            div()
                .flex()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .font_family(crate::theme::label_mono())
                        .text_size(px(crate::theme::COUNT.size))
                        .line_height(px(crate::theme::SMALL.line))
                        .text_color(th.muted)
                        .child(when(line["ts"].as_i64().unwrap_or_default())),
                )
                .child(
                    div()
                        .debug_selector(move || format!("settings-sync-log-summary-{i}"))
                        .flex_1()
                        .min_w(px(0.))
                        .text_size(px(crate::theme::SMALL.size))
                        .line_height(px(crate::theme::SMALL.line))
                        .text_color(th.muted)
                        .child(summary_text(outcome, &details, th)),
                ),
        )
        .when_some(error, |d, error| {
            d.child(
                div()
                    .debug_selector(move || format!("settings-sync-log-error-{i}"))
                    .mt_1()
                    .w_full()
                    .font_family(crate::theme::code_mono())
                    .text_size(px(crate::theme::CODE_TEXT_SIZE))
                    .text_color(th.ink_2)
                    .child(error),
            )
        })
        .when_some(hint, |d, hint| {
            d.child(
                div()
                    .debug_selector(move || format!("settings-sync-log-hint-{i}"))
                    .mt_1()
                    .w_full()
                    .text_size(px(crate::theme::CAPTION_SIZE))
                    .text_color(th.muted)
                    .child(hint),
            )
        })
}

fn note_row(selector: &'static str, text: impl Into<SharedString>, color: gpui::Hsla) -> gpui::Div {
    div()
        .debug_selector(move || selector.into())
        .text_size(px(crate::theme::CAPTION_SIZE))
        .text_color(color)
        .child(text.into())
}

impl Render for SyncLogView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = theme(cx).clone();
        let can_copy = matches!(&self.lines, Lines::Loaded(lines) if !lines.is_empty());
        let intro = div()
            .debug_selector(|| "settings-sync-log-intro".into())
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .text_size(px(crate::theme::CAPTION_SIZE))
                    .text_color(th.muted)
                    .child(INTRO),
            )
            .when(can_copy, |d| {
                d.child(
                    quiet_control(
                        "settings-sync-log-copy",
                        if self.copied { "Copied" } else { "Copy" },
                        &th,
                    )
                    .debug_selector(|| "settings-sync-log-copy".into())
                    .flex_none()
                    .on_click(cx.listener(|this, _, _, cx| this.copy(cx))),
                )
            });
        let mut card = div()
            .debug_selector(|| "settings-sync-log".into())
            .w_full()
            .max_w(px(CONTENT_WIDTH))
            .mx_auto()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .mt_2()
            .child(card_top(&th, "Sync log"))
            .child(appearance_row(intro, false, &th));
        match &self.lines {
            Lines::Loading => {
                card = card.child(appearance_row(
                    note_row("settings-sync-log-loading", LOADING, th.muted),
                    true,
                    &th,
                ));
            }
            Lines::Unreadable(reason) => {
                card = card.child(appearance_row(
                    note_row(
                        "settings-sync-log-unreadable",
                        format!("Could not read the sync log: {reason}"),
                        th.danger,
                    ),
                    true,
                    &th,
                ));
            }
            Lines::Loaded(lines) if lines.is_empty() => {
                card = card.child(appearance_row(
                    note_row("settings-sync-log-empty", EMPTY, th.muted),
                    true,
                    &th,
                ));
            }
            Lines::Loaded(lines) => {
                let last = lines.len() - 1;
                for (i, line) in lines.iter().enumerate() {
                    card = card.child(appearance_row(round_row(i, line, &th), i == last, &th));
                }
            }
        }
        card
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_synced_round_says_what_moved() {
        let line = json!({
            "outcome": "synced", "source": "app", "queued": 0, "waiting": [],
            "pushed": 3, "pulled_pages": 1, "blobs_up": 0, "blobs_down": 2, "failed": [],
        });
        assert_eq!(outcome_word("synced"), "Synced");
        assert!(!is_problem("synced"));
        assert_eq!(
            details(&line),
            "3 changes sent · 1 page received · 2 files received"
        );
        assert_eq!(error_text(&line), None);
        assert_eq!(hint("synced", None), None);
    }

    #[test]
    fn an_offline_round_shows_its_error_and_the_queue() {
        let line = json!({
            "outcome": "offline", "source": "daemon", "queued": 59, "waiting": [],
            "error": "transport: https://r.example/v1/graphs/g/manifest: Dns Failed",
        });
        assert!(is_problem("offline"));
        assert_eq!(details(&line), "59 changes queued · from the sync daemon");
        assert_eq!(
            error_text(&line).as_deref(),
            Some("transport: https://r.example/v1/graphs/g/manifest: Dns Failed")
        );
        assert!(hint("offline", error_text(&line).as_deref())
            .unwrap()
            .contains("did not resolve"));
    }

    #[test]
    fn a_certificate_for_another_name_is_named_as_a_network_block() {
        let error = "transport: https://utopia-relay.x.workers.dev/v1/graphs/utopia/manifest: Connection Failed: tls connection init failed: invalid peer certificate: certificate not valid for name \"utopia-relay.x.workers.dev\"; certificate is only valid for DnsName(\"rm.payla.id\")";
        let hint = hint("offline", Some(error)).unwrap();
        assert!(hint.contains("A different server answered"), "{hint}");
    }

    #[test]
    fn a_partial_round_lists_its_failed_pages_and_their_kinds() {
        let line = json!({
            "outcome": "partial", "queued": 2, "waiting": [{"page": "p"}],
            "failed": [{"page": "a", "kind": "store: full"}, {"page": "b", "kind": "store: full"}],
        });
        assert_eq!(outcome_word("partial"), "Partly synced");
        assert_eq!(
            details(&line),
            "2 pages could not sync · 1 page waits for another device · 2 changes queued"
        );
        assert_eq!(error_text(&line).as_deref(), Some("store: full"));
    }

    #[test]
    fn a_refused_token_and_an_old_protocol_say_what_to_do() {
        assert_eq!(outcome_word("needs_auth"), "Sign-in required");
        assert!(hint("needs_auth", Some("unauthorized"))
            .unwrap()
            .contains("token"));
        assert!(hint("unsupported", None)
            .unwrap()
            .contains("protocol version"));
    }

    #[test]
    fn the_outcome_and_its_counts_are_one_line() {
        assert_eq!(
            summary("offline", "59 changes queued"),
            "Offline · 59 changes queued"
        );
        assert_eq!(summary("synced", ""), "Synced");
    }

    #[test]
    fn a_line_from_an_older_version_shows_what_it_has() {
        let line = json!({ "outcome": "something_new" });
        assert_eq!(outcome_word("something_new"), "something_new");
        assert_eq!(details(&line), "");
        assert_eq!(error_text(&line), None);
        assert_eq!(when(i64::MAX), "");
    }
}
