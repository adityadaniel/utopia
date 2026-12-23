use std::collections::HashMap;

use chrono::NaiveDate;
use gpui::{div, prelude::*, px, Context, SharedString, Window};
use utopia_core::{BlockId, BlockKind, PageId, PageKind};
use utopia_store::{LinkedRefs, Mention, PageRow, RefChild, RefHit, RefSort};

use super::journal::JOURNAL_BATCH;
use super::properties::PropertyBlock;
use super::RowItem;
use crate::theme::theme;

#[derive(Debug, Clone)]
pub(super) enum Item {
    Header,
    Row(RowItem),
    Notice {
        depth: usize,
        text: SharedString,
    },
    QueryHeader {
        depth: usize,
        label: SharedString,
    },
    QueryHit {
        depth: usize,
        hit: utopia_store::QueryHit,
    },
    Attachment {
        depth: usize,
        blob: utopia_core::attach::BlobRef,
        path: Option<std::path::PathBuf>,
        size: Option<u64>,
        present: bool,
        host: BlockId,
    },
    Empty,
    RefsHeader {
        title: SharedString,
        count: usize,
        date: Option<NaiveDate>,
        collapsed: bool,
        scheduled: bool,
    },
    RefsControls,
    RefsEnd,
    GroupHeader {
        page: PageRow,
        count: usize,
        first: bool,
    },
    Hit {
        panel: PageId,
        hit: RefHit,
        children: Vec<RefChild>,
        hidden: usize,
        day_title: Option<SharedString>,
    },
    More {
        page: PageId,
        title: SharedString,
        hidden: usize,
    },
    NoRefs,
    UnlinkedHeader {
        count: Option<usize>,
        open: bool,
    },
    Mention(Mention),
    NoMentions,
    UnlinkedEnd,
    DayHeader {
        date: NaiveDate,
        page: Option<PageId>,
        title: SharedString,
        weekday: SharedString,
        today: bool,
        first: bool,
    },
    EmptyDay {
        date: NaiveDate,
        weekday: SharedString,
        title: SharedString,
        first: bool,
    },
    DayEmpty {
        date: NaiveDate,
    },
    JournalEnd,
    JournalExhausted,
}

#[derive(Debug, Clone)]
pub(super) struct DayHeading {
    pub(super) ix: usize,
    pub(super) end: usize,
    pub(super) date: NaiveDate,
    pub(super) title: SharedString,
    pub(super) weekday: SharedString,
    pub(super) today: bool,
    pub(super) first: bool,
}

pub(super) struct FeedDay {
    pub(super) date: NaiveDate,
    pub(super) page: Option<PageId>,
    pub(super) title: String,
    pub(super) rows: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Feed {
    Idle {
        shown_through: NaiveDate,
    },
    Loading {
        shown_through: NaiveDate,
        want_through: NaiveDate,
    },
    Exhausted {
        shown_through: NaiveDate,
    },
}

impl Feed {
    pub(super) fn shown_through(&self) -> NaiveDate {
        match *self {
            Feed::Idle { shown_through }
            | Feed::Loading { shown_through, .. }
            | Feed::Exhausted { shown_through } => shown_through,
        }
    }

    pub(super) fn want_through(&self) -> NaiveDate {
        match *self {
            Feed::Loading { want_through, .. } => want_through,
            Feed::Idle { shown_through } | Feed::Exhausted { shown_through } => shown_through,
        }
    }

    pub(super) fn request(&self) -> Option<Feed> {
        match *self {
            Feed::Idle { shown_through } => Some(
                match shown_through.checked_sub_days(chrono::Days::new(JOURNAL_BATCH as u64)) {
                    Some(want_through) => Feed::Loading {
                        shown_through,
                        want_through,
                    },
                    None => Feed::Exhausted { shown_through },
                },
            ),
            Feed::Loading { .. } | Feed::Exhausted { .. } => None,
        }
    }

