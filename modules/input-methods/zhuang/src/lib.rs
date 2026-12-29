//! Zhuang (`Vahcuengh` / 壮语 / 古壮字) `InputMethod` for Pluriaboard.
//!
//! Unifies all three historical and modern Zhuang writing conventions in one zero-heap-bloat module:
//! 1. **1982 Standard Latin Vahcuengh** (ASCII letter-tones `z, j, x, q, h`, e.g., `vahcuengh`, `mwngz`, `raemx`) — default on Space.
//! 2. **Sawndip (`古壮字`)** traditional Zhuang ideographs (`話僮`, `淰`, `岜`, `那`, `欄`, `佈`) in the candidate bar.
//! 3. **1957 Classical Sawcuengh Unicode orthography** (`vɑhcueŋh` / `mɯngƨ` with `ɯ` and tone letters `ƨ, з, ч, ƽ, ƅ`) generated algorithmically.

use pluriaboard_keyboard_engine::{
    Candidate, CandidateKind, ImeCapabilities, ImeDecision, ImeViewContext, InputFieldType,
    InputMethod, InputMethodDescriptor, LogicalKey,
};
use pluriaboard_text_engine::Preedit;

/// Sorted `.rodata` 1982 Standard Zhuang -> `(Sawndip ideographs, gloss)`.
const ZHUANG_SAWNDIP_LEXICON: &[(&str, &[(&str, &str)])] = &[
    ("bae", &[("去", "go")]),
    ("baenz", &[("成", "become")]),
    ("banj", &[("村", "village"), ("版", "village")]),
    ("bi", &[("年", "year")]),
    ("boux", &[("佈", "person")]),
    ("bya", &[("岜", "mountain"), ("魚", "fish")]),
    ("coenz", &[("句", "word/phrase")]),
    ("cuengh", &[("僮", "Zhuang"), ("壮", "Zhuang")]),
    ("da", &[("河", "river")]),
    ("daeuj", &[("來", "come")]),
    ("daengz", &[("到", "arrive")]),
    ("dah", &[("河", "river")]),
    ("de", &[("他", "he/she")]),
    ("doeng", &[("峒", "valley")]),
    ("doengz", &[("同", "same")]),
    ("faex", &[("木", "tree/wood")]),
    ("feiz", &[("火", "fire")]),
    ("fwn", &[("雨", "rain")]),
    ("gaj", &[("殺", "kill")]),
    ("geq", &[("老", "old")]),
    ("gij", &[("的", "classifier")]),
    ("gonq", &[("先", "before")]),
    ("gou", &[("𠊎", "I/me"), ("我", "I/me")]),
    ("guhhong", &[("做工", "work")]),
    ("gwn", &[("喫", "eat"), ("食", "eat")]),
    ("gyaj", &[("秧", "seedling")]),
    ("gyoengq", &[("群", "plural")]),
    ("haeux", &[("穀", "grain/rice")]),
    ("haex", &[("給", "give")]),
    ("hawj", &[("給", "give")]),
    ("hwnz", &[("夜", "night")]),
    ("laj", &[("下", "below")]),
    ("lawz", &[("哪", "which")]),
    ("lug", &[("子", "child")]),
    ("mbaj", &[("瘋", "crazy")]),
    ("mbanj", &[("村", "village"), ("版", "village")]),
    ("mbouj", &[("不", "not"), ("否", "not")]),
    ("mboq", &[("泉", "spring")]),
    ("mbwn", &[("天", "sky")]),
    ("meh", &[("母", "mother")]),
    ("moq", &[("新", "new")]),
    ("mou", &[("豬", "pig")]),
    ("mwngz", &[("蒙", "you"), ("你", "you")]),
    ("na", &[("那", "paddy field")]),
    ("naj", &[("那", "paddy/face"), ("面", "face")]),
    ("ndaej", &[("得", "obtain/can")]),
    ("ndaw", &[("內", "inside")]),
    ("ndei", &[("好", "good")]),
    ("ndoeng", &[("林", "forest")]),
    ("ndwen", &[("月", "month/moon")]),
    ("ngoenz", &[("日", "day")]),
    ("noix", &[("少", "small/little")]),
    ("nuengx", &[("弟", "younger sibling"), ("妹", "younger sister")]),
    ("ok", &[("出", "exit")]),
    ("ox", &[("出", "exit")]),
    ("raemx", &[("淰", "water"), ("水", "water")]),
    ("ranz", &[("欄", "house"), ("家", "house")]),
    ("roeg", &[("鳥", "bird")]),
    ("roen", &[("路", "road")]),
    ("roengz", &[("下", "descend")]),
    ("rox", &[("知", "know")]),
    ("saw", &[("書", "book/script"), ("字", "character")]),
    ("sawcuengh", &[("書僮", "Zhuang script")]),
    ("sawndip", &[("字生", "Sawndip")]),
    ("song", &[("雙", "two"), ("二", "two")]),
    ("vah", &[("話", "language/speech")]),
    ("vahcuengh", &[("話僮", "Zhuang language")]),
    ("vaiz", &[("牛", "buffalo")]),
    ("vunz", &[("人", "person")]),
    ("youq", &[("在", "at/live")]),
];

