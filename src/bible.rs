//! Bible reference parsing and navigation helpers.
//!
//! Ports `GoToReference` and `TryLoadAgendaBibleReference` without the
//! `int.Parse` crash: every malformed input returns `None`.

use crate::model::{BibleTranslation, BibleVerse};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BibleReference {
    pub book: String,
    pub chapter: i32,
    pub start: i32,
    pub end: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAgendaReference {
    pub bible_index: usize,
    pub reference: BibleReference,
    pub reference_text: String,
    pub translation_name: Option<String>,
}

fn parse_number(raw: &str) -> Option<i32> {
    let raw = raw.trim();
    if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse::<i32>().ok()
}

/// Parses `John 3:16` or `Psalm 23:1-6`.
///
/// Equivalent to the C# regex
/// `^(?<book>.+?)\s+(?<chapter>\d+)\s*:\s*(?<start>\d+)(?:\s*-\s*(?<end>\d+))?$`
/// but never panics and rejects overflow.
pub fn parse_reference(input: &str) -> Option<BibleReference> {
    let input = input.trim();
    let (left, right) = input.rsplit_once(':')?;

    let right = right.trim();
    let (start_raw, end_raw) = match right.find('-') {
        Some(pos) => {
            let end_part = &right[pos + 1..];
            if end_part.contains('-') {
                return None;
            }
            (right[..pos].trim(), Some(end_part.trim()))
        }
        None => (right, None),
    };
    let start = parse_number(start_raw)?;
    let end = match end_raw {
        Some(raw) => parse_number(raw)?.max(start),
        None => start,
    };

    let left = left.trim_end();
    let chapter_start = left
        .char_indices()
        .rev()
        .find(|(_, c)| !c.is_ascii_digit())
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(0);
    if chapter_start == left.len() {
        return None;
    }
    let chapter = parse_number(&left[chapter_start..])?;
    let before = &left[..chapter_start];
    if !before.chars().last().is_some_and(char::is_whitespace) {
        return None;
    }
    let book = before.trim();
    if book.is_empty() {
        return None;
    }
    Some(BibleReference {
        book: book.to_string(),
        chapter,
        start,
        end,
    })
}

/// Splits `"Genesis 9:1-10 (Telugu_Bible_BSI)"` into the reference text and the
/// optional translation name. Equivalent to the C# regex
/// `^(?<reference>.+?)\s+\((?<translation>[^()]*)\)$`.
pub fn parse_agenda_title(title: &str) -> (String, Option<String>) {
    let title = title.trim();
    if let Some(inner) = title.strip_suffix(')') {
        // Find the last '(' whose inside has no other parentheses.
        if let Some(pos) = inner.rfind('(') {
            let before = &inner[..pos];
            let inside = &inner[pos + 1..];
            if !inside.contains('(')
                && !inside.contains(')')
                && before.chars().last().is_some_and(char::is_whitespace)
            {
                let reference = before.trim();
                if !reference.is_empty() {
                    return (reference.to_string(), Some(inside.trim().to_string()));
                }
            }
        }
    }
    (title.to_string(), None)
}

fn normalize_book_name(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_lowercase()
}

/// Canonical book order used by the C# navigator.
const CANONICAL_BOOK_ORDER: &[&str] = &[
    "Genesis",
    "Exodus",
    "Leviticus",
    "Numbers",
    "Deuteronomy",
    "Joshua",
    "Judges",
    "Ruth",
    "1 Samuel",
    "2 Samuel",
    "1 Kings",
    "2 Kings",
    "1 Chronicles",
    "2 Chronicles",
    "Ezra",
    "Nehemiah",
    "Esther",
    "Job",
    "Psalm",
    "Proverbs",
    "Ecclesiastes",
    "Song of Solomon",
    "Isaiah",
    "Jeremiah",
    "Lamentations",
    "Ezekiel",
    "Daniel",
    "Hosea",
    "Joel",
    "Amos",
    "Obadiah",
    "Jonah",
    "Micah",
    "Nahum",
    "Habakkuk",
    "Zephaniah",
    "Haggai",
    "Zechariah",
    "Malachi",
    "Matthew",
    "Mark",
    "Luke",
    "John",
    "Acts",
    "Romans",
    "1 Corinthians",
    "2 Corinthians",
    "Galatians",
    "Ephesians",
    "Philippians",
    "Colossians",
    "1 Thessalonians",
    "2 Thessalonians",
    "1 Timothy",
    "2 Timothy",
    "Titus",
    "Philemon",
    "Hebrews",
    "James",
    "1 Peter",
    "2 Peter",
    "1 John",
    "2 John",
    "3 John",
    "Jude",
    "Revelation",
];

/// Book names of `bible` in canonical order, then unknown books alphabetically.
/// Spelling comes from the translation.
pub fn book_names(bible: &BibleTranslation) -> Vec<String> {
    let mut available: Vec<&str> = Vec::new();
    for verse in &bible.verses {
        if !available
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&verse.book))
        {
            available.push(&verse.book);
        }
    }
    let mut ordered: Vec<String> = CANONICAL_BOOK_ORDER
        .iter()
        .filter_map(|name| {
            available
                .iter()
                .find(|book| book.eq_ignore_ascii_case(name))
                .map(|book| (*book).to_string())
        })
        .collect();
    let extras: Vec<String> = available
        .iter()
        .filter(|book| {
            !CANONICAL_BOOK_ORDER
                .iter()
                .any(|name| name.eq_ignore_ascii_case(book))
        })
        .map(|book| (*book).to_string())
        .collect();
    // Preserve the translation's verse order for localized book names.
    ordered.extend(extras);
    ordered
}

