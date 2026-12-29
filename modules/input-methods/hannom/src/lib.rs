//! Vietnamese Sino-Nôm / Hán-Nôm (`漢喃`) `InputMethod` for Pluriaboard.
//!
//! Composes Vietnamese Quốc ngữ syllables via Telex (`pluriaboard_ime_vietnamese::syllable`)
//! and surfaces ranked Sino-Vietnamese (Chữ Hán) and vernacular Chữ Nôm ideographs — including
//! CJK Unified Ideographs Extension B astral-plane characters (`𡨸` chữ, `𠊛` người, `𡗶` trời,
//! `𣈜` ngày, `𣳔` nước) — from a zero-heap-allocation `.rodata` lexicon.

use pluriaboard_ime_vietnamese::charset::{BaseVowel, Tone};
use pluriaboard_ime_vietnamese::syllable::{
    HornBreveMode, ModifierOutcome, SyllableBuffer, ToneStyle,
};
use pluriaboard_keyboard_engine::{
    Candidate, CandidateKind, ImeCapabilities, ImeDecision, ImeViewContext, InputFieldType,
    InputMethod, InputMethodDescriptor, LogicalKey,
};
use pluriaboard_text_engine::Preedit;

/// Sorted `.rodata` NFC lowercase Quốc ngữ -> Hán-Nôm ideographs (`(reading, &[(ideograph, tag)])`).
/// Phase 4 augments this with a full memory-mapped (`mmap`) Hán-Nôm FST dictionary.
const HANNOM_LEXICON: &[(&str, &[(&str, &str)])] = &[
    ("an", &[("安", "Hán")]),
    ("anh", &[("英", "Hán"), ("兄", "Nôm")]),
    ("ba", &[("𠀧", "Nôm"), ("三", "Hán")]),
    ("bình", &[("平", "Hán")]),
    ("bạn", &[("伴", "Hán-Nôm"), ("朋", "Hán")]),
    ("bắc", &[("北", "Hán")]),
    ("bốn", &[("𦊚", "Nôm"), ("四", "Hán")]),
    ("cha", &[("𤕔", "Nôm"), ("父", "Hán")]),
    ("chào", &[("嘲", "Nôm")]),
    ("chín", &[("𠃩", "Nôm"), ("九", "Hán")]),
    ("chữ", &[("𡨸", "Nôm"), ("字", "Hán")]),
    ("con", &[("𡥵", "Nôm"), ("子", "Hán")]),
    ("có", &[("𣎏", "Nôm"), ("有", "Hán")]),
    ("cửa", &[("𨷯", "Nôm"), ("門", "Hán")]),
    ("danh", &[("名", "Hán")]),
    ("dân", &[("民", "Hán")]),
    ("gia", &[("家", "Hán")]),
    ("giang", &[("江", "Hán")]),
    ("gió", &[("𩙋", "Nôm"), ("風", "Hán")]),
    ("hai", &[("𠄩", "Nôm"), ("二", "Hán")]),
    ("hoa", &[("花", "Hán"), ("華", "Hán")]),
    ("hoà", &[("和", "Hán")]),
    ("hán", &[("漢", "Hán"), ("汉", "Hán")]),
    ("hòa", &[("和", "Hán")]),
    ("hạnh", &[("幸", "Hán"), ("行", "Hán")]),
    ("hải", &[("海", "Hán")]),
    ("học", &[("學", "Hán"), ("学", "Hán")]),
    ("khí", &[("氣", "Hán")]),
    ("không", &[("空", "Hán-Nôm")]),
    ("kinh", &[("京", "Hán"), ("經", "Hán")]),
    ("long", &[("龍", "Hán")]),
    ("là", &[("𱺵", "Nôm"), ("是", "Hán")]),
    ("làng", &[("廊", "Nôm")]),
    ("lộc", &[("祿", "Hán")]),
    ("lửa", &[("𤄯", "Nôm"), ("火", "Hán")]),
    ("minh", &[("明", "Hán")]),
    ("mưa", &[("𩅹", "Nôm"), ("雨", "Hán")]),
    ("mười", &[("𨑮", "Nôm"), ("十", "Hán")]),
    ("mẹ", &[("媄", "Nôm"), ("母", "Hán")]),
    ("một", &[("𠬠", "Nôm"), ("一", "Hán")]),
    ("nam", &[("南", "Hán"), ("男", "Hán")]),
    ("ngày", &[("𣈜", "Nôm"), ("日", "Hán")]),
    ("ngôn", &[("言", "Hán")]),
    ("người", &[("𠊛", "Nôm"), ("人", "Hán")]),
    ("ngữ", &[("語", "Hán")]),
    ("nhà", &[("茹", "Nôm"), ("家", "Hán")]),
    ("nhân", &[("人", "Hán"), ("仁", "Hán")]),
    ("nhất", &[("一", "Hán"), ("壹", "Hán")]),
    ("nhật", &[("日", "Hán")]),
    ("non", &[("𡽫", "Nôm"), ("山", "Hán")]),
    ("nôm", &[("喃", "Nôm")]),
    ("núi", &[("𡶀", "Nôm"), ("山", "Hán")]),
    ("năm", &[("𠼼", "Nôm"), ("年", "Hán"), ("五", "Hán")]),
    ("nước", &[("𣳔", "Nôm"), ("國", "Hán"), ("水", "Hán")]),
    ("phong", &[("風", "Hán"), ("豐", "Hán")]),
    ("phúc", &[("福", "Hán")]),
    ("phương", &[("方", "Hán"), ("芳", "Hán")]),
    ("quốc", &[("國", "Hán"), ("国", "Hán")]),
    ("sau", &[("𡢐", "Nôm"), ("後", "Hán")]),
    ("sinh", &[("生", "Hán")]),
    ("sáu", &[("𦒹", "Nôm"), ("六", "Hán")]),
    ("sông", &[("瀧", "Nôm"), ("江", "Hán")]),
    ("sơn", &[("山", "Hán")]),
    ("thanh", &[("青", "Hán"), ("清", "Hán"), ("聲", "Hán")]),
    ("thiên", &[("天", "Hán"), ("千", "Hán")]),
    ("thành", &[("城", "Hán"), ("成", "Hán")]),
    ("thái", &[("太", "Hán"), ("泰", "Hán")]),
    ("tháng", &[("𣎃", "Nôm"), ("月", "Hán")]),
    ("thọ", &[("壽", "Hán")]),
    ("thời", &[("時", "Hán")]),
    ("tiếng", &[("㗂", "Nôm"), ("聲", "Hán")]),
    ("trung", &[("中", "Hán"), ("忠", "Hán")]),
    ("trăng", &[("𦝄", "Nôm"), ("月", "Hán")]),
    ("trường", &[("場", "Hán"), ("長", "Hán")]),
    ("trời", &[("𡗶", "Nôm"), ("天", "Hán")]),
    ("tâm", &[("心", "Hán")]),
    ("tây", &[("西", "Hán")]),
    ("tình", &[("情", "Hán")]),
    ("tôi", &[("碎", "Nôm"), ("我", "Hán")]),
    ("tử", &[("子", "Hán")]),
    ("tự", &[("字", "Hán"), ("自", "Hán")]),
    ("việt", &[("越", "Hán"), ("粤", "Hán")]),
    ("vào", &[("𠓨", "Nôm"), ("入", "Hán")]),
    ("văn", &[("文", "Hán")]),
    ("vĩnh", &[("永", "Hán")]),
    ("xin", &[("吀", "Nôm")]),
    ("xuân", &[("春", "Hán")]),
    ("yêu", &[("𢞅", "Nôm"), ("愛", "Hán")]),
    ("ăn", &[("咹", "Nôm"), ("食", "Hán")]),
    ("đông", &[("東", "Hán"), ("冬", "Hán")]),
    ("đại", &[("大", "Hán"), ("代", "Hán")]),
    ("đạo", &[("道", "Hán")]),
    ("đất", &[("𡐙", "Nôm"), ("地", "Hán")]),
    ("đẹp", &[("𢢲", "Nôm"), ("美", "Hán")]),
    ("đức", &[("德", "Hán")]),
];

