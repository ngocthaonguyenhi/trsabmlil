//! Bidirectional NFC Vietnamese vowel and consonant lookup tables.
//!
//! Zero heap allocations; all 144 precomposed NFC vowel forms live in constant tables.

/// The six Latin base vowels in Vietnamese orthography.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BaseVowel {
    A,
    E,
    I,
    O,
    U,
    Y,
}

/// Diacritic shape modifying a vowel's quality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VowelShape {
    #[default]
    Plain,
    /// Breve (trăng): `ă`
    Breve,
    /// Circumflex (mũ): `â`, `ê`, `ô`
    Circumflex,
    /// Horn (móc): `ơ`, `ư`
    Horn,
}

/// The six lexical tones of Vietnamese (five diacritic marks + level tone).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Tone {
    /// Ngang (no tone mark)
    #[default]
    None,
    /// Sắc (acute): `á`
    Acute,
    /// Huyền (grave): `à`
    Grave,
    /// Hỏi (hook above): `ả`
    Hook,
    /// Ngã (tilde): `ã`
    Tilde,
    /// Nặng (dot below): `ạ`
    Dot,
}

/// Structural classification of a single letter in a Vietnamese syllable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LetterKind {
    Vowel { base: BaseVowel, shape: VowelShape },
    D { stroked: bool },
    Consonant(char),
}

/// Decomposed representation of an NFC character parsed from host text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecomposedChar {
    pub kind: LetterKind,
    pub tone: Tone,
    pub is_upper: bool,
}

const fn tone_index(tone: Tone) -> usize {
    match tone {
        Tone::None => 0,
        Tone::Acute => 1,
        Tone::Grave => 2,
        Tone::Hook => 3,
        Tone::Tilde => 4,
        Tone::Dot => 5,
    }
}

/// Precomposed lowercase NFC forms ordered by `[None, Acute, Grave, Hook, Tilde, Dot]`.
const VOWEL_ROWS: &[(BaseVowel, VowelShape, [char; 6], [char; 6])] = &[
    (
        BaseVowel::A,
        VowelShape::Plain,
        ['a', 'á', 'à', 'ả', 'ã', 'ạ'],
        ['A', 'Á', 'À', 'Ả', 'Ã', 'Ạ'],
    ),
    (
        BaseVowel::A,
        VowelShape::Breve,
        ['ă', 'ắ', 'ằ', 'ẳ', 'ẵ', 'ặ'],
        ['Ă', 'Ắ', 'Ằ', 'Ẳ', 'Ẵ', 'Ặ'],
    ),
    (
        BaseVowel::A,
        VowelShape::Circumflex,
        ['â', 'ấ', 'ầ', 'ẩ', 'ẫ', 'ậ'],
        ['Â', 'Ấ', 'Ầ', 'Ẩ', 'Ẫ', 'Ậ'],
    ),
    (
        BaseVowel::E,
        VowelShape::Plain,
        ['e', 'é', 'è', 'ẻ', 'ẽ', 'ẹ'],
        ['E', 'É', 'È', 'Ẻ', 'Ẽ', 'Ẹ'],
    ),
    (
        BaseVowel::E,
        VowelShape::Circumflex,
        ['ê', 'ế', 'ề', 'ể', 'ễ', 'ệ'],
        ['Ê', 'Ế', 'Ề', 'Ể', 'Ễ', 'Ệ'],
    ),
    (
        BaseVowel::I,
        VowelShape::Plain,
        ['i', 'í', 'ì', 'ỉ', 'ĩ', 'ị'],
        ['I', 'Í', 'Ì', 'Ỉ', 'Ĩ', 'Ị'],
    ),
    (
        BaseVowel::O,
        VowelShape::Plain,
        ['o', 'ó', 'ò', 'ỏ', 'õ', 'ọ'],
        ['O', 'Ó', 'Ò', 'Ỏ', 'Õ', 'Ọ'],
    ),
    (
        BaseVowel::O,
        VowelShape::Circumflex,
        ['ô', 'ố', 'ồ', 'ổ', 'ỗ', 'ộ'],
        ['Ô', 'Ố', 'Ồ', 'Ổ', 'Ỗ', 'Ộ'],
    ),
    (
        BaseVowel::O,
        VowelShape::Horn,
        ['ơ', 'ớ', 'ờ', 'ở', 'ỡ', 'ợ'],
        ['Ơ', 'Ớ', 'Ờ', 'Ở', 'Ỡ', 'Ợ'],
    ),
    (
        BaseVowel::U,
        VowelShape::Plain,
        ['u', 'ú', 'ù', 'ủ', 'ũ', 'ụ'],
        ['U', 'Ú', 'Ù', 'Ủ', 'Ũ', 'Ụ'],
    ),
    (
        BaseVowel::U,
        VowelShape::Horn,
        ['ư', 'ứ', 'ừ', 'ử', 'ữ', 'ự'],
        ['Ư', 'Ứ', 'Ừ', 'Ử', 'Ữ', 'Ự'],
    ),
    (
        BaseVowel::Y,
        VowelShape::Plain,
        ['y', 'ý', 'ỳ', 'ỷ', 'ỹ', 'ỵ'],
        ['Y', 'Ý', 'Ỳ', 'Ỷ', 'Ỹ', 'Ỵ'],
    ),
];

