//! Grapheme-safe `TextBuffer` trait and `GraphemeTextBuffer` implementation.

use crate::grapheme::{
    common_grapheme_prefix_bytes, delete_word_backward_grapheme_count, grapheme_byte_offset,
    grapheme_count, head_graphemes, normalize_nfc, span_metrics, split_head_graphemes,
    split_tail_graphemes, tail_graphemes, utf16_offset_at_grapheme,
};
use crate::types::{
    HostCapabilities, Preedit, SpanMetrics, SurroundingSnapshot, TextOp,
    DEFAULT_MAX_SURROUNDING_GRAPHEMES,
};

/// Grapheme-safe composition and surrounding-text buffer contract.
pub trait TextBuffer: Send {
    /// Snap local window to host truth (focus-in or external cursor movement) and clear stale preedit.
    fn sync_from_host(&mut self, snapshot: SurroundingSnapshot, max_graphemes: usize);

    fn text_before_cursor(&self) -> &str;
    fn text_after_cursor(&self) -> &str;
    fn selected_text(&self) -> &str;
    fn preedit(&self) -> Option<&Preedit>;

    /// Total extended grapheme clusters in `before_cursor`.
    fn grapheme_len_before_cursor(&self) -> usize;

    /// Slice of up to the last `n` extended grapheme clusters before the cursor.
    fn tail_graphemes(&self, n: usize) -> &str;

    /// Start or update active preedit. Emits `SetComposingText` when `caps.supports_composing_span`
    /// is true, or a minimal common-grapheme-prefix `DeleteSurrounding + CommitText` diff on iOS.
    fn set_preedit(&mut self, preedit: Preedit, caps: HostCapabilities) -> Vec<TextOp>;

    /// Cancel active preedit without committing it.
    fn clear_preedit(&mut self, caps: HostCapabilities) -> Vec<TextOp>;

    /// Pull `delete_before_graphemes` committed extended grapheme clusters immediately before the
    /// cursor back into an active composing span (`preedit`).
    ///
    /// Designed for Vietnamese Telex/VNI word backtracking and retroactive tone-mark re-placement
    /// without splitting grapheme clusters or NFD combining sequences.
    fn recompose_backward(
        &mut self,
        delete_before_graphemes: usize,
        preedit: Preedit,
        caps: HostCapabilities,
    ) -> Vec<TextOp>;

    /// Commit NFC-normalized text (replacing any active preedit or selection) and update local window.
    fn commit_text(&mut self, text: &str, caps: HostCapabilities) -> Vec<TextOp>;

    /// Finalize active preedit in place into committed text.
    fn finish_preedit(&mut self, caps: HostCapabilities) -> Vec<TextOp>;

    /// Delete active selection if non-empty; otherwise delete up to `count` extended grapheme
    /// clusters before the cursor (falling back to `SendDeleteKey` when the local window is empty).
    fn delete_backward_graphemes(&mut self, count: usize) -> Vec<TextOp>;

    /// Delete one word (or trailing whitespace + word) before the cursor on grapheme boundaries.
    fn delete_word_backward(&mut self) -> Vec<TextOp>;

    /// Delete up to `count` extended grapheme clusters after the cursor.
    fn delete_forward_graphemes(&mut self, count: usize) -> Vec<TextOp>;

    /// Move cursor left (`delta < 0`) or right (`delta > 0`) by extended grapheme clusters
    /// within the synchronized surrounding window.
    fn move_cursor_graphemes(&mut self, delta: i32) -> Option<TextOp>;

    /// Clear all text and preedit state (mandatory on focus-out or password fields).
    fn clear_all(&mut self);
}

/// Default production `TextBuffer` bounded to a sliding grapheme window around the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphemeTextBuffer {
    before_cursor: String,
    selected: String,
    after_cursor: String,
    preedit: Option<Preedit>,
    max_surrounding_graphemes: usize,
}

impl Default for GraphemeTextBuffer {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_SURROUNDING_GRAPHEMES)
    }
}

