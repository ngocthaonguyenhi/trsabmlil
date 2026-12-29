//! Declarative keyboard layout model and built-in English QWERTY layout.

use crate::types::{KeyId, KeyboardLayer};

/// Behavioral definition bound to a visual keycap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyBehavior {
    Char {
        normal: char,
        shifted: Option<char>,
    },
    Text(String),
    Backspace,
    Space,
    Enter,
    Shift,
    SwitchLayer(KeyboardLayer),
    NextInputMethod,
}

/// Visual styling role used by native views to theme keycaps consistently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyVisualRole {
    Character,
    Modifier,
    Action,
    Spacebar,
}

/// Specification of a single key within a layout row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeySpec {
    pub id: KeyId,
    pub label: String,
    pub shifted_label: Option<String>,
    pub behavior: KeyBehavior,
    pub long_press_alts: Vec<String>,
    /// Key width in thousandths of a standard unit key (e.g., `1000` = 1.0u, `1500` = 1.5u).
    pub width_milli: u16,
    pub role: KeyVisualRole,
}

/// Horizontal row of keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowSpec {
    pub keys: Vec<KeySpec>,
}

/// Complete key grid for a single keyboard layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerSpec {
    pub layer: KeyboardLayer,
    pub rows: Vec<RowSpec>,
}

/// Declarative multi-layer keyboard layout owned by `KeyboardEngine`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyboardLayout {
    pub id: String,
    pub display_name: String,
    pub layers: Vec<LayerSpec>,
}

impl KeyboardLayout {
    /// Look up a `LayerSpec` by layer enum.
    pub fn layer(&self, layer: KeyboardLayer) -> Option<&LayerSpec> {
        self.layers.iter().find(|spec| spec.layer == layer)
    }

    /// Resolve a `KeyId` within `layer`.
    pub fn resolve_key(&self, layer: KeyboardLayer, id: KeyId) -> Option<&KeySpec> {
        self.layer(layer)?
            .rows
            .iter()
            .flat_map(|row| row.keys.iter())
            .find(|key| key.id == id)
    }

    /// Built-in Phase 1 English QWERTY layout with Alphabetic, Symbols, `SymbolsShift`, and Numpad layers.
    pub fn qwerty_en() -> Self {
        let mut next_id: u16 = 1;
        let alpha_layer = qwerty_alpha_layer(&mut next_id);
        let symbols_layer = qwerty_symbols_layer(&mut next_id);
        let symbols_shift_layer = qwerty_symbols_shift_layer(&mut next_id);
        let numpad_layer = qwerty_numpad_layer(&mut next_id);

        Self {
            id: "core.qwerty.en".to_owned(),
            display_name: "English (QWERTY)".to_owned(),
            layers: vec![alpha_layer, symbols_layer, symbols_shift_layer, numpad_layer],
        }
    }
}

fn alloc_id(next_id: &mut u16) -> KeyId {
    let id = KeyId(*next_id);
    *next_id += 1;
    id
}

