//! Tày language (`Tiếng Tày`, ISO 639-3 `tyz`) InputMethods for Pluriaboard:
//! 1. **`TayAlphabetInputMethod` (`tyz.tay`)** — 1961 Tày Latin Alphabet (*Chữ Tày Quốc ngữ*),
//!    supporting `sl-`, `bj-`, `pj-`, `phj-`, initial `f-` (`fạ`, `fừn`), `-ẩư` (`khẩư`, `mẩư`),
//!    and long `oo` (`bjoóc`, `noọng`) with `RecomposeWord` backtracking.
//! 2. **`TayNomInputMethod` (`tyz.nom`)** — Traditional **Chữ Nôm Tày (`𡨸喃齊`)** ideograph input
//!    converting Tày Quốc ngữ syllables into authentic Nôm Tày characters (`淰` nặm, `岜` pja/phja,
//!    `欄` rườn, `那` nà, `戀` lượn, `傷` slương, `𡨸` slư, `𠊛` cần, `𡗶` fạ).

pub mod syllable;

use pluriaboard_keyboard_engine::{
    Candidate, CandidateKind, ImeCapabilities, ImeDecision, ImeViewContext, InputFieldType,
    InputMethod, InputMethodDescriptor, LogicalKey,
};
use pluriaboard_text_engine::{trailing_word_graphemes, Preedit};

use crate::syllable::TaySyllableBuffer;

/// Sorted `.rodata` NFC lowercase Tày reading -> `&[(Chữ Nôm Tày ideograph, Vietnamese/English gloss)]`.
const TAY_NOM_LEXICON: &[(&str, &[(&str, &str)])] = &[
    ("bjoóc", &[("花", "hoa"), ("華", "hoa")]),
    ("bản", &[("版", "bản làng"), ("本", "bản"), ("村", "thôn bản")]),
    ("chết", &[("七", "bảy / 7")]),
    ("cần", &[("𠊛", "người"), ("勤", "người (Nôm âm)"), ("人", "nhân")]),
    ("cẩu", &[("九", "chín / 9")]),
    ("cẩư", &[("近", "gần")]),
    ("fạ", &[("𡗶", "trời"), ("天", "thiên"), ("法", "trời (Nôm âm)")]),
    ("fằn", &[("夢", "giấc mơ"), ("種", "hạt giống")]),
    ("fầy", &[("𤄯", "lửa"), ("火", "hỏa")]),
    ("fừn", &[("薪", "củi"), ("柴", "củi")]),
    ("hả", &[("五", "năm / 5")]),
    ("hẩư", &[("許", "cho"), ("給", "cấp/cho")]),
    ("hốc", &[("六", "sáu / 6")]),
    ("khẩư", &[("𠓨", "vào"), ("入", "nhập/vào"), ("口", "khẩu")]),
    ("kin", &[("咹", "ăn"), ("喫", "ăn"), ("食", "thực")]),
    ("lục", &[("𡥵", "con"), ("子", "tử"), ("六", "lục")]),
    ("lượn", &[("戀", "hát lượn"), ("歌", "ca")]),
    ("mja", &[("刀", "dao phát")]),
    ("mạy", &[("木", "cây/gỗ"), ("梅", "cây (Nôm âm)")]),
    ("mẻ", &[("媄", "mẹ"), ("母", "mẫu")]),
    ("mẩư", &[("新", "mới"), ("枚", "mới (Nôm âm)")]),
    ("mừa", &[("回", "về"), ("歸", "quy/về")]),
    ("mường", &[("猛", "mường"), ("芒", "mường"), ("鄉", "quê hương")]),
    ("noọng", &[("濃", "em"), ("弟", "em trai"), ("妹", "em gái")]),
    ("nà", &[("那", "ruộng"), ("田", "điền")]),
    ("nôm", &[("喃", "Nôm")]),
    ("nặm", &[("淰", "nước"), ("𣳔", "nước"), ("水", "thủy")]),
    ("nẩư", &[("內", "trong")]),
    ("phja", &[("岜", "núi đá"), ("山", "sơn")]),
    ("pja", &[("岜", "núi đá"), ("魚", "cá")]),
    ("pây", &[("𢴍", "đi"), ("去", "khứ/đi"), ("悲", "đi (Nôm âm)")]),
    ("pò", &[("父", "cha/bố"), ("爸", "bố")]),
    ("pẹt", &[("八", "tám / 8")]),
    ("pỉ", &[("兄", "anh"), ("姉", "chị")]),
    ("rườn", &[("欄", "nhà sàn"), ("家", "nhà")]),
    ("slao", &[("女", "thiếu nữ")]),
    ("slong", &[("雙", "hai / 2"), ("二", "nhị")]),
    ("slàm", &[("三", "ba / 3")]),
    ("slí", &[("四", "bốn / 4")]),
    ("slíp", &[("十", "mười / 10")]),
    ("slư", &[("𡨸", "chữ"), ("書", "sách/chữ")]),
    ("slương", &[("傷", "thương/yêu"), ("愛", "yêu")]),
    ("tày", &[("齊", "Tày"), ("岱", "Tày")]),
    ("tẩư", &[("底", "dưới")]),
    ("đin", &[("𡐙", "đất"), ("地", "địa"), ("田", "đất")]),
    ("đều", &[("一", "một / 1")]),
];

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