/// Vietnamese Sino-Nôm (`漢喃`) `InputMethod`.
#[derive(Debug, Clone)]
pub struct HanNomInputMethod {
    descriptor: InputMethodDescriptor,
    syllable: SyllableBuffer,
    tone_style: ToneStyle,
    cached_preedit: Option<Preedit>,
    cached_candidates: Vec<Candidate>,
}

impl Default for HanNomInputMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl HanNomInputMethod {
    pub fn new() -> Self {
        Self {
            descriptor: InputMethodDescriptor {
                id: "vi.hannom".to_owned(),
                language_tag: "vi-Hani".to_owned(),
                display_name: "Hán-Nôm (漢喃)".to_owned(),
                capabilities: ImeCapabilities {
                    uses_composition: true,
                    provides_candidates: true,
                    supports_word_recomposition: false,
                },
            },
            syllable: SyllableBuffer::new(),
            tone_style: ToneStyle::Modern,
            cached_preedit: None,
            cached_candidates: Vec::new(),
        }
    }

    fn should_bypass_field(field_type: InputFieldType) -> bool {
        matches!(
            field_type,
            InputFieldType::Email
                | InputFieldType::Uri
                | InputFieldType::Number
                | InputFieldType::Phone
                | InputFieldType::Password
        )
    }

