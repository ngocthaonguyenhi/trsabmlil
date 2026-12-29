//! Phonological Vietnamese syllable buffer with dynamic tone placement,
//! `qu`/`gi` onset awareness, `ươ` compound expansion, double-key escape/undo,
//! and lossless parsing from committed NFC/NFD host text for `RecomposeWord`.

use pluriaboard_text_engine::normalize_nfc;

use crate::charset::{
    ascii_base, compose_letter, decompose_char, BaseVowel, LetterKind, Tone, VowelShape,
};

/// Vietnamese orthography tone placement convention for open `oa`, `oe`, `uy` syllables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToneStyle {
    /// New-style / chuẩn mới (default): `hoà`, `khoẻ`, `thuý`.
    #[default]
    Modern,
    /// Old-style / chuẩn cũ: `hòa`, `khỏe`, `thúy`.
    Traditional,
}

/// Modifier selection mode for breve (`ă`) and horn (`ơ`, `ư`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HornBreveMode {
    /// Telex `w`: applies `ă`, `ơ`, `ư`, `ươ`, and optional standalone `w` → `ư`.
    TelexW,
    /// VNI `7`: applies horn (`ơ`, `ư`, `ươ`) only.
    Vni7,
    /// VNI `8`: applies breve (`ă`) only.
    Vni8,
}

/// Result of attempting to apply a diacritic or tone modifier to a `SyllableBuffer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierOutcome {
    /// Key does not apply to the current syllable state.
    NotApplicable,
    /// Modifier was applied (or alphabetic double-key escaped inside the syllable).
    Applied,
    /// Non-alphabetic double-key escape (e.g., VNI `a11` -> `"a1"`): diacritic was undone
    /// and the caller should commit the syllable and pass the trigger digit through.
    EscapedCommitTrigger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LetterCell {
    kind: LetterKind,
    is_upper: bool,
}

const VALID_ONSETS: &[&str] = &[
    "", "b", "c", "ch", "d", "g", "gh", "gi", "h", "k", "kh", "l", "m", "n", "ng", "ngh", "nh", "p",
    "ph", "q", "r", "s", "t", "th", "tr", "v", "x",
];

const VALID_CODAS: &[&str] = &["", "c", "ch", "m", "n", "ng", "nh", "p", "t"];

/// Active syllable state machine shared by both Telex and VNI.
#[derive(Debug, Clone, Default)]
pub struct SyllableBuffer {
    cells: Vec<LetterCell>,
    tone: Tone,
    escaped_tone: Option<Tone>,
    escaped_circumflex: bool,
    escaped_horn_breve: bool,
    escaped_d_stroke: bool,
    escaped_standalone_w: bool,
    standalone_w_origin: Option<usize>,
}

