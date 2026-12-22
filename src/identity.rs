//! Song identity: the single source of truth for "is this the same song?".
//! Port of `ChurchProjector/SongIdentity.cs` (NFKC, case, spacing and
//! punctuation ignored; combining marks kept).

use unicode_general_category::{get_general_category, GeneralCategory};
use unicode_normalization::UnicodeNormalization;

pub const MIN_LYRICS_MATCH_LEN: usize = 60;

fn is_combining_mark(c: char) -> bool {
    matches!(
        get_general_category(c),
        GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark
    )
}

pub fn normalize_title(title: &str) -> String {
    if title.trim().is_empty() {
        return String::new();
    }
    let lowered: String = title.nfkc().collect::<String>().to_lowercase();
    let mut out = String::with_capacity(lowered.len());
    let mut last_was_separator = false;
    for c in lowered.chars() {
        if c.is_alphanumeric() || is_combining_mark(c) {
            out.push(c);
            last_was_separator = false;
        } else if !last_was_separator {
            out.push(' ');
            last_was_separator = true;
        }
    }
    out.trim().to_string()
}

pub fn normalize_lyrics(lyrics: &str) -> String {
    if lyrics.trim().is_empty() {
        return String::new();
    }
    let lowered: String = lyrics.nfkc().collect::<String>().to_lowercase();
    lowered
        .chars()
        .filter(|&c| c.is_alphanumeric() || is_combining_mark(c))
        .collect()
}

pub fn titles_match(a: &str, b: &str) -> bool {
    let a = normalize_title(a);
    !a.is_empty() && a == normalize_title(b)
}

pub fn lyrics_match(a: &str, b: &str) -> bool {
    let a = normalize_lyrics(a);
    if a.chars().count() < MIN_LYRICS_MATCH_LEN {
        return false;
    }
    a == normalize_lyrics(b)
}

pub fn is_same_song(title_a: &str, lyrics_a: &str, title_b: &str, lyrics_b: &str) -> bool {
    titles_match(title_a, title_b) || lyrics_match(lyrics_a, lyrics_b)
}
