//! Phonological Vietnamese syllable buffer with dynamic tone placement,
//! `qu`/`gi` onset awareness, `ươ` and `ưa` expansion, double-key escape/undo,
//! phonotactic validation with automatic raw-English restoration,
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
    /// Telex `w`: applies `ă`, `ơ`, `ư`, `ươ`, `ưa`, and optional standalone `w` → `ư`.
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

/// Two-vowel nuclei that may validly be followed by a Vietnamese consonant coda
/// (includes plain ASCII typing precursors like `ie`, `ye`, `uo`, `ưo`, `ue`, `ua`).
const CLOSED_ELIGIBLE_DIPHTHONGS: &[&str] = &[
    "ie", "iê", "ye", "yê", "ua", "uă", "uâ", "uo", "uô", "ưo", "ươ", "oa", "oă", "oe", "ue", "uê",
    "uơ", "uy",
];

/// Two-vowel nuclei ending in a semivowel off-glide; strictly open (no consonant coda allowed).
const OPEN_ONLY_DIPHTHONGS: &[&str] = &[
    "ai", "ao", "au", "ay", "ây", "eo", "eu", "êu", "ia", "iu", "oi", "ôi", "ơi", "ưa", "ui", "ưi",
    "uu", "ưu", "ya",
];

/// Three-vowel nuclei that are strictly open (never take a consonant coda).
const OPEN_ONLY_TRIPHTHONGS: &[&str] = &[
    "ieu", "iêu", "yeu", "yêu", "uoi", "uôi", "ưoi", "ươi", "uou", "ưou", "ươu", "oai", "oay",
    "oeo", "uay", "uây", "uya", "uyu",
];

