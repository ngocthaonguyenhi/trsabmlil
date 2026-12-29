//! Vietnamese Telex and VNI `InputMethod` implementations for Pluriaboard.
//!
//! Plugs directly into `pluriaboard_keyboard_engine::KeyboardEngine` with zero core changes,
//! supporting both Modern (`hoà, thuý`) and Traditional (`hòa, thúy`) orthography,
//! double-key English escape, `qu`/`gi` onsets, compound `ươ`, and grapheme-safe
//! `ImeDecision::RecomposeWord` backtracking & retroactive tone-mark re-placement.

pub mod charset;
pub mod syllable;

use pluriaboard_keyboard_engine::{
    ImeCapabilities, ImeDecision, ImeViewContext, InputFieldType, InputMethod,
    InputMethodDescriptor, LogicalKey,
};
use pluriaboard_text_engine::{trailing_word_graphemes, Preedit};

use crate::charset::{BaseVowel, Tone};
use crate::syllable::{HornBreveMode, ModifierOutcome, SyllableBuffer};

pub use crate::syllable::ToneStyle;

/// Vietnamese input scheme selector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VietnameseScheme {
    Telex,
    Vni,
}

/// Runtime configuration for Vietnamese Telex / VNI modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VietnameseConfig {
    pub tone_style: ToneStyle,
    /// Allow Telex standalone `w` → `ư` at word start or after a consonant (`tw` → `tư`).
    pub allow_standalone_w: bool,
    /// Pull the immediately preceding committed Vietnamese word back into composition on Backspace.
    pub recompose_on_backspace: bool,
    /// Pull the immediately preceding committed Vietnamese word back into composition when typing
    /// a continuation letter or tone modifier right after it (e.g., `hòa` + `n` → `hoàn`).
    pub recompose_on_continue: bool,
}

impl Default for VietnameseConfig {
    fn default() -> Self {
        Self {
            tone_style: ToneStyle::Modern,
            allow_standalone_w: true,
            recompose_on_backspace: true,
            recompose_on_continue: true,
        }
    }
}

/// Core Vietnamese IME state shared by `TelexInputMethod` and `VniInputMethod`.
#[derive(Debug, Clone)]
pub struct VietnameseInputMethod {
    scheme: VietnameseScheme,
    config: VietnameseConfig,
    descriptor: InputMethodDescriptor,
    syllable: SyllableBuffer,
    cached_preedit: Option<Preedit>,
}

impl VietnameseInputMethod {
    pub fn telex(config: VietnameseConfig) -> Self {
        Self::new(VietnameseScheme::Telex, config)
    }

    pub fn vni(config: VietnameseConfig) -> Self {
        Self::new(VietnameseScheme::Vni, config)
    }

    pub fn new(scheme: VietnameseScheme, config: VietnameseConfig) -> Self {
        let descriptor = match scheme {
            VietnameseScheme::Telex => InputMethodDescriptor {
                id: "vi.telex".to_owned(),
                language_tag: "vi-VN".to_owned(),
                display_name: "Tiếng Việt (Telex)".to_owned(),
                capabilities: ImeCapabilities {
                    uses_composition: true,
                    provides_candidates: false,
                    supports_word_recomposition: true,
                },
            },
            VietnameseScheme::Vni => InputMethodDescriptor {
                id: "vi.vni".to_owned(),
                language_tag: "vi-VN".to_owned(),
                display_name: "Tiếng Việt (VNI)".to_owned(),
                capabilities: ImeCapabilities {
                    uses_composition: true,
                    provides_candidates: false,
                    supports_word_recomposition: true,
                },
            },
        };

        Self {
            scheme,
            config,
            descriptor,
            syllable: SyllableBuffer::new(),
            cached_preedit: None,
        }
    }

    pub const fn scheme(&self) -> VietnameseScheme {
        self.scheme
    }

    pub const fn config(&self) -> VietnameseConfig {
        self.config
    }

