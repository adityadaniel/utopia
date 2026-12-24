use super::*;
use crate::command::{Command, PageMeta};
use crate::ids::BlockId;
use crate::tree::PageState;
use crate::vault::{page_document, BlockTarget, VaultLinks};
use BlockKind::{Bullet, Code, Heading, Numbered, Quote, Todo};

fn rows(src: &str) -> Vec<(usize, BlockKind, String)> {
    let note = parse_note(src);
    let depth = |mut i: usize| {
        let mut n = 0;
        while let Some(p) = note.blocks[i].parent {
            assert!(p < i, "a parent comes before its child");
            i = p;
            n += 1;
        }
        n
    };
    (0..note.blocks.len())
        .map(|i| (depth(i), note.blocks[i].kind, note.blocks[i].text.clone()))
        .collect()
}

fn check(src: &str, want: &[(usize, BlockKind, &str)]) {
    let want: Vec<_> = want
        .iter()
        .map(|(d, k, t)| (*d, *k, t.to_string()))
        .collect();
    assert_eq!(rows(src), want, "{src:?}");
}

#[test]
fn mi_5_paragraphs_headings_and_sections() {
    check(
        "Intro\nsecond line\n\n# One\nright under\n\n## Two\n\ndeep\n\n# Three\n",
        &[
            (0, Bullet, "Intro\nsecond line"),
            (0, Heading(1), "One"),
            (1, Bullet, "right under"),
            (1, Heading(2), "Two"),
            (2, Bullet, "deep"),
            (0, Heading(1), "Three"),
        ],
    );
    check(
        "Big\n===\n\nSmall\n---\n\ntext",
        &[
            (0, Heading(1), "Big"),
            (1, Heading(2), "Small"),
            (2, Bullet, "text"),
        ],
    );
    let note = parse_note("##### Five\n\nbelow");
    assert_eq!(note.blocks[0].kind, Heading(3));
    assert_eq!(note.flattened_headings, 1);
}

#[test]
fn mi_5_a_list_right_under_a_block_is_its_children() {
    check(
        "Parent\n- child\n  1. grandchild\n     - deeper\n- [x] done\n\nNext\n\n- alone\n",
        &[
            (0, Bullet, "Parent"),
            (1, Bullet, "child"),
            (2, Numbered, "grandchild"),
            (3, Bullet, "deeper"),
            (1, Todo, "done"),
            (0, Bullet, "Next"),
            (0, Bullet, "alone"),
        ],
    );
    assert!(parse_note("- [x] done").blocks[0].checked);
}

#[test]
fn mi_5_a_new_marker_after_a_blank_line_leaves_the_children() {
    check(
        "Q\n- by hand?\n\n* [ ] Book\n* [ ] Send\n\nSteps\n1. one\n\n1) Top\n",
        &[
            (0, Bullet, "Q"),
            (1, Bullet, "by hand?"),
            (0, Todo, "Book"),
            (0, Todo, "Send"),
            (0, Bullet, "Steps"),
            (1, Numbered, "one"),
            (0, Numbered, "Top"),
        ],
    );
}

#[test]
fn mi_5_tabs_and_loose_lists_nest() {
    check(
        "- a\n\t- b\n\t\t- c\n\n\t  more of b?\n- d\n\n- e\n",
        &[
            (0, Bullet, "a"),
            (1, Bullet, "b"),
            (2, Bullet, "c"),
            (2, Bullet, "more of b?"),
            (0, Bullet, "d"),
            (0, Bullet, "e"),
        ],
    );
}

#[test]
fn mi_5_code_and_quotes_keep_their_lines() {
    check(
        "```rust\nfn x() {\n\n    1\n}\n```\n- note\n\n> said\n>\n> twice\n\n````\n```\n````\n\n- ```sh\n  ls\n\n    deep\n  ```\n",
        &[
            (0, Code, "rust\nfn x() {\n\n    1\n}"),
            (1, Bullet, "note"),
            (0, Quote, "said\n\ntwice"),
            (0, Code, "```"),
            (0, Code, "sh\nls\n\n  deep"),
        ],
    );
    check("```mermaid\ngraph\n", &[(0, Code, "mermaid\ngraph")]);
    check(
        "a\n\n    let x;\n\n      y\n\nb",
        &[
            (0, Bullet, "a"),
            (0, Code, "let x;\n\n  y"),
            (0, Bullet, "b"),
        ],
    );
}

#[test]
fn mi_5_ids_name_the_block_they_follow() {
    let note = parse_note(
        "para ^a\n\nitem ^b\n- kid ^c\n\n> q\n\n^d\n- under q\n\n```\nx\n```\n\n^e\n\n## Head ^f\n\n- ```\n  y\n  ```\n  ^g\n\narea \\^2\n",
    );
    let ids: Vec<_> = note
        .blocks
        .iter()
        .map(|b| (b.text.as_str(), b.id.as_deref()))
        .collect();
    assert_eq!(
        ids,
        [
            ("para", Some("a")),
            ("item", Some("b")),
            ("kid", Some("c")),
            ("q", Some("d")),
            ("under q", None),
            ("x", Some("e")),
            ("Head", Some("f")),
            ("y", Some("g")),
            ("area ^2", None),
        ]
    );
    assert_eq!(note.blocks[4].parent, Some(3));
}

