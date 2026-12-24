use std::collections::HashSet;
use std::ops::Range;

use crate::attach::{highlight_markup, markup};
use crate::inline::{is_tag_char, page_link_text, parse, Inline, Mark};
use crate::vault::block_label;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedPage {
    pub title: String,
    pub shown_names_it: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkedFile {
    Stored {
        hash: String,
        name: String,
        mime: String,
    },
    Missing,
}

pub trait NoteLinks {
    fn is_utopia_export(&self) -> bool;
    fn has_note(&self, path: &str) -> bool;
    fn page(&self, path: &str, shown: Option<&str>) -> LinkedPage;
    fn block(&self, path: &str, anchor: &str) -> Option<String>;
    fn block_text(&self, path: &str, anchor: &str) -> Option<String>;
    fn file(&self, path: &str) -> Option<LinkedFile>;
}

struct Target<'a> {
    path: &'a str,
    fragment: &'a str,
    shown: Option<&'a str>,
}

impl<'a> Target<'a> {
    fn of(raw: &'a str) -> Self {
        let (target, shown) = match raw.split_once('|') {
            Some((t, s)) => (t.strip_suffix('\\').unwrap_or(t), Some(s.trim())),
            None => (raw, None),
        };
        let (path, fragment) = target.split_once('#').unwrap_or((target, ""));
        Target {
            path: path.trim(),
            fragment: fragment.trim(),
            shown: shown.filter(|s| !s.is_empty()),
        }
    }
}

fn local_path(url: &str) -> Option<String> {
    let path = url.split('#').next().unwrap_or("");
    let has_scheme = path
        .split_once(':')
        .is_some_and(|(s, _)| s.len() > 1 && s.bytes().all(|b| b.is_ascii_alphanumeric()));
    (!path.is_empty() && !has_scheme && !path.starts_with('/')).then(|| percent_decoded(path))
}

fn percent_decoded(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| b.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

const NO_ALT: &str = "\u{fffc}";

fn with_alt(src: &str) -> String {
    if src.contains(NO_ALT) {
        src.to_string()
    } else {
        src.replace("![](", &format!("![{NO_ALT}]("))
    }
}

pub fn file_targets(src: &str) -> Vec<String> {
    fn walk(nodes: &[Inline], out: &mut Vec<String>) {
        for n in nodes {
            match n {
                Inline::Emph { children, .. } => walk(children, out),
                Inline::PageRef { title, .. } => out.push(Target::of(title).path.to_string()),
                Inline::Link { url, .. } => out.extend(local_path(url)),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&parse(&with_alt(src)), &mut out);
    out.retain(|p| !p.is_empty());
    out
}

fn leaves(nodes: &[Inline], out: &mut Vec<Range<usize>>) {
    for n in nodes {
        match n {
            Inline::Emph { children, .. } => leaves(children, out),
            n => out.extend(n.range().cloned()),
        }
    }
}

fn emphasis(nodes: &[Inline], out: &mut HashSet<(Mark, usize, usize)>) {
    for n in nodes {
        if let Inline::Emph {
            mark,
            children,
            range,
        } = n
        {
            out.insert((*mark, range.start, range.end));
            emphasis(children, out);
        }
    }
}

type Pair = (Mark, usize, usize);

fn mark_pairs(src: &str, sign: char, mark: Mark, atoms: &[Range<usize>]) -> Vec<Pair> {
    let len = mark.delimiter().len();
    let b = src.as_bytes();
    let mut runs = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if let Some(atom) = atoms.iter().find(|r| r.contains(&i)) {
            i = atom.end;
            continue;
        }
        let run = b[i..].iter().take_while(|c| **c == sign as u8).count();
        if run == len && (i == 0 || b[i - 1] != b'\\') {
            runs.push(i);
        }
        i += run.max(1);
    }
    let before = |i: usize| src[..i].chars().next_back();
    let after = |i: usize| src[i + len..].chars().next();
    let solid = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace());
    let word = |c: Option<char>| mark == Mark::Italic && c.is_some_and(char::is_alphanumeric);
    let mut out = Vec::new();
    let mut open: Option<usize> = None;
    for at in runs {
        match open {
            Some(from)
                if solid(before(at)) && !word(after(at)) && !src[from..at].contains('\n') =>
            {
                out.push((mark, from, at + len));
                open = None;
            }
            _ if solid(after(at)) && !word(before(at)) => open = Some(at),
            _ => {}
        }
    }
    out
}

fn swapped(src: &str, pairs: &[Pair]) -> String {
    let mut out = src.to_string();
    for (mark, from, to) in pairs {
        let sign = mark.delimiter();
        out.replace_range(*from..from + sign.len(), sign);
        out.replace_range(to - sign.len()..*to, sign);
    }
    out
}

fn with_utopia_marks(src: &str, is_utopia_export: bool) -> String {
    let stars = !is_utopia_export && src.contains('*');
    if !stars && !src.contains("==") {
        return src.to_string();
    }
    let mut atoms = Vec::new();
    leaves(&parse(src), &mut atoms);
    let mut pairs = mark_pairs(src, '=', Mark::Highlight, &atoms);
    if stars {
        pairs.extend(mark_pairs(src, '*', Mark::Italic, &atoms));
    }
    for _ in 0..2 {
        let out = swapped(src, &pairs);
        let mut found = HashSet::new();
        emphasis(&parse(&out), &mut found);
        let total = pairs.len();
        pairs.retain(|p| found.contains(p));
        if pairs.len() == total {
            return out;
        }
    }
    src.to_string()
}

struct Rewriter<'a> {
    src: &'a str,
    links: &'a dyn NoteLinks,
    edits: Vec<(Range<usize>, String)>,
}