    pub fn set_tone_style(&mut self, tone_style: ToneStyle) {
        self.config.tone_style = tone_style;
        if !self.syllable.is_empty() {
            self.sync_cached_preedit();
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

    fn sync_cached_preedit(&mut self) -> Preedit {
        let rendered = self.syllable.render(self.config.tone_style);
        let preedit = Preedit::at_end(rendered);
        self.cached_preedit = Some(preedit.clone());
        preedit
    }

    fn is_scheme_modifier(&self, ch: char) -> bool {
        match self.scheme {
            VietnameseScheme::Telex => matches!(
                ch.to_ascii_lowercase(),
                'a' | 'e' | 'o' | 'w' | 'd' | 's' | 'f' | 'r' | 'x' | 'j' | 'z'
            ),
            VietnameseScheme::Vni => ch.is_ascii_digit(),
        }
    }

    /// Apply `ch` to `target` buffer.
    fn apply_char_to(&self, target: &mut SyllableBuffer, ch: char) -> ModifierOutcome {
        match self.scheme {
            VietnameseScheme::Telex => {
                if !ch.is_ascii_alphabetic() {
                    return ModifierOutcome::NotApplicable;
                }
                let lower = ch.to_ascii_lowercase();
                let outcome = match lower {
                    's' => target.apply_tone(Tone::Acute, ch),
                    'f' => target.apply_tone(Tone::Grave, ch),
                    'r' => target.apply_tone(Tone::Hook, ch),
                    'x' => target.apply_tone(Tone::Tilde, ch),
                    'j' => target.apply_tone(Tone::Dot, ch),
                    'z' => target.clear_tone(),
                    'd' => target.apply_d_stroke(ch),
                    'a' => target.apply_circumflex(Some(BaseVowel::A), ch),
                    'e' => target.apply_circumflex(Some(BaseVowel::E), ch),
                    'o' => target.apply_circumflex(Some(BaseVowel::O), ch),
                    'w' => target.apply_horn_or_breve(
                        HornBreveMode::TelexW,
                        ch,
                        self.config.allow_standalone_w,
                    ),
                    _ => ModifierOutcome::NotApplicable,
                };
                if outcome == ModifierOutcome::NotApplicable {
                    target.push_ascii(ch);
                }
                ModifierOutcome::Applied
            }
            VietnameseScheme::Vni => {
                if ch.is_ascii_alphabetic() {
                    target.push_ascii(ch);
                    return ModifierOutcome::Applied;
                }
                if ch.is_ascii_digit() && !target.is_empty() {
                    return match ch {
                        '1' => target.apply_tone(Tone::Acute, ch),
                        '2' => target.apply_tone(Tone::Grave, ch),
                        '3' => target.apply_tone(Tone::Hook, ch),
                        '4' => target.apply_tone(Tone::Tilde, ch),
                        '5' => target.apply_tone(Tone::Dot, ch),
                        '0' => target.clear_tone(),
                        '6' => target.apply_circumflex(None, ch),
                        '7' => target.apply_horn_or_breve(HornBreveMode::Vni7, ch, false),
                        '8' => target.apply_horn_or_breve(HornBreveMode::Vni8, ch, false),
                        '9' => target.apply_d_stroke(ch),
                        _ => ModifierOutcome::NotApplicable,
                    };
                }
                ModifierOutcome::NotApplicable
            }
        }
    }

    fn try_recompose_on_continue(
        &mut self,
        ch: char,
        committed_before: &str,
    ) -> Option<ImeDecision> {
        if !self.config.recompose_on_continue {
            return None;
        }
        if !ch.is_ascii_alphabetic() && !self.is_scheme_modifier(ch) {
            return None;
        }

        let (word, word_graphemes) = trailing_word_graphemes(committed_before);
        if word_graphemes == 0 {
            return None;
        }

        let mut candidate = SyllableBuffer::from_committed_word(word)?;
        if self.apply_char_to(&mut candidate, ch) != ModifierOutcome::Applied
            || !candidate.is_valid_vietnamese_structure()
        {
            return None;
        }

        self.syllable = candidate;
        let preedit = self.sync_cached_preedit();
        Some(ImeDecision::RecomposeWord {
            delete_before_graphemes: word_graphemes,
            preedit,
            candidates: Vec::new(),
        })
    }

    fn try_recompose_on_backspace(&mut self, committed_before: &str) -> Option<ImeDecision> {
        if !self.config.recompose_on_backspace {
            return None;
        }
        let (word, word_graphemes) = trailing_word_graphemes(committed_before);
        if word_graphemes <= 1 {
            // Single-grapheme word is deleted directly by TextBuffer; no active preedit remains.
            return None;
        }

        let mut candidate = SyllableBuffer::from_committed_word(word)?;
        if !candidate.pop_last() {
            return None;
        }

        self.syllable = candidate;
        let preedit = self.sync_cached_preedit();
        Some(ImeDecision::RecomposeWord {
            delete_before_graphemes: word_graphemes,
            preedit,
            candidates: Vec::new(),
        })
    }

    fn commit_active_with_passthrough(&mut self) -> ImeDecision {
        let text = self.syllable.render(self.config.tone_style);
        self.reset();
        ImeDecision::Commit {
            text,
            remaining_preedit: None,
            candidates: Vec::new(),
            passthrough_trigger: true,
        }
    }
}

impl InputMethod for VietnameseInputMethod {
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
                if self.syllable.is_empty() {
                    if let Some(decision) =
                        self.try_recompose_on_continue(*ch, ctx.committed_before)
                    {
                        return decision;
                    }
                }

                let mut next = self.syllable.clone();
                match self.apply_char_to(&mut next, *ch) {
                    ModifierOutcome::Applied => {
                        self.syllable = next;
                        let preedit = self.sync_cached_preedit();
                        ImeDecision::UpdatePreedit {
                            preedit,
                            candidates: Vec::new(),
                        }
                    }
                    ModifierOutcome::EscapedCommitTrigger => {
                        self.syllable = next;
                        self.commit_active_with_passthrough()
                    }
                    ModifierOutcome::NotApplicable => {
                        if self.syllable.is_empty() {
                            ImeDecision::PassThrough
                        } else {
                            // Non-syllable character (punctuation, unused VNI digit): commit syllable + pass through.
                            self.commit_active_with_passthrough()
                        }
                    }
                }
            }
            LogicalKey::Backspace => {
                if !self.syllable.is_empty() {
                    if self.syllable.pop_last() {
                        let preedit = self.sync_cached_preedit();
                        ImeDecision::UpdatePreedit {
                            preedit,
                            candidates: Vec::new(),
                        }
                    } else {
                        self.reset();
                        ImeDecision::CancelPreedit
                    }
                } else if let Some(decision) =
                    self.try_recompose_on_backspace(ctx.committed_before)
                {
                    decision
                } else {
                    ImeDecision::PassThrough
                }
            }
            LogicalKey::Space | LogicalKey::Enter | LogicalKey::Tab | LogicalKey::Text(_) => {
                if self.syllable.is_empty() {
                    ImeDecision::PassThrough
                } else {
                    self.commit_active_with_passthrough()
                }
            }
            LogicalKey::Escape => {
                if self.syllable.is_empty() {
                    ImeDecision::PassThrough
                } else {
                    self.reset();
                    ImeDecision::CancelPreedit
                }
            }
        }
    }

    fn flush_composition(&mut self) -> Option<String> {
        if self.syllable.is_empty() {
            return None;
        }
        let text = self.syllable.render(self.config.tone_style);
        self.reset();
        Some(text)
    }

    fn reset(&mut self) {
        self.syllable.clear();
        self.cached_preedit = None;
    }
}

