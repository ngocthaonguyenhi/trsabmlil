//! Phonological syllable composer for the Tày language (1961 Chữ Tày Quốc ngữ standard).
//!
//! Supports Tày-specific consonant clusters (`sl-`, `bj-`, `pj-`, `phj-`, `mj-`, `khj-`, `kj-`,
//! `pl-`, `kl-`, `bl-`, `fl-`, and initial `f-`), Tày `-ẩư`/`-ăư` off-glide rhymes (`khẩư`, `mẩư`,
//! `hẩư`), Tày long `oo` rhymes (`bjoóc`, `noọng`), compound `ươ` (`slương`, `rườn`, `lượn`),
//! and lossless parsing from committed NFC/NFD host text for `RecomposeWord`.

use pluriaboard_ime_vietnamese::charset::{
    ascii_base, compose_letter, decompose_char, BaseVowel, LetterKind, Tone, VowelShape,
};
use pluriaboard_text_engine::normalize_nfc;

const TAY_ONSETS: &[&str] = &[
    "", "b", "bj", "bl", "c", "ch", "d", "f", "fl", "g", "gh", "gi", "h", "k", "kh", "khj", "kj",
    "kl", "l", "m", "mj", "n", "ng", "ngh", "nh", "p", "ph", "phj", "pj", "pl", "q", "r", "s",
    "sl", "t", "th", "tr", "v", "x",
];

const TAY_CODAS: &[&str] = &["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TayCell {
    kind: LetterKind,
    is_upper: bool,
}

/// Tày syllable state machine shared by `TayAlphabetInputMethod` and `TayNomInputMethod`.
#[derive(Debug, Clone, Default)]
pub struct TaySyllableBuffer {
    cells: Vec<TayCell>,
    tone: Tone,
    escaped_tone: Option<Tone>,
    escaped_circumflex: bool,
    escaped_horn_breve: bool,
    escaped_d_stroke: bool,
}

