mod frontmatter;
mod inline;

pub use inline::{file_targets, to_utopia, LinkedFile, LinkedPage, NoteLinks};

use crate::command::BlockKind;
use crate::vault::{is_thematic_break, split_anchor, unescape_heading, unescape_lines};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteBlock {
    pub parent: Option<usize>,
    pub kind: BlockKind,
    pub checked: bool,
    pub text: String,
    pub id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Note {
    pub aliases: Vec<String>,
    pub blocks: Vec<NoteBlock>,
    pub flattened_headings: usize,
}

const TAB: usize = 4;
const BLANK: [char; 2] = [' ', '\t'];

fn indent_of(line: &str) -> usize {
    let mut col = 0;
    for c in line.chars() {
        match c {
            ' ' => col += 1,
            '\t' => col += TAB - col % TAB,
            _ => break,
        }
    }
    col
}

fn after_column(line: &str, want: usize) -> String {
    let mut col = 0;
    for (i, c) in line.char_indices() {
        if col >= want {
            return format!("{}{}", " ".repeat(col - want), &line[i..]);
        }
        match c {
            ' ' => col += 1,
            '\t' => col += TAB - col % TAB,
            _ => return line[i..].to_string(),
        }
    }
    " ".repeat(col.saturating_sub(want))
}

fn heading_level(rest: &str) -> Option<u8> {
    let n = rest.bytes().take_while(|b| *b == b'#').count();
    let spaced = rest[n..].is_empty() || rest[n..].starts_with(BLANK);
    ((1..=6).contains(&n) && spaced).then_some(n as u8)
}

fn fence_open(rest: &str) -> Option<(char, usize, &str)> {
    let mark = rest.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let len = rest.chars().take_while(|c| *c == mark).count();
    let info = rest[len..].trim_matches(BLANK);
    (len >= 3 && !(mark == '`' && info.contains('`'))).then_some((mark, len, info))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Marker {
    delim: char,
    number: Option<u32>,
    width: usize,
}

fn marker(rest: &str) -> Option<Marker> {
    let first = rest.chars().next()?;
    let (delim, number, width) = if matches!(first, '-' | '*' | '+') {
        (first, None, 1)
    } else {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let delim = rest[digits..].chars().next()?;
        if !(1..=9).contains(&digits) || !matches!(delim, '.' | ')') {
            return None;
        }
        (delim, rest[..digits].parse().ok(), digits + 1)
    };
    let after = &rest[width..];
    ((after.is_empty() || after.starts_with(BLANK)) && !is_rule(rest)).then_some(Marker {
        delim,
        number,
        width,
    })
}

fn is_rule(rest: &str) -> bool {
    rest.starts_with(['-', '*', '_']) && is_thematic_break(rest)
}

fn check_box(rest: &str) -> Option<(bool, &str)> {
    let checked = match rest.get(..3)? {
        "[ ]" => false,
        "[x]" | "[X]" => true,
        _ => return None,
    };
    let after = &rest[3..];
    (after.is_empty() || after.starts_with(BLANK)).then(|| (checked, after.trim_matches(BLANK)))
}

fn underline_level(rest: &str) -> Option<u8> {
    let all = |b: u8| !rest.is_empty() && rest.bytes().all(|c| c == b);
    if all(b'=') {
        Some(1)
    } else {
        all(b'-').then_some(2)
    }
}

struct Draft {
    parent: Option<usize>,
    kind: BlockKind,
    checked: bool,
    lines: Vec<String>,
    id: Option<String>,
    listed: bool,
}

struct Item {
    column: usize,
    block: usize,
    empty: bool,
    has_children: bool,
}

struct Open {
    block: usize,
    depth: usize,
}

struct List {
    parent: Option<usize>,
    delim: char,
}

struct Fence {
    block: usize,
    close: Option<(char, usize)>,
    column: usize,
    depth: usize,
    waiting_blanks: usize,
}

#[derive(Default)]
struct Parser {
    drafts: Vec<Draft>,
    items: Vec<Item>,
    headings: Vec<(u8, usize)>,
    open: Option<Open>,
    list: Option<List>,
    last: Option<usize>,
    fence: Option<Fence>,
    blanks: usize,
    flattened: usize,
}

impl Parser {
    fn section(&self) -> Option<usize> {
        self.headings.last().map(|(_, b)| *b)
    }

    fn add(&mut self, parent: Option<usize>, kind: BlockKind) -> usize {
        self.drafts.push(Draft {
            parent,
            kind,
            checked: false,
            lines: Vec::new(),
            id: None,
            listed: false,
        });
        self.drafts.len() - 1
    }

    fn block_at(&mut self, depth: usize, kind: BlockKind) -> usize {
        if depth == 0 {
            self.list = None;
            let block = self.add(self.section(), kind);
            self.last = Some(block);
            return block;
        }
        let item = &mut self.items[depth - 1];
        let own = item.block;
        if item.empty {
            item.empty = false;
            if kind != BlockKind::Bullet {
                self.drafts[own].kind = kind;
            }
            return own;
        }
        item.has_children = true;
        let block = self.add(Some(own), kind);
        self.drafts[block].listed = true;
        block
    }

    fn line(&mut self, line: &str) {
        if self.fence.is_some() && self.fence_line(line) {
            return;
        }
        let trimmed = line.trim_matches(BLANK);
        if trimmed.is_empty() {
            self.blanks += 1;
            return;
        }
        let column = indent_of(line);
        let depth = self.items.iter().take_while(|i| column >= i.column).count();
        self.content(depth, column, trimmed);
        self.blanks = 0;
    }

    fn fence_line(&mut self, line: &str) -> bool {
        let Some(f) = self.fence.as_mut() else {
            return false;
        };
        let blank = line.trim_matches(BLANK).is_empty();
        let column = indent_of(line);
        let container = match f.depth {
            0 => 0,
            d => self.items[d - 1].column,
        };
        let Some((mark, len)) = f.close else {
            if blank {
                f.waiting_blanks += 1;
                return true;
            }
            if column < f.column {
                self.blanks = f.waiting_blanks;
                self.fence = None;
                return false;
            }
            let gap = std::mem::take(&mut f.waiting_blanks);
            let lines = &mut self.drafts[f.block].lines;
            lines.extend(std::iter::repeat_n(String::new(), gap));
            lines.push(after_column(line, f.column));
            return true;
        };
        if !blank && column < container {
            self.fence = None;
            return false;
        }
        let body = after_column(line, f.column);
        let end = body.trim_matches(BLANK);
        if indent_of(&body) < TAB && end.chars().count() >= len && end.chars().all(|c| c == mark) {
            self.fence = None;
            self.blanks = 0;
        } else {
            self.drafts[f.block].lines.push(body);
        }
        true
    }

    fn content(&mut self, depth: usize, column: usize, rest: &str) {
        let base = match depth {
            0 => 0,
            d => self.items[d - 1].column,
        };
        let inner = column - base;
        let found = marker(rest);
        if self.continues(depth, inner, rest, found) {
            return;
        }
        self.items.truncate(depth);
        self.open = None;
        if let Some(m) = found {
            self.list_item(depth, column, rest, m);
        } else if depth == 0 && inner >= TAB {
            let block = self.block_at(0, BlockKind::Code);
            self.drafts[block]
                .lines
                .push(format!("{}{rest}", " ".repeat(inner - TAB)));
            self.fence = Some(Fence {
                block,
                close: None,
                column: TAB,
                depth: 0,
                waiting_blanks: 0,
            });
        } else {
            self.start(depth, column, rest);
        }
    }

    fn continues(&mut self, depth: usize, inner: usize, rest: &str, found: Option<Marker>) -> bool {
        let Some(open) = &self.open else { return false };
        let (block, home) = (open.block, open.depth);
        let same = depth == home;
        if self.drafts[block].kind == BlockKind::Quote {
            if self.blanks > 0 {
                return false;
            }
            if let (true, Some(quoted)) = (same, rest.strip_prefix('>')) {
                let line = quoted.strip_prefix(' ').unwrap_or(quoted);
                self.drafts[block].lines.push(line.to_string());
                return true;
            }
        } else if self.blanks > 0 {
            let joins = same
                && depth > 0
                && !self.items[depth - 1].has_children
                && self.items[depth - 1].block == block
                && !self.starts_block(rest, found);
            if joins {
                let gap = self.blanks;
                let lines = &mut self.drafts[block].lines;
                lines.extend(std::iter::repeat_n(String::new(), gap));
                lines.push(rest.to_string());
            }
            return joins;
        } else if same && depth == 0 && self.underline(block, rest) {
            return true;
        }
        let interrupts = match found {
            Some(m) if same => {
                m.number.unwrap_or(1) == 1 && !rest[m.width..].trim_matches(BLANK).is_empty()
            }
            Some(_) => true,
            None => inner < TAB && self.starts_block(rest, None),
        };
        if interrupts || depth > home {
            return false;
        }
        self.drafts[block].lines.push(rest.to_string());
        true
    }

    fn starts_block(&self, rest: &str, found: Option<Marker>) -> bool {
        found.is_some()
            || rest.starts_with('>')
            || heading_level(rest).is_some()
            || fence_open(rest).is_some()
            || is_rule(rest)
    }

    fn underline(&mut self, block: usize, rest: &str) -> bool {
        let Some(level) = underline_level(rest) else {
            return false;
        };
        if self.drafts[block].lines.len() != 1 {
            return false;
        }
        self.enter_section(level);
        self.drafts[block].parent = self.section();
        self.drafts[block].kind = BlockKind::Heading(level);
        self.headings.push((level, block));
        self.open = None;
        self.last = None;
        true
    }

    fn enter_section(&mut self, level: u8) {
        while self.headings.last().is_some_and(|(l, _)| *l >= level) {
            self.headings.pop();
        }
    }

    fn list_item(&mut self, depth: usize, column: usize, rest: &str, m: Marker) {
        let parent = if depth > 0 {
            let item = &mut self.items[depth - 1];
            item.empty = false;
            item.has_children = true;
            Some(item.block)
        } else {
            match &self.list {
                Some(l) if self.blanks == 0 || l.delim == m.delim => l.parent,
                Some(_) => self.section(),
                None if self.blanks == 0 => self.last.or(self.section()),
                None => self.section(),
            }
        };
        if depth == 0 {
            self.list = Some(List {
                parent,
                delim: m.delim,
            });
            self.last = None;
        }
        let kind = if m.number.is_some() {
            BlockKind::Numbered
        } else {
            BlockKind::Bullet
        };
        let block = self.add(parent, kind);
        self.drafts[block].listed = true;
        let after = &rest[m.width..];
        let text = after.trim_matches(BLANK);
        let at = column + m.width;
        let gap = indent_from(after, at);
        let gap = if text.is_empty() || gap > TAB { 1 } else { gap };
        self.items.push(Item {
            column: at + gap,
            block,
            empty: true,
            has_children: false,
        });
        self.blanks = 0;
        if let Some((checked, text)) = check_box(text) {
            let item = self.items.last_mut().expect("pushed above");
            item.empty = false;
            self.drafts[block].kind = BlockKind::Todo;
            self.drafts[block].checked = checked;
            self.drafts[block].lines.push(text.to_string());
            self.open = Some(Open {
                block,
                depth: depth + 1,
            });
        } else if !text.is_empty() {
            match marker(text) {
                Some(inner) => self.list_item(depth + 1, at + gap, text, inner),
                None => self.start(depth + 1, at + gap, text),
            }
        }
    }

    fn start(&mut self, depth: usize, column: usize, rest: &str) {
        if let Some((mark, len, info)) = fence_open(rest) {
            let block = self.block_at(depth, BlockKind::Code);
            if !info.is_empty() {
                self.drafts[block].lines.push(info.to_string());
            }
            self.fence = Some(Fence {
                block,
                close: Some((mark, len)),
                column,
                depth,
                waiting_blanks: 0,
            });
        } else if let Some(level) = heading_level(rest) {
            self.heading(depth, level, &rest[level as usize..]);
        } else if let Some(quoted) = rest.strip_prefix('>') {
            let block = self.block_at(depth, BlockKind::Quote);
            let line = quoted.strip_prefix(' ').unwrap_or(quoted);
            self.drafts[block].lines.push(line.to_string());
            self.open = Some(Open { block, depth });
        } else if !self.names_the_block_above(depth, rest) {
            let block = self.block_at(depth, BlockKind::Bullet);
            self.drafts[block].lines.push(rest.to_string());
            self.open = (!is_rule(rest)).then_some(Open { block, depth });
        }
    }

    fn heading(&mut self, depth: usize, level: u8, text: &str) {
        self.flattened += usize::from(level > 3);
        let kind = BlockKind::Heading(level.min(3));
        if depth == 0 {
            self.enter_section(level);
        }
        let block = self.block_at(depth, kind);
        self.drafts[block]
            .lines
            .push(text.trim_matches(BLANK).to_string());
        if depth == 0 {
            self.headings.push((level, block));
            self.last = None;
        } else {
            self.open = Some(Open { block, depth });
        }
    }

    fn names_the_block_above(&mut self, depth: usize, rest: &str) -> bool {
        let Some(("", id)) = split_anchor(rest) else {
            return false;
        };
        let above = match depth {
            0 => self.last,
            d if self.items[d - 1].has_children || self.items[d - 1].empty => None,
            d => Some(self.items[d - 1].block),
        };
        let Some(block) = above.filter(|b| self.drafts[*b].id.is_none()) else {
            return false;
        };
        self.drafts[block].id = Some(id.to_string());
        true
    }
}

fn indent_from(after: &str, start: usize) -> usize {
    let mut col = start;
    for c in after.chars() {
        match c {
            ' ' => col += 1,
            '\t' => col += TAB - col % TAB,
            _ => break,
        }
    }
    col - start
}

fn finish(mut d: Draft) -> NoteBlock {
    let mut id = d.id;
    if d.kind != BlockKind::Code && id.is_none() {
        let first_only = matches!(d.kind, BlockKind::Heading(_)) && !d.listed;
        let at = if first_only {
            0
        } else {
            d.lines.len().max(1) - 1
        };
        if let Some((text, found)) = d.lines.get(at).and_then(|l| split_anchor(l)) {
            if !text.is_empty() || at > 0 {
                id = Some(found.to_string());
                let text = text.to_string();
                if text.is_empty() {
                    d.lines.pop();
                } else {
                    d.lines[at] = text;
                }
            }
        }
    }
    let lines = match d.kind {
        BlockKind::Code => d.lines,
        BlockKind::Heading(_) if !d.lines.is_empty() => {
            let mut lines = vec![unescape_heading(&d.lines[0])];
            lines.extend(unescape_lines(&d.lines[1..], false));
            lines
        }
        kind => {
            let boxed = d.listed && matches!(kind, BlockKind::Bullet | BlockKind::Numbered);
            unescape_lines(&d.lines, boxed)
        }
    };
    NoteBlock {
        parent: d.parent,
        kind: d.kind,
        checked: d.checked,
        text: lines.join("\n"),
        id,
    }
}

pub fn parse_note(src: &str) -> Note {
    let src = src.strip_prefix('\u{feff}').unwrap_or(src);
    let windows = src.contains('\n') && src.matches('\n').count() == src.matches("\r\n").count();
    let owned;
    let src = if windows {
        owned = src.replace("\r\n", "\n");
        owned.as_str()
    } else {
        src
    };
    let (front, body) = frontmatter::split(src);
    let mut p = Parser::default();
    let body = body.strip_suffix('\n').unwrap_or(body);
    for line in body.split('\n') {
        p.line(line);
    }
    let shift = front.properties.len();
    let mut blocks: Vec<NoteBlock> = front
        .properties
        .into_iter()
        .map(|text| NoteBlock {
            parent: None,
            kind: BlockKind::Bullet,
            checked: false,
            text,
            id: None,
        })
        .collect();
    let flattened_headings = p.flattened;
    blocks.extend(p.drafts.into_iter().map(finish).map(|mut b| {
        b.parent = b.parent.map(|p| p + shift);
        b
    }));
    Note {
        aliases: front.aliases,
        blocks,
        flattened_headings,
    }
}

#[cfg(test)]
mod tests;