/// Chapter numbers of `book` in `bible`, in order and without repeats.
pub fn chapter_numbers(bible: &BibleTranslation, book: &str) -> Vec<i32> {
    let mut numbers: Vec<i32> = bible
        .verses
        .iter()
        .filter(|verse| verse.book.eq_ignore_ascii_case(book))
        .map(|verse| verse.chapter)
        .collect();
    numbers.sort_unstable();
    numbers.dedup();
    numbers
}

/// Case- and whitespace-insensitive book lookup, returning the spelling used
/// by the translation.
pub fn find_book<'a>(bible: &'a BibleTranslation, input: &str) -> Option<&'a str> {
    let wanted = normalize_book_name(input);
    // Bible verses are grouped by book, so consecutive verses share a name.
    // Compare the raw name first and normalize only when the name changes;
    // this removes one allocation per verse from the 31k-verse lookup.
    let mut previous: Option<&str> = None;
    for verse in &bible.verses {
        let book = verse.book.as_str();
        if previous == Some(book) {
            continue;
        }
        previous = Some(book);
        if normalize_book_name(book) == wanted {
            return Some(book);
        }
    }
    None
}

/// Verses of `bible` that fall inside `reference`, in verse order.
pub fn verses_in_reference<'a>(
    bible: &'a BibleTranslation,
    reference: &BibleReference,
) -> Vec<&'a BibleVerse> {
    let Some(book) = find_book(bible, &reference.book) else {
        return Vec::new();
    };
    let mut verses: Vec<&BibleVerse> = bible
        .verses
        .iter()
        .filter(|v| {
            v.book.eq_ignore_ascii_case(book)
                && v.chapter == reference.chapter
                && v.verse >= reference.start
                && v.verse <= reference.end
        })
        .collect();
    verses.sort_by_key(|v| v.verse);
    verses
}

/// Resolves a Bible agenda title to a translation. Search order mirrors C#:
/// matching translation name first, then the current translation, then others.
pub fn resolve_agenda_reference<'a>(
    bibles: &'a [BibleTranslation],
    title: &str,
    current_bible_id: Option<&str>,
) -> Option<ResolvedAgendaReference> {
    let (reference_text, translation_name) = parse_agenda_title(title);
    let reference = parse_reference(&reference_text)?;

    let mut order: Vec<usize> = (0..bibles.len()).collect();
    order.sort_by_key(|&i| {
        let b = &bibles[i];
        if translation_name
            .as_deref()
            .is_some_and(|name| b.name.eq_ignore_ascii_case(name))
        {
            0
        } else if current_bible_id.is_some_and(|id| id.eq_ignore_ascii_case(&b.id)) {
            1
        } else {
            2
        }
    });

    for index in order {
        let bible = &bibles[index];
        if !verses_in_reference(bible, &reference).is_empty() {
            return Some(ResolvedAgendaReference {
                bible_index: index,
                reference,
                reference_text,
                translation_name,
            });
        }
    }
    None
}