impl GraphemeTextBuffer {
    pub fn new(max_surrounding_graphemes: usize) -> Self {
        Self {
            before_cursor: String::new(),
            selected: String::new(),
            after_cursor: String::new(),
            preedit: None,
            max_surrounding_graphemes: max_surrounding_graphemes.max(1),
        }
    }

    fn normalize_preedit(preedit: &Preedit) -> Preedit {
        let text = normalize_nfc(&preedit.text);
        let len = grapheme_count(&text);
        let cursor_grapheme = preedit.cursor_grapheme.min(len);
        let active_segment = preedit.active_segment.and_then(|(start, end)| {
            let s = start.min(len);
            let e = end.min(len);
            (s <= e).then_some((s, e))
        });
        Preedit {
            text,
            cursor_grapheme,
            active_segment,
        }
    }

    fn truncate_window(&mut self) {
        let max = self.max_surrounding_graphemes;
        if grapheme_count(&self.before_cursor) > max {
            let keep = tail_graphemes(&self.before_cursor, max).to_owned();
            self.before_cursor = keep;
        }
        if grapheme_count(&self.after_cursor) > max {
            let keep = head_graphemes(&self.after_cursor, max).to_owned();
            self.after_cursor = keep;
        }
    }

    /// Compute the minimal grapheme-safe diff to transition text on hosts without a composing
    /// span API (iOS `UITextDocumentProxy`).
    fn diff_host_text_without_composing(
        old_text: &str,
        old_cursor_grapheme: usize,
        new_text: &str,
        new_cursor_grapheme: usize,
    ) -> Vec<TextOp> {
        let mut ops = Vec::new();
        let old_len = grapheme_count(old_text);
        let new_len = grapheme_count(new_text);

        // 1. Move cursor to end of old span if it was inside the span.
        if old_cursor_grapheme < old_len {
            let tail = &old_text[grapheme_byte_offset(old_text, old_cursor_grapheme)..];
            let m = span_metrics(tail);
            if !m.is_empty() {
                ops.push(TextOp::MoveCursorGraphemes {
                    delta_graphemes: saturating_usize_to_i32(m.graphemes),
                    delta_utf16: saturating_usize_to_i32(m.utf16_units),
                });
            }
        }

        // 2. Compute longest exact extended-grapheme-cluster prefix and replace only the differing tail.
        let common_bytes = common_grapheme_prefix_bytes(old_text, new_text);
        let to_delete = &old_text[common_bytes..];
        let to_insert = &new_text[common_bytes..];

        if !to_delete.is_empty() {
            ops.push(TextOp::DeleteSurrounding {
                before: span_metrics(to_delete),
                after: SpanMetrics::ZERO,
            });
        }
        if !to_insert.is_empty() {
            ops.push(TextOp::CommitText {
                text: to_insert.to_owned(),
                relative_cursor_graphemes: 0,
            });
        }

        // 3. Reposition cursor inside new span if needed.
        if new_cursor_grapheme < new_len {
            let tail = &new_text[grapheme_byte_offset(new_text, new_cursor_grapheme)..];
            let m = span_metrics(tail);
            if !m.is_empty() {
                ops.push(TextOp::MoveCursorGraphemes {
                    delta_graphemes: -saturating_usize_to_i32(m.graphemes),
                    delta_utf16: -saturating_usize_to_i32(m.utf16_units),
                });
            }
        }

        ops
    }
}

fn saturating_usize_to_i32(val: usize) -> i32 {
    i32::try_from(val).unwrap_or(i32::MAX)
}

impl TextBuffer for GraphemeTextBuffer {
    fn sync_from_host(&mut self, snapshot: SurroundingSnapshot, max_graphemes: usize) {
        self.max_surrounding_graphemes = max_graphemes.max(1);
        self.before_cursor = snapshot.before_cursor;
        self.selected = snapshot.selected;
        self.after_cursor = snapshot.after_cursor;
        self.preedit = None;
        self.truncate_window();
    }

    fn text_before_cursor(&self) -> &str {
        &self.before_cursor
    }

    fn text_after_cursor(&self) -> &str {
        &self.after_cursor
    }