    fn apply_telex_char(&mut self, ch: char) -> bool {
        if !ch.is_ascii_alphabetic() {
            return false;
        }
        let lower = ch.to_ascii_lowercase();
        let outcome = match lower {
            's' => self.syllable.apply_tone(Tone::Acute, ch),
            'f' => self.syllable.apply_tone(Tone::Grave, ch),
            'r' => self.syllable.apply_tone(Tone::Hook, ch),
            'x' => self.syllable.apply_tone(Tone::Tilde, ch),
            'j' => self.syllable.apply_tone(Tone::Dot, ch),
            'z' => self.syllable.clear_tone(),
            'd' => self.syllable.apply_d_stroke(ch),
            'a' => self.syllable.apply_circumflex(Some(BaseVowel::A), ch),
            'e' => self.syllable.apply_circumflex(Some(BaseVowel::E), ch),
            'o' => self.syllable.apply_circumflex(Some(BaseVowel::O), ch),
            'w' => self
                .syllable
                .apply_horn_or_breve(HornBreveMode::TelexW, ch, true),
            _ => ModifierOutcome::NotApplicable,
        };
        if outcome == ModifierOutcome::NotApplicable {
            self.syllable.push_ascii(ch);
        }
        true
    }

    fn rebuild_state(&mut self) -> (Preedit, Vec<Candidate>) {
        let quoc_ngu = self.syllable.render(self.tone_style);
        let lookup_key = quoc_ngu.to_lowercase();
        let preedit = Preedit::at_end(quoc_ngu.clone());

        let mut candidates = Vec::new();

        // 1. Exact tone-matched Hán-Nôm readings.
        if let Ok(idx) = HANNOM_LEXICON.binary_search_by_key(&lookup_key.as_str(), |&(k, _)| k) {
            for &(ideograph, script_tag) in HANNOM_LEXICON[idx].1 {
                let trimmed = ideograph.trim();
                if !trimmed.is_empty() && trimmed != lookup_key {
                    candidates.push(Candidate {
                        text: trimmed.to_owned(),
                        annotation: Some(format!("{lookup_key} · {script_tag}")),
                        kind: CandidateKind::Conversion,
                    });
                }
            }
        }

        // 2. Prefix readings while syllable is still being typed.
        if candidates.len() < 6 && !lookup_key.is_empty() {
            for &(reading, entries) in HANNOM_LEXICON {
                if reading != lookup_key && reading.starts_with(&lookup_key) {
                    for &(ideograph, script_tag) in entries {
                        let trimmed = ideograph.trim();
                        if !trimmed.is_empty()
                            && !candidates.iter().any(|c| c.text == trimmed)
                        {
                            candidates.push(Candidate {
                                text: trimmed.to_owned(),
                                annotation: Some(format!("{reading} · {script_tag}")),
                                kind: CandidateKind::Completion,
                            });
                        }
                    }
                    if candidates.len() >= 6 {
                        break;
                    }
                }
            }
        }

        // 3. Always offer the Latin Quốc ngữ syllable itself at the tail.
        if !quoc_ngu.is_empty() {
            candidates.push(Candidate {
                text: quoc_ngu,
                annotation: Some("Quốc ngữ".to_owned()),
                kind: CandidateKind::Conversion,
            });
        }

        self.cached_preedit = Some(preedit.clone());
        self.cached_candidates.clone_from(&candidates);
        (preedit, candidates)
    }
}