#[test]
fn mi_8_what_has_no_utopia_form_stays_as_text() {
    check(
        "| a | b |\n|---|---|\n| 1 | 2 |\n\n> [!note] Title\n> body\n\n<details>\n<summary>x</summary>\n\n[^1]: foot\n\n---\n\n- [-] dropped\n1986. A year\n",
        &[
            (0, Bullet, "| a | b |\n|---|---|\n| 1 | 2 |"),
            (0, Quote, "[!note] Title\nbody"),
            (0, Bullet, "<details>\n<summary>x</summary>"),
            (0, Bullet, "[^1]: foot"),
            (0, Bullet, "---"),
            (0, Bullet, "[-] dropped"),
            (0, Numbered, "A year"),
        ],
    );
}

#[test]
fn mi_8_windows_line_ends_and_a_byte_order_mark() {
    check(
        "\u{feff}a\r\nb\r\n\r\nc\r\n",
        &[(0, Bullet, "a\nb"), (0, Bullet, "c")],
    );
}

struct Vault;

impl NoteLinks for Vault {
    fn is_utopia_export(&self) -> bool {
        false
    }
    fn has_note(&self, path: &str) -> bool {
        matches!(path, "Note" | "Note.md")
    }
    fn page(&self, path: &str, shown: Option<&str>) -> LinkedPage {
        let title = match path {
            "2026-12-01" => "December 1st, 2026",
            "Note.md" => "Note",
            "" => "Self",
            p => p,
        };
        LinkedPage {
            title: title.into(),
            shown_names_it: shown.is_some_and(|s| s == title || s == "the note"),
        }
    }
    fn block(&self, path: &str, anchor: &str) -> Option<String> {
        (path == "Note" && anchor == "abc").then(|| "ABC".into())
    }
    fn block_text(&self, _: &str, _: &str) -> Option<String> {
        Some("What it **says**".into())
    }
    fn file(&self, path: &str) -> Option<LinkedFile> {
        let mime = match path.rsplit_once('.')?.1 {
            "png" => "image/png",
            "pdf" => "application/pdf",
            "zip" => "application/octet-stream",
            _ => return None,
        };
        Some(if path.starts_with("gone") {
            LinkedFile::Missing
        } else {
            LinkedFile::Stored {
                hash: "a".repeat(64),
                name: path.rsplit('/').next().unwrap_or(path).into(),
                mime: mime.into(),
            }
        })
    }
}

#[test]
fn mi_5_links_become_utopia_markup() {
    let h = "a".repeat(64);
    for (md, want) in [
        ("[[Note]]", "[[Note]]".to_string()),
        ("[[Note|the note]]", "[[the note]]".into()),
        (
            "see [[Note|shown text]]",
            "see shown text ([[Note]])".into(),
        ),
        ("| [[Note\\|x]] |", "| x ([[Note]]) |".into()),
        (
            "[[Note#Part|x]] [[#Here]]",
            "x ([[Note]] > Part) [[Self]] > Here".into(),
        ),
        ("[[Note#^abc]]", "((ABC))".into()),
        ("[[Note#^abc|What it says]]", "((ABC))".into()),
        ("[[Note#^abc|my words]]", "my words ((ABC))".into()),
        ("![[Note#^abc]]", "{{embed: ((ABC))}}".into()),
        ("![[Note]] \\![[Note]]", "![[Note]] ![[Note]]".into()),
        ("![[img/cat.png]]", format!("![cat.png](blob:{h})")),
        ("![[cat.png|300]]", format!("![cat.png|300](blob:{h})")),
        ("![[p.pdf]]", format!("{{{{pdf: blob:{h}}}}}")),
        (
            "[[p.pdf#page=3|p. 3]]",
            crate::attach::highlight_markup(&h, 2, &[[0.; 4]]),
        ),
        ("[[a.zip|the zip]]", format!("[the zip](blob:{h})")),
        (
            "![[Books.zip#To read]]",
            format!("[Books.zip#To read](blob:{h})"),
        ),
        (
            "[[Books.zip#To read|my books]]",
            format!("[my books (Books.zip#To read)](blob:{h})"),
        ),
        (
            "[my books](Books.zip#To%20read)",
            format!("[my books (Books.zip#To read)](blob:{h})"),
        ),
        (
            "[[Books.zip#To read|Books.zip#To read]]",
            format!("[Books.zip#To read](blob:{h})"),
        ),
        ("![[cat.png#dark]]", format!("![cat.png#dark](blob:{h})")),
        ("![[gone.png]]", "!\\[[gone.png]]".into()),
        (
            "![alt](my%20cat.png)",
            format!("![my cat.png|alt](blob:{h})"),
        ),
        (
            "[text](Note.md) [web](https://e.com)",
            "text ([[Note]]) [web](https://e.com)".into(),
        ),
        (
            "==hot== a == b *it* 2*3*4 **b**",
            "^^hot^^ a == b _it_ 2*3*4 **b**".into(),
        ),
        (
            "#area/home #ok issue #12 ((aside))",
            "#[[area/home]] #ok issue \\#12 \\((aside))".into(),
        ),
        ("`[[Note|x]] ==y==`", "`[[Note|x]] ==y==`".into()),
    ] {
        assert_eq!(to_utopia(md, &Vault), want, "{md:?}");
    }
}