    fn selected_text(&self) -> &str {
        &self.selected
    }

    fn preedit(&self) -> Option<&Preedit> {
        self.preedit.as_ref()
    }

    fn grapheme_len_before_cursor(&self) -> usize {
        grapheme_count(&self.before_cursor)
    }

    fn tail_graphemes(&self, n: usize) -> &str {
        tail_graphemes(&self.before_cursor, n)
    }

    fn set_preedit(&mut self, preedit: Preedit, caps: HostCapabilities) -> Vec<TextOp> {
        let normalized = Self::normalize_preedit(&preedit);
        if normalized.text.is_empty() {
            return self.clear_preedit(caps);
        }

        self.selected.clear();

        if caps.supports_composing_span {
            let cursor_utf16 =
                utf16_offset_at_grapheme(&normalized.text, normalized.cursor_grapheme);
            let op = TextOp::SetComposingText {
                text: normalized.text.clone(),
                cursor_grapheme: normalized.cursor_grapheme,
                cursor_utf16,
            };
            self.preedit = Some(normalized);
            vec![op]
        } else {
            let (old_text, old_cursor) = self
                .preedit
                .as_ref()
                .map_or(("", 0), |p| (p.text.as_str(), p.cursor_grapheme));
            let ops = Self::diff_host_text_without_composing(
                old_text,
                old_cursor,
                &normalized.text,
                normalized.cursor_grapheme,
            );
            self.preedit = Some(normalized);
            ops
        }
    }

    fn clear_preedit(&mut self, caps: HostCapabilities) -> Vec<TextOp> {
        let Some(old) = self.preedit.take() else {
            return Vec::new();
        };

        if caps.supports_composing_span {
            vec![
                TextOp::SetComposingText {
                    text: String::new(),
                    cursor_grapheme: 0,
                    cursor_utf16: 0,
                },
                TextOp::FinishComposing,
            ]
        } else {
            Self::diff_host_text_without_composing(&old.text, old.cursor_grapheme, "", 0)
        }
    }

    fn recompose_backward(
        &mut self,
        delete_before_graphemes: usize,
        preedit: Preedit,
        caps: HostCapabilities,
    ) -> Vec<TextOp> {
        let mut ops = Vec::new();

        // Ensure any prior active composition is cleared cleanly before absorbing committed graphemes.
        if self.preedit.is_some() {
            ops.extend(self.clear_preedit(caps));
        }
        self.selected.clear();

        let (keep_prefix, absorbed) =
            split_tail_graphemes(&self.before_cursor, delete_before_graphemes);
        let absorbed_owned = absorbed.to_owned();
        let absorbed_metrics = span_metrics(&absorbed_owned);
        let keep_len = keep_prefix.len();
        self.before_cursor.truncate(keep_len);

        let normalized = Self::normalize_preedit(&preedit);

        if caps.supports_composing_span {
            if !absorbed_metrics.is_empty() {
                ops.push(TextOp::DeleteSurrounding {
                    before: absorbed_metrics,
                    after: SpanMetrics::ZERO,
                });
            }
            if !normalized.text.is_empty() {
                let cursor_utf16 =
                    utf16_offset_at_grapheme(&normalized.text, normalized.cursor_grapheme);
                ops.push(TextOp::SetComposingText {
                    text: normalized.text.clone(),
                    cursor_grapheme: normalized.cursor_grapheme,
                    cursor_utf16,
                });
                self.preedit = Some(normalized);
            }
        } else {
            // On hosts without composing spans, diff the exact absorbed slice directly against the
            // new preedit so unchanged leading graphemes stay in place with zero flicker, while
            // NFD/combining clusters that differ from NFC are replaced atomically.
            ops.extend(Self::diff_host_text_without_composing(
                &absorbed_owned,
                absorbed_metrics.graphemes,
                &normalized.text,
                normalized.cursor_grapheme,
            ));
            if !normalized.text.is_empty() {
                self.preedit = Some(normalized);
            }
        }

        ops
    }