impl InputMethod for HanNomInputMethod {
    fn descriptor(&self) -> &InputMethodDescriptor {
        &self.descriptor
    }

    fn is_composing(&self) -> bool {
        !self.syllable.is_empty()
    }

    fn current_preedit(&self) -> Option<&Preedit> {
        self.cached_preedit.as_ref()
    }

    fn process_key(&mut self, key: &LogicalKey, ctx: &ImeViewContext<'_>) -> ImeDecision {
        if Self::should_bypass_field(ctx.field_type) {
            return ImeDecision::PassThrough;
        }

        match key {
            LogicalKey::Char(ch) => {
                if self.is_composing() && ('1'..='9').contains(ch) {
                    let idx = (*ch as usize) - ('1' as usize);
                    if idx < self.cached_candidates.len() {
                        return self.select_candidate(idx, ctx);
                    }
                }

                if self.apply_telex_char(*ch) {
                    let (preedit, candidates) = self.rebuild_state();
                    return ImeDecision::UpdatePreedit {
                        preedit,
                        candidates,
                    };
                }

                if let Some(committed) = self.flush_composition() {
                    ImeDecision::Commit {
                        text: committed,
                        remaining_preedit: None,
                        candidates: Vec::new(),
                        passthrough_trigger: true,
                    }
                } else {
                    ImeDecision::PassThrough
                }
            }
            LogicalKey::Backspace => {
                if !self.is_composing() {
                    return ImeDecision::PassThrough;
                }
                if self.syllable.pop_last() {
                    let (preedit, candidates) = self.rebuild_state();
                    ImeDecision::UpdatePreedit {
                        preedit,
                        candidates,
                    }
                } else {
                    self.reset();
                    ImeDecision::CancelPreedit
                }
            }
            LogicalKey::Space => {
                if self.is_composing() {
                    // Space commits top Hán-Nôm ideograph without inserting a space between characters
                    // (`việt` + Space + `nam` + Space -> `越南`; `chữ` + Space + `nôm` + Space -> `𡨸喃`).
                    let text = self
                        .cached_candidates
                        .first()
                        .map_or_else(|| self.syllable.render(self.tone_style), |c| c.text.clone());
                    self.reset();
                    ImeDecision::Commit {
                        text,
                        remaining_preedit: None,
                        candidates: Vec::new(),
                        passthrough_trigger: false,
                    }
                } else {
                    ImeDecision::PassThrough
                }
            }
            LogicalKey::Enter => {
                if self.is_composing() {
                    // Enter commits the Quốc ngữ syllable directly.
                    let text = self.syllable.render(self.tone_style);
                    self.reset();
                    ImeDecision::Commit {
                        text,
                        remaining_preedit: None,
                        candidates: Vec::new(),
                        passthrough_trigger: false,
                    }
                } else {
                    ImeDecision::PassThrough
                }
            }
            LogicalKey::Escape => {
                if self.is_composing() {
                    self.reset();
                    ImeDecision::CancelPreedit
                } else {
                    ImeDecision::PassThrough
                }
            }
            LogicalKey::Tab | LogicalKey::Text(_) => {
                if let Some(committed) = self.flush_composition() {
                    ImeDecision::Commit {
                        text: committed,
                        remaining_preedit: None,
                        candidates: Vec::new(),
                        passthrough_trigger: true,
                    }
                } else {
                    ImeDecision::PassThrough
                }
            }
        }
    }