impl SyllableBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    pub fn clear(&mut self) {
        self.cells.clear();
        self.tone = Tone::None;
        self.escaped_tone = None;
        self.escaped_circumflex = false;
        self.escaped_horn_breve = false;
        self.escaped_d_stroke = false;
        self.escaped_standalone_w = false;
        self.standalone_w_origin = None;
    }

    /// Reconstruct a live `SyllableBuffer` from an already-committed host word (NFC or NFD).
    /// Returns `None` if `word` is empty, contains non-Vietnamese characters, or is structurally
    /// not a valid Vietnamese syllable.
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
                    // More than one tone mark means not a valid single Vietnamese syllable.
                    return None;
                }
                buf.tone = dec.tone;
            }
            buf.cells.push(LetterCell {
                kind: dec.kind,
                is_upper: dec.is_upper,
            });
        }

        if buf.is_valid_vietnamese_structure() {
            Some(buf)
        } else {
            None
        }
    }

    /// Append a raw ASCII letter (preserving capitalization) and auto-promote `ưo` + coda → `ươ`.
    pub fn push_ascii(&mut self, ch: char) {
        let Some(dec) = decompose_char(ch) else {
            return;
        };
        // Typing any other letter ends the immediate double-`w` standalone undo window.
        if !ch.eq_ignore_ascii_case(&'w') {
            self.standalone_w_origin = None;
        }
        self.cells.push(LetterCell {
            kind: dec.kind,
            is_upper: dec.is_upper,
        });
        self.maybe_promote_uo_horn();
    }

    /// Remove the last letter cell. Clears tone if no vowels remain.
    /// Returns `true` if the buffer is still non-empty.
    pub fn pop_last(&mut self) -> bool {
        let popped_idx = self.cells.len().checked_sub(1);
        self.cells.pop();
        if self.standalone_w_origin == popped_idx {
            self.standalone_w_origin = None;
        }
        if self.vowel_nucleus_indices().is_empty() {
            self.tone = Tone::None;
        }
        // Reset escape flags when editing back so the user can cleanly re-apply diacritics.
        self.escaped_tone = None;
        self.escaped_circumflex = false;
        self.escaped_horn_breve = false;
        self.escaped_d_stroke = false;
        self.escaped_standalone_w = false;
        !self.cells.is_empty()
    }

    /// Render the syllable in NFC with the active tone placed per `style`.
    pub fn render(&self, style: ToneStyle) -> String {
        let tone_idx = if self.tone == Tone::None {
            None
        } else {
            self.choose_tone_target(style)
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

    /// Apply or undo a tone mark (`s/f/r/x/j` in Telex, `1..=5` in VNI).
    pub fn apply_tone(&mut self, tone: Tone, raw_key: char) -> ModifierOutcome {
        if !self.is_valid_vietnamese_structure() || self.vowel_nucleus_indices().is_empty() {
            return ModifierOutcome::NotApplicable;
        }
        if self.escaped_tone == Some(tone) {
            return ModifierOutcome::NotApplicable;
        }
        if self.tone == tone {
            // Double-key escape: strip tone and emit literal trigger.
            self.tone = Tone::None;
            self.escaped_tone = Some(tone);
            if raw_key.is_ascii_alphabetic() {
                self.push_ascii(raw_key);
                return ModifierOutcome::Applied;
            }
            return ModifierOutcome::EscapedCommitTrigger;
        }
        self.tone = tone;
        self.escaped_tone = None;
        self.standalone_w_origin = None;
        ModifierOutcome::Applied
    }

    /// Remove an active tone mark (`z` in Telex, `0` in VNI).
    pub fn clear_tone(&mut self) -> ModifierOutcome {
        if self.tone == Tone::None {
            ModifierOutcome::NotApplicable
        } else {
            self.tone = Tone::None;
            self.escaped_tone = None;
            ModifierOutcome::Applied
        }
    }

    /// Apply or undo `d` → `đ` (`dd` / delayed `d` in Telex, `9` in VNI).
    pub fn apply_d_stroke(&mut self, raw_key: char) -> ModifierOutcome {
        if self.escaped_d_stroke || !self.is_valid_vietnamese_structure() {
            return ModifierOutcome::NotApplicable;
        }
        let Some(first) = self.cells.first_mut() else {
            return ModifierOutcome::NotApplicable;
        };
        let LetterKind::D { stroked } = &mut first.kind else {
            return ModifierOutcome::NotApplicable;
        };

        if *stroked {
            *stroked = false;
            self.escaped_d_stroke = true;
            if raw_key.is_ascii_alphabetic() {
                self.push_ascii(raw_key);
                return ModifierOutcome::Applied;
            }
            return ModifierOutcome::EscapedCommitTrigger;
        }
        *stroked = true;
        self.standalone_w_origin = None;
        ModifierOutcome::Applied
    }

    /// Apply or undo circumflex (`â`, `ê`, `ô`).
    /// `target_base`: `Some(A | E | O)` for Telex (`aa`/`ee`/`oo`), `None` for VNI (`6`).
    pub fn apply_circumflex(
        &mut self,
        target_base: Option<BaseVowel>,
        raw_key: char,
    ) -> ModifierOutcome {
        if self.escaped_circumflex || !self.is_valid_vietnamese_structure() {
            return ModifierOutcome::NotApplicable;
        }

        let nucleus = self.vowel_nucleus_indices();
        let target_idx = nucleus.into_iter().rev().find(|&idx| {
            matches!(
                self.cells[idx].kind,
                LetterKind::Vowel { base, .. }
                    if match target_base {
                        Some(expected) => base == expected,
                        None => matches!(base, BaseVowel::A | BaseVowel::E | BaseVowel::O),
                    }
            )
        });

        let Some(idx) = target_idx else {
            return ModifierOutcome::NotApplicable;
        };

        if let LetterKind::Vowel { shape, .. } = &mut self.cells[idx].kind {
            if *shape == VowelShape::Circumflex {
                *shape = VowelShape::Plain;
                self.escaped_circumflex = true;
                if raw_key.is_ascii_alphabetic() {
                    self.push_ascii(raw_key);
                    return ModifierOutcome::Applied;
                }
                return ModifierOutcome::EscapedCommitTrigger;
            }
            *shape = VowelShape::Circumflex;
            self.standalone_w_origin = None;
            return ModifierOutcome::Applied;
        }

        ModifierOutcome::NotApplicable
    }

    /// Apply or undo breve (`ă`) / horn (`ơ`, `ư`, `ươ`) / Telex standalone `w` → `ư`.
    pub fn apply_horn_or_breve(
        &mut self,
        mode: HornBreveMode,
        raw_key: char,
        allow_standalone_w: bool,
    ) -> ModifierOutcome {
        // Immediate double-`w` escape for Telex standalone `w` (`w` -> `ư` -> `w`).
        if mode == HornBreveMode::TelexW {
            if let Some(origin_idx) = self.standalone_w_origin {
                if origin_idx + 1 == self.cells.len() {
                    let was_upper = self.cells[origin_idx].is_upper;
                    self.cells.pop();
                    self.standalone_w_origin = None;
                    self.escaped_standalone_w = true;
                    let literal = if was_upper { 'W' } else { 'w' };
                    self.push_ascii(literal);
                    return ModifierOutcome::Applied;
                }
            }
        }

        if self.escaped_horn_breve || !self.is_valid_vietnamese_structure() {
            return ModifierOutcome::NotApplicable;
        }

        let nucleus = self.vowel_nucleus_indices();

        // 1. Compound `uo` -> `ươ` (e.g., `truongw` -> `trương`, `ruouw` -> `rươu`, `duoc7` -> `được`).
        if matches!(mode, HornBreveMode::TelexW | HornBreveMode::Vni7) {
            if let Some(outcome) = self.try_apply_compound_uo(&nucleus, raw_key) {
                return outcome;
            }
        }

        // 2. Single vowel modification (searching right-to-left so `oa` + `w` -> `oă`).
        let target_idx = nucleus.iter().copied().rev().find(|&idx| {
            matches!(
                self.cells[idx].kind,
                LetterKind::Vowel { base, .. }
                    if match mode {
                        HornBreveMode::TelexW => {
                            matches!(base, BaseVowel::A | BaseVowel::O | BaseVowel::U)
                        }
                        HornBreveMode::Vni7 => matches!(base, BaseVowel::O | BaseVowel::U),
                        HornBreveMode::Vni8 => matches!(base, BaseVowel::A),
                    }
            )
        });

        if let Some(idx) = target_idx {
            if let LetterKind::Vowel { base, shape } = &mut self.cells[idx].kind {
                let desired = match base {
                    BaseVowel::A => VowelShape::Breve,
                    BaseVowel::O | BaseVowel::U => VowelShape::Horn,
                    _ => return ModifierOutcome::NotApplicable,
                };
                if *shape == desired {
                    *shape = VowelShape::Plain;
                    self.escaped_horn_breve = true;
                    if raw_key.is_ascii_alphabetic() {
                        self.push_ascii(raw_key);
                        return ModifierOutcome::Applied;
                    }
                    return ModifierOutcome::EscapedCommitTrigger;
                }
                *shape = desired;
                self.standalone_w_origin = None;
                return ModifierOutcome::Applied;
            }
        }

        // 3. Telex standalone `w` -> `ư` when no vowels exist yet (e.g., `w` -> `ư`, `tw` -> `tư`).
        if mode == HornBreveMode::TelexW
            && allow_standalone_w
            && !self.escaped_standalone_w
            && nucleus.is_empty()
            && self.can_accept_standalone_w()
        {
            let idx = self.cells.len();
            self.cells.push(LetterCell {
                kind: LetterKind::Vowel {
                    base: BaseVowel::U,
                    shape: VowelShape::Horn,
                },
                is_upper: raw_key.is_ascii_uppercase(),
            });
            self.standalone_w_origin = Some(idx);
            return ModifierOutcome::Applied;
        }

        ModifierOutcome::NotApplicable
    }

    /// True if `self` conforms to valid Vietnamese onset + single vowel cluster + valid coda.
    pub fn is_valid_vietnamese_structure(&self) -> bool {
        if self.cells.is_empty() {
            return true;
        }

        let Some((onset_end, vowel_end)) = self.segment_indices() else {
            return false;
        };

        let onset = self.ascii_slice(0, onset_end);
        if !VALID_ONSETS.contains(&onset.as_str()) {
            return false;
        }

        // Validate vowel cluster length (excluding `qu`/`gi` glide, max 3 vowels in Vietnamese).
        let nucleus_len = self.vowel_nucleus_indices().len();
        if nucleus_len > 3 {
            return false;
        }

        // Validate coda consonants (no vowels allowed after coda starts).
        let coda = self.ascii_slice(vowel_end, self.cells.len());
        VALID_CODAS.contains(&coda.as_str())
    }

    fn can_accept_standalone_w(&self) -> bool {
        let onset = self.ascii_slice(0, self.cells.len());
        // `q` requires `u`, never standalone `ư`.
        onset != "q" && VALID_ONSETS.contains(&onset.as_str())
    }

    fn set_vowel_shape(&mut self, idx: usize, new_shape: VowelShape) {
        if let LetterKind::Vowel { shape, .. } = &mut self.cells[idx].kind {
            *shape = new_shape;
        }
    }

    fn try_apply_compound_uo(
        &mut self,
        nucleus: &[usize],
        raw_key: char,
    ) -> Option<ModifierOutcome> {
        let (u_idx, o_idx) = self.find_adjacent_uo_pair(nucleus)?;
        let u_horn = matches!(
            self.cells[u_idx].kind,
            LetterKind::Vowel {
                shape: VowelShape::Horn,
                ..
            }
        );
        let o_horn = matches!(
            self.cells[o_idx].kind,
            LetterKind::Vowel {
                shape: VowelShape::Horn,
                ..
            }
        );

        if u_horn && o_horn {
            self.set_vowel_shape(u_idx, VowelShape::Plain);
            self.set_vowel_shape(o_idx, VowelShape::Plain);
            self.escaped_horn_breve = true;
            if raw_key.is_ascii_alphabetic() {
                self.push_ascii(raw_key);
                return Some(ModifierOutcome::Applied);
            }
            return Some(ModifierOutcome::EscapedCommitTrigger);
        }

        self.set_vowel_shape(u_idx, VowelShape::Horn);
        self.set_vowel_shape(o_idx, VowelShape::Horn);
        self.standalone_w_origin = None;
        Some(ModifierOutcome::Applied)
    }

    fn find_adjacent_uo_pair(&self, nucleus: &[usize]) -> Option<(usize, usize)> {
        for pair in nucleus.windows(2) {
            let (i0, i1) = (pair[0], pair[1]);
            if i1 == i0 + 1
                && matches!(
                    self.cells[i0].kind,
                    LetterKind::Vowel {
                        base: BaseVowel::U,
                        ..
                    }
                )
                && matches!(
                    self.cells[i1].kind,
                    LetterKind::Vowel {
                        base: BaseVowel::O,
                        ..
                    }
                )
            {
                return Some((i0, i1));
            }
        }
        None
    }

    /// Auto-promote `ưo` -> `ươ` when followed by a coda or glide (so `t r u w o n g` -> `trương`).
    fn maybe_promote_uo_horn(&mut self) {
        if !self.is_valid_vietnamese_structure() {
            return;
        }
        let nucleus = self.vowel_nucleus_indices();
        if let Some((u_idx, o_idx)) = self.find_adjacent_uo_pair(&nucleus) {
            let u_is_horn = matches!(
                self.cells[u_idx].kind,
                LetterKind::Vowel {
                    shape: VowelShape::Horn,
                    ..
                }
            );
            let o_is_plain = matches!(
                self.cells[o_idx].kind,
                LetterKind::Vowel {
                    shape: VowelShape::Plain,
                    ..
                }
            );
            let has_following = o_idx + 1 < self.cells.len();
            if u_is_horn && o_is_plain && has_following {
                self.set_vowel_shape(o_idx, VowelShape::Horn);
            }
        }
    }

    /// Segment `cells` into `(onset_end, vowel_end)`. Returns `None` if disjoint vowel islands exist.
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

        // Disjoint vowel after coda (e.g., "camera", "buffer") is invalid Vietnamese syllable structure.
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
            .map(|cell| ascii_base(cell.kind))
            .collect()
    }

    /// Indices of vowel cells forming the syllable nucleus, properly excluding the onset glides
    /// `u` in `qu-` and `i` in `gi-` when followed by another vowel.
    fn vowel_nucleus_indices(&self) -> Vec<usize> {
        let Some((onset_end, vowel_end)) = self.segment_indices() else {
            return Vec::new();
        };
        if onset_end == vowel_end {
            return Vec::new();
        }

        let mut start = onset_end;

        // `qu` + vowel -> `u` belongs to onset (`quá`, `quốc`, `quý`).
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

        // `gi` + vowel -> `i` belongs to onset (`giá`, `giàu`, `giường`), whereas `gì`/`gìn` keeps `i`.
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

    /// Standard Vietnamese tone placement supporting both `Modern` and `Traditional` styles.
    fn choose_tone_target(&self, style: ToneStyle) -> Option<usize> {
        let nucleus = self.vowel_nucleus_indices();
        if nucleus.is_empty() {
            return None;
        }
        if nucleus.len() == 1 {
            return Some(nucleus[0]);
        }

        // Rule 2b: Compound `ươ` always places tone on `ơ` (`trường`, `người`, `rượu`).
        if let Some((_, o_idx)) = self.find_adjacent_uo_pair(&nucleus) {
            if matches!(
                self.cells[o_idx].kind,
                LetterKind::Vowel {
                    shape: VowelShape::Horn,
                    ..
                }
            ) {
                return Some(o_idx);
            }
        }

        // Rule 2a: Any vowel carrying a shape modifier (`ă`, `â`, `ê`, `ô`, `ơ`, `ư`) takes priority.
        if let Some(mod_idx) = nucleus.iter().copied().find(|&idx| {
            matches!(
                self.cells[idx].kind,
                LetterKind::Vowel { shape, .. } if shape != VowelShape::Plain
            )
        }) {
            return Some(mod_idx);
        }

        // Rule 4: Three plain vowels (`oai`, `oay`, `uya`, `uyu`, `oeo`) -> middle vowel.
        if nucleus.len() >= 3 {
            return Some(nucleus[1]);
        }

        // Rule 3: Two plain vowels.
        let (i0, i1) = (nucleus[0], nucleus[1]);
        if self.has_coda() {
            // Closed syllable always places tone on second vowel (`hoàn`, `toán`, `suýt`).
            return Some(i1);
        }

        let (LetterKind::Vowel { base: b0, .. }, LetterKind::Vowel { base: b1, .. }) =
            (self.cells[i0].kind, self.cells[i1].kind)
        else {
            return Some(i0);
        };

        if matches!(
            (b0, b1),
            (BaseVowel::O, BaseVowel::A | BaseVowel::E) | (BaseVowel::U, BaseVowel::Y)
        ) {
            match style {
                ToneStyle::Modern => Some(i1),
                ToneStyle::Traditional => Some(i0),
            }
        } else {
            Some(i0)
        }
    }
}