    fn commit_text(&mut self, text: &str, caps: HostCapabilities) -> Vec<TextOp> {
        let normalized = normalize_nfc(text);
        let had_selection = !self.selected.is_empty();
        self.selected.clear();
        let old_preedit = self.preedit.take();

        if !normalized.is_empty() {
            self.before_cursor.push_str(&normalized);
            self.truncate_window();
        }

        if caps.supports_composing_span {
            if !normalized.is_empty() || old_preedit.is_some() || had_selection {
                vec![TextOp::CommitText {
                    text: normalized,
                    relative_cursor_graphemes: 0,
                }]
            } else {
                Vec::new()
            }
        } else if let Some(old) = old_preedit {
            let target_cursor = grapheme_count(&normalized);
            Self::diff_host_text_without_composing(
                &old.text,
                old.cursor_grapheme,
                &normalized,
                target_cursor,
            )
        } else if !normalized.is_empty() || had_selection {
            vec![TextOp::CommitText {
                text: normalized,
                relative_cursor_graphemes: 0,
            }]
        } else {
            Vec::new()
        }
    }

    fn finish_preedit(&mut self, caps: HostCapabilities) -> Vec<TextOp> {
        let Some(old) = self.preedit.take() else {
            return Vec::new();
        };

        self.before_cursor.push_str(&old.text);
        self.truncate_window();

        if caps.supports_composing_span {
            vec![TextOp::FinishComposing]
        } else {
            let old_len = grapheme_count(&old.text);
            if old.cursor_grapheme < old_len {
                let tail = &old.text[grapheme_byte_offset(&old.text, old.cursor_grapheme)..];
                let m = span_metrics(tail);
                if !m.is_empty() {
                    return vec![TextOp::MoveCursorGraphemes {
                        delta_graphemes: saturating_usize_to_i32(m.graphemes),
                        delta_utf16: saturating_usize_to_i32(m.utf16_units),
                    }];
                }
            }
            Vec::new()
        }
    }

    fn delete_backward_graphemes(&mut self, count: usize) -> Vec<TextOp> {
        if count == 0 {
            return Vec::new();
        }

        let mut ops = Vec::new();
        let mut remaining = count;

        if !self.selected.is_empty() {
            self.selected.clear();
            ops.push(TextOp::SendDeleteKey);
            remaining -= 1;
            if remaining == 0 {
                return ops;
            }
        }

        if self.before_cursor.is_empty() {
            ops.resize(ops.len() + remaining, TextOp::SendDeleteKey);
            return ops;
        }

        let (keep, removed) = split_tail_graphemes(&self.before_cursor, remaining);
        let metrics = span_metrics(removed);
        let keep_len = keep.len();
        self.before_cursor.truncate(keep_len);

        if !metrics.is_empty() {
            ops.push(TextOp::DeleteSurrounding {
                before: metrics,
                after: SpanMetrics::ZERO,
            });
        }

        ops
    }

    fn delete_word_backward(&mut self) -> Vec<TextOp> {
        if !self.selected.is_empty() {
            return self.delete_backward_graphemes(1);
        }
        let count = delete_word_backward_grapheme_count(&self.before_cursor);
        if count == 0 {
            vec![TextOp::SendDeleteKey]
        } else {
            self.delete_backward_graphemes(count)
        }
    }

    fn delete_forward_graphemes(&mut self, count: usize) -> Vec<TextOp> {
        if count == 0 {
            return Vec::new();
        }

        if !self.selected.is_empty() {
            self.selected.clear();
            return vec![TextOp::SendDeleteKey];
        }

        if self.after_cursor.is_empty() {
            return Vec::new();
        }

        let (removed, remainder) = split_head_graphemes(&self.after_cursor, count);
        let metrics = span_metrics(removed);
        let remainder_owned = remainder.to_owned();
        self.after_cursor = remainder_owned;

        if metrics.is_empty() {
            Vec::new()
        } else {
            vec![TextOp::DeleteSurrounding {
                before: SpanMetrics::ZERO,
                after: metrics,
            }]
        }
    }