impl TaySyllableBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn from_committed_word(word: &str) -> Option<Self> {
        let normalized = normalize_nfc(word);
        if normalized.is_empty() || normalized.chars().count() > 12 {
            return None;
        }
        let mut buf = Self::new();
        for ch in normalized.chars() {
            let dec = decompose_char(ch)?;
            if dec.tone != Tone::None {
                if buf.tone != Tone::None {
                    return None;
                }
                buf.tone = dec.tone;
            }
            buf.cells.push(TayCell {
                kind: dec.kind,
                is_upper: dec.is_upper,
            });
        }
        buf.is_valid_tay_structure().then_some(buf)
    }

    pub fn push_ascii(&mut self, ch: char) {
        let Some(dec) = decompose_char(ch) else {
            return;
        };
        self.cells.push(TayCell {
            kind: dec.kind,
            is_upper: dec.is_upper,
        });
        self.maybe_promote_uo_horn();
    }

    pub fn pop_last(&mut self) -> bool {
        self.cells.pop();
        if self.vowel_nucleus_indices().is_empty() {
            self.tone = Tone::None;
        }
        self.escaped_tone = None;
        self.escaped_circumflex = false;
        self.escaped_horn_breve = false;
        self.escaped_d_stroke = false;
        !self.cells.is_empty()
    }

    /// Apply a Telex character according to Tày phonology (`f` before any vowel is onset `'f'`;
    /// `ooo` escapes circumflex into Tày long `oo` as in `bjoóc` / `noọng`).
    pub fn feed_telex_char(&mut self, ch: char) -> bool {
        if !ch.is_ascii_alphabetic() {
            return false;
        }
        let lower = ch.to_ascii_lowercase();
        let has_vowel = !self.vowel_nucleus_indices().is_empty();

        let applied = match lower {
            's' if has_vowel => self.apply_tone(Tone::Acute, ch),
            'f' if has_vowel => self.apply_tone(Tone::Grave, ch),
            'r' if has_vowel => self.apply_tone(Tone::Hook, ch),
            'x' if has_vowel => self.apply_tone(Tone::Tilde, ch),
            'j' if has_vowel => self.apply_tone(Tone::Dot, ch),
            'z' if has_vowel => self.clear_tone(),
            'd' => self.apply_d_stroke(ch),
            'a' => self.apply_circumflex(BaseVowel::A, ch),
            'e' => self.apply_circumflex(BaseVowel::E, ch),
            'o' => self.apply_circumflex(BaseVowel::O, ch),
            'w' => self.apply_w(ch),
            _ => false,
        };

        if !applied {
            self.push_ascii(ch);
        }
        true
    }

    pub fn render(&self) -> String {
        let tone_idx = if self.tone == Tone::None {
            None
        } else {
            self.choose_tone_target()
        };

        let mut out = String::with_capacity(self.cells.len() * 2);
        for (idx, cell) in self.cells.iter().enumerate() {
            let cell_tone = if tone_idx == Some(idx) {
                self.tone
            } else {
                Tone::None
            };
            out.push(compose_letter(cell.kind, cell_tone, cell.is_upper));
        }
        out
    }

    fn apply_tone(&mut self, tone: Tone, raw_key: char) -> bool {
        if !self.is_valid_tay_structure() || self.escaped_tone == Some(tone) {
            return false;
        }
        if self.tone == tone {
            self.tone = Tone::None;
            self.escaped_tone = Some(tone);
            self.push_ascii(raw_key);
            return true;
        }
        self.tone = tone;
        true
    }

    fn clear_tone(&mut self) -> bool {
        if self.tone == Tone::None {
            false
        } else {
            self.tone = Tone::None;
            self.escaped_tone = None;
            true
        }
    }

    fn apply_d_stroke(&mut self, raw_key: char) -> bool {
        if self.escaped_d_stroke || !self.is_valid_tay_structure() {
            return false;
        }
        let Some(first) = self.cells.first_mut() else {
            return false;
        };
        let LetterKind::D { stroked } = &mut first.kind else {
            return false;
        };
        if *stroked {
            *stroked = false;
            self.escaped_d_stroke = true;
            self.push_ascii(raw_key);
            return true;
        }
        *stroked = true;
        true
    }

    fn apply_circumflex(&mut self, expected: BaseVowel, raw_key: char) -> bool {
        if self.escaped_circumflex || !self.is_valid_tay_structure() {
            return false;
        }
        let nucleus = self.vowel_nucleus_indices();
        let Some(idx) = nucleus.into_iter().rev().find(|&i| {
            matches!(
                self.cells[i].kind,
                LetterKind::Vowel { base, .. } if base == expected
            )
        }) else {
            return false;
        };

        if let LetterKind::Vowel { shape, .. } = &mut self.cells[idx].kind {
            if *shape == VowelShape::Circumflex {
                // `ooo` -> Tày long `oo` (`bjoóc`, `noọng`)!
                *shape = VowelShape::Plain;
                self.escaped_circumflex = true;
                self.push_ascii(raw_key);
                return true;
            }
            *shape = VowelShape::Circumflex;
            return true;
        }
        false
    }

    fn apply_w(&mut self, raw_key: char) -> bool {
        if self.escaped_horn_breve || !self.is_valid_tay_structure() {
            return false;
        }
        let nucleus = self.vowel_nucleus_indices();

        // 1. Compound `uo` -> `ươ` (`slương`, `rườn`, `mường`, `lượn`).
        for pair in nucleus.windows(2) {
            let (u_idx, o_idx) = (pair[0], pair[1]);
            if o_idx == u_idx + 1
                && matches!(
                    self.cells[u_idx].kind,
                    LetterKind::Vowel {
                        base: BaseVowel::U,
                        ..
                    }
                )
                && matches!(
                    self.cells[o_idx].kind,
                    LetterKind::Vowel {
                        base: BaseVowel::O,
                        ..
                    }
                )
            {
                let both_horn = matches!(
                    self.cells[u_idx].kind,
                    LetterKind::Vowel {
                        shape: VowelShape::Horn,
                        ..
                    }
                ) && matches!(
                    self.cells[o_idx].kind,
                    LetterKind::Vowel {
                        shape: VowelShape::Horn,
                        ..
                    }
                );
                if both_horn {
                    self.set_shape(u_idx, VowelShape::Plain);
                    self.set_shape(o_idx, VowelShape::Plain);
                    self.escaped_horn_breve = true;
                    self.push_ascii(raw_key);
                    return true;
                }
                self.set_shape(u_idx, VowelShape::Horn);
                self.set_shape(o_idx, VowelShape::Horn);
                return true;
            }
        }

        // 2. Diphthong `ua` -> `ưa` (`mừa`).
        if nucleus.len() == 2 && !self.has_coda() {
            let (u_idx, a_idx) = (nucleus[0], nucleus[1]);
            if matches!(
                self.cells[u_idx].kind,
                LetterKind::Vowel {
                    base: BaseVowel::U,
                    shape: VowelShape::Plain,
                }
            ) && matches!(
                self.cells[a_idx].kind,
                LetterKind::Vowel {
                    base: BaseVowel::A,
                    shape: VowelShape::Plain,
                }
            ) {
                self.set_shape(u_idx, VowelShape::Horn);
                return true;
            }
        }

        // 3. Single vowel right-to-left (handles `khau` + `aa`/`w` -> `khâư` -> `khẩư`, `namw` -> `năm`).
        if let Some(idx) = nucleus.iter().copied().rev().find(|&i| {
            matches!(
                self.cells[i].kind,
                LetterKind::Vowel {
                    base: BaseVowel::A | BaseVowel::O | BaseVowel::U,
                    ..
                }
            )
        }) {
            if let LetterKind::Vowel { base, shape } = &mut self.cells[idx].kind {
                let desired = match base {
                    BaseVowel::A => VowelShape::Breve,
                    BaseVowel::O | BaseVowel::U => VowelShape::Horn,
                    _ => return false,
                };
                if *shape == desired {
                    *shape = VowelShape::Plain;
                    self.escaped_horn_breve = true;
                    self.push_ascii(raw_key);
                    return true;
                }
                *shape = desired;
                return true;
            }
        }

        false
    }

    fn set_shape(&mut self, idx: usize, new_shape: VowelShape) {
        if let LetterKind::Vowel { shape, .. } = &mut self.cells[idx].kind {
            *shape = new_shape;
        }
    }

    fn maybe_promote_uo_horn(&mut self) {
        let nucleus = self.vowel_nucleus_indices();
        for pair in nucleus.windows(2) {
            let (u_idx, o_idx) = (pair[0], pair[1]);
            if o_idx == u_idx + 1
                && o_idx + 1 < self.cells.len()
                && matches!(
                    self.cells[u_idx].kind,
                    LetterKind::Vowel {
                        base: BaseVowel::U,
                        shape: VowelShape::Horn,
                    }
                )
                && matches!(
                    self.cells[o_idx].kind,
                    LetterKind::Vowel {
                        base: BaseVowel::O,
                        shape: VowelShape::Plain,
                    }
                )
            {
                self.set_shape(o_idx, VowelShape::Horn);
            }
        }
    }

    pub fn is_valid_tay_structure(&self) -> bool {
        if self.cells.is_empty() {
            return true;
        }
        let Some((onset_end, vowel_end)) = self.segment_indices() else {
            return false;
        };
        let onset = self.ascii_slice(0, onset_end);
        if !TAY_ONSETS.contains(&onset.as_str()) {
            return false;
        }
        if self.vowel_nucleus_indices().len() > 3 {
            return false;
        }
        let coda = self.ascii_slice(vowel_end, self.cells.len());
        TAY_CODAS.contains(&coda.as_str())
    }

    fn segment_indices(&self) -> Option<(usize, usize)> {
        let mut idx = 0;
        let len = self.cells.len();
        while idx < len && !matches!(self.cells[idx].kind, LetterKind::Vowel { .. }) {
            idx += 1;
        }
        let onset_end = idx;
        while idx < len && matches!(self.cells[idx].kind, LetterKind::Vowel { .. }) {
            idx += 1;
        }
        let vowel_end = idx;
        while idx < len {
            if matches!(self.cells[idx].kind, LetterKind::Vowel { .. }) {
                return None;
            }
            idx += 1;
        }
        Some((onset_end, vowel_end))
    }

    fn ascii_slice(&self, start: usize, end: usize) -> String {
        self.cells[start..end]
            .iter()
            .map(|c| ascii_base(c.kind))
            .collect()
    }

    fn vowel_nucleus_indices(&self) -> Vec<usize> {
        let Some((onset_end, vowel_end)) = self.segment_indices() else {
            return Vec::new();
        };
        if onset_end == vowel_end {
            return Vec::new();
        }
        let mut start = onset_end;
        if onset_end == 1
            && ascii_base(self.cells[0].kind) == 'q'
            && vowel_end - onset_end >= 2
            && matches!(
                self.cells[1].kind,
                LetterKind::Vowel {
                    base: BaseVowel::U,
                    shape: VowelShape::Plain,
                }
            )
        {
            start = 2;
        }
        if onset_end == 1
            && ascii_base(self.cells[0].kind) == 'g'
            && vowel_end - onset_end >= 2
            && matches!(
                self.cells[1].kind,
                LetterKind::Vowel {
                    base: BaseVowel::I,
                    shape: VowelShape::Plain,
                }
            )
        {
            start = 2;
        }
        (start..vowel_end).collect()
    }

    fn has_coda(&self) -> bool {
        self.segment_indices()
            .is_some_and(|(_, vowel_end)| vowel_end < self.cells.len())
    }

    fn choose_tone_target(&self) -> Option<usize> {
        let nucleus = self.vowel_nucleus_indices();
        if nucleus.is_empty() {
            return None;
        }
        if nucleus.len() == 1 {
            return Some(nucleus[0]);
        }

        // Tày `-âư` / `-ăư` (`khẩư`, `mẩư`, `hẩư`) places tone on `â`/`ă` (first vowel),
        // whereas compound `ươ` (`slương`, `rườn`) places tone on `ơ` (second vowel).
        if nucleus.len() == 2 {
            let (i0, i1) = (nucleus[0], nucleus[1]);
            if matches!(
                self.cells[i0].kind,
                LetterKind::Vowel {
                    base: BaseVowel::A,
                    shape: VowelShape::Circumflex | VowelShape::Breve,
                }
            ) && matches!(
                self.cells[i1].kind,
                LetterKind::Vowel {
                    base: BaseVowel::U,
                    shape: VowelShape::Horn,
                }
            ) {
                return Some(i0);
            }
            if matches!(
                self.cells[i0].kind,
                LetterKind::Vowel {
                    base: BaseVowel::U,
                    shape: VowelShape::Horn,
                }
            ) && matches!(
                self.cells[i1].kind,
                LetterKind::Vowel {
                    base: BaseVowel::O,
                    shape: VowelShape::Horn,
                }
            ) {
                return Some(i1);
            }
        }

        if let Some(mod_idx) = nucleus.iter().copied().find(|&i| {
            matches!(
                self.cells[i].kind,
                LetterKind::Vowel { shape, .. } if shape != VowelShape::Plain
            )
        }) {
            return Some(mod_idx);
        }

        if nucleus.len() >= 3 {
            return Some(nucleus[1]);
        }

        // Closed 2-vowel rhymes (including Tày long `oo` in `bjoóc`, `noọng`) place tone on 2nd vowel.
        if self.has_coda() {
            Some(nucleus[1])
        } else {
            Some(nucleus[0])
        }
    }
}