const TONES: [Tone; 6] = [
    Tone::None,
    Tone::Acute,
    Tone::Grave,
    Tone::Hook,
    Tone::Tilde,
    Tone::Dot,
];

/// Compose a Vietnamese vowel into its precomposed NFC `char`, preserving exact casing.
pub fn compose_vowel(base: BaseVowel, shape: VowelShape, tone: Tone, is_upper: bool) -> char {
    let idx = tone_index(tone);
    for &(row_base, row_shape, lower, upper) in VOWEL_ROWS {
        if row_base == base && row_shape == shape {
            return if is_upper { upper[idx] } else { lower[idx] };
        }
    }
    // Fallback to plain vowel if an unsupported shape combination is ever requested.
    for &(row_base, row_shape, lower, upper) in VOWEL_ROWS {
        if row_base == base && row_shape == VowelShape::Plain {
            return if is_upper { upper[idx] } else { lower[idx] };
        }
    }
    if is_upper {
        'A'
    } else {
        'a'
    }
}

/// Compose a `LetterKind` + optional tone into its NFC `char`.
pub fn compose_letter(kind: LetterKind, tone: Tone, is_upper: bool) -> char {
    match kind {
        LetterKind::Vowel { base, shape } => compose_vowel(base, shape, tone, is_upper),
        LetterKind::D { stroked: true } => {
            if is_upper {
                'Đ'
            } else {
                'đ'
            }
        }
        LetterKind::D { stroked: false } => {
            if is_upper {
                'D'
            } else {
                'd'
            }
        }
        LetterKind::Consonant(ch) => {
            if is_upper {
                ch.to_ascii_uppercase()
            } else {
                ch
            }
        }
    }
}

/// Decompose any NFC Vietnamese vowel, `đ`/`Đ`, or ASCII letter into structured components.
pub fn decompose_char(ch: char) -> Option<DecomposedChar> {
    match ch {
        'd' => {
            return Some(DecomposedChar {
                kind: LetterKind::D { stroked: false },
                tone: Tone::None,
                is_upper: false,
            })
        }
        'D' => {
            return Some(DecomposedChar {
                kind: LetterKind::D { stroked: false },
                tone: Tone::None,
                is_upper: true,
            })
        }
        'đ' => {
            return Some(DecomposedChar {
                kind: LetterKind::D { stroked: true },
                tone: Tone::None,
                is_upper: false,
            })
        }
        'Đ' => {
            return Some(DecomposedChar {
                kind: LetterKind::D { stroked: true },
                tone: Tone::None,
                is_upper: true,
            })
        }
        _ => {}
    }

    for &(base, shape, lower, upper) in VOWEL_ROWS {
        for (i, &c) in lower.iter().enumerate() {
            if c == ch {
                return Some(DecomposedChar {
                    kind: LetterKind::Vowel { base, shape },
                    tone: TONES[i],
                    is_upper: false,
                });
            }
        }
        for (i, &c) in upper.iter().enumerate() {
            if c == ch {
                return Some(DecomposedChar {
                    kind: LetterKind::Vowel { base, shape },
                    tone: TONES[i],
                    is_upper: true,
                });
            }
        }
    }

    if ch.is_ascii_alphabetic() {
        return Some(DecomposedChar {
            kind: LetterKind::Consonant(ch.to_ascii_lowercase()),
            tone: Tone::None,
            is_upper: ch.is_ascii_uppercase(),
        });
    }

    None
}

/// Return the plain lowercase ASCII base letter of a `LetterKind` for onset/coda validation.
pub const fn ascii_base(kind: LetterKind) -> char {
    match kind {
        LetterKind::Vowel { base, .. } => match base {
            BaseVowel::A => 'a',
            BaseVowel::E => 'e',
            BaseVowel::I => 'i',
            BaseVowel::O => 'o',
            BaseVowel::U => 'u',
            BaseVowel::Y => 'y',
        },
        LetterKind::D { .. } => 'd',
        LetterKind::Consonant(c) => c,
    }
}