    fn select_candidate(&mut self, index: usize, _ctx: &ImeViewContext<'_>) -> ImeDecision {
        let Some(chosen) = self.cached_candidates.get(index).cloned() else {
            return ImeDecision::ConsumedNoChange { candidates: None };
        };
        self.reset();
        ImeDecision::Commit {
            text: chosen.text,
            remaining_preedit: None,
            candidates: Vec::new(),
            passthrough_trigger: false,
        }
    }

    fn flush_composition(&mut self) -> Option<String> {
        if !self.is_composing() {
            return None;
        }
        let text = self
            .cached_candidates
            .first()
            .map_or_else(|| self.syllable.render(self.tone_style), |c| c.text.clone());
        self.reset();
        Some(text)
    }

    fn reset(&mut self) {
        self.syllable.clear();
        self.cached_preedit = None;
        self.cached_candidates.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pluriaboard_keyboard_engine::{
        AutoCapMode, InputContext, KeyAction, KeyEvent, KeyboardEngine, KeyboardLayout,
        PluriaboardEngine,
    };
    use pluriaboard_text_engine::{
        GraphemeTextBuffer, HostCapabilities, SpanMetrics, SurroundingSnapshot, TextOp,
    };

    #[test]
    fn hannom_lexicon_is_strictly_sorted_for_binary_search() {
        for pair in HANNOM_LEXICON.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "HANNOM_LEXICON out of order: '{}' >= '{}'",
                pair[0].0,
                pair[1].0
            );
        }
    }

    #[test]
    fn hannom_converts_quoc_ngu_telex_to_sino_vietnamese_and_astral_nom_safely() {
        let mut engine = PluriaboardEngine::with_components(
            Box::new(GraphemeTextBuffer::default()),
            Box::new(HanNomInputMethod::new()),
            KeyboardLayout::qwerty_en(),
        );
        engine.on_focus_in(
            InputContext {
                auto_capitalize: AutoCapMode::None,
                host_caps: HostCapabilities::android(),
                ..InputContext::default()
            },
            SurroundingSnapshot::default(),
        );

        // Type "vieetj " + "nam " -> "越南"
        for ch in "vieetj".chars() {
            engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Character(ch),
                is_repeat: false,
            });
        }
        assert_eq!(engine.buffer().preedit().map(|p| p.text.as_str()), Some("việt"));
        engine.handle_key(KeyEvent::KeyPress {
            action: KeyAction::Space,
            is_repeat: false,
        });
        for ch in "nam".chars() {
            engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Character(ch),
                is_repeat: false,
            });
        }
        engine.handle_key(KeyEvent::KeyPress {
            action: KeyAction::Space,
            is_repeat: false,
        });
        assert_eq!(engine.buffer().text_before_cursor(), "越南");

        // Type "chuwx" ("chữ") + Space -> CJK Extension B astral Chữ Nôm "𡨸" (U+21A38, 2 UTF-16 units, 4 UTF-8 bytes)!
        for ch in "chuwx".chars() {
            engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Character(ch),
                is_repeat: false,
            });
        }
        engine.handle_key(KeyEvent::KeyPress {
            action: KeyAction::Space,
            is_repeat: false,
        });
        assert_eq!(engine.buffer().text_before_cursor(), "越南𡨸");

        // Backspace deletes astral-plane "𡨸" as 1 extended grapheme cluster with exact 2 UTF-16 surrogate units!
        let bs = engine.handle_key(KeyEvent::KeyPress {
            action: KeyAction::Backspace,
            is_repeat: false,
        });
        assert_eq!(
            bs.text_ops,
            vec![TextOp::DeleteSurrounding {
                before: SpanMetrics {
                    graphemes: 1,
                    utf16_units: 2,
                    utf8_bytes: 4,
                },
                after: SpanMetrics::ZERO,
            }]
        );
        assert_eq!(engine.buffer().text_before_cursor(), "越南");
    }
}