impl Rewriter<'_> {
    fn walk(&mut self, nodes: &[Inline]) {
        for n in nodes {
            match n {
                Inline::Emph { children, .. } => self.walk(children),
                Inline::PageRef { title, range } => self.wikilink(title, range.clone()),
                Inline::Tag {
                    title,
                    bracketed: true,
                    range,
                } if title.contains('|') => {
                    self.wikilink(title, range.start + 1..range.end);
                }
                Inline::Tag {
                    title,
                    bracketed: false,
                    range,
                } if !self.links.is_utopia_export() => self.tag(title, range.clone()),
                Inline::BlockRef { range, .. } if !self.links.is_utopia_export() => {
                    self.edits.push((range.start..range.start, "\\".into()));
                }
                Inline::Link { text, url, range } if !self.links.is_utopia_export() => {
                    self.markdown_link(text, url, range.clone());
                }
                _ => {}
            }
        }
    }

    fn wikilink(&mut self, raw: &str, range: Range<usize>) {
        let before = &self.src[..range.start];
        let banged = before.ends_with('!');
        let escaped = before.ends_with("\\!");
        let bang = range.start - usize::from(banged);
        if escaped {
            self.edits.push((bang - 1..bang, String::new()));
        }
        let embeds = banged && !escaped;
        let whole = bang..range.end;
        let t = Target::of(raw);
        match self.links.file(t.path).filter(|_| !t.path.is_empty()) {
            Some(LinkedFile::Stored { hash, name, mime }) => {
                let rep = self.attachment(&t, &hash, &name, &mime, embeds);
                let over = if embeds { whole } else { range };
                self.edits.push((over, rep));
                return;
            }
            Some(LinkedFile::Missing) => {
                self.edits.push((range.start..range.start, "\\".into()));
                return;
            }
            None => {}
        }
        if let Some(anchor) = t.fragment.strip_prefix('^') {
            if let Some(uid) = self.links.block(t.path, anchor) {
                if embeds {
                    self.edits
                        .push((whole, format!("{{{{embed: (({uid}))}}}}")));
                    return;
                }
                let own_words = t.shown.filter(|s| {
                    !self.links.is_utopia_export()
                        && self
                            .links
                            .block_text(t.path, anchor)
                            .is_none_or(|text| block_label(&text) != *s)
                });
                let rep = match own_words {
                    Some(words) => format!("{words} (({uid}))"),
                    None => format!("(({uid}))"),
                };
                self.edits.push((range, rep));
                return;
            }
        }
        let rep = self.page_link(&t);
        self.edits.push((range, rep));
    }

    fn page_link(&self, t: &Target) -> String {
        let page = self.links.page(t.path, t.shown);
        let place = if t.fragment.is_empty() {
            String::new()
        } else {
            format!(" > {}", t.fragment.replace('#', " > "))
        };
        match t.shown {
            Some(shown) if page.shown_names_it && place.is_empty() => format!("[[{shown}]]"),
            Some(shown) => format!("{shown} ({}{place})", page_link_text(&page.title, false)),
            None => format!("{}{place}", page_link_text(&page.title, false)),
        }
    }

    fn tag(&mut self, title: &str, range: Range<usize>) {
        let rest = &self.src[range.end..];
        let more: usize = rest
            .chars()
            .take_while(|c| is_tag_char(*c) || *c == '/')
            .map(char::len_utf8)
            .sum();
        let nested = rest[..more].trim_end_matches('/');
        if !nested.is_empty() {
            let end = range.end + nested.len();
            self.edits
                .push((range.start..end, format!("#[[{title}{nested}]]")));
        } else if title.chars().all(|c| c.is_ascii_digit()) {
            self.edits.push((range.start..range.start, "\\".into()));
        }
    }

    fn markdown_link(&mut self, text: &str, url: &str, range: Range<usize>) {
        let Some(path) = local_path(url) else { return };
        let fragment = percent_decoded(url.split_once('#').map_or("", |(_, f)| f));
        let embeds = self.src[range.clone()].starts_with("![");
        let t = Target {
            path: &path,
            fragment: &fragment,
            shown: Some(text).filter(|t| *t != NO_ALT),
        };
        if let Some(LinkedFile::Stored { hash, name, mime }) = self.links.file(&path) {
            let rep = self.attachment(&t, &hash, &name, &mime, embeds);
            self.edits.push((range, rep));
        } else if self.links.has_note(&path) && !embeds {
            let rep = self.page_link(&t);
            self.edits.push((range, rep));
        }
    }

    fn attachment(&self, t: &Target, hash: &str, name: &str, mime: &str, embeds: bool) -> String {
        let page = t
            .fragment
            .strip_prefix("page=")
            .and_then(|n| n.parse::<usize>().ok())
            .filter(|n| *n > 0 && mime == "application/pdf");
        if let Some(page) = page {
            let chip = highlight_markup(hash, page - 1, &[[0.; 4]]);
            return match t.shown.filter(|s| *s != format!("p. {page}")) {
                Some(words) => format!("{words} {chip}"),
                None => chip,
            };
        }
        if embeds && mime == "application/pdf" {
            return format!("{{{{pdf: blob:{hash}}}}}");
        }
        let part = match t.fragment {
            "" => String::new(),
            part => format!("{name}#{part}"),
        };
        let name = if part.is_empty() { name } else { &part };
        if embeds && (mime.starts_with("image/") || self.links.is_utopia_export()) {
            let name = match t.shown {
                Some(shown) if shown != name => format!("{name}|{shown}"),
                _ => name.to_string(),
            };
            return markup(&name, hash, "image/");
        }
        let label = match t.shown {
            Some(shown) if !part.is_empty() && shown != part => format!("{shown} ({part})"),
            Some(shown) => shown.to_string(),
            None => name.to_string(),
        };
        markup(&label, hash, "")
    }
}

pub fn to_utopia(src: &str, links: &dyn NoteLinks) -> String {
    if links.is_utopia_export() || src.contains(NO_ALT) || !src.contains("![](") {
        return rewritten(src, links);
    }
    rewritten(&with_alt(src), links).replace(NO_ALT, "")
}

fn rewritten(src: &str, links: &dyn NoteLinks) -> String {
    let src = with_utopia_marks(src, links.is_utopia_export());
    let mut r = Rewriter {
        src: &src,
        links,
        edits: Vec::new(),
    };
    r.walk(&parse(&src));
    let mut edits = r.edits;
    if edits.is_empty() {
        return src;
    }
    edits.sort_by_key(|(range, _)| (range.start, range.end));
    let mut out = String::with_capacity(src.len() + 16 * edits.len());
    let mut at = 0;
    for (range, rep) in edits {
        out.push_str(&src[at..range.start]);
        out.push_str(&rep);
        at = range.end;
    }
    out.push_str(&src[at..]);
    out
}