/// Convenience type alias for Vietnamese Telex `InputMethod`.
pub type TelexInputMethod = VietnameseInputMethod;

/// Convenience type alias for Vietnamese VNI `InputMethod`.
pub type VniInputMethod = VietnameseInputMethod;

#[cfg(test)]
mod tests {
    use super::*;
    use pluriaboard_keyboard_engine::{
        AutoCapMode, InputContext, KeyAction, KeyEvent, KeyboardEngine, KeyboardLayout,
        PluriaboardEngine, PrivacyMode,
    };
    use pluriaboard_text_engine::{
        GraphemeTextBuffer, HostCapabilities, SpanMetrics, SurroundingSnapshot, TextOp,
    };

    fn type_word(ime: VietnameseInputMethod, input: &str, caps: HostCapabilities) -> String {
        let mut engine = PluriaboardEngine::with_components(
            Box::new(GraphemeTextBuffer::default()),
            Box::new(ime),
            KeyboardLayout::qwerty_en(),
        );
        engine.on_focus_in(
            InputContext {
                auto_capitalize: AutoCapMode::None,
                host_caps: caps,
                ..InputContext::default()
            },
            SurroundingSnapshot::default(),
        );

        for ch in input.chars() {
            let action = match ch {
                ' ' => KeyAction::Space,
                '\u{0008}' => KeyAction::Backspace,
                other => KeyAction::Character(other),
            };
            engine.handle_key(KeyEvent::KeyPress {
                action,
                is_repeat: false,
            });
        }

        // Flush any remaining preedit into committed output for assertion.
        if engine.ui_state().is_composing {
            engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Space,
                is_repeat: false,
            });
            return engine
                .buffer()
                .text_before_cursor()
                .trim_end_matches(' ')
                .to_owned();
        }
        engine.buffer().text_before_cursor().to_owned()
    }

    #[test]
    fn telex_handles_complex_vietnamese_syllables_and_casing() {
        let cfg = VietnameseConfig::default();
        let cases = [
            ("truongwf", "trường"),
            ("truwongf", "trường"),
            ("tienges", "tiếng"),
            ("Tienges", "Tiếng"),
            ("TIENGES", "TIẾNG"),
            ("nguyenex", "nguyễn"),
            ("nguoiwf", "người"),
            ("ruouwj", "rượu"),
            ("duocwj", "dược"),
            ("dduocwj", "được"),
            ("duocwdj", "được"),
            ("dangds", "đáng"),
            ("Dd", "Đ"),
            ("quas", "quá"),
            ("quys", "quý"),
            ("quocos", "quốc"),
            ("gias", "giá"),
            ("gif", "gì"),
            ("giuongwf", "giường"),
            ("ngoanwf", "ngoằn"),
            ("ngoaif", "ngoài"),
            ("muas", "múa"),
            ("muaw", "mưa"),
            ("cuawr", "cửa"),
            ("suawx", "sữa"),
            ("giuawx", "giữa"),
            ("quanw", "quăn"),
            ("hoanw", "hoăn"),
            ("thuees", "thuế"),
            ("hueej", "huệ"),
            ("ueer", "uể"),
            ("tw", "tư"),
            ("w", "ư"),
            ("W", "Ư"),
            ("xin chaof Vieetj Nam!", "xin chào Việt Nam!"),
        ];

        for (raw, expected) in cases {
            for caps in [HostCapabilities::android(), HostCapabilities::ios()] {
                let got = type_word(VietnameseInputMethod::telex(cfg), raw, caps);
                assert_eq!(got, expected, "Telex failed for '{raw}' (caps={caps:?})");
            }
        }
    }

    #[test]
    fn vni_handles_numeric_tones_diacritics_escapes_and_standalone_numbers() {
        let cfg = VietnameseConfig::default();
        let cases = [
            ("truong72", "trường"),
            ("tieng61", "tiếng"),
            ("Tieng61", "Tiếng"),
            ("duoc795", "được"),
            ("d9ang1", "đáng"),
            ("D9a6t1", "Đất"),
            ("a81", "ắ"),
            ("hoac85", "hoặc"),
            ("hoa2", "hoà"),
            ("hoa2n", "hoàn"),
            ("qua1", "quá"),
            ("gi2", "gì"),
            ("gia1", "giá"),
            ("tieng610", "tiêng"), // '0' clears tone
            ("a11", "a1"),         // VNI double-digit escape
            ("a66", "a6"),         // VNI circumflex double-digit escape
            ("d99", "d9"),         // VNI d-stroke double-digit escape
            ("2026", "2026"),      // standalone digits pass through untouched
            ("xin chao2 2026!", "xin chào 2026!"),
        ];

        for (raw, expected) in cases {
            for caps in [HostCapabilities::android(), HostCapabilities::ios()] {
                let got = type_word(VietnameseInputMethod::vni(cfg), raw, caps);
                assert_eq!(got, expected, "VNI failed for '{raw}' (caps={caps:?})");
            }
        }
    }

    #[test]
    fn modern_vs_traditional_tone_placement_and_retroactive_shift() {
        let modern = VietnameseConfig {
            tone_style: ToneStyle::Modern,
            ..VietnameseConfig::default()
        };
        let traditional = VietnameseConfig {
            tone_style: ToneStyle::Traditional,
            ..VietnameseConfig::default()
        };

        assert_eq!(
            type_word(VietnameseInputMethod::telex(modern), "hoaf", HostCapabilities::android()),
            "hoà"
        );
        assert_eq!(
            type_word(VietnameseInputMethod::telex(traditional), "hoaf", HostCapabilities::android()),
            "hòa"
        );
        assert_eq!(
            type_word(VietnameseInputMethod::telex(modern), "khoer", HostCapabilities::android()),
            "khoẻ"
        );
        assert_eq!(
            type_word(VietnameseInputMethod::telex(traditional), "khoer", HostCapabilities::android()),
            "khỏe"
        );
        assert_eq!(
            type_word(VietnameseInputMethod::telex(modern), "thuys", HostCapabilities::android()),
            "thuý"
        );
        assert_eq!(
            type_word(VietnameseInputMethod::telex(traditional), "thuys", HostCapabilities::android()),
            "thúy"
        );

        // Adding coda 'n' shifts tone to 'a' in BOTH Modern and Traditional styles!
        assert_eq!(
            type_word(VietnameseInputMethod::telex(traditional), "hoafn", HostCapabilities::android()),
            "hoàn"
        );
        // Backspacing 'n' shifts tone cleanly back to 'o' in Traditional style!
        assert_eq!(
            type_word(
                VietnameseInputMethod::telex(traditional),
                "hoafn\u{0008}",
                HostCapabilities::android()
            ),
            "hòa"
        );
    }

    #[test]
    fn telex_double_key_escape_and_non_vietnamese_english_words() {
        let cfg = VietnameseConfig::default();
        for (raw, expected) in [
            ("tesst", "test"),
            ("boook", "book"),
            ("book", "book"),
            ("ddd", "dd"),
            ("ww", "w"),
            ("www", "ww"),
            ("wwww", "www"),
            ("tiengesz", "tiêng"),
            ("camera", "camera"),
            ("forest", "forest"),
            ("server", "server"),
            ("service", "service"),
            ("person", "person"),
            ("user", "user"),
            ("uses", "uses"),
            ("case", "case"),
            ("base", "base"),
            ("care", "care"),
            ("teams", "teams"),
            ("beans", "beans"),
            ("coins", "coins"),
            ("window", "window"),
            ("world", "world"),
            ("xoong", "xông"),
            ("xooong", "xoong"),
        ] {
            assert_eq!(
                type_word(
                    VietnameseInputMethod::telex(cfg),
                    raw,
                    HostCapabilities::android()
                ),
                expected,
                "English/escape Telex test failed for '{raw}'"
            );
        }
    }

    #[test]
    fn recompose_word_backtracks_and_replaces_tone_on_nfd_host_text_safely() {
        // 1. Backspace into committed "👨‍👩‍👧‍👦 hoàn" (Traditional style):
        //    Backspacing 'n' recomposes into "hòa" (tone jumps from 'a' back to 'o'!) without touching emoji.
        let traditional = VietnameseConfig {
            tone_style: ToneStyle::Traditional,
            ..VietnameseConfig::default()
        };
        for caps in [HostCapabilities::android(), HostCapabilities::ios()] {
            let mut engine = PluriaboardEngine::with_components(
                Box::new(GraphemeTextBuffer::default()),
                Box::new(VietnameseInputMethod::telex(traditional)),
                KeyboardLayout::qwerty_en(),
            );
            engine.on_focus_in(
                InputContext {
                    auto_capitalize: AutoCapMode::None,
                    host_caps: caps,
                    ..InputContext::default()
                },
                SurroundingSnapshot::new("👨‍👩‍👧‍👦 hoàn", "", ""),
            );

            let bs = engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Backspace,
                is_repeat: false,
            });
            assert!(bs.ui_state.is_composing);
            assert_eq!(engine.buffer().text_before_cursor(), "👨‍👩‍👧‍👦 ");
            assert_eq!(engine.buffer().preedit().map(|p| p.text.as_str()), Some("hòa"));

            // Now change tone to acute ('s' -> "hóa") and add 'n' -> "hoán"!
            engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Character('s'),
                is_repeat: false,
            });
            assert_eq!(engine.buffer().preedit().map(|p| p.text.as_str()), Some("hóa"));
            engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Character('n'),
                is_repeat: false,
            });
            assert_eq!(engine.buffer().preedit().map(|p| p.text.as_str()), Some("hoán"));
            engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Space,
                is_repeat: false,
            });
            assert_eq!(engine.buffer().text_before_cursor(), "👨‍👩‍👧‍👦 hoán ");
        }

        // 2. Retroactive continuation on NFD host text "🇻🇳 ho\u{0300}a" + 'n' -> NFC "🇻🇳 hoàn"
        let mut engine = PluriaboardEngine::with_components(
            Box::new(GraphemeTextBuffer::default()),
            Box::new(VietnameseInputMethod::telex(traditional)),
            KeyboardLayout::qwerty_en(),
        );
        engine.on_focus_in(
            InputContext {
                auto_capitalize: AutoCapMode::None,
                host_caps: HostCapabilities::android(),
                ..InputContext::default()
            },
            SurroundingSnapshot::new("🇻🇳 ho\u{0300}a", "", ""),
        );

        let eff = engine.handle_key(KeyEvent::KeyPress {
            action: KeyAction::Character('n'),
            is_repeat: false,
        });
        assert_eq!(engine.buffer().text_before_cursor(), "🇻🇳 ");
        assert_eq!(engine.buffer().preedit().map(|p| p.text.as_str()), Some("hoàn"));
        assert_eq!(
            eff.text_ops,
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
    }

    #[test]
    fn telex_and_vni_bypass_email_and_password_fields() {
        for ime in [
            VietnameseInputMethod::telex(VietnameseConfig::default()),
            VietnameseInputMethod::vni(VietnameseConfig::default()),
        ] {
            let mut engine = PluriaboardEngine::with_components(
                Box::new(GraphemeTextBuffer::default()),
                Box::new(ime),
                KeyboardLayout::qwerty_en(),
            );
            engine.on_focus_in(
                InputContext {
                    field_type: InputFieldType::Email,
                    auto_capitalize: AutoCapMode::None,
                    privacy: PrivacyMode::Standard,
                    ..InputContext::default()
                },
                SurroundingSnapshot::default(),
            );

            for ch in "test1@gmail.com".chars() {
                engine.handle_key(KeyEvent::KeyPress {
                    action: KeyAction::Character(ch),
                    is_repeat: false,
                });
            }
            assert!(!engine.ui_state().is_composing);
            assert_eq!(engine.buffer().text_before_cursor(), "test1@gmail.com");
        }
    }
}
