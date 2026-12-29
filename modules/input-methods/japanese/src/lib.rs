//! Japanese Romaji-to-Kana & Kanji `InputMethod` for Pluriaboard.
//!
//! Converts Hepburn and Kunrei-shiki Romaji into Hiragana in real time (including Sokuon
//! geminate consonants `っ`, Yoon palatalized glides `きゃ/しゃ/ちゃ`, and syllabic `ん`),
//! while offering `.rodata` Kanji phrase conversions, Hiragana, and algorithmic Katakana
//! candidates with zero startup heap allocations.

use pluriaboard_keyboard_engine::{
    Candidate, CandidateKind, ImeCapabilities, ImeDecision, ImeViewContext, InputFieldType,
    InputMethod, InputMethodDescriptor, LogicalKey,
};
use pluriaboard_text_engine::Preedit;

/// Static Romaji -> Hiragana syllable rules ordered longest-first for greedy matching.
const ROMAJI_TABLE: &[(&str, &str)] = &[
    // 4-char sequences
    ("ltsu", "っ"),
    ("xtsu", "っ"),
    // 3-char sequences
    ("kya", "きゃ"),
    ("kyu", "きゅ"),
    ("kyo", "きょ"),
    ("sha", "しゃ"),
    ("shu", "しゅ"),
    ("sho", "しょ"),
    ("sya", "しゃ"),
    ("syu", "しゅ"),
    ("syo", "しょ"),
    ("shi", "し"),
    ("cha", "ちゃ"),
    ("chu", "ちゅ"),
    ("cho", "ちょ"),
    ("tya", "ちゃ"),
    ("tyu", "ちゅ"),
    ("tyo", "ちょ"),
    ("chi", "ち"),
    ("tsu", "つ"),
    ("nya", "にゃ"),
    ("nyu", "にゅ"),
    ("nyo", "にょ"),
    ("hya", "ひゃ"),
    ("hyu", "ひゅ"),
    ("hyo", "ひょ"),
    ("mya", "みゃ"),
    ("myu", "みゅ"),
    ("myo", "みょ"),
    ("rya", "りゃ"),
    ("ryu", "りゅ"),
    ("ryo", "りょ"),
    ("gya", "ぎゃ"),
    ("gyu", "ぎゅ"),
    ("gyo", "ぎょ"),
    ("jya", "じゃ"),
    ("jyu", "じゅ"),
    ("jyo", "じょ"),
    ("zya", "じゃ"),
    ("zyu", "じゅ"),
    ("zyo", "じょ"),
    ("bya", "びゃ"),
    ("byu", "びゅ"),
    ("byo", "びょ"),
    ("pya", "ぴゃ"),
    ("pyu", "ぴゅ"),
    ("pyo", "ぴょ"),
    ("xtu", "っ"),
    ("ltu", "っ"),
    ("xya", "ゃ"),
    ("xyu", "ゅ"),
    ("xyo", "ょ"),
    // 2-char sequences
    ("ka", "か"),
    ("ki", "き"),
    ("ku", "く"),
    ("ke", "け"),
    ("ko", "こ"),
    ("sa", "さ"),
    ("si", "し"),
    ("su", "す"),
    ("se", "せ"),
    ("so", "そ"),
    ("ta", "た"),
    ("ti", "ち"),
    ("tu", "つ"),
    ("te", "て"),
    ("to", "と"),
    ("na", "な"),
    ("ni", "に"),
    ("nu", "ぬ"),
    ("ne", "ね"),
    ("no", "の"),
    ("ha", "は"),
    ("hi", "ひ"),
    ("fu", "ふ"),
    ("hu", "ふ"),
    ("he", "へ"),
    ("ho", "ほ"),
    ("ma", "ま"),
    ("mi", "み"),
    ("mu", "む"),
    ("me", "め"),
    ("mo", "も"),
    ("ya", "や"),
    ("yu", "ゆ"),
    ("yo", "よ"),
    ("ra", "ら"),
    ("ri", "り"),
    ("ru", "る"),
    ("re", "れ"),
    ("ro", "ろ"),
    ("wa", "わ"),
    ("wi", "ゐ"),
    ("we", "ゑ"),
    ("wo", "を"),
    ("nn", "ん"),
    ("n'", "ん"),
    ("ga", "が"),
    ("gi", "ぎ"),
    ("gu", "ぐ"),
    ("ge", "げ"),
    ("go", "ご"),
    ("za", "ざ"),
    ("ji", "じ"),
    ("zi", "じ"),
    ("zu", "ず"),
    ("ze", "ぜ"),
    ("zo", "ぞ"),
    ("da", "だ"),
    ("di", "ぢ"),
    ("du", "づ"),
    ("de", "で"),
    ("do", "ど"),
    ("ba", "ば"),
    ("bi", "び"),
    ("bu", "ぶ"),
    ("be", "べ"),
    ("bo", "ぼ"),
    ("pa", "ぱ"),
    ("pi", "ぴ"),
    ("pu", "ぷ"),
    ("pe", "ぺ"),
    ("po", "ぽ"),
    ("ja", "じゃ"),
    ("ju", "じゅ"),
    ("jo", "じょ"),
    ("xa", "ぁ"),
    ("xi", "ぃ"),
    ("xu", "ぅ"),
    ("xe", "ぇ"),
    ("xo", "ぉ"),
    // Single vowels & prolongation mark
    ("a", "あ"),
    ("i", "い"),
    ("u", "う"),
    ("e", "え"),
    ("o", "お"),
    ("-", "ー"),
];

