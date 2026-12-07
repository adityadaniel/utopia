use std::collections::HashMap;

use chrono::NaiveTime;

use crate::date::{parse_unambiguous_date, DateFormat};
use crate::inline::{attribute, extract_refs};
use crate::title::normalize_title;

pub const PROPERTY_CONFIG_PAGE: &str = "config/properties";

pub const HIDDEN_PAGE_TITLES: &[&str] = &[PROPERTY_CONFIG_PAGE];

pub const HIDDEN_PAGE_QUERY_PREFIX: &str = "config/";

pub fn is_hidden_page_title(title: &str) -> bool {
    let key = normalize_title(title);
    HIDDEN_PAGE_TITLES
        .iter()
        .any(|hidden| normalize_title(hidden) == key)
}

pub fn query_reveals_hidden_pages(query: &str) -> bool {
    normalize_title(query).starts_with(HIDDEN_PAGE_QUERY_PREFIX)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PropertyIcon {
    Text,
    Person,
    People,
    Calendar,
    Clock,
    Status,
    Star,
    Number,
    Link,
    Mail,
    Phone,
    Place,
    Organization,
    Tag,
    List,
    Page,
    Check,
    Book,
    Bookmark,
    Globe,
    Flag,
}

impl PropertyIcon {
    pub const ALL: &'static [PropertyIcon] = &[
        PropertyIcon::Text,
        PropertyIcon::Person,
        PropertyIcon::People,
        PropertyIcon::Calendar,
        PropertyIcon::Clock,
        PropertyIcon::Status,
        PropertyIcon::Star,
        PropertyIcon::Number,
        PropertyIcon::Link,
        PropertyIcon::Mail,
        PropertyIcon::Phone,
        PropertyIcon::Place,
        PropertyIcon::Organization,
        PropertyIcon::Tag,
        PropertyIcon::List,
        PropertyIcon::Page,
        PropertyIcon::Check,
        PropertyIcon::Book,
        PropertyIcon::Bookmark,
        PropertyIcon::Globe,
        PropertyIcon::Flag,
    ];

    pub fn name(self) -> &'static str {
        match self {
            PropertyIcon::Text => "text",
            PropertyIcon::Person => "person",
            PropertyIcon::People => "people",
            PropertyIcon::Calendar => "calendar",
            PropertyIcon::Clock => "clock",
            PropertyIcon::Status => "status",
            PropertyIcon::Star => "star",
            PropertyIcon::Number => "number",
            PropertyIcon::Link => "link",
            PropertyIcon::Mail => "mail",
            PropertyIcon::Phone => "phone",
            PropertyIcon::Place => "place",
            PropertyIcon::Organization => "organization",
            PropertyIcon::Tag => "tag",
            PropertyIcon::List => "list",
            PropertyIcon::Page => "page",
            PropertyIcon::Check => "check",
            PropertyIcon::Book => "book",
            PropertyIcon::Bookmark => "bookmark",
            PropertyIcon::Globe => "globe",
            PropertyIcon::Flag => "flag",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PropertyIcon::Text => "Text",
            PropertyIcon::Person => "Person",
            PropertyIcon::People => "People",
            PropertyIcon::Calendar => "Date",
            PropertyIcon::Clock => "Time",
            PropertyIcon::Status => "Status",
            PropertyIcon::Star => "Rating",
            PropertyIcon::Number => "Number",
            PropertyIcon::Link => "Link",
            PropertyIcon::Mail => "Email",
            PropertyIcon::Phone => "Phone",
            PropertyIcon::Place => "Place",
            PropertyIcon::Organization => "Organization",
            PropertyIcon::Tag => "Tags",
            PropertyIcon::List => "List",
            PropertyIcon::Page => "Page",
            PropertyIcon::Check => "Yes or no",
            PropertyIcon::Book => "Book",
            PropertyIcon::Bookmark => "Bookmark",
            PropertyIcon::Globe => "Language",
            PropertyIcon::Flag => "Priority",
        }
    }

    pub fn from_name(name: &str) -> Option<PropertyIcon> {
        let wanted = name.trim().to_lowercase();
        PropertyIcon::ALL
            .iter()
            .copied()
            .find(|i| i.name() == wanted)
    }
}

