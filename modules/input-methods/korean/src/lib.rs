//! Korean Dubeolsik (2-Set / 두벌식) Hangul `InputMethod` for Pluriaboard.
//!
//! Pure algorithmic Unicode Hangul Jamo automaton (`U+AC00..=U+D7A3`) with zero dictionary
//! memory overhead: supports compound vowels (`ㅘ`, `ㅝ`, `ㅢ`), compound batchim (`ㄳ`, `ㄺ`, `ㅄ`),
//! sub-Jamo backspace decomposition (`닭` → `달` → `다` → `ㄷ`), and automatic Jongseong-to-Choseong
//! syllable splitting (`한` + `ㅏ` → commits `하`, preedits `나`).

use pluriaboard_keyboard_engine::{
    ImeCapabilities, ImeDecision, ImeViewContext, InputFieldType, InputMethod,
    InputMethodDescriptor, LogicalKey,
};
use pluriaboard_text_engine::Preedit;

const CHOSEONG_COMPAT: [char; 19] = [
    'ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ',
    'ㅌ', 'ㅍ', 'ㅎ',
];

const JUNGSEONG_COMPAT: [char; 21] = [
    'ㅏ', 'ㅐ', 'ㅑ', 'ㅒ', 'ㅓ', 'ㅔ', 'ㅕ', 'ㅖ', 'ㅗ', 'ㅘ', 'ㅙ', 'ㅚ', 'ㅛ', 'ㅜ', 'ㅝ', 'ㅞ',
    'ㅟ', 'ㅠ', 'ㅡ', 'ㅢ', 'ㅣ',
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JamoInput {
    Consonant(u8),
    Vowel(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum HangulState {
    #[default]
    Empty,
    /// Standalone initial consonant `L` (`0..19`).
    Choseong(u8),
    /// Standalone vowel `V` (`0..21`) typed without a preceding consonant.
    Jungseong(u8),
    /// Syllable with initial `L` and medial `V` (`v_prev` remembers base vowel before compound).
    Lv { l: u8, v: u8, v_prev: Option<u8> },
    /// Complete syllable block with initial `L`, medial `V`, and final `T` (`1..28`).
    Lvt {
        l: u8,
        v: u8,
        v_prev: Option<u8>,
        t: u8,
    },
}

impl HangulState {
    fn render(self) -> Option<char> {
        match self {
            Self::Empty => None,
            Self::Choseong(l) => CHOSEONG_COMPAT.get(usize::from(l)).copied(),
            Self::Jungseong(v) => JUNGSEONG_COMPAT.get(usize::from(v)).copied(),
            Self::Lv { l, v, .. } => compose_syllable(l, v, 0),
            Self::Lvt { l, v, t, .. } => compose_syllable(l, v, t),
        }
    }
}

fn compose_syllable(l: u8, v: u8, t: u8) -> Option<char> {
    let code = 0xAC00 + (u32::from(l) * 21 + u32::from(v)) * 28 + u32::from(t);
    char::from_u32(code)
}

const fn map_dubeolsik(ch: char) -> Option<JamoInput> {
    match ch {
        'r' => Some(JamoInput::Consonant(0)),  // ㄱ
        'R' => Some(JamoInput::Consonant(1)),  // ㄲ
        's' | 'S' => Some(JamoInput::Consonant(2)), // ㄴ
        'e' => Some(JamoInput::Consonant(3)),  // ㄷ
        'E' => Some(JamoInput::Consonant(4)),  // ㄸ
        'f' | 'F' => Some(JamoInput::Consonant(5)), // ㄹ
        'a' | 'A' => Some(JamoInput::Consonant(6)), // ㅁ
        'q' => Some(JamoInput::Consonant(7)),  // ㅂ
        'Q' => Some(JamoInput::Consonant(8)),  // ㅃ
        't' => Some(JamoInput::Consonant(9)),  // ㅅ
        'T' => Some(JamoInput::Consonant(10)), // ㅆ
        'd' | 'D' => Some(JamoInput::Consonant(11)), // ㅇ
        'w' => Some(JamoInput::Consonant(12)), // ㅈ
        'W' => Some(JamoInput::Consonant(13)), // ㅉ
        'c' | 'C' => Some(JamoInput::Consonant(14)), // ㅊ
        'z' | 'Z' => Some(JamoInput::Consonant(15)), // ㅋ
        'x' | 'X' => Some(JamoInput::Consonant(16)), // ㅌ
        'v' | 'V' => Some(JamoInput::Consonant(17)), // ㅍ
        'g' | 'G' => Some(JamoInput::Consonant(18)), // ㅎ

        'k' | 'K' => Some(JamoInput::Vowel(0)),  // ㅏ
        'o' => Some(JamoInput::Vowel(1)),        // ㅐ
        'i' | 'I' => Some(JamoInput::Vowel(2)),  // ㅑ
        'O' => Some(JamoInput::Vowel(3)),        // ㅒ
        'j' | 'J' => Some(JamoInput::Vowel(4)),  // ㅓ
        'p' => Some(JamoInput::Vowel(5)),        // ㅔ
        'u' | 'U' => Some(JamoInput::Vowel(6)),  // ㅕ
        'P' => Some(JamoInput::Vowel(7)),        // ㅖ
        'h' | 'H' => Some(JamoInput::Vowel(8)),  // ㅗ
        'y' | 'Y' => Some(JamoInput::Vowel(12)), // ㅛ
        'n' | 'N' => Some(JamoInput::Vowel(13)), // ㅜ
        'b' | 'B' => Some(JamoInput::Vowel(17)), // ㅠ
        'm' | 'M' => Some(JamoInput::Vowel(18)), // ㅡ
        'l' | 'L' => Some(JamoInput::Vowel(20)), // ㅣ
        _ => None,
    }
}

const fn combine_vowels(v1: u8, v2: u8) -> Option<u8> {
    match (v1, v2) {
        (8, 0) => Some(9),    // ㅗ + ㅏ = ㅘ
        (8, 1) => Some(10),   // ㅗ + ㅐ = ㅙ
        (8, 20) => Some(11),  // ㅗ + ㅣ = ㅚ
        (13, 4) => Some(14),  // ㅜ + ㅓ = ㅝ
        (13, 5) => Some(15),  // ㅜ + ㅔ = ㅞ
        (13, 20) => Some(16), // ㅜ + ㅣ = ㅟ
        (18, 20) => Some(19), // ㅡ + ㅣ = ㅢ
        _ => None,
    }
}

const fn choseong_to_jongseong(l: u8) -> Option<u8> {
    match l {
        0 => Some(1),   // ㄱ
        1 => Some(2),   // ㄲ
        2 => Some(4),   // ㄴ
        3 => Some(7),   // ㄷ
        5 => Some(8),   // ㄹ
        6 => Some(16),  // ㅁ
        7 => Some(17),  // ㅂ
        9 => Some(19),  // ㅅ
        10 => Some(20), // ㅆ
        11 => Some(21), // ㅇ
        12 => Some(22), // ㅈ
        14 => Some(23), // ㅊ
        15 => Some(24), // ㅋ
        16 => Some(25), // ㅌ
        17 => Some(26), // ㅍ
        18 => Some(27), // ㅎ
        _ => None,      // ㄸ, ㅃ, ㅉ cannot occupy Jongseong
    }
}

const fn combine_jongseong(t1: u8, next_l: u8) -> Option<u8> {
    match (t1, next_l) {
        (1, 9) => Some(3),    // ㄱ + ㅅ = ㄳ
        (4, 12) => Some(5),   // ㄴ + ㅈ = ㄵ
        (4, 18) => Some(6),   // ㄴ + ㅎ = ㄶ
        (8, 0) => Some(9),    // ㄹ + ㄱ = ㄺ
        (8, 6) => Some(10),   // ㄹ + ㅁ = ㄻ
        (8, 7) => Some(11),   // ㄹ + ㅂ = ㄼ
        (8, 9) => Some(12),   // ㄹ + ㅅ = ㄽ
        (8, 16) => Some(13),  // ㄹ + ㅌ = ㄾ
        (8, 17) => Some(14),  // ㄹ + ㅍ = ㄿ
        (8, 18) => Some(15),  // ㄹ + ㅎ = ㅀ
        (17, 9) => Some(18),  // ㅂ + ㅅ = ㅄ
        _ => None,
    }
}

/// Split Jongseong `t` into `(remaining_jongseong, detached_choseong)` when a vowel follows.
const fn split_jongseong(t: u8) -> (u8, u8) {
    match t {
        1 => (0, 0),   // ㄱ
        2 => (0, 1),   // ㄲ
        3 => (1, 9),   // ㄳ -> ㄱ + ㅅ
        4 => (0, 2),   // ㄴ
        5 => (4, 12),  // ㄵ -> ㄴ + ㅈ
        6 => (4, 18),  // ㄶ -> ㄴ + ㅎ
        7 => (0, 3),   // ㄷ
        8 => (0, 5),   // ㄹ
        9 => (8, 0),   // ㄺ -> ㄹ + ㄱ
        10 => (8, 6),  // ㄻ -> ㄹ + ㅁ
        11 => (8, 7),  // ㄼ -> ㄹ + ㅂ
        12 => (8, 9),  // ㄽ -> ㄹ + ㅅ
        13 => (8, 16), // ㄾ -> ㄹ + ㅌ
        14 => (8, 17), // ㄿ -> ㄹ + ㅍ
        15 => (8, 18), // ㅀ -> ㄹ + ㅎ
        16 => (0, 6),  // ㅁ
        17 => (0, 7),  // ㅂ
        18 => (17, 9), // ㅄ -> ㅂ + ㅅ
        19 => (0, 9),  // ㅅ
        20 => (0, 10), // ㅆ
        22 => (0, 12), // ㅈ
        23 => (0, 14), // ㅊ
        24 => (0, 15), // ㅋ
        25 => (0, 16), // ㅌ
        26 => (0, 17), // ㅍ
        27 => (0, 18), // ㅎ
        _ => (0, 11),  // ㅇ (21) and fallback
    }
}

/// Korean 2-Set (Dubeolsik) Hangul `InputMethod`.
#[derive(Debug, Clone)]
pub struct HangulInputMethod {
    descriptor: InputMethodDescriptor,
    state: HangulState,
    cached_preedit: Option<Preedit>,
}

impl Default for HangulInputMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl HangulInputMethod {
    pub fn new() -> Self {
        Self {
            descriptor: InputMethodDescriptor {
                id: "ko.hangul".to_owned(),
                language_tag: "ko-KR".to_owned(),
                display_name: "한국어 (두벌식)".to_owned(),
                capabilities: ImeCapabilities {
                    uses_composition: true,
                    provides_candidates: false,
                    supports_word_recomposition: false,
                },
            },
            state: HangulState::Empty,
            cached_preedit: None,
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

    fn set_state(&mut self, next: HangulState) -> Preedit {
        self.state = next;
        let text = next.render().map_or_else(String::new, |c| c.to_string());
        let preedit = Preedit::at_end(text);
        self.cached_preedit = Some(preedit.clone());
        preedit
    }

    fn commit_and_preedit(&mut self, committed: String, next: HangulState) -> ImeDecision {
        let next_preedit = self.set_state(next);
        ImeDecision::Commit {
            text: committed,
            remaining_preedit: Some(next_preedit),
            candidates: Vec::new(),
            passthrough_trigger: false,
        }
    }

    fn update_only(&mut self, next: HangulState) -> ImeDecision {
        let preedit = self.set_state(next);
        ImeDecision::UpdatePreedit {
            preedit,
            candidates: Vec::new(),
        }
    }

    fn step_jamo(&mut self, jamo: JamoInput) -> ImeDecision {
        match jamo {
            JamoInput::Consonant(next_l) => self.step_consonant(next_l),
            JamoInput::Vowel(next_v) => self.step_vowel(next_v),
        }
    }

    fn step_consonant(&mut self, next_l: u8) -> ImeDecision {
        match self.state {
            HangulState::Empty => self.update_only(HangulState::Choseong(next_l)),
            HangulState::Choseong(prev_l) => self.commit_and_preedit(
                CHOSEONG_COMPAT[usize::from(prev_l)].to_string(),
                HangulState::Choseong(next_l),
            ),
            HangulState::Jungseong(v1) => self.commit_and_preedit(
                JUNGSEONG_COMPAT[usize::from(v1)].to_string(),
                HangulState::Choseong(next_l),
            ),
            HangulState::Lv { l, v, v_prev } => {
                if let Some(t) = choseong_to_jongseong(next_l) {
                    self.update_only(HangulState::Lvt { l, v, v_prev, t })
                } else {
                    let committed = compose_syllable(l, v, 0).unwrap_or('가').to_string();
                    self.commit_and_preedit(committed, HangulState::Choseong(next_l))
                }
            }
            HangulState::Lvt { l, v, v_prev, t } => {
                if let Some(compound_t) = combine_jongseong(t, next_l) {
                    self.update_only(HangulState::Lvt {
                        l,
                        v,
                        v_prev,
                        t: compound_t,
                    })
                } else {
                    let committed = compose_syllable(l, v, t).unwrap_or('각').to_string();
                    self.commit_and_preedit(committed, HangulState::Choseong(next_l))
                }
            }
        }
    }

    fn step_vowel(&mut self, next_v: u8) -> ImeDecision {
        match self.state {
            HangulState::Empty => self.update_only(HangulState::Jungseong(next_v)),
            HangulState::Choseong(l) => self.update_only(HangulState::Lv {
                l,
                v: next_v,
                v_prev: None,
            }),
            HangulState::Jungseong(v1) => {
                if let Some(combined) = combine_vowels(v1, next_v) {
                    self.update_only(HangulState::Jungseong(combined))
                } else {
                    self.commit_and_preedit(
                        JUNGSEONG_COMPAT[usize::from(v1)].to_string(),
                        HangulState::Jungseong(next_v),
                    )
                }
            }
            HangulState::Lv { l, v, v_prev } => {
                if v_prev.is_none() {
                    if let Some(combined) = combine_vowels(v, next_v) {
                        return self.update_only(HangulState::Lv {
                            l,
                            v: combined,
                            v_prev: Some(v),
                        });
                    }
                }
                let committed = compose_syllable(l, v, 0).unwrap_or('가').to_string();
                self.commit_and_preedit(committed, HangulState::Jungseong(next_v))
            }
            HangulState::Lvt { l, v, t, .. } => {
                // Jongseong split: `한` + `ㅏ` -> commit `하`, preedit `나`; `닭` + `ㅏ` -> commit `달`, preedit `가`.
                let (rem_t, moved_l) = split_jongseong(t);
                let committed = compose_syllable(l, v, rem_t).unwrap_or('가').to_string();
                self.commit_and_preedit(
                    committed,
                    HangulState::Lv {
                        l: moved_l,
                        v: next_v,
                        v_prev: None,
                    },
                )
            }
        }
    }

    fn backspace_jamo(&mut self) -> ImeDecision {
        match self.state {
            HangulState::Empty => ImeDecision::PassThrough,
            HangulState::Choseong(_) | HangulState::Jungseong(_) => {
                self.reset();
                ImeDecision::CancelPreedit
            }
            HangulState::Lv { l, v_prev, .. } => {
                let next = match v_prev {
                    Some(base_v) => HangulState::Lv {
                        l,
                        v: base_v,
                        v_prev: None,
                    },
                    None => HangulState::Choseong(l),
                };
                let preedit = self.set_state(next);
                ImeDecision::UpdatePreedit {
                    preedit,
                    candidates: Vec::new(),
                }
            }
            HangulState::Lvt { l, v, v_prev, t } => {
                let (rem_t, _) = split_jongseong(t);
                let next = if rem_t == 0 {
                    HangulState::Lv { l, v, v_prev }
                } else {
                    HangulState::Lvt {
                        l,
                        v,
                        v_prev,
                        t: rem_t,
                    }
                };
                let preedit = self.set_state(next);
                ImeDecision::UpdatePreedit {
                    preedit,
                    candidates: Vec::new(),
                }
            }
        }
    }
}

impl InputMethod for HangulInputMethod {
    fn descriptor(&self) -> &InputMethodDescriptor {
        &self.descriptor
    }

    fn is_composing(&self) -> bool {
        self.state != HangulState::Empty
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
                if let Some(jamo) = map_dubeolsik(*ch) {
                    self.step_jamo(jamo)
                } else if let Some(committed) = self.flush_composition() {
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
            LogicalKey::Backspace => self.backspace_jamo(),
            LogicalKey::Escape => {
                if self.is_composing() {
                    self.reset();
                    ImeDecision::CancelPreedit
                } else {
                    ImeDecision::PassThrough
                }
            }
            LogicalKey::Space | LogicalKey::Enter | LogicalKey::Tab | LogicalKey::Text(_) => {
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

    fn flush_composition(&mut self) -> Option<String> {
        let rendered = self.state.render()?;
        self.reset();
        Some(rendered.to_string())
    }

    fn reset(&mut self) {
        self.state = HangulState::Empty;
        self.cached_preedit = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pluriaboard_keyboard_engine::{
        AutoCapMode, InputContext, KeyAction, KeyEvent, KeyboardEngine, KeyboardLayout,
        PluriaboardEngine,
    };
    use pluriaboard_text_engine::{GraphemeTextBuffer, HostCapabilities, SurroundingSnapshot};

    fn type_hangul(keys: &str, caps: HostCapabilities) -> String {
        let mut engine = PluriaboardEngine::with_components(
            Box::new(GraphemeTextBuffer::default()),
            Box::new(HangulInputMethod::new()),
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

        for ch in keys.chars() {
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
    fn composes_korean_phrases_syllable_splits_and_compound_batchim() {
        for caps in [HostCapabilities::android(), HostCapabilities::ios()] {
            // "안녕하세요" = d k s s u d g k t p d y
            assert_eq!(type_hangul("dkssudgktpdy", caps), "안녕하세요");
            // "한국어" = g k s r n r d j (includes Jongseong split `국` + `ㅇ` vs `ㄱ`+`어`)
            assert_eq!(type_hangul("gksrnrdj", caps), "한국어");
            // `한` (`gks`) + `ㅏ` (`k`) -> Jongseong split -> `하나`!
            assert_eq!(type_hangul("gksk", caps), "하나");
            // Compound batchim split: `닭` (`ekfr`) + `ㅏ` (`k`) -> `달가`!
            assert_eq!(type_hangul("ekfrk", caps), "달가");
            // Compound vowel + fortis consonant: `꽃` (`Rhc`)
            assert_eq!(type_hangul("Rhc", caps), "꽃");
        }
    }

    #[test]
    fn sub_jamo_backspace_decomposes_step_by_step() {
        let caps = HostCapabilities::android();
        // `닭` (`ekfr`) + 1 backspace -> `달`
        assert_eq!(type_hangul("ekfr\u{0008}", caps), "달");
        // `닭` (`ekfr`) + 2 backspaces -> `다`
        assert_eq!(type_hangul("ekfr\u{0008}\u{0008}", caps), "다");
        // `과` (`rhk`) + 1 backspace -> `고`
        assert_eq!(type_hangul("rhk\u{0008}", caps), "고");
    }
}