/// Read-only `.rodata` Hiragana -> Kanji/word conversion entries.
/// Phase 4 augments this with memory-mapped (`mmap`) FST dictionaries.
const KANJI_LEXICON: &[(&str, &[&str])] = &[
    ("あい", &["愛", "合い"]),
    ("あさ", &["朝"]),
    ("あした", &["明日"]),
    ("ありがとう", &["ありがとう", "有難う"]),
    ("いえ", &["家"]),
    ("いま", &["今"]),
    ("うみ", &["海"]),
    ("えき", &["駅"]),
    ("おちゃ", &["お茶"]),
    ("おはよう", &["おはよう", "お早う"]),
    ("かぞく", &["家族"]),
    ("かわ", &["川", "河"]),
    ("がっこう", &["学校"]),
    ("きのう", &["昨日"]),
    ("きょう", &["今日", "京"]),
    ("くるま", &["車"]),
    ("こころ", &["心"]),
    ("ことば", &["言葉"]),
    ("こんにちは", &["こんにちは", "今日は"]),
    ("こんにちわ", &["こんにちは"]),
    ("こんばんは", &["こんばんは", "今晩は"]),
    ("さくら", &["桜"]),
    ("しごと", &["仕事"]),
    ("すき", &["好き"]),
    ("せかい", &["世界"]),
    ("せんせい", &["先生"]),
    ("そら", &["空"]),
    ("だいがく", &["大学"]),
    ("ちず", &["地図"]),
    ("つき", &["月"]),
    ("でんしゃ", &["電車"]),
    ("でんわ", &["電話"]),
    ("とうきょう", &["東京"]),
    ("ともだち", &["友達"]),
    ("なまえ", &["名前"]),
    ("にほん", &["日本"]),
    ("にほんご", &["日本語"]),
    ("ねこ", &["猫"]),
    ("はな", &["花", "話"]),
    ("はる", &["春"]),
    ("ひ", &["日", "火"]),
    ("ひと", &["人"]),
    ("べんきょう", &["勉強"]),
    ("ほん", &["本"]),
    ("まち", &["町", "街"]),
    ("みず", &["水"]),
    ("みち", &["道"]),
    ("やま", &["山"]),
    ("ゆき", &["雪"]),
    ("よる", &["夜"]),
    ("わたし", &["私"]),
];

/// Convert a Hiragana string into Katakana (`U+3041..=U+3096` -> `U+30A1..=U+30F6`).
pub fn hiragana_to_katakana(input: &str) -> String {
    input
        .chars()
        .map(|ch| {
            let cp = u32::from(ch);
            if (0x3041..=0x3096).contains(&cp) {
                char::from_u32(cp + 0x60).unwrap_or(ch)
            } else {
                ch
            }
        })
        .collect()
}

/// Japanese Romaji-to-Kana & Kanji `InputMethod`.
#[derive(Debug, Clone)]
pub struct JapaneseRomajiInputMethod {
    descriptor: InputMethodDescriptor,
    kana_prefix: String,
    pending_romaji: String,
    cached_preedit: Option<Preedit>,
    cached_candidates: Vec<Candidate>,
}

impl Default for JapaneseRomajiInputMethod {
    fn default() -> Self {
        Self::new()
    }
}