// ---------------------------------------------------------------------------
// 1. Tày Latin Alphabet InputMethod (`tyz.tay`)
// ---------------------------------------------------------------------------

/// Tày Latin Alphabet (*Chữ Tày Quốc ngữ*) `InputMethod`.
#[derive(Debug, Clone)]
pub struct TayAlphabetInputMethod {
    descriptor: InputMethodDescriptor,
    syllable: TaySyllableBuffer,
    cached_preedit: Option<Preedit>,
}

impl Default for TayAlphabetInputMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl TayAlphabetInputMethod {
    pub fn new() -> Self {
        Self {
            descriptor: InputMethodDescriptor {
                id: "tyz.tay".to_owned(),
                language_tag: "tyz-Latn".to_owned(),
                display_name: "Tiếng Tày (Chữ Tày)".to_owned(),
                capabilities: ImeCapabilities {
                    uses_composition: true,
                    provides_candidates: false,
                    supports_word_recomposition: true,
                },
            },
            syllable: TaySyllableBuffer::new(),
            cached_preedit: None,
        }
    }

    fn sync_preedit(&mut self) -> Preedit {
        let preedit = Preedit::at_end(self.syllable.render());
        self.cached_preedit = Some(preedit.clone());
        preedit
    }

    fn try_recompose_on_backspace(&mut self, committed_before: &str) -> Option<ImeDecision> {
        let (word, word_graphemes) = trailing_word_graphemes(committed_before);
        if word_graphemes <= 1 {
            return None;
        }
        let mut candidate = TaySyllableBuffer::from_committed_word(word)?;
        if !candidate.pop_last() {
            return None;
        }
        self.syllable = candidate;
        let preedit = self.sync_preedit();
        Some(ImeDecision::RecomposeWord {
            delete_before_graphemes: word_graphemes,
            preedit,
            candidates: Vec::new(),
        })
    }
}

impl InputMethod for TayAlphabetInputMethod {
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
        if should_bypass_field(ctx.field_type) {
            return ImeDecision::PassThrough;
        }