/// Active syllable state machine shared by both Telex and VNI.
#[derive(Debug, Clone, Default)]
pub struct SyllableBuffer {
    cells: Vec<LetterCell>,
    tone: Tone,
    /// Exact literal keystrokes typed so far, used to restore non-Vietnamese words
    /// (e.g., `"server"`, `"window"`, `"book"`, `"case"`) without mangling.
    raw_keys: String,
    /// Latched once keystrokes diverge from valid Vietnamese phonotactics.
    raw_mode: bool,
    /// Tracks the immediately preceding keystroke if it acted as a modifier,
    /// distinguishing consecutive double-key escapes (`tesst` -> `test`) from
    /// non-consecutive letters (`uses` -> `uses`).
    last_modifier_key: Option<char>,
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
        if self.raw_mode {
            self.raw_keys.is_empty()
        } else {
            self.cells.is_empty()
        }
    }

    pub const fn is_raw_mode(&self) -> bool {
        self.raw_mode
    }

    pub fn clear(&mut self) {
        *self = Self::default();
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
                    return None;
                }
                buf.tone = dec.tone;
            }
            buf.cells.push(LetterCell {
                kind: dec.kind,
                is_upper: dec.is_upper,
            });
        }
        buf.raw_keys = normalized;

        if buf.is_valid_vietnamese_structure() {
            Some(buf)
        } else {
            None
        }
    }

    /// Append a raw ASCII letter (preserving capitalization), auto-promoting `ưo` + coda → `ươ`,
    /// or latching `raw_mode` if the resulting sequence violates Vietnamese phonotactics.
    pub fn push_ascii(&mut self, ch: char) {
        self.raw_keys.push(ch);
        self.last_modifier_key = None;

        if self.raw_mode {
            return;
        }

        let Some(dec) = decompose_char(ch) else {
            self.raw_mode = true;
            return;
        };

        if !ch.eq_ignore_ascii_case(&'w') {
            self.standalone_w_origin = None;
        }
        self.cells.push(LetterCell {
            kind: dec.kind,
            is_upper: dec.is_upper,
        });
        self.maybe_promote_uo_horn();

        if !self.is_valid_vietnamese_structure() {
            self.raw_mode = true;
        }
    }

    /// Remove the last character/cell. Returns `true` if the buffer is still non-empty.
    pub fn pop_last(&mut self) -> bool {
        if self.raw_mode {
            self.raw_keys.pop();
            if self.raw_keys.is_empty() {
                self.clear();
                return false;
            }
            return true;
        }

        let popped_idx = self.cells.len().checked_sub(1);
        self.cells.pop();
        if self.standalone_w_origin == popped_idx {
            self.standalone_w_origin = None;
        }
        if self.vowel_nucleus_indices().is_empty() {
            self.tone = Tone::None;
        }
        self.last_modifier_key = None;
        self.escaped_tone = None;
        self.escaped_circumflex = false;
        self.escaped_horn_breve = false;
        self.escaped_d_stroke = false;
        self.escaped_standalone_w = false;

        if self.cells.is_empty() {
            self.clear();
            false
        } else {
            self.raw_keys = self.render_composed(ToneStyle::Modern);
            true
        }
    }

    /// Render the syllable in NFC (or exact raw ASCII keystrokes if latched into `raw_mode`).
    pub fn render(&self, style: ToneStyle) -> String {
        if self.raw_mode {
            return self.raw_keys.clone();
        }
        self.render_composed(style)
    }

    fn render_composed(&self, style: ToneStyle) -> String {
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

    fn record_modifier_escape(&mut self, raw_key: char) -> ModifierOutcome {
        let consecutive = self
            .last_modifier_key
            .is_some_and(|prev| prev.eq_ignore_ascii_case(&raw_key));
        self.last_modifier_key = None;

        if raw_key.is_ascii_alphabetic() {
            if !consecutive {
                self.raw_keys.push(raw_key);
            }
            if let Some(dec) = decompose_char(raw_key) {
                self.cells.push(LetterCell {
                    kind: dec.kind,
                    is_upper: dec.is_upper,
                });
            }
            if !self.is_valid_vietnamese_structure() {
                self.raw_mode = true;
            }
            ModifierOutcome::Applied
        } else {
            ModifierOutcome::EscapedCommitTrigger
        }
    }

    /// Apply or undo a tone mark (`s/f/r/x/j` in Telex, `1..=5` in VNI).
    pub fn apply_tone(&mut self, tone: Tone, raw_key: char) -> ModifierOutcome {
        if self.raw_mode
            || !self.is_valid_vietnamese_structure()
            || self.vowel_nucleus_indices().is_empty()
        {
            return ModifierOutcome::NotApplicable;
        }
        if self.escaped_tone == Some(tone) {
            return ModifierOutcome::NotApplicable;
        }
        if self.tone == tone {
            self.tone = Tone::None;
            self.escaped_tone = Some(tone);
            return self.record_modifier_escape(raw_key);
        }
        self.tone = tone;
        self.escaped_tone = None;
        self.standalone_w_origin = None;
        if raw_key.is_ascii_alphabetic() {
            self.raw_keys.push(raw_key);
        }
        self.last_modifier_key = Some(raw_key);
        ModifierOutcome::Applied
    }

    /// Remove an active tone mark (`z` in Telex, `0` in VNI).
    pub fn clear_tone(&mut self) -> ModifierOutcome {
        if self.raw_mode || self.tone == Tone::None {
            ModifierOutcome::NotApplicable
        } else {
            self.tone = Tone::None;
            self.escaped_tone = None;
            self.last_modifier_key = None;
            ModifierOutcome::Applied
        }
    }

    /// Apply or undo `d` → `đ` (`dd` / delayed `d` in Telex, `9` in VNI).
    pub fn apply_d_stroke(&mut self, raw_key: char) -> ModifierOutcome {
        if self.raw_mode || self.escaped_d_stroke || !self.is_valid_vietnamese_structure() {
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
            return self.record_modifier_escape(raw_key);
        }
        *stroked = true;
        self.standalone_w_origin = None;
        if raw_key.is_ascii_alphabetic() {
            self.raw_keys.push(raw_key);
        }
        self.last_modifier_key = Some(raw_key);
        ModifierOutcome::Applied
    }

    /// Apply or undo circumflex (`â`, `ê`, `ô`).
    pub fn apply_circumflex(
        &mut self,
        target_base: Option<BaseVowel>,
        raw_key: char,
    ) -> ModifierOutcome {
        if self.raw_mode || self.escaped_circumflex || !self.is_valid_vietnamese_structure() {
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

        let is_already_circumflex = matches!(
            self.cells[idx].kind,
            LetterKind::Vowel {
                shape: VowelShape::Circumflex,
                ..
            }
        );

        if is_already_circumflex {
            self.set_vowel_shape(idx, VowelShape::Plain);
            self.escaped_circumflex = true;
            return self.record_modifier_escape(raw_key);
        }

        self.set_vowel_shape(idx, VowelShape::Circumflex);
        if !self.is_valid_vietnamese_structure() {
            self.set_vowel_shape(idx, VowelShape::Plain);
            return ModifierOutcome::NotApplicable;
        }
        self.standalone_w_origin = None;
        if raw_key.is_ascii_alphabetic() {
            self.raw_keys.push(raw_key);
        }
        self.last_modifier_key = Some(raw_key);
        ModifierOutcome::Applied
    }

    /// Apply or undo breve (`ă`) / horn (`ơ`, `ư`, `ươ`, `ưa`) / Telex standalone `w` → `ư`.
    pub fn apply_horn_or_breve(
        &mut self,
        mode: HornBreveMode,
        raw_key: char,
        allow_standalone_w: bool,
    ) -> ModifierOutcome {
        if self.raw_mode {
            return ModifierOutcome::NotApplicable;
        }

        // Immediate double-`w` escape for Telex standalone `w` (`w` -> `ư` -> `w`).
        if mode == HornBreveMode::TelexW {
            if let Some(origin_idx) = self.standalone_w_origin {
                if origin_idx + 1 == self.cells.len() {
                    let was_upper = self.cells[origin_idx].is_upper;
                    self.cells.pop();
                    self.standalone_w_origin = None;
                    self.escaped_standalone_w = true;
                    self.last_modifier_key = None;
                    let literal = if was_upper { 'W' } else { 'w' };
                    if let Some(dec) = decompose_char(literal) {
                        self.cells.push(LetterCell {
                            kind: dec.kind,
                            is_upper: dec.is_upper,
                        });
                    }
                    if !self.is_valid_vietnamese_structure() {
                        self.raw_mode = true;
                    }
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

        // 2. Diphthong `ua` + Telex `w` -> `ưa` (`muaw` -> `mưa`, `cuawr` -> `cửa`, `giuawx` -> `giữa`),
        //    whereas `quanw` has `qu-` onset stripped (`nucleus == [a]`) so it still produces `quăn`.
        if mode == HornBreveMode::TelexW {
            if let Some(outcome) = self.try_apply_ua_to_ua_horn(&nucleus, raw_key) {
                return outcome;
            }
        }

        // 3. Single vowel modification (searching right-to-left so `oa` + `w` -> `oă`).
        if let Some(outcome) = self.try_apply_single_horn_or_breve(&nucleus, mode, raw_key) {
            return outcome;
        }

        // 4. Telex standalone `w` -> `ư` when no vowels exist yet (`w` -> `ư`, `tw` -> `tư`).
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
            self.raw_keys.push(raw_key);
            self.last_modifier_key = Some(raw_key);
            return ModifierOutcome::Applied;
        }

        ModifierOutcome::NotApplicable
    }

    /// True if `self` conforms to valid Vietnamese onset + phonotactically valid vowel nucleus + coda.
    pub fn is_valid_vietnamese_structure(&self) -> bool {
        if self.raw_mode {
            return false;
        }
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

        let coda = self.ascii_slice(vowel_end, self.cells.len());
        if !VALID_CODAS.contains(&coda.as_str()) {
            return false;
        }

        let nucleus = self.vowel_nucleus_indices();
        self.is_valid_nucleus_and_coda(&nucleus, &coda)
    }

    fn is_valid_nucleus_and_coda(&self, nucleus: &[usize], coda: &str) -> bool {
        match nucleus.len() {
            0 => coda.is_empty(),
            1 => true,
            2 => {
                let pattern = self.nucleus_code(nucleus);
                if pattern == "ue" {
                    // Plain `ue` is only a typing precursor for `uê` (`thuế`, `huệ`, `uể`)
                    // before any tone is applied; `u` + `s` + `e` is English `use`/`user`/`uses`.
                    self.tone == Tone::None && coda.is_empty()
                } else if CLOSED_ELIGIBLE_DIPHTHONGS.contains(&pattern.as_str()) {
                    true
                } else {
                    coda.is_empty() && OPEN_ONLY_DIPHTHONGS.contains(&pattern.as_str())
                }
            }
            3 => {
                let pattern = self.nucleus_code(nucleus);
                if pattern == "uye" || pattern == "uyê" {
                    matches!(coda, "" | "n" | "t")
                } else {
                    coda.is_empty() && OPEN_ONLY_TRIPHTHONGS.contains(&pattern.as_str())
                }
            }
            _ => false,
        }
    }

    fn nucleus_code(&self, nucleus: &[usize]) -> String {
        let mut s = String::with_capacity(6);
        for &idx in nucleus {
            if let LetterKind::Vowel { base, shape } = self.cells[idx].kind {
                s.push(compose_letter(
                    LetterKind::Vowel { base, shape },
                    Tone::None,
                    false,
                ));
            }
        }
        s
    }

    fn can_accept_standalone_w(&self) -> bool {
        let onset = self.ascii_slice(0, self.cells.len());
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
            return Some(self.record_modifier_escape(raw_key));
        }

        self.set_vowel_shape(u_idx, VowelShape::Horn);
        self.set_vowel_shape(o_idx, VowelShape::Horn);
        self.standalone_w_origin = None;
        if raw_key.is_ascii_alphabetic() {
            self.raw_keys.push(raw_key);
        }
        self.last_modifier_key = Some(raw_key);
        Some(ModifierOutcome::Applied)
    }

    fn try_apply_ua_to_ua_horn(
        &mut self,
        nucleus: &[usize],
        raw_key: char,
    ) -> Option<ModifierOutcome> {
        if nucleus.len() != 2 || self.has_coda() {
            return None;
        }
        let (u_idx, a_idx) = (nucleus[0], nucleus[1]);
        let (
            LetterKind::Vowel {
                base: BaseVowel::U,
                shape: u_shape,
            },
            LetterKind::Vowel {
                base: BaseVowel::A,
                shape: VowelShape::Plain,
            },
        ) = (self.cells[u_idx].kind, self.cells[a_idx].kind)
        else {
            return None;
        };

        if u_shape == VowelShape::Horn {
            self.set_vowel_shape(u_idx, VowelShape::Plain);
            self.escaped_horn_breve = true;
            return Some(self.record_modifier_escape(raw_key));
        }

        self.set_vowel_shape(u_idx, VowelShape::Horn);
        self.standalone_w_origin = None;
        self.raw_keys.push(raw_key);
        self.last_modifier_key = Some(raw_key);
        Some(ModifierOutcome::Applied)
    }

    fn try_apply_single_horn_or_breve(
        &mut self,
        nucleus: &[usize],
        mode: HornBreveMode,
        raw_key: char,
    ) -> Option<ModifierOutcome> {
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
        })?;

        let LetterKind::Vowel { base, shape } = self.cells[target_idx].kind else {
            return None;
        };
        let desired = match base {
            BaseVowel::A => VowelShape::Breve,
            BaseVowel::O | BaseVowel::U => VowelShape::Horn,
            _ => return None,
        };

        if shape == desired {
            self.set_vowel_shape(target_idx, VowelShape::Plain);
            self.escaped_horn_breve = true;
            return Some(self.record_modifier_escape(raw_key));
        }

        self.set_vowel_shape(target_idx, desired);
        if !self.is_valid_vietnamese_structure() {
            self.set_vowel_shape(target_idx, shape);
            return None;
        }
        self.standalone_w_origin = None;
        if raw_key.is_ascii_alphabetic() {
            self.raw_keys.push(raw_key);
        }
        self.last_modifier_key = Some(raw_key);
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

    /// Auto-promote `ưo` -> `ươ` when followed by a coda or glide (`t r u w o n g` -> `trương`).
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