fn qwerty_alpha_layer(next_id: &mut u16) -> LayerSpec {
    LayerSpec {
        layer: KeyboardLayer::Alphabetic,
        rows: vec![
            RowSpec {
                keys: [
                    ('q', &["1"][..]),
                    ('w', &["2"][..]),
                    ('e', &["3", "è", "é", "ẻ", "ẽ", "ẹ", "ê"][..]),
                    ('r', &["4"][..]),
                    ('t', &["5"][..]),
                    ('y', &["6", "ỳ", "ý", "ỷ", "ỹ", "ỵ"][..]),
                    ('u', &["7", "ù", "ú", "ủ", "ũ", "ụ", "ư"][..]),
                    ('i', &["8", "ì", "í", "ỉ", "ĩ", "ị"][..]),
                    ('o', &["9", "ò", "ó", "ỏ", "õ", "ọ", "ô", "ơ"][..]),
                    ('p', &["0"][..]),
                ]
                .into_iter()
                .map(|(ch, alts)| alpha_key(alloc_id(next_id), ch, alts))
                .collect(),
            },
            RowSpec {
                keys: [
                    ('a', &["à", "á", "ả", "ã", "ạ", "ă", "â"][..]),
                    ('s', &["ß"][..]),
                    ('d', &["đ"][..]),
                    ('f', &[][..]),
                    ('g', &[][..]),
                    ('h', &[][..]),
                    ('j', &[][..]),
                    ('k', &[][..]),
                    ('l', &[][..]),
                ]
                .into_iter()
                .map(|(ch, alts)| alpha_key(alloc_id(next_id), ch, alts))
                .collect(),
            },
            RowSpec {
                keys: {
                    let mut row = vec![modifier_key(
                        alloc_id(next_id),
                        "⇧",
                        KeyBehavior::Shift,
                        1500,
                    )];
                    for ch in ['z', 'x', 'c', 'v', 'b', 'n', 'm'] {
                        row.push(alpha_key(alloc_id(next_id), ch, &[]));
                    }
                    row.push(modifier_key(
                        alloc_id(next_id),
                        "⌫",
                        KeyBehavior::Backspace,
                        1500,
                    ));
                    row
                },
            },
            RowSpec {
                keys: vec![
                    modifier_key(
                        alloc_id(next_id),
                        "?123",
                        KeyBehavior::SwitchLayer(KeyboardLayer::Symbols),
                        1500,
                    ),
                    modifier_key(alloc_id(next_id), "🌐", KeyBehavior::NextInputMethod, 1000),
                    symbol_key(alloc_id(next_id), ',', None, 1000),
                    spacebar_key(alloc_id(next_id), 4000),
                    symbol_key(
                        alloc_id(next_id),
                        '.',
                        Some(&["!", "?", ",", ";", ":"]),
                        1000,
                    ),
                    enter_key(alloc_id(next_id), 1500),
                ],
            },
        ],
    }
}

fn qwerty_symbols_layer(next_id: &mut u16) -> LayerSpec {
    LayerSpec {
        layer: KeyboardLayer::Symbols,
        rows: vec![
            RowSpec {
                keys: ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0']
                    .into_iter()
                    .map(|ch| symbol_key(alloc_id(next_id), ch, None, 1000))
                    .collect(),
            },
            RowSpec {
                keys: ['@', '#', '$', '_', '&', '-', '+', '(', ')', '/']
                    .into_iter()
                    .map(|ch| symbol_key(alloc_id(next_id), ch, None, 1000))
                    .collect(),
            },
            RowSpec {
                keys: {
                    let mut row = vec![modifier_key(
                        alloc_id(next_id),
                        "=\\<",
                        KeyBehavior::SwitchLayer(KeyboardLayer::SymbolsShift),
                        1500,
                    )];
                    for ch in ['*', '"', '\'', ':', ';', '!', '?'] {
                        row.push(symbol_key(alloc_id(next_id), ch, None, 1000));
                    }
                    row.push(modifier_key(
                        alloc_id(next_id),
                        "⌫",
                        KeyBehavior::Backspace,
                        1500,
                    ));
                    row
                },
            },
            RowSpec {
                keys: vec![
                    modifier_key(
                        alloc_id(next_id),
                        "ABC",
                        KeyBehavior::SwitchLayer(KeyboardLayer::Alphabetic),
                        1500,
                    ),
                    symbol_key(alloc_id(next_id), ',', None, 1000),
                    spacebar_key(alloc_id(next_id), 5000),
                    symbol_key(alloc_id(next_id), '.', None, 1000),
                    enter_key(alloc_id(next_id), 1500),
                ],
            },
        ],
    }
}

fn qwerty_symbols_shift_layer(next_id: &mut u16) -> LayerSpec {
    LayerSpec {
        layer: KeyboardLayer::SymbolsShift,
        rows: vec![
            RowSpec {
                keys: ['~', '`', '|', '•', '√', 'π', '÷', '×', '§', 'Δ']
                    .into_iter()
                    .map(|ch| symbol_key(alloc_id(next_id), ch, None, 1000))
                    .collect(),
            },
            RowSpec {
                keys: ['£', '¢', '€', '¥', '^', '°', '=', '{', '}', '\\']
                    .into_iter()
                    .map(|ch| symbol_key(alloc_id(next_id), ch, None, 1000))
                    .collect(),
            },
            RowSpec {
                keys: {
                    let mut row = vec![modifier_key(
                        alloc_id(next_id),
                        "?123",
                        KeyBehavior::SwitchLayer(KeyboardLayer::Symbols),
                        1500,
                    )];
                    for ch in ['%', '©', '®', '™', '✓', '[', ']'] {
                        row.push(symbol_key(alloc_id(next_id), ch, None, 1000));
                    }
                    row.push(modifier_key(
                        alloc_id(next_id),
                        "⌫",
                        KeyBehavior::Backspace,
                        1500,
                    ));
                    row
                },
            },
            RowSpec {
                keys: vec![
                    modifier_key(
                        alloc_id(next_id),
                        "ABC",
                        KeyBehavior::SwitchLayer(KeyboardLayer::Alphabetic),
                        1500,
                    ),
                    symbol_key(alloc_id(next_id), '<', None, 1000),
                    spacebar_key(alloc_id(next_id), 5000),
                    symbol_key(alloc_id(next_id), '>', None, 1000),
                    enter_key(alloc_id(next_id), 1500),
                ],
            },
        ],
    }
}

