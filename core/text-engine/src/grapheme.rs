//! Pure UAX #29 extended grapheme cluster utilities and NFC normalization.
//!
//! All text slicing, cursor offsets, and deletion measurements in Pluriaboard
//! pass through this module so raw UTF-8 byte indices or UTF-16 surrogate halves
//! are never split.

use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

use crate::types::SpanMetrics;

/// Count extended grapheme clusters in `text` (UAX #29).
pub fn grapheme_count(text: &str) -> usize {
    text.graphemes(true).count()
}

/// Measure `text` in extended grapheme clusters, UTF-16 code units, and UTF-8 bytes.
pub fn span_metrics(text: &str) -> SpanMetrics {
    SpanMetrics {
        graphemes: text.graphemes(true).count(),
        utf16_units: text.encode_utf16().count(),
        utf8_bytes: text.len(),
    }
}

/// Normalize `text` into Unicode Normalization Form C (NFC).
///
/// Committed IME output defaults to NFC so composed Vietnamese, Latin, and
/// Hangul characters render and match consistently across Android, iOS, and `HarmonyOS`.
pub fn normalize_nfc(text: &str) -> String {
    text.nfc().collect()
}

/// Return the UTF-8 byte offset of the `grapheme_idx`-th extended grapheme cluster.
/// Clamps to `text.len()` if `grapheme_idx` exceeds the grapheme count.
pub fn grapheme_byte_offset(text: &str, grapheme_idx: usize) -> usize {
    if grapheme_idx == 0 {
        return 0;
    }
    text.grapheme_indices(true)
        .nth(grapheme_idx)
        .map_or(text.len(), |(idx, _)| idx)
}

/// Return the UTF-16 code unit offset corresponding to `grapheme_idx` in `text`.
/// Clamps to the full UTF-16 length if `grapheme_idx` exceeds the grapheme count.
pub fn utf16_offset_at_grapheme(text: &str, grapheme_idx: usize) -> usize {
    let byte_offset = grapheme_byte_offset(text, grapheme_idx);
    text[..byte_offset].encode_utf16().count()
}

/// Split `text` into `(prefix, suffix)` where `suffix` holds up to `count` trailing
/// extended grapheme clusters.
pub fn split_tail_graphemes(text: &str, count: usize) -> (&str, &str) {
    if count == 0 || text.is_empty() {
        return (text, "");
    }
    let split_byte = text
        .grapheme_indices(true)
        .rev()
        .take(count)
        .last()
        .map_or(text.len(), |(idx, _)| idx);
    text.split_at(split_byte)
}

/// Split `text` into `(prefix, remainder)` where `prefix` holds up to `count` leading
/// extended grapheme clusters.
pub fn split_head_graphemes(text: &str, count: usize) -> (&str, &str) {
    if count == 0 || text.is_empty() {
        return ("", text);
    }
    let split_byte = grapheme_byte_offset(text, count);
    text.split_at(split_byte)
}

/// Return a slice containing up to the last `count` extended grapheme clusters of `text`.
pub fn tail_graphemes(text: &str, count: usize) -> &str {
    split_tail_graphemes(text, count).1
}

/// Return a slice containing up to the first `count` extended grapheme clusters of `text`.
pub fn head_graphemes(text: &str, count: usize) -> &str {
    split_head_graphemes(text, count).0
}

/// Return the UTF-8 byte length of the longest identical extended-grapheme-cluster prefix
/// shared by `a` and `b`.
///
/// Comparing whole extended grapheme clusters guarantees that:
/// - ZWJ emoji sequences (`👨‍👩‍👧‍👦` vs `👨‍👩‍👧`) are never split mid-sequence.
/// - Decomposed combining sequences (`e\u{0302}` vs `e\u{0302}\u{0301}`) are never split
///   between base and combining mark.
/// - Exact-slice equality ensures NFD host text is cleanly replaced with NFC output so
///   stored UTF-16 metrics always match the host document.
pub fn common_grapheme_prefix_bytes(a: &str, b: &str) -> usize {
    let mut byte_len = 0;
    for (ga, gb) in a.graphemes(true).zip(b.graphemes(true)) {
        if ga == gb {
            byte_len += ga.len();
        } else {
            break;
        }
    }
    byte_len
}

/// Returns true if an extended grapheme cluster belongs to a word token
/// (alphanumeric base scalar or underscore, preserving any attached combining marks).
pub fn is_word_grapheme(grapheme: &str) -> bool {
    grapheme
        .chars()
        .next()
        .is_some_and(|c| c.is_alphanumeric() || c == '_')
}

/// Returns true if an extended grapheme cluster is whitespace.
pub fn is_whitespace_grapheme(grapheme: &str) -> bool {
    grapheme.chars().next().is_some_and(char::is_whitespace)
}

/// Extract the contiguous trailing word before the cursor as `(word_slice, grapheme_count)`.
///
/// Stops at whitespace, punctuation, and emoji boundaries while keeping combining marks
/// (e.g., NFD Vietnamese vowels or Devanagari/Khmer clusters) attached to their base letters.
/// Returns `("", 0)` if `text` is empty or does not end with a word grapheme.
pub fn trailing_word_graphemes(text: &str) -> (&str, usize) {
    let mut count = 0;
    let mut start_byte = text.len();

    for (idx, g) in text.grapheme_indices(true).rev() {
        if is_word_grapheme(g) {
            start_byte = idx;
            count += 1;
        } else {
            break;
        }
    }

    (&text[start_byte..], count)
}

/// Count how many extended grapheme clusters should be removed by a backward word deletion
/// (e.g., swipe-left on Backspace): absorbs trailing whitespace, then deletes one contiguous
/// run of word graphemes or non-word non-whitespace graphemes.
pub fn delete_word_backward_grapheme_count(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }

    let mut iter = text.graphemes(true).rev().peekable();
    let mut count = 0;

    while let Some(&g) = iter.peek() {
        if is_whitespace_grapheme(g) {
            count += 1;
            iter.next();
        } else {
            break;
        }
    }

    let Some(&first_non_ws) = iter.peek() else {
        return count;
    };

    if is_word_grapheme(first_non_ws) {
        while let Some(&g) = iter.peek() {
            if is_word_grapheme(g) {
                count += 1;
                iter.next();
            } else {
                break;
            }
        }
    } else {
        // Delete a single punctuation / emoji cluster when cursor is after non-word symbols.
        count += 1;
    }

    count
}
