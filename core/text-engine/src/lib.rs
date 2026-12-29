//! Pluriaboard Text Engine.
//!
//! Provides UAX #29 extended-grapheme-cluster editing primitives, NFC normalization,
//! bounded surrounding-text synchronization, and host-adapted preedit diffing
//! for Android, iOS, and `HarmonyOS`.

pub mod buffer;
pub mod grapheme;
pub mod types;

pub use buffer::{GraphemeTextBuffer, TextBuffer};
pub use grapheme::{
    common_grapheme_prefix_bytes, delete_word_backward_grapheme_count, grapheme_byte_offset,
    grapheme_count, head_graphemes, is_whitespace_grapheme, is_word_grapheme, normalize_nfc,
    span_metrics, split_head_graphemes, split_tail_graphemes, tail_graphemes,
    trailing_word_graphemes, utf16_offset_at_grapheme,
};
pub use types::{
    EditorAction, HostCapabilities, Preedit, SpanMetrics, SurroundingSnapshot, TextOp,
    DEFAULT_MAX_SURROUNDING_GRAPHEMES,
};