fn qwerty_numpad_layer(next_id: &mut u16) -> LayerSpec {
    LayerSpec {
        layer: KeyboardLayer::Numpad,
        rows: vec![
            RowSpec {
                keys: vec![
                    symbol_key(alloc_id(next_id), '1', None, 1000),
                    symbol_key(alloc_id(next_id), '2', None, 1000),
                    symbol_key(alloc_id(next_id), '3', None, 1000),
                    symbol_key(alloc_id(next_id), '-', None, 1000),
                ],
            },
            RowSpec {
                keys: vec![
                    symbol_key(alloc_id(next_id), '4', None, 1000),
                    symbol_key(alloc_id(next_id), '5', None, 1000),
                    symbol_key(alloc_id(next_id), '6', None, 1000),
                    modifier_key(alloc_id(next_id), "␣", KeyBehavior::Space, 1000),
                ],
            },
            RowSpec {
                keys: vec![
                    symbol_key(alloc_id(next_id), '7', None, 1000),
                    symbol_key(alloc_id(next_id), '8', None, 1000),
                    symbol_key(alloc_id(next_id), '9', None, 1000),
                    modifier_key(alloc_id(next_id), "⌫", KeyBehavior::Backspace, 1000),
                ],
            },
            RowSpec {
                keys: vec![
                    symbol_key(alloc_id(next_id), '+', Some(&["*", "#"]), 1000),
                    symbol_key(alloc_id(next_id), '0', None, 1000),
                    symbol_key(alloc_id(next_id), '.', Some(&[","]), 1000),
                    enter_key(alloc_id(next_id), 1000),
                ],
            },
        ],
    }
}

fn spacebar_key(id: KeyId, width_milli: u16) -> KeySpec {
    KeySpec {
        id,
        label: "space".to_owned(),
        shifted_label: None,
        behavior: KeyBehavior::Space,
        long_press_alts: Vec::new(),
        width_milli,
        role: KeyVisualRole::Spacebar,
    }
}

fn enter_key(id: KeyId, width_milli: u16) -> KeySpec {
    KeySpec {
        id,
        label: "↵".to_owned(),
        shifted_label: None,
        behavior: KeyBehavior::Enter,
        long_press_alts: Vec::new(),
        width_milli,
        role: KeyVisualRole::Action,
    }
}

fn alpha_key(id: KeyId, ch: char, alts: &[&str]) -> KeySpec {
    let upper = ch.to_ascii_uppercase();
    KeySpec {
        id,
        label: ch.to_string(),
        shifted_label: Some(upper.to_string()),
        behavior: KeyBehavior::Char {
            normal: ch,
            shifted: Some(upper),
        },
        long_press_alts: alts.iter().map(|s| (*s).to_owned()).collect(),
        width_milli: 1000,
        role: KeyVisualRole::Character,
    }
}

fn symbol_key(id: KeyId, ch: char, alts: Option<&[&str]>, width_milli: u16) -> KeySpec {
    KeySpec {
        id,
        label: ch.to_string(),
        shifted_label: None,
        behavior: KeyBehavior::Char {
            normal: ch,
            shifted: None,
        },
        long_press_alts: alts
            .map(|items| items.iter().map(|s| (*s).to_owned()).collect())
            .unwrap_or_default(),
        width_milli,
        role: KeyVisualRole::Character,
    }
}

fn modifier_key(id: KeyId, label: &str, behavior: KeyBehavior, width_milli: u16) -> KeySpec {
    KeySpec {
        id,
        label: label.to_owned(),
        shifted_label: None,
        behavior,
        long_press_alts: Vec::new(),
        width_milli,
        role: KeyVisualRole::Modifier,
    }
}