struct NoLinks;

impl VaultLinks for NoLinks {
    fn page_file(&self, target: &str) -> String {
        target.to_string()
    }
    fn block(&self, _: &str) -> Option<BlockTarget> {
        None
    }
    fn attachment(&self, _: &str) -> Option<String> {
        None
    }
    fn anchor(&self, id: &BlockId) -> Option<String> {
        id.as_str().starts_with("ref").then(|| id.to_string())
    }
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

const LINES: [&str; 40] = [
    "plain words",
    "- dash",
    "* star",
    "+ plus",
    "1. one",
    "7) seven",
    "2026. year",
    "# hash",
    "#tag",
    "> quote",
    "```",
    "~~~",
    "---",
    "***",
    "===",
    "--",
    "-",
    "|---|---|",
    "a | b",
    "[1]: /url",
    "[foo",
    "bar]: /url",
    "<div>",
    "<b>x</b> y",
    "[ ] box",
    "[x] box",
    "[[Page]]",
    "m ^2",
    "^abc",
    "ends #",
    "##",
    "\\- slashed",
    "\\",
    "",
    "",
    "rust",
    "key:: value",
    "\\^x",
    "![[Page]]",
    "    padded  ",
];

fn random_page(dice: &mut Dice) -> PageState {
    let mut st = PageState::new("p".into(), PageMeta::default());
    let mut stack: Vec<BlockId> = Vec::new();
    for n in 0..1 + dice.roll(9) {
        let depth = dice.roll(stack.len().min(4) + 1);
        let text: Vec<&str> = (0..1 + dice.roll(4))
            .map(|_| LINES[dice.roll(LINES.len())])
            .collect();
        let kind = [
            Bullet,
            Bullet,
            Bullet,
            Todo,
            Numbered,
            Quote,
            Code,
            Heading(1),
            Heading(2),
            Heading(3),
        ][dice.roll(10)];
        let text = text.join("\n");
        let marked = dice.roll(4) == 0 && !text.trim().is_empty();
        let id = BlockId(format!("{}{n}", if marked { "ref" } else { "b" }));
        let (parent, after) = (
            depth.checked_sub(1).map(|d| stack[d].clone()),
            stack.get(depth).cloned(),
        );
        st.apply(
            &Command::InsertBlock {
                id: id.clone(),
                parent,
                after,
                text,
                kind,
            },
            0,
        )
        .unwrap();
        stack.truncate(depth);
        stack.push(id);
    }
    st
}

fn rebuilt(note: &Note) -> PageState {
    let mut st = PageState::new("p".into(), PageMeta::default());
    let mut ids: Vec<BlockId> = Vec::new();
    for (n, b) in note.blocks.iter().enumerate() {
        let id = BlockId(b.id.clone().unwrap_or(format!("n{n}")));
        let parent = b.parent.map(|p| ids[p].clone());
        let after = st.last_child(parent.as_ref(), false);
        let insert = Command::InsertBlock {
            id: id.clone(),
            parent,
            after,
            text: to_utopia(&b.text, &Plain),
            kind: b.kind,
        };
        st.apply(&insert, 0).unwrap();
        ids.push(id);
    }
    st
}

struct Plain;

impl NoteLinks for Plain {
    fn is_utopia_export(&self) -> bool {
        true
    }
    fn has_note(&self, _: &str) -> bool {
        false
    }
    fn page(&self, path: &str, _: Option<&str>) -> LinkedPage {
        LinkedPage {
            title: path.into(),
            shown_names_it: false,
        }
    }
    fn block(&self, _: &str, _: &str) -> Option<String> {
        None
    }
    fn block_text(&self, _: &str, _: &str) -> Option<String> {
        None
    }
    fn file(&self, _: &str) -> Option<LinkedFile> {
        None
    }
}

#[test]
fn mi_7_any_page_reads_back_to_the_same_document() {
    let mut failures = Vec::new();
    for seed in 1..=20_000u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let page = random_page(&mut dice);
        let first = page_document(&page, &[], &NoLinks);
        let second = page_document(&rebuilt(&parse_note(&first)), &[], &NoLinks);
        if first != second {
            failures.push((first.len(), seed, first, second));
        }
    }
    failures.sort();
    let shown: Vec<String> = failures
        .iter()
        .take(4)
        .map(|(_, seed, a, b)| format!("seed {seed}\n--- first\n{a}\n--- second\n{b}"))
        .collect();
    assert!(
        failures.is_empty(),
        "{} pages changed\n{}",
        failures.len(),
        shown.join("\n")
    );
}