    fn move_cursor_graphemes(&mut self, delta: i32) -> Option<TextOp> {
        if delta == 0 {
            return None;
        }

        self.selected.clear();

        if delta < 0 {
            let steps = usize::try_from(delta.unsigned_abs()).unwrap_or(usize::MAX);
            let (keep, moved) = split_tail_graphemes(&self.before_cursor, steps);
            if moved.is_empty() {
                return None;
            }
            let m = span_metrics(moved);
            let moved_owned = moved.to_owned();
            let keep_len = keep.len();
            self.before_cursor.truncate(keep_len);
            self.after_cursor.insert_str(0, &moved_owned);
            self.truncate_window();

            Some(TextOp::MoveCursorGraphemes {
                delta_graphemes: -saturating_usize_to_i32(m.graphemes),
                delta_utf16: -saturating_usize_to_i32(m.utf16_units),
            })
        } else {
            let steps = usize::try_from(delta).unwrap_or(0);
            let (moved, remainder) = split_head_graphemes(&self.after_cursor, steps);
            if moved.is_empty() {
                return None;
            }
            let m = span_metrics(moved);
            let moved_owned = moved.to_owned();
            self.after_cursor = remainder.to_owned();
            self.before_cursor.push_str(&moved_owned);
            self.truncate_window();

            Some(TextOp::MoveCursorGraphemes {
                delta_graphemes: saturating_usize_to_i32(m.graphemes),
                delta_utf16: saturating_usize_to_i32(m.utf16_units),
            })
        }
    }