        match key {
            LogicalKey::Char(ch) => {
                if self.syllable.feed_telex_char(*ch) {
                    let preedit = self.sync_preedit();
                    ImeDecision::UpdatePreedit {
                        preedit,
                        candidates: Vec::new(),
                    }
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
            LogicalKey::Backspace => {
                if !self.syllable.is_empty() {
                    if self.syllable.pop_last() {
                        let preedit = self.sync_preedit();
                        ImeDecision::UpdatePreedit {
                            preedit,
                            candidates: Vec::new(),
                        }
                    } else {
                        self.reset();
                        ImeDecision::CancelPreedit
                    }
                } else if let Some(recompose) =
                    self.try_recompose_on_backspace(ctx.committed_before)
                {
                    recompose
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
            LogicalKey::Escape => {
                if self.is_composing() {
                    self.reset();
                    ImeDecision::CancelPreedit
                } else {
                    ImeDecision::PassThrough
                }
            }
        }
    }

    fn flush_composition(&mut self) -> Option<String> {
        if self.syllable.is_empty() {
            return None;
        }
        let text = self.syllable.render();
        self.reset();
        Some(text)
    }

    fn reset(&mut self) {
        self.syllable.clear();
        self.cached_preedit = None;
    }
}

// ---------------------------------------------------------------------------
// 2. Chữ Nôm Tày InputMethod (`tyz.nom` — 𡨸喃齊)
// ---------------------------------------------------------------------------

/// Chữ Nôm Tày (`𡨸喃齊`) ideograph `InputMethod`.
#[derive(Debug, Clone)]
pub struct TayNomInputMethod {
    descriptor: InputMethodDescriptor,
    syllable: TaySyllableBuffer,
    cached_preedit: Option<Preedit>,
    cached_candidates: Vec<Candidate>,
}

impl Default for TayNomInputMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl TayNomInputMethod {
    pub fn new() -> Self {
        Self {
            descriptor: InputMethodDescriptor {
                id: "tyz.nom".to_owned(),
                language_tag: "tyz-Hani".to_owned(),
                display_name: "Chữ Nôm Tày (𡨸喃齊)".to_owned(),
                capabilities: ImeCapabilities {
                    uses_composition: true,
                    provides_candidates: true,
                    supports_word_recomposition: false,
                },
            },
            syllable: TaySyllableBuffer::new(),
            cached_preedit: None,
            cached_candidates: Vec::new(),
        }
    }

    fn rebuild_state(&mut self) -> (Preedit, Vec<Candidate>) {
        let latin = self.syllable.render();
        let lookup = latin.to_lowercase();
        let preedit = Preedit::at_end(latin.clone());

        let mut candidates = Vec::new();

        if let Ok(idx) = TAY_NOM_LEXICON.binary_search_by_key(&lookup.as_str(), |&(k, _)| k) {
            for &(ideograph, gloss) in TAY_NOM_LEXICON[idx].1 {
                candidates.push(Candidate {
                    text: ideograph.to_owned(),
                    annotation: Some(format!("{lookup} · {gloss}")),
                    kind: CandidateKind::Conversion,
                });
            }
        }

        if candidates.len() < 6 && !lookup.is_empty() {
            for &(reading, entries) in TAY_NOM_LEXICON {
                if reading != lookup && reading.starts_with(&lookup) {
                    for &(ideograph, gloss) in entries {
                        if !candidates.iter().any(|c| c.text == ideograph) {
                            candidates.push(Candidate {
                                text: ideograph.to_owned(),
                                annotation: Some(format!("{reading} · {gloss}")),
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

        if !latin.is_empty() {
            candidates.push(Candidate {
                text: latin,
                annotation: Some("Chữ Tày".to_owned()),
                kind: CandidateKind::Conversion,
            });
        }

        self.cached_preedit = Some(preedit.clone());
        self.cached_candidates.clone_from(&candidates);
        (preedit, candidates)
    }
}

impl InputMethod for TayNomInputMethod {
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
        if should_bypass_field(ctx.field_type) {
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
                if self.syllable.feed_telex_char(*ch) {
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
                    let text = self
                        .cached_candidates
                        .first()
                        .map_or_else(|| self.syllable.render(), |c| c.text.clone());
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
                    let text = self.syllable.render();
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
            .map_or_else(|| self.syllable.render(), |c| c.text.clone());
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
    use pluriaboard_text_engine::{GraphemeTextBuffer, HostCapabilities, SurroundingSnapshot};

    #[test]
    fn tay_nom_lexicon_is_strictly_sorted() {
        for pair in TAY_NOM_LEXICON.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "TAY_NOM_LEXICON out of order: '{}' >= '{}'",
                pair[0].0,
                pair[1].0
            );
        }
    }

    #[test]
    fn tay_alphabet_composes_tay_clusters_f_onset_au_glide_and_long_oo() {
        let mut engine = PluriaboardEngine::with_components(
            Box::new(GraphemeTextBuffer::default()),
            Box::new(TayAlphabetInputMethod::new()),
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

        let sentence = "sluongw faj fuwnf khaauwr bjoocs ";
        for ch in sentence.chars() {
            let action = if ch == ' ' {
                KeyAction::Space
            } else {
                KeyAction::Character(ch)
            };
            engine.handle_key(KeyEvent::KeyPress {
                action,
                is_repeat: false,
            });
        }
        // Wait: `bjoocs` has 2 `o`s -> `bjôc` -> `bjốc`; 3 `o`s `bjooocs` -> `bjoóc`!
        assert_eq!(
            engine.buffer().text_before_cursor(),
            "slương fạ fừn khẩư bjốc "
        );

        for ch in "bjooocs ".chars() {
            let action = if ch == ' ' {
                KeyAction::Space
            } else {
                KeyAction::Character(ch)
            };
            engine.handle_key(KeyEvent::KeyPress {
                action,
                is_repeat: false,
            });
        }
        assert_eq!(
            engine.buffer().text_before_cursor(),
            "slương fạ fừn khẩư bjốc bjoóc "
        );
    }

    #[test]
    fn tay_nom_converts_tay_syllables_into_chu_nom_tay_ideographs() {
        let mut engine = PluriaboardEngine::with_components(
            Box::new(GraphemeTextBuffer::default()),
            Box::new(TayNomInputMethod::new()),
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

        // `sluw ` (`slư` -> `𡨸`) + `noom ` (`nôm` -> `喃`) + `tayf ` (`tày` -> `齊`) + `nawmj ` (`nặm` -> `淰`)
        for ch in "sluw noom tayf nawmj ".chars() {
            let action = if ch == ' ' {
                KeyAction::Space
            } else {
                KeyAction::Character(ch)
            };
            engine.handle_key(KeyEvent::KeyPress {
                action,
                is_repeat: false,
            });
        }
        assert_eq!(engine.buffer().text_before_cursor(), "𡨸喃齊淰");
    }
}