pub fn normalize_property_key(key: &str) -> String {
    key.split(|c: char| c.is_whitespace() || c == '_' || c == '-')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

const KEY_ICONS: &[(PropertyIcon, &[&str])] = &[
    (
        PropertyIcon::Status,
        &["status", "state", "stage", "progress"],
    ),
    (PropertyIcon::List, &["aliases", "alias"]),
    (
        PropertyIcon::Tag,
        &[
            "tags",
            "tag",
            "topics",
            "topic",
            "keywords",
            "labels",
            "label",
            "category",
            "categories",
            "genre",
            "genres",
        ],
    ),
    (
        PropertyIcon::Person,
        &[
            "author",
            "owner",
            "assignee",
            "creator",
            "by",
            "person",
            "contact",
            "lead",
            "manager",
            "reviewer",
            "host",
            "speaker",
            "director",
            "editor",
            "translator",
            "illustrator",
            "narrator",
            "founder",
            "mentor",
            "coach",
            "who",
            "recommended by",
        ],
    ),
    (
        PropertyIcon::People,
        &[
            "authors",
            "owners",
            "assignees",
            "people",
            "attendees",
            "participants",
            "members",
            "team",
            "with",
            "guests",
            "speakers",
            "reviewers",
            "contacts",
            "cast",
        ],
    ),
    (
        PropertyIcon::Calendar,
        &[
            "date",
            "due",
            "deadline",
            "start",
            "started",
            "end",
            "ended",
            "finished",
            "completed",
            "created",
            "updated",
            "modified",
            "published",
            "released",
            "scheduled",
            "birthday",
            "born",
            "when",
            "day",
            "since",
            "until",
        ],
    ),
    (
        PropertyIcon::Clock,
        &[
            "time",
            "duration",
            "length",
            "runtime",
            "hours",
            "time spent",
        ],
    ),
    (
        PropertyIcon::Star,
        &["rating", "ratings", "stars", "score", "rank"],
    ),
    (
        PropertyIcon::Link,
        &[
            "url",
            "link",
            "links",
            "website",
            "site",
            "homepage",
            "source",
            "repo",
            "repository",
        ],
    ),
    (PropertyIcon::Mail, &["email", "mail", "e mail"]),
    (
        PropertyIcon::Phone,
        &["phone", "mobile", "tel", "telephone"],
    ),
    (
        PropertyIcon::Place,
        &[
            "location", "place", "city", "country", "address", "where", "venue", "region",
        ],
    ),
    (
        PropertyIcon::Organization,
        &[
            "company",
            "organization",
            "organisation",
            "org",
            "employer",
            "publisher",
            "client",
            "school",
            "university",
        ],
    ),
    (PropertyIcon::Book, &["book", "books", "reading"]),
    (PropertyIcon::Flag, &["priority"]),
    (PropertyIcon::Globe, &["language", "languages", "lang"]),
    (
        PropertyIcon::Number,
        &[
            "pages", "count", "year", "price", "cost", "amount", "budget", "number", "isbn",
        ],
    ),
];

const DATE_KEY_SUFFIXES: &[&str] = &[" date", " at", " on"];

fn icon_for_key(key: &str) -> Option<PropertyIcon> {
    if let Some((icon, _)) = KEY_ICONS.iter().find(|(_, keys)| keys.contains(&key)) {
        return Some(*icon);
    }
    DATE_KEY_SUFFIXES
        .iter()
        .any(|s| key.ends_with(s))
        .then_some(PropertyIcon::Calendar)
}

fn icon_for_value(value: &str, date_format: &DateFormat) -> Option<PropertyIcon> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    let lower = value.to_lowercase();
    if matches!(lower.as_str(), "true" | "false" | "yes" | "no") {
        return Some(PropertyIcon::Check);
    }
    if value.trim_end_matches('%').parse::<f64>().is_ok() {
        return Some(PropertyIcon::Number);
    }
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("www.") {
        return Some(PropertyIcon::Link);
    }
    if !value.contains(char::is_whitespace) && value.contains('@') && value.contains('.') {
        return Some(PropertyIcon::Mail);
    }
    if NaiveTime::parse_from_str(value, "%H:%M").is_ok() {
        return Some(PropertyIcon::Clock);
    }
    if parse_unambiguous_date(value, date_format).is_some() {
        return Some(PropertyIcon::Calendar);
    }
    let refs: Vec<_> = extract_refs(value)
        .into_iter()
        .filter(|r| r.is_page_like())
        .collect();
    match refs.as_slice() {
        [] => None,
        [only] if value == &value[only.range.clone()] => {
            if parse_unambiguous_date(&only.target, date_format).is_some() {
                Some(PropertyIcon::Calendar)
            } else {
                Some(PropertyIcon::Page)
            }
        }
        [_] => None,
        _ => Some(PropertyIcon::List),
    }
}