    fn clear_all(&mut self) {
        self.before_cursor.clear();
        self.selected.clear();
        self.after_cursor.clear();
        self.preedit = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grapheme::trailing_word_graphemes;

    #[test]
    fn delete_zwj_family_emoji_as_single_grapheme_with_exact_utf16_units() {
        let mut buf = GraphemeTextBuffer::default();
        // 👨‍👩‍👧‍👦 = 7 Unicode scalars, 11 UTF-16 code units, 25 UTF-8 bytes, 1 extended grapheme cluster.
        buf.sync_from_host(
            SurroundingSnapshot::new("hi 👨‍👩‍👧‍👦", "", ""),
            256,
        );

        let ops = buf.delete_backward_graphemes(1);
        assert_eq!(buf.text_before_cursor(), "hi ");
        assert_eq!(
            ops,
            vec![TextOp::DeleteSurrounding {
                before: SpanMetrics {
                    graphemes: 1,
                    utf16_units: 11,
                    utf8_bytes: 25,
                },
                after: SpanMetrics::ZERO,
            }]
        );
    }

    #[test]
    fn delete_regional_indicator_flags_and_skin_tone_modifier_intact() {
        let mut buf = GraphemeTextBuffer::default();
        // 🇻🇳 = 2 scalars, 4 UTF-16 units; 👩🏽‍🔬 = 4 scalars, 7 UTF-16 units.
        buf.sync_from_host(SurroundingSnapshot::new("🇻🇳👩🏽‍🔬", "", ""), 256);

        let ops1 = buf.delete_backward_graphemes(1);
        assert_eq!(buf.text_before_cursor(), "🇻🇳");
        assert_eq!(
            ops1,
            vec![TextOp::DeleteSurrounding {
                before: SpanMetrics {
                    graphemes: 1,
                    utf16_units: 7,
                    utf8_bytes: 15,
                },
                after: SpanMetrics::ZERO,
            }]
        );

        let ops2 = buf.delete_backward_graphemes(1);
        assert_eq!(buf.text_before_cursor(), "");
        assert_eq!(
            ops2,
            vec![TextOp::DeleteSurrounding {
                before: SpanMetrics {
                    graphemes: 1,
                    utf16_units: 4,
                    utf8_bytes: 8,
                },
                after: SpanMetrics::ZERO,
            }]
        );
    }

    #[test]
    fn delete_nfd_vietnamese_diacritics_as_atomic_grapheme() {
        let mut buf = GraphemeTextBuffer::default();
        // NFD "tiếng": 'e' + U+0302 (circumflex) + U+0301 (acute) = 1 grapheme, 3 UTF-16 units.
        let nfd_e_circumflex_acute = "e\u{0302}\u{0301}";
        buf.sync_from_host(
            SurroundingSnapshot::new(format!("ti{nfd_e_circumflex_acute}"), "", ""),
            256,
        );
        assert_eq!(buf.grapheme_len_before_cursor(), 3);

        let ops = buf.delete_backward_graphemes(1);
        assert_eq!(buf.text_before_cursor(), "ti");
        assert_eq!(
            ops,
            vec![TextOp::DeleteSurrounding {
                before: SpanMetrics {
                    graphemes: 1,
                    utf16_units: 3,
                    utf8_bytes: 5,
                },
                after: SpanMetrics::ZERO,
            }]
        );
    }

    #[test]
    fn cursor_movement_preserves_rtl_arabic_thai_khmer_and_indic_clusters() {
        let mut buf = GraphemeTextBuffer::default();
        // Arabic with harakat, Thai vowel/tone cluster, Devanagari conjunct, Khmer coeng cluster.
        let sample = "مَرْحَبًا กำ क्षि ខ្ញុំ";
        buf.sync_from_host(SurroundingSnapshot::new(sample, "", ""), 256);

        let total_graphemes = buf.grapheme_len_before_cursor();
        let mut moved_total = 0;

        while let Some(TextOp::MoveCursorGraphemes {
            delta_graphemes, ..
        }) = buf.move_cursor_graphemes(-1)
        {
            assert_eq!(delta_graphemes, -1);
            moved_total += 1;
        }

        assert_eq!(moved_total, total_graphemes);
        assert_eq!(buf.text_before_cursor(), "");
        assert_eq!(buf.text_after_cursor(), sample);

        // Move all the way back right in one step.
        let op = buf
            .move_cursor_graphemes(i32::try_from(total_graphemes).unwrap())
            .expect("should move right");
        assert_eq!(
            op,
            TextOp::MoveCursorGraphemes {
                delta_graphemes: i32::try_from(total_graphemes).unwrap(),
                delta_utf16: i32::try_from(sample.encode_utf16().count()).unwrap(),
            }
        );
        assert_eq!(buf.text_before_cursor(), sample);
        assert_eq!(buf.text_after_cursor(), "");
    }

    #[test]
    fn commit_normalizes_nfd_output_to_nfc() {
        let mut buf = GraphemeTextBuffer::default();
        let ops = buf.commit_text("tie\u{0302}\u{0301}ng", HostCapabilities::android());
        assert_eq!(buf.text_before_cursor(), "tiếng");
        assert_eq!(
            ops,
            vec![TextOp::CommitText {
                text: "tiếng".to_owned(),
                relative_cursor_graphemes: 0,
            }]
        );
    }

    #[test]
    fn preedit_transition_on_android_uses_native_composing_span() {
        let mut buf = GraphemeTextBuffer::default();
        let caps = HostCapabilities::android();

        let ops1 = buf.set_preedit(Preedit::at_end("trương"), caps);
        assert_eq!(
            ops1,
            vec![TextOp::SetComposingText {
                text: "trương".to_owned(),
                cursor_grapheme: 6,
                cursor_utf16: 6,
            }]
        );

        let ops2 = buf.set_preedit(Preedit::at_end("trường"), caps);
        assert_eq!(
            ops2,
            vec![TextOp::SetComposingText {
                text: "trường".to_owned(),
                cursor_grapheme: 6,
                cursor_utf16: 6,
            }]
        );

        let ops3 = buf.commit_text("trường", caps);
        assert_eq!(
            ops3,
            vec![TextOp::CommitText {
                text: "trường".to_owned(),
                relative_cursor_graphemes: 0,
            }]
        );
        assert_eq!(buf.text_before_cursor(), "trường");
        assert!(buf.preedit().is_none());
    }

    #[test]
    fn preedit_transition_on_ios_computes_minimal_grapheme_diff() {
        let mut buf = GraphemeTextBuffer::default();
        let caps = HostCapabilities::ios();

        // Start preedit: "trương"
        let ops1 = buf.set_preedit(Preedit::at_end("trương"), caps);
        assert_eq!(
            ops1,
            vec![TextOp::CommitText {
                text: "trương".to_owned(),
                relative_cursor_graphemes: 0,
            }]
        );

        // Tone update: "trương" -> "trường" shares common grapheme prefix "trư".
        let ops2 = buf.set_preedit(Preedit::at_end("trường"), caps);
        assert_eq!(
            ops2,
            vec![
                TextOp::DeleteSurrounding {
                    before: SpanMetrics::of("ơng"),
                    after: SpanMetrics::ZERO,
                },
                TextOp::CommitText {
                    text: "ờng".to_owned(),
                    relative_cursor_graphemes: 0,
                },
            ]
        );

        // Final commit of identical text on iOS emits zero redundant ops.
        let ops3 = buf.commit_text("trường", caps);
        assert_eq!(ops3, Vec::new());
        assert_eq!(buf.text_before_cursor(), "trường");
        assert!(buf.preedit().is_none());
    }

    #[test]
    fn recompose_backward_handles_nfd_tone_replacement_without_breaking_neighboring_emoji() {
        let mut buf = GraphemeTextBuffer::default();
        // Host synced NFD "hòa" right after a ZWJ emoji.
        let host_text = "👨‍👩‍👧‍👦 ho\u{0300}a";
        buf.sync_from_host(SurroundingSnapshot::new(host_text, "", ""), 256);

        let (word, word_graphemes) = trailing_word_graphemes(buf.text_before_cursor());
        assert_eq!(word, "ho\u{0300}a");
        assert_eq!(word_graphemes, 3);

        // Android: atomically deletes exact 4 UTF-16 units (h + o + combining grave + a) and sets NFC composing "hoàn".
        let ops_android =
            buf.recompose_backward(word_graphemes, Preedit::at_end("hoàn"), HostCapabilities::android());
        assert_eq!(buf.text_before_cursor(), "👨‍👩‍👧‍👦 ");
        assert_eq!(buf.preedit().map(|p| p.text.as_str()), Some("hoàn"));
        assert_eq!(
            ops_android,
            vec![
                TextOp::DeleteSurrounding {
                    before: SpanMetrics {
                        graphemes: 3,
                        utf16_units: 4,
                        utf8_bytes: 5,
                    },
                    after: SpanMetrics::ZERO,
                },
                TextOp::SetComposingText {
                    text: "hoàn".to_owned(),
                    cursor_grapheme: 4,
                    cursor_utf16: 4,
                },
            ]
        );

        // iOS: keeps shared 'h', deletes NFD "o\u{0300}a" (2 graphemes, 3 UTF-16 units), inserts NFC "oàn".
        let mut ios_buf = GraphemeTextBuffer::default();
        ios_buf.sync_from_host(SurroundingSnapshot::new(host_text, "", ""), 256);
        let ops_ios = ios_buf.recompose_backward(
            word_graphemes,
            Preedit::at_end("hoàn"),
            HostCapabilities::ios(),
        );
        assert_eq!(ios_buf.text_before_cursor(), "👨‍👩‍👧‍👦 ");
        assert_eq!(ios_buf.preedit().map(|p| p.text.as_str()), Some("hoàn"));
        assert_eq!(
            ops_ios,
            vec![
                TextOp::DeleteSurrounding {
                    before: SpanMetrics {
                        graphemes: 2,
                        utf16_units: 3,
                        utf8_bytes: 4,
                    },
                    after: SpanMetrics::ZERO,
                },
                TextOp::CommitText {
                    text: "oàn".to_owned(),
                    relative_cursor_graphemes: 0,
                },
            ]
        );
    }

    #[test]
    fn sliding_window_bounds_memory_on_grapheme_boundaries() {
        let mut buf = GraphemeTextBuffer::new(3);
        let caps = HostCapabilities::android();
        buf.commit_text("a🇻🇳👨‍👩‍👧‍👦ế", caps);
        // Should retain strictly the last 3 graphemes without splitting any emoji or diacritic.
        assert_eq!(buf.grapheme_len_before_cursor(), 3);
        assert_eq!(buf.text_before_cursor(), "🇻🇳👨‍👩‍👧‍👦ế");
    }

    #[test]
    fn empty_window_delete_falls_back_to_host_delete_key() {
        let mut buf = GraphemeTextBuffer::default();
        assert_eq!(buf.delete_backward_graphemes(1), vec![TextOp::SendDeleteKey]);
    }

    #[test]
    fn delete_forward_graphemes_respects_zwj_nfd_and_rtl_clusters() {
        let mut buf = GraphemeTextBuffer::default();
        // After cursor: ZWJ family emoji + NFD 'ế' + Arabic cluster "مَ"
        buf.sync_from_host(
            SurroundingSnapshot::new("", "", "👨‍👩‍👧‍👦e\u{0302}\u{0301}مَ"),
            256,
        );

        let ops1 = buf.delete_forward_graphemes(1);
        assert_eq!(buf.text_after_cursor(), "e\u{0302}\u{0301}مَ");
        assert_eq!(
            ops1,
            vec![TextOp::DeleteSurrounding {
                before: SpanMetrics::ZERO,
                after: SpanMetrics {
                    graphemes: 1,
                    utf16_units: 11,
                    utf8_bytes: 25,
                },
            }]
        );

        let ops2 = buf.delete_forward_graphemes(1);
        assert_eq!(buf.text_after_cursor(), "مَ");
        assert_eq!(
            ops2,
            vec![TextOp::DeleteSurrounding {
                before: SpanMetrics::ZERO,
                after: SpanMetrics {
                    graphemes: 1,
                    utf16_units: 3,
                    utf8_bytes: 5,
                },
            }]
        );
    }

    #[test]
    fn delete_word_backward_stops_cleanly_at_emoji_and_word_boundaries() {
        let mut buf = GraphemeTextBuffer::default();
        buf.sync_from_host(
            SurroundingSnapshot::new("👨‍👩‍👧‍👦 xin chào  ", "", ""),
            256,
        );

        let ops1 = buf.delete_word_backward();
        assert_eq!(buf.text_before_cursor(), "👨‍👩‍👧‍👦 xin ");
        assert_eq!(
            ops1,
            vec![TextOp::DeleteSurrounding {
                before: SpanMetrics::of("chào  "),
                after: SpanMetrics::ZERO,
            }]
        );

        let ops2 = buf.delete_word_backward();
        assert_eq!(buf.text_before_cursor(), "👨‍👩‍👧‍👦 ");
        assert_eq!(
            ops2,
            vec![TextOp::DeleteSurrounding {
                before: SpanMetrics::of("xin "),
                after: SpanMetrics::ZERO,
            }]
        );

        // Next delete_word_backward deletes trailing space + the entire ZWJ emoji as 1 grapheme.
        let ops3 = buf.delete_word_backward();
        assert_eq!(buf.text_before_cursor(), "");
        assert_eq!(
            ops3,
            vec![TextOp::DeleteSurrounding {
                before: SpanMetrics::of("👨‍👩‍👧‍👦 "),
                after: SpanMetrics::ZERO,
            }]
        );
    }

    #[test]
    fn recompose_backward_clamps_out_of_bounds_and_handles_empty_preedit() {
        for caps in [HostCapabilities::android(), HostCapabilities::ios()] {
            let mut buf = GraphemeTextBuffer::default();
            buf.sync_from_host(SurroundingSnapshot::new("ế", "", ""), 256);

            // Requesting 99 graphemes clamps safely to 1 grapheme ("ế"), empty preedit clears cleanly.
            let ops = buf.recompose_backward(99, Preedit::at_end(""), caps);
            assert_eq!(buf.text_before_cursor(), "");
            assert!(buf.preedit().is_none());
            assert_eq!(
                ops,
                vec![TextOp::DeleteSurrounding {
                    before: SpanMetrics::of("ế"),
                    after: SpanMetrics::ZERO,
                }]
            );
        }
    }
}