    pub(super) fn settle(self, shown_through: NaiveDate, oldest: Option<NaiveDate>) -> Feed {
        match oldest {
            Some(oldest) if shown_through <= oldest => Feed::Exhausted { shown_through },
            None => Feed::Exhausted { shown_through },
            Some(_) => Feed::Idle { shown_through },
        }
    }

    pub(super) fn sentinel(&self) -> bool {
        matches!(self, Feed::Idle { .. })
    }
}

#[derive(Debug, Clone)]
pub(super) struct Journal {
    pub(super) feed: Feed,
    pub(super) pages: Vec<PageId>,
    pub(super) refs: HashMap<PageId, LinkedRefs>,
    pub(super) refs_version: u64,
}

#[derive(Debug, Clone)]
pub(super) enum Mode {
    Empty,
    Page { page: PageId },
    Zoomed { page: PageId, root: BlockId },
    Journal { today: PageId, journal: Journal },
}

impl Mode {
    pub(super) fn page(&self) -> Option<&PageId> {
        match self {
            Mode::Empty => None,
            Mode::Page { page } | Mode::Zoomed { page, .. } => Some(page),
            Mode::Journal { today, .. } => Some(today),
        }
    }

    pub(super) fn zoom(&self) -> Option<&BlockId> {
        match self {
            Mode::Zoomed { root, .. } => Some(root),
            _ => None,
        }
    }

    pub(super) fn journal(&self) -> Option<&Journal> {
        match self {
            Mode::Journal { journal, .. } => Some(journal),
            _ => None,
        }
    }

    pub(super) fn journal_mut(&mut self) -> Option<&mut Journal> {
        match self {
            Mode::Journal { journal, .. } => Some(journal),
            _ => None,
        }
    }

    pub(super) fn is_journal(&self) -> bool {
        matches!(self, Mode::Journal { .. })
    }

