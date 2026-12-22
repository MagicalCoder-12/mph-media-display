//! Slide engine. Port of `RebuildSlides`, `WrapLinesForAutoFit`, verse
//! navigation and `ShowBibleVerses` from `Form1.cs` / `Form1.Bible.cs`.

use crate::model::{BibleTranslation, BibleVerse};

pub const PLACEHOLDER_SLIDE: &str = "Type song lyrics here";
/// C# uses `Environment.NewLine`, which is CRLF on Windows.
pub const NEWLINE: &str = "\r\n";
pub const AUTO_FIT_MAX_WIDTH: f32 = 1080.0;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SlideDeck {
    pub slides: Vec<String>,
    /// First slide index of each verse.
    pub verse_slide_indexes: Vec<usize>,
}

impl SlideDeck {
    /// Blank lines separate verses. With AutoFit enabled, each complete verse
    /// occupies one slide and the renderer sizes and wraps it to the canvas.
    /// Manual mode may split a verse into pages of at most `max_lines` lines.
    /// `measure` is retained for API compatibility.
    pub fn from_lyrics(
        lyrics: &str,
        max_lines: usize,
        auto_fit: bool,
        _measure: Option<&dyn Fn(&str) -> f32>,
    ) -> Self {
        let max_lines = max_lines.max(1);
        let mut slides = Vec::new();
        let mut verse_slide_indexes = Vec::new();
        let mut verse = Vec::new();
        let mut finish_verse = |lines: &mut Vec<&str>| {
            if lines.is_empty() {
                return;
            }
            verse_slide_indexes.push(slides.len());
            let lines_per_slide = if auto_fit { lines.len() } else { max_lines };
            for page in lines.chunks(lines_per_slide) {
                slides.push(page.join(NEWLINE));
            }
            lines.clear();
        };
        for line in lyrics.lines() {
            let line = line.trim();
            if line.is_empty() {
                finish_verse(&mut verse);
            } else {
                verse.push(line);
            }
        }
        finish_verse(&mut verse);

        if slides.is_empty() {
            slides.push(PLACEHOLDER_SLIDE.to_string());
            verse_slide_indexes.push(0);
        }
        Self {
            slides,
            verse_slide_indexes,
        }
    }

    /// One slide per verse: text, blank line, `Reference (Translation)`.
    pub fn from_bible_verses(bible: &BibleTranslation, verses: &[&BibleVerse]) -> Self {
        let slides: Vec<String> = verses
            .iter()
            .map(|verse| {
                format!(
                    "{}{}{}{} ({})",
                    verse.text,
                    NEWLINE,
                    NEWLINE,
                    verse.reference(),
                    bible.name
                )
            })
            .collect();
        let mut verse_slide_indexes: Vec<usize> = (0..slides.len()).collect();
        if slides.is_empty() {
            verse_slide_indexes.clear();
            return Self {
                slides: vec![PLACEHOLDER_SLIDE.to_string()],
                verse_slide_indexes: vec![0],
            };
        }
        Self {
            slides,
            verse_slide_indexes,
        }
    }

    /// Matches `SlideLabel`: `"{index+1}   {slide}"`.
    pub fn slide_label(&self, index: usize) -> String {
        let text = self.slides.get(index).map(String::as_str).unwrap_or("");
        format!("{}   {}", index + 1, text)
    }

    /// Zero-based verse that owns a slide, using the same map as the 1-9 jumps.
    pub fn verse_index_of(&self, slide: usize) -> Option<usize> {
        if self.verse_slide_indexes.is_empty() {
            return None;
        }
        let mut verse = self.verse_slide_indexes.len() - 1;
        while verse > 0 && self.verse_slide_indexes[verse] > slide {
            verse -= 1;
        }
        Some(verse)
    }

    pub fn verse_count(&self) -> usize {
        self.verse_slide_indexes.len()
    }

    /// How many slides the verse is split across.
    pub fn page_count_of(&self, verse: usize) -> usize {
        if verse >= self.verse_slide_indexes.len() {
            return 0;
        }
        let next = self
            .verse_slide_indexes
            .get(verse + 1)
            .copied()
            .unwrap_or(self.slides.len());
        next.saturating_sub(self.verse_slide_indexes[verse])
    }

    /// Where Ctrl+Page Down lands.
    pub fn next_verse_slide(&self, current_slide: usize) -> usize {
        let Some(verse) = self.verse_index_of(current_slide) else {
            return current_slide;
        };
        if verse + 1 < self.verse_slide_indexes.len() {
            self.verse_slide_indexes[verse + 1]
        } else {
            self.slides.len().saturating_sub(1)
        }
    }

    /// Where Ctrl+Page Up lands.
    pub fn previous_verse_slide(&self, current_slide: usize) -> usize {
        let Some(verse) = self.verse_index_of(current_slide) else {
            return current_slide;
        };
        if self.verse_slide_indexes[verse] < current_slide {
            self.verse_slide_indexes[verse]
        } else if verse > 0 {
            self.verse_slide_indexes[verse - 1]
        } else {
            0
        }
    }

    /// First slide of a one-based verse number (the 1-9 keys).
    pub fn slide_for_verse(&self, verse_number: usize) -> Option<usize> {
        if verse_number == 0 || verse_number > self.verse_slide_indexes.len() {
            return None;
        }
        Some(self.verse_slide_indexes[verse_number - 1])
    }
}

/// Word-wrap lines to `max_width` using the same step-by-step algorithm as
/// `WrapLinesForAutoFit`. Index arithmetic is done on chars, not UTF-16 units.
pub fn wrap_lines(lines: &[String], max_width: f32, measure: &dyn Fn(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    for line in lines {
        let mut remaining: String = line.trim().to_string();
        if remaining.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut width = measure(&remaining);
        while width > max_width {
            let chars: Vec<char> = remaining.chars().collect();
            if chars.is_empty() {
                break;
            }
            let proportional = (chars.len() as f32 * max_width / width) as usize;
            let mut take = proportional.clamp(1, chars.len());
            while take > 1 && measure(&chars[..take].iter().collect::<String>()) > max_width {
                take -= 1;
            }
            let search_last = take.min(chars.len().saturating_sub(1));
            let space_at = (0..=search_last).rev().find(|&i| chars[i] == ' ');
            let break_at = match space_at {
                Some(index) if index > 0 => index,
                _ => take,
            };
            let head: String = chars[..break_at].iter().collect();
            out.push(head.trim_end().to_string());
            remaining = chars[break_at..].iter().collect::<String>();
            remaining = remaining.trim_start().to_string();
            if remaining.is_empty() {
                break;
            }
            width = measure(&remaining);
        }
        if !remaining.is_empty() || out.is_empty() {
            out.push(remaining);
        }
    }
    out
}