impl JapaneseRomajiInputMethod {
    pub fn new() -> Self {
        Self {
            descriptor: InputMethodDescriptor {
                id: "ja.romaji".to_owned(),
                language_tag: "ja-JP".to_owned(),
                display_name: "日本語 (ローマ字)".to_owned(),
                capabilities: ImeCapabilities {
                    uses_composition: true,
                    provides_candidates: true,
                    supports_word_recomposition: false,
                },
            },
            kana_prefix: String::new(),
            pending_romaji: String::new(),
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

    fn feed_romaji_char(&mut self, ch: char) {
        let lower = ch.to_ascii_lowercase();

        // Resolve pending single `n` before a consonant that cannot continue `na..no`/`nya..nyo`/`nn`.
        if self.pending_romaji == "n"
            && !matches!(lower, 'a' | 'i' | 'u' | 'e' | 'o' | 'y' | 'n' | '\'')
        {
            self.kana_prefix.push('ん');
            self.pending_romaji.clear();
        }

        // Sokuon geminate consonant (`kk` -> `っk`, `tt` -> `っt`, `cch` -> `っch`), excluding `nn`.
        if self.pending_romaji.len() == 1 {
            let prev = self.pending_romaji.chars().next().unwrap_or('\0');
            if prev == lower
                && prev.is_ascii_alphabetic()
                && !matches!(prev, 'a' | 'i' | 'u' | 'e' | 'o' | 'n')
            {
                self.kana_prefix.push('っ');
                // Keep single consonant in `pending_romaji` for the upcoming vowel.
                return;
            }
        }

        self.pending_romaji.push(lower);

        if let Some(&(_, kana)) = ROMAJI_TABLE
            .iter()
            .find(|&&(rom, _)| rom == self.pending_romaji)
        {
            self.kana_prefix.push_str(kana);
            self.pending_romaji.clear();
            return;
        }

        // If `pending_romaji` is no longer a prefix of any valid Romaji rule, flush oldest chars.
        while !self.pending_romaji.is_empty()
            && !ROMAJI_TABLE
                .iter()
                .any(|&(rom, _)| rom.starts_with(&self.pending_romaji))
        {
            let first = self.pending_romaji.remove(0);
            if first == 'n' {
                self.kana_prefix.push('ん');
            } else {
                self.kana_prefix.push(first);
            }
            if let Some(&(_, kana)) = ROMAJI_TABLE
                .iter()
                .find(|&&(rom, _)| rom == self.pending_romaji)
            {
                self.kana_prefix.push_str(kana);
                self.pending_romaji.clear();
                break;
            }
        }
    }

    /// Effective Hiragana string if finalized right now (promoting trailing `'n'` to `'ん'`).
    fn effective_hiragana(&self) -> String {
        if self.pending_romaji == "n" {
            format!("{}ん", self.kana_prefix)
        } else {
            format!("{}{}", self.kana_prefix, self.pending_romaji)
        }
    }

    fn rebuild_state(&mut self) -> (Preedit, Vec<Candidate>) {
        let display = format!("{}{}", self.kana_prefix, self.pending_romaji);
        let preedit = Preedit::at_end(display);

        let effective = self.effective_hiragana();
        let mut candidates = Vec::new();

        if let Ok(idx) = KANJI_LEXICON.binary_search_by_key(&effective.as_str(), |&(k, _)| k) {
            for &kanji in KANJI_LEXICON[idx].1 {
                candidates.push(Candidate {
                    text: kanji.to_owned(),
                    annotation: Some(effective.clone()),
                    kind: CandidateKind::Conversion,
                });
            }
        }

        if !effective.is_empty() {
            if !candidates.iter().any(|c| c.text == effective) {
                candidates.push(Candidate {
                    text: effective.clone(),
                    annotation: Some("ひらがな".to_owned()),
                    kind: CandidateKind::Conversion,
                });
            }
            let katakana = hiragana_to_katakana(&effective);
            if katakana != effective && !candidates.iter().any(|c| c.text == katakana) {
                candidates.push(Candidate {
                    text: katakana,
                    annotation: Some("カタカナ".to_owned()),
                    kind: CandidateKind::Conversion,
                });
            }
        }

        self.cached_preedit = Some(preedit.clone());
        self.cached_candidates.clone_from(&candidates);
        (preedit, candidates)
    }
    fn handle_char_input(&mut self, ch: char, ctx: &ImeViewContext<'_>) -> ImeDecision {
        if self.is_composing() && ('1'..='9').contains(&ch) {
            let idx = (ch as usize) - ('1' as usize);
            if idx < self.cached_candidates.len() {
                return self.select_candidate(idx, ctx);
            }
        }

        if ch.is_ascii_alphabetic() || ch == '-' || (ch == '\'' && self.pending_romaji == "n") {
            self.feed_romaji_char(ch);
            let (preedit, candidates) = self.rebuild_state();
            return ImeDecision::UpdatePreedit {
                preedit,
                candidates,
            };
        }

        if matches!(ch, '.' | ',') {
            let jp_punct = if ch == '.' { "。" } else { "、" };
            let prefix = self.flush_composition().unwrap_or_default();
            return ImeDecision::Commit {
                text: format!("{prefix}{jp_punct}"),
                remaining_preedit: None,
                candidates: Vec::new(),
                passthrough_trigger: false,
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
}

impl InputMethod for JapaneseRomajiInputMethod {
    fn descriptor(&self) -> &InputMethodDescriptor {
        &self.descriptor
    }

    fn is_composing(&self) -> bool {
        !self.kana_prefix.is_empty() || !self.pending_romaji.is_empty()
    }

    fn current_preedit(&self) -> Option<&Preedit> {
        self.cached_preedit.as_ref()
    }

    fn process_key(&mut self, key: &LogicalKey, ctx: &ImeViewContext<'_>) -> ImeDecision {
        if Self::should_bypass_field(ctx.field_type) {
            return ImeDecision::PassThrough;
        }

        match key {
            LogicalKey::Char(ch) => self.handle_char_input(*ch, ctx),
            LogicalKey::Backspace => {
                if !self.pending_romaji.is_empty() {
                    self.pending_romaji.pop();
                } else if !self.kana_prefix.is_empty() {
                    self.kana_prefix.pop();
                } else {
                    return ImeDecision::PassThrough;
                }

                if self.is_composing() {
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
                    // Space commits top conversion candidate (Kanji if available, else Hiragana).
                    let text = self
                        .cached_candidates
                        .first()
                        .map_or_else(|| self.effective_hiragana(), |c| c.text.clone());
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
                    // Enter confirms the Hiragana reading without inserting a newline.
                    let text = self.effective_hiragana();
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
        let text = self.effective_hiragana();
        self.reset();
        Some(text)
    }

    fn reset(&mut self) {
        self.kana_prefix.clear();
        self.pending_romaji.clear();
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
    fn lexicon_is_strictly_sorted_for_binary_search() {
        for pair in KANJI_LEXICON.windows(2) {
            assert!(
                pair[0].0 < pair[1].0,
                "KANJI_LEXICON out of order: '{}' >= '{}'",
                pair[0].0,
                pair[1].0
            );
        }
    }

    #[test]
    fn romaji_converts_sokuon_yoon_kanji_and_katakana_candidates() {
        let mut engine = PluriaboardEngine::with_components(
            Box::new(GraphemeTextBuffer::default()),
            Box::new(JapaneseRomajiInputMethod::new()),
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

        let mut last_eff = None;
        for ch in "nihongo".chars() {
            last_eff = Some(engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Character(ch),
                is_repeat: false,
            }));
        }
        assert_eq!(engine.buffer().preedit().map(|p| p.text.as_str()), Some("にほんご"));
        let cands = last_eff.unwrap().candidates.expect("must emit candidates");
        assert_eq!(cands[0].text, "日本語");
        assert!(cands.iter().any(|c| c.text == "にほんご"));
        assert!(cands.iter().any(|c| c.text == "ニホンゴ"));

        // Space commits top Kanji candidate ("日本語") and swallows Space.
        engine.handle_key(KeyEvent::KeyPress {
            action: KeyAction::Space,
            is_repeat: false,
        });
        assert_eq!(engine.buffer().text_before_cursor(), "日本語");

        // Type "gakkou" -> preedit "がっこう", select Katakana candidate ("ガッコウ").
        let mut eff2 = None;
        for ch in "gakkou".chars() {
            eff2 = Some(engine.handle_key(KeyEvent::KeyPress {
                action: KeyAction::Character(ch),
                is_repeat: false,
            }));
        }
        assert_eq!(engine.buffer().preedit().map(|p| p.text.as_str()), Some("がっこう"));
        let cands2 = eff2.unwrap().candidates.unwrap();
        let kata_idx = cands2.iter().position(|c| c.text == "ガッコウ").unwrap();
        engine.select_candidate(kata_idx);
        assert_eq!(engine.buffer().text_before_cursor(), "日本語ガッコウ");
    }
}