pub fn automatic_property_icon(key: &str, value: &str, date_format: &DateFormat) -> PropertyIcon {
    icon_for_key(&normalize_property_key(key))
        .or_else(|| icon_for_value(value, date_format))
        .unwrap_or(PropertyIcon::Text)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PropertyIconChoices {
    chosen: HashMap<String, PropertyIcon>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedPropertyIcon {
    pub icon: PropertyIcon,
    pub automatic: PropertyIcon,
    pub chosen: bool,
}

impl PropertyIconChoices {
    pub fn from_config_lines<'a>(lines: impl IntoIterator<Item = &'a str>) -> Self {
        let mut chosen = HashMap::new();
        for line in lines {
            let Some((key, range)) = attribute(line) else {
                continue;
            };
            let Some(icon) = PropertyIcon::from_name(&line[range]) else {
                continue;
            };
            chosen.entry(normalize_property_key(&key)).or_insert(icon);
        }
        PropertyIconChoices { chosen }
    }

    pub fn chosen(&self, key: &str) -> Option<PropertyIcon> {
        self.chosen.get(&normalize_property_key(key)).copied()
    }

    pub fn resolve(
        &self,
        key: &str,
        value: &str,
        date_format: &DateFormat,
    ) -> ResolvedPropertyIcon {
        let automatic = automatic_property_icon(key, value, date_format);
        match self.chosen(key) {
            Some(icon) => ResolvedPropertyIcon {
                icon,
                automatic,
                chosen: true,
            },
            None => ResolvedPropertyIcon {
                icon: automatic,
                automatic,
                chosen: false,
            },
        }
    }

    pub fn len(&self) -> usize {
        self.chosen.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chosen.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auto(key: &str, value: &str) -> PropertyIcon {
        automatic_property_icon(key, value, &DateFormat::default())
    }

    #[test]
    fn pi_2_the_key_names_the_icon_even_with_an_empty_value() {
        assert_eq!(auto("author", "John Steinbeck"), PropertyIcon::Person);
        assert_eq!(auto("Author", ""), PropertyIcon::Person);
        assert_eq!(auto("rating", ""), PropertyIcon::Star);
        assert_eq!(auto("started", ""), PropertyIcon::Calendar);
        assert_eq!(auto("finished", ""), PropertyIcon::Calendar);
        assert_eq!(auto("status", "reading"), PropertyIcon::Status);
        assert_eq!(auto("attendees", "[[Ana]] [[Rina]]"), PropertyIcon::People);
        assert_eq!(auto("tags", "#fiction"), PropertyIcon::Tag);
        assert_eq!(auto("aliases", ""), PropertyIcon::List);
    }

    #[test]
    fn pi_2_spelling_of_the_key_does_not_matter() {
        assert_eq!(auto("Due_Date", ""), PropertyIcon::Calendar);
        assert_eq!(auto("due-date", ""), PropertyIcon::Calendar);
        assert_eq!(auto("  Created   At ", ""), PropertyIcon::Calendar);
        assert_eq!(auto("Recommended by", ""), PropertyIcon::Person);
        assert_eq!(
            normalize_property_key(" Time_spent-Today "),
            "time spent today"
        );
    }

    #[test]
    fn pi_2_an_unknown_key_takes_the_icon_of_its_value() {
        let fmt = DateFormat::default();
        assert_eq!(auto("pages read", "312"), PropertyIcon::Number);
        assert_eq!(auto("progress pct", "45%"), PropertyIcon::Number);
        assert_eq!(
            auto("goodreads", "https://goodreads.com/b/1"),
            PropertyIcon::Link
        );
        assert_eq!(auto("contact me", "ana@example.com"), PropertyIcon::Mail);
        assert_eq!(auto("alarm", "07:30"), PropertyIcon::Clock);
        assert_eq!(auto("reread", "yes"), PropertyIcon::Check);
        assert_eq!(auto("met", "2026-12-05"), PropertyIcon::Calendar);
        let day = fmt.format(chrono::NaiveDate::from_ymd_opt(2026, 12, 5).unwrap());
        assert_eq!(auto("met", &format!("[[{day}]]")), PropertyIcon::Calendar);
        assert_eq!(auto("project", "[[Atlas Launch]]"), PropertyIcon::Page);
        assert_eq!(auto("project", "#atlas"), PropertyIcon::Page);
        assert_eq!(
            auto("series", "[[Dune]] [[Children of Dune]]"),
            PropertyIcon::List
        );
    }

    #[test]
    fn pi_2_anything_else_is_text() {
        assert_eq!(auto("mood", "quiet"), PropertyIcon::Text);
        assert_eq!(auto("mood", ""), PropertyIcon::Text);
        assert_eq!(auto("note", "see [[Ana]] about it"), PropertyIcon::Text);
        assert_eq!(auto("ambiguous", "11/6/26"), PropertyIcon::Text);
    }

    #[test]
    fn pi_5_the_config_page_is_hidden_until_asked_for() {
        assert!(is_hidden_page_title("config/properties"));
        assert!(is_hidden_page_title("  Config/Properties "));
        assert!(!is_hidden_page_title("config"));
        assert!(!is_hidden_page_title("properties"));
        assert!(!is_hidden_page_title("templates/book"));
        assert!(query_reveals_hidden_pages("config/"));
        assert!(query_reveals_hidden_pages("Config/prop"));
        assert!(!query_reveals_hidden_pages("config"));
        assert!(!query_reveals_hidden_pages("prop"));
    }

    #[test]
    fn pi_4_names_are_frozen_and_round_trip() {
        let names: Vec<&str> = PropertyIcon::ALL.iter().map(|i| i.name()).collect();
        assert_eq!(
            names,
            [
                "text",
                "person",
                "people",
                "calendar",
                "clock",
                "status",
                "star",
                "number",
                "link",
                "mail",
                "phone",
                "place",
                "organization",
                "tag",
                "list",
                "page",
                "check",
                "book",
                "bookmark",
                "globe",
                "flag",
            ]
        );
        for &i in PropertyIcon::ALL {
            assert_eq!(PropertyIcon::from_name(i.name()), Some(i));
            assert_eq!(PropertyIcon::from_name(&i.name().to_uppercase()), Some(i));
        }
        assert_eq!(PropertyIcon::from_name(" star "), Some(PropertyIcon::Star));
        assert_eq!(PropertyIcon::from_name("rocket"), None);
    }

    #[test]
    fn pi_3_a_chosen_icon_wins_and_the_first_line_for_a_key_counts() {
        let choices = PropertyIconChoices::from_config_lines([
            "author:: star",
            "Author:: book",
            "mood:: rocket",
            "plain text, not an attribute",
            "due_date:: flag",
        ]);
        assert_eq!(choices.len(), 2);
        let fmt = DateFormat::default();
        let author = choices.resolve("AUTHOR", "John Steinbeck", &fmt);
        assert_eq!(
            author,
            ResolvedPropertyIcon {
                icon: PropertyIcon::Star,
                automatic: PropertyIcon::Person,
                chosen: true,
            }
        );
        assert_eq!(choices.chosen("due date"), Some(PropertyIcon::Flag));
        let mood = choices.resolve("mood", "quiet", &fmt);
        assert!(!mood.chosen, "an unknown icon name falls back to automatic");
        assert_eq!(mood.icon, PropertyIcon::Text);
    }
}
