//! Core text buffer, host capability, and editing command value types.

use crate::grapheme::{grapheme_count, span_metrics};

/// Default upper bound on cached surrounding graphemes kept in RAM per side of the cursor.
pub const DEFAULT_MAX_SURROUNDING_GRAPHEMES: usize = 256;

/// Exact measurements of a text span in every unit required by mobile hosts.
///
/// - Android `InputConnection.deleteSurroundingText` counts `utf16_units`.
/// - iOS `UITextDocumentProxy.deleteBackward` deletes `graphemes`.
/// - Rust buffers and UTF-8 consumers use `utf8_bytes` or `graphemes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SpanMetrics {
    pub graphemes: usize,
    pub utf16_units: usize,
    pub utf8_bytes: usize,
}

impl SpanMetrics {
    pub const ZERO: Self = Self {
        graphemes: 0,
        utf16_units: 0,
        utf8_bytes: 0,
    };

    pub fn of(text: &str) -> Self {
        span_metrics(text)
    }

    pub const fn is_empty(self) -> bool {
        self.graphemes == 0 && self.utf16_units == 0 && self.utf8_bytes == 0
    }
}

/// Capabilities declared by the native host editor on focus-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostCapabilities {
    /// `true` on Android (`InputConnection.setComposingText`) and `HarmonyOS`;
    /// `false` on iOS (`UITextDocumentProxy` lacks a third-party marked-text API).
    pub supports_composing_span: bool,
    /// Upper bound of cached surrounding graphemes retained in RAM on each side of the cursor.
    pub max_surrounding_graphemes: usize,
}

impl HostCapabilities {
    pub const fn android() -> Self {
        Self {
            supports_composing_span: true,
            max_surrounding_graphemes: DEFAULT_MAX_SURROUNDING_GRAPHEMES,
        }
    }

    pub const fn ios() -> Self {
        Self {
            supports_composing_span: false,
            max_surrounding_graphemes: DEFAULT_MAX_SURROUNDING_GRAPHEMES,
        }
    }

    pub const fn harmonyos() -> Self {
        Self {
            supports_composing_span: true,
            max_surrounding_graphemes: DEFAULT_MAX_SURROUNDING_GRAPHEMES,
        }
    }
}

impl Default for HostCapabilities {
    fn default() -> Self {
        Self::android()
    }
}

/// Synchronized text window around the host cursor (never the full host document).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SurroundingSnapshot {
    pub before_cursor: String,
    pub selected: String,
    pub after_cursor: String,
}

impl SurroundingSnapshot {
    pub fn new(
        before_cursor: impl Into<String>,
        selected: impl Into<String>,
        after_cursor: impl Into<String>,
    ) -> Self {
        Self {
            before_cursor: before_cursor.into(),
            selected: selected.into(),
            after_cursor: after_cursor.into(),
        }
    }
}

/// Active uncommitted composition state (e.g., Telex/VNI syllable, Pinyin clause, Hangul block).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Preedit {
    /// Rendered composing text (NFC-normalized by `TextBuffer`).
    pub text: String,
    /// Cursor position inside `text`, measured in extended grapheme clusters (`0..=grapheme_len`).
    pub cursor_grapheme: usize,
    /// Optional active segment range `(start, end)` in graphemes (for multi-clause CJK IMEs).
    pub active_segment: Option<(usize, usize)>,
}

impl Preedit {
    /// Construct a preedit with the cursor placed at the end of `text`.
    pub fn at_end(text: impl Into<String>) -> Self {
        let text = text.into();
        let cursor_grapheme = grapheme_count(&text);
        Self {
            text,
            cursor_grapheme,
            active_segment: None,
        }
    }

    /// Construct a preedit with an explicit grapheme cursor position.
    pub fn with_cursor(text: impl Into<String>, cursor_grapheme: usize) -> Self {
        let text = text.into();
        let clamped = cursor_grapheme.min(grapheme_count(&text));
        Self {
            text,
            cursor_grapheme: clamped,
            active_segment: None,
        }
    }
}

/// Semantic OS editor action bound to the Return / Enter key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorAction {
    #[default]
    Newline,
    Done,
    Go,
    Search,
    Send,
    Next,
    Previous,
}

/// Host-executable text mutation commands emitted in order inside a single batched effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextOp {
    /// Commit finalized text at the cursor (replaces active composing span on hosts that support it).
    CommitText {
        text: String,
        /// Cursor offset relative to end of committed text in extended grapheme clusters (usually 0).
        relative_cursor_graphemes: i32,
    },
    /// Update the OS-underlined composing span (only emitted when `supports_composing_span == true`).
    SetComposingText {
        text: String,
        cursor_grapheme: usize,
        cursor_utf16: usize,
    },
    /// Finalize the active composing span in place without altering its text.
    FinishComposing,
    /// Delete exact known spans immediately before and/or after the cursor.
    DeleteSurrounding {
        before: SpanMetrics,
        after: SpanMetrics,
    },
    /// Fallback when local `before_cursor` is empty or selection must be deleted by the host.
    SendDeleteKey,
    /// Move cursor by signed extended grapheme clusters (spacebar glide / arrow keys).
    MoveCursorGraphemes {
        delta_graphemes: i32,
        delta_utf16: i32,
    },
    /// Trigger an OS editor action (Enter / Search / Send / Go / Done).
    PerformEditorAction(EditorAction),
}