    pub(super) fn retarget(&mut self, from: &PageId, to: &PageId) {
        match self {
            Mode::Page { page } if page == from => *page = to.clone(),
            Mode::Zoomed { page, .. } if page == from => *page = to.clone(),
            Mode::Journal { today, .. } if today == from => *today = to.clone(),
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Header {
    pub(super) title: String,
    pub(super) kind: PageKind,
    pub(super) date: Option<NaiveDate>,
    pub(super) aliases: Vec<String>,
    pub(super) deleted: bool,
    pub(super) missing: bool,
    pub(super) draft: bool,
    pub(super) zoom_path: Vec<(BlockId, String)>,
    pub(super) properties: Vec<PropertyBlock>,
    pub(super) first_mentioned: Option<(NaiveDate, String)>,
    pub(super) icon_config_page: Option<PageId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ControlMenu {
    Date,
    Sort,
}

pub(super) struct ControlChoice {
    pub(super) selector: &'static str,
    pub(super) label: &'static str,
    pub(super) days: Option<u64>,
    pub(super) sort: Option<RefSort>,
    pub(super) selected: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Invalidation {
    pub(super) rows: bool,
    pub(super) refs: bool,
    pub(super) unlinked: bool,
    pub(super) prefs: bool,
}

impl Invalidation {
    pub(super) fn rows() -> Self {
        Self {
            rows: true,
            ..Self::default()
        }
    }

    pub(super) fn refs() -> Self {
        Self {
            refs: true,
            ..Self::default()
        }
    }

    pub(super) fn unlinked() -> Self {
        Self {
            unlinked: true,
            ..Self::default()
        }
    }

    pub(super) fn prefs() -> Self {
        Self {
            prefs: true,
            ..Self::default()
        }
    }

    pub(super) fn any(self) -> bool {
        self.rows || self.refs || self.unlinked || self.prefs
    }
}

impl std::ops::BitOr for Invalidation {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self {
            rows: self.rows || other.rows,
            refs: self.refs || other.refs,
            unlinked: self.unlinked || other.unlinked,
            prefs: self.prefs || other.prefs,
        }
    }
}

#[derive(Default)]
pub(super) struct RebuildCycle {
    pub(super) pending: Invalidation,
    pub(super) store: u64,
}

impl RebuildCycle {
    pub(super) fn new() -> Self {
        Self {
            pending: Invalidation::rows(),
            store: 0,
        }
    }

    pub(super) fn invalidate(&mut self, why: Invalidation) {
        self.pending = self.pending | why;
    }

    pub(super) fn dirty(&self) -> bool {
        self.pending.any()
    }

    pub(super) fn store_changed(&mut self, version: u64, why: Invalidation) -> bool {
        if version <= self.store {
            return false;
        }
        self.invalidate(why);
        true
    }

    pub(super) fn built(&mut self, store: u64) {
        self.pending = Invalidation::default();
        self.store = store;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Interest {
    ThisPage,
    AllPages,
}

#[derive(Clone)]
pub(super) struct DraggedBlock {
    pub(super) page: PageId,
    pub(super) block: BlockId,
    pub(super) label: SharedString,
}

pub(super) struct DragPreview(pub(super) SharedString);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CutPaste {
    Moved,
    NoRoom,
    Spent,
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = theme(cx).clone();
        div()
            .px_2()
            .py_1()
            .bg(th.well)
            .border_1()
            .border_color(th.line)
            .rounded(px(crate::theme::RADIUS_CONTROL))
            .text_color(th.ink)
            .child(self.0.clone())
    }
}

pub(super) struct StartedNote {
    pub(super) block: BlockId,
    pub(super) wrote: bool,
}

pub(super) fn start_note(
    store: &mut utopia_store::Store,
    page: &PageId,
) -> Result<StartedNote, utopia_store::StoreError> {
    let (reuse, has_roots) = {
        let st = store.page_state(page)?;
        let roots = st.live_roots();
        let reuse = match roots.as_slice() {
            [only] if st.block(only).is_some_and(|b| b.text.is_empty()) => Some(only.clone()),
            _ => None,
        };
        (reuse, !roots.is_empty())
    };
    if let Some(block) = reuse {
        return Ok(StartedNote {
            block,
            wrote: false,
        });
    }
    if store.is_draft(page) {
        return Ok(StartedNote {
            block: store.draft_append_block(page)?,
            wrote: false,
        });
    }
    if !has_roots {
        return Ok(StartedNote {
            block: store.ensure_first_block(page)?,
            wrote: true,
        });
    }
    let after = store.page_state(page)?.last_child(None, false);
    let id = BlockId::new();
    store.execute(
        page,
        vec![utopia_core::Command::InsertBlock {
            id: id.clone(),
            parent: None,
            after,
            text: String::new(),
            kind: BlockKind::Bullet,
        }],
        utopia_store::EditOpts {
            no_undo: true,
            ..Default::default()
        },
    )?;
    Ok(StartedNote {
        block: id,
        wrote: true,
    })
}

pub(super) fn title_case(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

pub(super) fn initials(title: &str) -> String {
    let words: Vec<&str> = title.split_whitespace().collect();
    let mut out = String::new();
    if let Some(first) = words.first() {
        out.extend(first.chars().next().map(|c| c.to_uppercase().to_string()));
        if let Some(last) = words.last().filter(|_| words.len() > 1) {
            out.extend(last.chars().next().map(|c| c.to_uppercase().to_string()));
        } else {
            out.extend(first.chars().nth(1).map(|c| c.to_uppercase().to_string()));
        }
    }
    if out.is_empty() {
        out.push('?');
    }
    out
}

pub(super) fn weekday_label(date: NaiveDate) -> String {
    utopia_core::date::weekday_name_of(date).to_uppercase()
}

pub(super) fn human_size(n: u64) -> String {
    match n {
        0..1024 => format!("{n} B"),
        1024..1_048_576 => format!("{:.0} KB", n as f64 / 1024.),
        _ => format!("{:.1} MB", n as f64 / 1_048_576.),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feed_requests_one_batch_at_a_time() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 2).unwrap();
        let shown = today - chrono::Duration::days(JOURNAL_BATCH as i64 - 1);
        let idle = Feed::Idle {
            shown_through: shown,
        };
        assert!(idle.sentinel(), "an idle feed draws its end row");
        let loading = idle.request().expect("an idle feed asks for more");
        assert_eq!(
            loading,
            Feed::Loading {
                shown_through: shown,
                want_through: shown - chrono::Duration::days(JOURNAL_BATCH as i64),
            }
        );
        assert_eq!(
            loading.want_through(),
            shown - chrono::Duration::days(JOURNAL_BATCH as i64)
        );
        assert_eq!(
            loading.shown_through(),
            shown,
            "nothing moves until the rebuild"
        );
        assert_eq!(
            (shown - loading.want_through()).num_days(),
            JOURNAL_BATCH as i64,
            "one request moves the calendar window by a batch, pages or not"
        );
        assert_eq!(loading.request(), None, "one request in flight at a time");
        assert!(!loading.sentinel());
    }

    #[test]
    fn feed_exhausts_at_the_oldest_daily_page() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 2).unwrap();
        let shown = today - chrono::Duration::days(29);
        let idle = Feed::Idle {
            shown_through: shown,
        };
        let older = idle
            .clone()
            .settle(shown, Some(today - chrono::Duration::days(40)));
        assert_eq!(older, idle);
        assert!(older.sentinel());
        for oldest in [shown, today] {
            let next = idle.clone().settle(shown, Some(oldest));
            assert_eq!(
                next,
                Feed::Exhausted {
                    shown_through: shown
                }
            );
            assert!(!next.sentinel());
            assert_eq!(next.request(), None, "an exhausted feed asks for nothing");
        }
        assert_eq!(
            idle.settle(shown, None),
            Feed::Exhausted {
                shown_through: shown
            },
            "a graph with no daily page at all is exhausted too"
        );
    }

    #[test]
    fn a_mode_always_names_the_page_it_draws() {
        let page = PageId("page".into());
        let root = BlockId("block".into());
        let today = NaiveDate::from_ymd_opt(2026, 11, 2).unwrap();
        let journal = Journal {
            feed: Feed::Exhausted {
                shown_through: today,
            },
            pages: Vec::new(),
            refs: HashMap::new(),
            refs_version: 0,
        };

        assert_eq!(Mode::Empty.page(), None);
        assert_eq!(Mode::Empty.zoom(), None);
        assert!(Mode::Empty.journal().is_none());

        let plain = Mode::Page { page: page.clone() };
        assert_eq!(plain.page(), Some(&page));
        assert_eq!(plain.zoom(), None, "a whole page is not zoomed");
        assert!(plain.journal().is_none());

        let zoomed = Mode::Zoomed {
            page: page.clone(),
            root: root.clone(),
        };
        assert_eq!(zoomed.page(), Some(&page));
        assert_eq!(zoomed.zoom(), Some(&root));
        assert!(zoomed.journal().is_none());

        let feed = Mode::Journal {
            today: page.clone(),
            journal,
        };
        assert_eq!(feed.page(), Some(&page), "the feed always shows today");
        assert_eq!(feed.zoom(), None, "the feed is never zoomed");
        assert!(feed.journal().is_some() && feed.is_journal());
    }

    #[test]
    fn weekday_labels_are_upper_case_weekdays() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 5).unwrap();
        assert_eq!(weekday_label(today), "THURSDAY");
        assert_eq!(weekday_label(today.pred_opt().unwrap()), "WEDNESDAY");
        assert_eq!(weekday_label(today - chrono::Duration::days(3)), "MONDAY");
    }
}
