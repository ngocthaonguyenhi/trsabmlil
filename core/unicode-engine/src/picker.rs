//! Fast search index and privacy-aware favorites/recents state for the Unicode picker.

use pluriaboard_keyboard_engine::PrivacyMode;

use crate::catalog::{UnicodeCategory, UnicodeCategoryInfo, UnicodeEntry, CATALOG, CATEGORIES};

const MAX_FAVORITES: usize = 64;
const MAX_RECENTS: usize = 32;

/// Owned view of a Unicode symbol returned for favorites, recents, or search results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnicodeItem {
    pub value: String,
    pub display: String,
    pub name: String,
    pub codepoint: u32,
    pub category: UnicodeCategory,
    pub is_favorite: bool,
}

/// Stateful Unicode & Special Character picker with ranked search, favorites, and recents.
#[derive(Debug, Clone, Default)]
pub struct UnicodePicker {
    favorites: Vec<String>,
    recents: Vec<String>,
}

impl UnicodePicker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn categories() -> &'static [UnicodeCategoryInfo] {
        CATEGORIES
    }

    pub fn lookup(value: &str) -> Option<&'static UnicodeEntry> {
        CATALOG.iter().find(|entry| entry.value == value)
    }

    pub fn entries_in_category(&self, category: UnicodeCategory) -> Vec<UnicodeItem> {
        CATALOG
            .iter()
            .filter(|entry| entry.category == category)
            .map(|entry| self.to_item(entry))
            .collect()
    }

    /// Search catalog entries by symbol, Unicode hex codepoint (`U+20AB` or `20ab`),
    /// name, or keywords. Results are deterministically ranked by relevance.
    pub fn search(&self, query: &str, limit: usize) -> Vec<UnicodeItem> {
        let trimmed = query.trim();
        if trimmed.is_empty() || limit == 0 {
            return Vec::new();
        }

        let lower = trimmed.to_ascii_lowercase();
        let hex_query = parse_hex_codepoint(&lower);

        let mut scored: Vec<(u8, usize, &'static UnicodeEntry)> = CATALOG
            .iter()
            .enumerate()
            .filter_map(|(idx, entry)| {
                score_entry(entry, trimmed, &lower, hex_query).map(|score| (score, idx, entry))
            })
            .collect();

        scored.sort_unstable_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        scored
            .into_iter()
            .take(limit)
            .map(|(_, _, entry)| self.to_item(entry))
            .collect()
    }

    /// Toggle whether `value` is pinned in favorites. Returns `true` if now favorited.
    pub fn toggle_favorite(&mut self, value: &str) -> bool {
        if value.is_empty() {
            return false;
        }
        if let Some(pos) = self.favorites.iter().position(|s| s == value) {
            self.favorites.remove(pos);
            false
        } else {
            if self.favorites.len() >= MAX_FAVORITES {
                self.favorites.pop();
            }
            self.favorites.insert(0, value.to_owned());
            true
        }
    }

    pub fn is_favorite(&self, value: &str) -> bool {
        self.favorites.iter().any(|s| s == value)
    }

    pub fn favorites(&self) -> Vec<UnicodeItem> {
        self.favorites
            .iter()
            .map(|value| self.resolve_symbol_item(value))
            .collect()
    }

    pub fn load_favorites(&mut self, symbols: &[String]) {
        self.favorites.clear();
        for sym in symbols.iter().take(MAX_FAVORITES) {
            if !sym.is_empty() && !self.favorites.iter().any(|existing| existing == sym) {
                self.favorites.push(sym.clone());
            }
        }
    }

    pub fn export_favorites(&self) -> Vec<String> {
        self.favorites.clone()
    }

    /// Record a recently inserted symbol. Strictly ignored when `!privacy.allows_learning()`
    /// (Incognito or Password mode).
    pub fn record_recent(&mut self, value: &str, privacy: PrivacyMode) {
        if value.is_empty() || !privacy.allows_learning() {
            return;
        }
        if let Some(pos) = self.recents.iter().position(|s| s == value) {
            self.recents.remove(pos);
        }
        if self.recents.len() >= MAX_RECENTS {
            self.recents.pop();
        }
        self.recents.insert(0, value.to_owned());
    }

    pub fn recents(&self) -> Vec<UnicodeItem> {
        self.recents
            .iter()
            .map(|value| self.resolve_symbol_item(value))
            .collect()
    }

    pub fn clear_recents(&mut self) {
        self.recents.clear();
    }

    fn to_item(&self, entry: &'static UnicodeEntry) -> UnicodeItem {
        UnicodeItem {
            value: entry.value.to_owned(),
            display: entry.display.to_owned(),
            name: entry.name.to_owned(),
            codepoint: entry.codepoint,
            category: entry.category,
            is_favorite: self.is_favorite(entry.value),
        }
    }

    fn resolve_symbol_item(&self, value: &str) -> UnicodeItem {
        if let Some(entry) = Self::lookup(value) {
            self.to_item(entry)
        } else {
            let cp = value.chars().next().map_or(0, u32::from);
            UnicodeItem {
                value: value.to_owned(),
                display: value.to_owned(),
                name: format!("U+{cp:04X}"),
                codepoint: cp,
                category: UnicodeCategory::PunctuationAndSymbols,
                is_favorite: self.is_favorite(value),
            }
        }
    }
}