/// Convert a 1982 Standard Latin Zhuang token into 1957 Classical Sawcuengh Unicode orthography
/// (`w` -> `ɯ`, `oe` -> `ɵ`, `ae` -> `ə`, and final letter-tones `z/j/x/q/h` -> `ƨ/з/ч/ƽ/ƅ`).
pub fn to_1957_sawcuengh(word: &str) -> Option<String> {
    if word.len() < 2 || !word.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }

    let lower = word.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let last = bytes[bytes.len() - 1];
    let has_vowel = bytes[..bytes.len() - 1]
        .iter()
        .any(|b| matches!(b, b'a' | b'e' | b'i' | b'o' | b'u' | b'w' | b'y'));

    let (stem, tone_suffix) = if has_vowel {
        match last {
            b'z' => (&lower[..lower.len() - 1], Some('ƨ')),
            b'j' => (&lower[..lower.len() - 1], Some('з')),
            b'x' => (&lower[..lower.len() - 1], Some('ч')),
            b'q' => (&lower[..lower.len() - 1], Some('ƽ')),
            b'h' => (&lower[..lower.len() - 1], Some('ƅ')),
            _ => (lower.as_str(), None),
        }
    } else {
        (lower.as_str(), None)
    };

    let mut out = stem
        .replace("ae", "ə")
        .replace("oe", "ɵ")
        .replace("ng", "ŋ")
        .replace('w', "ɯ");

    if let Some(t) = tone_suffix {
        out.push(t);
    }

    (out != lower).then_some(out)
}

/// Zhuang (`Vahcuengh`) `InputMethod`.
#[derive(Debug, Clone)]
pub struct ZhuangInputMethod {
    descriptor: InputMethodDescriptor,
    buffer: String,
    cached_preedit: Option<Preedit>,
    cached_candidates: Vec<Candidate>,
}