fn parse_hex_codepoint(lower: &str) -> Option<u32> {
    let hex = lower
        .strip_prefix("u+")
        .or_else(|| lower.strip_prefix("0x"))
        .unwrap_or(lower);
    if (2..=6).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        None
    }
}

fn score_entry(
    entry: &'static UnicodeEntry,
    raw_query: &str,
    lower_query: &str,
    hex_query: Option<u32>,
) -> Option<u8> {
    if entry.value == raw_query || entry.display == raw_query {
        return Some(100);
    }
    if let Some(cp) = hex_query {
        if entry.codepoint == cp {
            return Some(95);
        }
    }

    let name_lower = entry.name.to_ascii_lowercase();
    if name_lower == lower_query {
        return Some(90);
    }
    if name_lower.starts_with(lower_query) {
        return Some(80);
    }
    if entry
        .keywords
        .split_ascii_whitespace()
        .any(|kw| kw == lower_query)
    {
        return Some(75);
    }
    if entry
        .keywords
        .split_ascii_whitespace()
        .any(|kw| kw.starts_with(lower_query))
    {
        return Some(65);
    }
    if name_lower.contains(lower_query) {
        return Some(50);
    }
    if entry.keywords.contains(lower_query) {
        return Some(40);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_finds_vietnamese_dong_by_keyword_and_unicode_codepoint() {
        let picker = UnicodePicker::new();

        let by_keyword = picker.search("vnd", 5);
        assert_eq!(by_keyword.first().map(|i| i.value.as_str()), Some("₫"));

        let by_hex = picker.search("U+20AB", 5);
        assert_eq!(by_hex.first().map(|i| i.value.as_str()), Some("₫"));
        assert_eq!(by_hex[0].codepoint, 0x20AB);
    }

    #[test]
    fn combining_marks_expose_dotted_circle_display_and_raw_insert_value() {
        let picker = UnicodePicker::new();
        let marks = picker.entries_in_category(UnicodeCategory::CombiningMarks);
        let acute = marks
            .iter()
            .find(|item| item.codepoint == 0x0301)
            .expect("combining acute must exist");
        assert_eq!(acute.value, "\u{0301}");
        assert_eq!(acute.display, "◌\u{0301}");
    }

    #[test]
    fn recents_strictly_respect_privacy_mode() {
        let mut picker = UnicodePicker::new();
        picker.record_recent("₫", PrivacyMode::Incognito);
        picker.record_recent("∑", PrivacyMode::Password);
        assert_eq!(picker.recents(), Vec::new());

        picker.record_recent("₫", PrivacyMode::Standard);
        picker.record_recent("→", PrivacyMode::Standard);
        let recents: Vec<String> = picker.recents().into_iter().map(|i| i.value).collect();
        assert_eq!(recents, vec!["→", "₫"]);
    }

    #[test]
    fn favorites_toggle_and_roundtrip_export() {
        let mut picker = UnicodePicker::new();
        assert!(picker.toggle_favorite("₫"));
        assert!(picker.toggle_favorite("∞"));
        assert_eq!(picker.export_favorites(), vec!["∞", "₫"]);

        let entries = picker.entries_in_category(UnicodeCategory::Currency);
        let dong = entries.iter().find(|e| e.value == "₫").unwrap();
        assert!(dong.is_favorite);

        assert!(!picker.toggle_favorite("₫"));
        assert_eq!(picker.export_favorites(), vec!["∞"]);
    }
}