impl Default for ZhuangInputMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl ZhuangInputMethod {
    pub fn new() -> Self {
        Self {
            descriptor: InputMethodDescriptor {
                id: "za.zhuang".to_owned(),
                language_tag: "za-Latn".to_owned(),
                display_name: "Vahcuengh (壮语)".to_owned(),
                capabilities: ImeCapabilities {
                    uses_composition: true,
                    provides_candidates: true,
                    supports_word_recomposition: false,
                },
            },
            buffer: String::new(),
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

    fn rebuild_state(&mut self) -> (Preedit, Vec<Candidate>) {
        let preedit = Preedit::at_end(self.buffer.clone());
        let lower = self.buffer.to_ascii_lowercase();
        let mut candidates = Vec::new();

        // 1. Standard 1982 Latin Vahcuengh first (so Space commits Latin Vahcuengh seamlessly).
        if !self.buffer.is_empty() {
            candidates.push(Candidate {
                text: self.buffer.clone(),
                annotation: Some("Vahcuengh".to_owned()),
                kind: CandidateKind::Conversion,
            });
        }

        // 2. Exact Sawndip ideograph matches (`古壮字`).
        if let Ok(idx) =
            ZHUANG_SAWNDIP_LEXICON.binary_search_by_key(&lower.as_str(), |&(k, _)| k)
        {
            for &(ideograph, gloss) in ZHUANG_SAWNDIP_LEXICON[idx].1 {
                candidates.push(Candidate {
                    text: ideograph.to_owned(),
                    annotation: Some(format!("Sawndip · {gloss}")),
                    kind: CandidateKind::Conversion,
                });
            }
        }

        // 3. Classical 1957 Sawcuengh Unicode orthography (`ɯ`, `ŋ`, `ƨ/з/ч/ƽ/ƅ`).
        if let Some(classical) = to_1957_sawcuengh(&self.buffer) {
            candidates.push(Candidate {
                text: classical,
                annotation: Some("1957 Sawcuengh".to_owned()),
                kind: CandidateKind::Conversion,
            });
        }

        self.cached_preedit = Some(preedit.clone());
        self.cached_candidates.clone_from(&candidates);
        (preedit, candidates)
    }
}

impl InputMethod for ZhuangInputMethod {
    fn descriptor(&self) -> &InputMethodDescriptor {
        &self.descriptor
    }

    fn is_composing(&self) -> bool {
        !self.buffer.is_empty()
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
                // Digits `1..=9` select candidates directly (1982 Zhuang uses letter tones z/j/x/q/h).
                if self.is_composing() && ('1'..='9').contains(ch) {
                    let idx = (*ch as usize) - ('1' as usize);
                    if idx < self.cached_candidates.len() {
                        return self.select_candidate(idx, ctx);
                    }
                }

                if ch.is_ascii_alphabetic() {
                    self.buffer.push(*ch);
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
                if self.buffer.pop().is_none() {
                    return ImeDecision::PassThrough;
                }
                if self.buffer.is_empty() {
                    self.reset();
                    ImeDecision::CancelPreedit
                } else {
                    let (preedit, candidates) = self.rebuild_state();
                    ImeDecision::UpdatePreedit {
                        preedit,
                        candidates,
                    }
                }
            }
            LogicalKey::Space | LogicalKey::Enter | LogicalKey::Tab | LogicalKey::Text(_) => {
                if let Some(committed) = self.flush_composition() {
                    // Space commits standard 1982 Latin Vahcuengh and inserts the space.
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
        let text = std::mem::take(&mut self.buffer);
        self.reset();
        Some(text)
    }

    fn reset(&mut self) {
        self.buffer.clear();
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
    fn zhuang_lexicon_is_strictly_sorted() {
        for pair in ZHUANG_SAWNDIP_LEXICON.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "ZHUANG_SAWNDIP_LEXICON out of order: '{}' >= '{}'",
                pair[0].0,
                pair[1].0
            );
        }
    }

    #[test]
    fn zhuang_supports_1982_latin_sawndip_and_1957_sawcuengh() {
        let mut engine = PluriaboardEngine::with_components(
            Box::new(GraphemeTextBuffer::default()),
            Box::new(ZhuangInputMethod::new()),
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

        let mut eff = None;
        for ch in "raemx".chars() {
            eff = Some(engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Character(ch),
                is_repeat: false,
            }));
        }
        let cands = eff.unwrap().candidates.unwrap();
        assert_eq!(cands[0].text, "raemx");
        assert!(cands.iter().any(|c| c.text == "淰"));
        assert!(cands.iter().any(|c| c.text == "rəmч"));

        // Select Sawndip "淰" (`2` -> index 1)
        engine.select_candidate(1);
        assert_eq!(engine.buffer().text_before_cursor(), "淰");

        // Standard Latin Vahcuengh sentence flow on Space
        for ch in "mwngz".chars() {
            engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Character(ch),
                is_repeat: false,
            });
        }
        engine.handle_key(KeyEvent::KeyPress {
            action: KeyAction::Space,
            is_repeat: false,
        });
        assert_eq!(engine.buffer().text_before_cursor(), "淰mwngz ");
    }
}
