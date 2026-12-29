//! Read-only static catalog of categorized Unicode special characters.
//!
//! Stored purely in `.rodata` (`&'static` slices) so startup costs zero heap allocations
//! and contributes negligible dirty RSS under iOS Jetsam memory limits.

/// Top-level category in the Unicode & Special Character picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnicodeCategory {
    Math,
    Currency,
    Programming,
    Arrows,
    SuperscriptSubscript,
    CombiningMarks,
    PunctuationAndSymbols,
    Greek,
}

/// Metadata describing a `UnicodeCategory` for picker tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnicodeCategoryInfo {
    pub category: UnicodeCategory,
    pub id: &'static str,
    pub display_name: &'static str,
    pub icon: &'static str,
}

/// Static catalog entry for a special character or combining mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnicodeEntry {
    /// Text inserted into the editor when tapped (e.g., `"\u{0301}"` for combining acute).
    pub value: &'static str,
    /// Visual label shown on the picker keycap (e.g., `"◌́"` for combining marks).
    pub display: &'static str,
    /// Human-readable Unicode name.
    pub name: &'static str,
    /// Space-separated search keywords (lowercase ASCII).
    pub keywords: &'static str,
    /// Primary Unicode scalar codepoint (`U+XXXX`) for hex lookup and tooltips.
    pub codepoint: u32,
    pub category: UnicodeCategory,
}

pub const CATEGORIES: &[UnicodeCategoryInfo] = &[
    UnicodeCategoryInfo {
        category: UnicodeCategory::Math,
        id: "math",
        display_name: "Math",
        icon: "∑",
    },
    UnicodeCategoryInfo {
        category: UnicodeCategory::Currency,
        id: "currency",
        display_name: "Currency",
        icon: "₫",
    },
    UnicodeCategoryInfo {
        category: UnicodeCategory::Programming,
        id: "programming",
        display_name: "Code",
        icon: "{}",
    },
    UnicodeCategoryInfo {
        category: UnicodeCategory::Arrows,
        id: "arrows",
        display_name: "Arrows",
        icon: "→",
    },
    UnicodeCategoryInfo {
        category: UnicodeCategory::SuperscriptSubscript,
        id: "sup_sub",
        display_name: "Sup/Sub",
        icon: "x²",
    },
    UnicodeCategoryInfo {
        category: UnicodeCategory::CombiningMarks,
        id: "combining",
        display_name: "Diacritics",
        icon: "◌́",
    },
    UnicodeCategoryInfo {
        category: UnicodeCategory::PunctuationAndSymbols,
        id: "symbols",
        display_name: "Symbols",
        icon: "★",
    },
    UnicodeCategoryInfo {
        category: UnicodeCategory::Greek,
        id: "greek",
        display_name: "Greek",
        icon: "Ω",
    },
];

const fn entry(
    value: &'static str,
    name: &'static str,
    keywords: &'static str,
    codepoint: u32,
    category: UnicodeCategory,
) -> UnicodeEntry {
    UnicodeEntry {
        value,
        display: value,
        name,
        keywords,
        codepoint,
        category,
    }
}

const fn combining(
    value: &'static str,
    display: &'static str,
    name: &'static str,
    keywords: &'static str,
    codepoint: u32,
) -> UnicodeEntry {
    UnicodeEntry {
        value,
        display,
        name,
        keywords,
        codepoint,
        category: UnicodeCategory::CombiningMarks,
    }
}

pub const CATALOG: &[UnicodeEntry] = &[
    // --- Math ---
    entry("±", "Plus-Minus Sign", "plus minus tolerance pm", 0x00B1, UnicodeCategory::Math),
    entry("×", "Multiplication Sign", "multiply times cross product", 0x00D7, UnicodeCategory::Math),
    entry("÷", "Division Sign", "divide obelus", 0x00F7, UnicodeCategory::Math),
    entry("≠", "Not Equal To", "not equal neq", 0x2260, UnicodeCategory::Math),
    entry("≈", "Almost Equal To", "approx approximately", 0x2248, UnicodeCategory::Math),
    entry("≤", "Less-Than Or Equal To", "less equal leq lte", 0x2264, UnicodeCategory::Math),
    entry("≥", "Greater-Than Or Equal To", "greater equal geq gte", 0x2265, UnicodeCategory::Math),
    entry("∞", "Infinity", "infinite forever limit", 0x221E, UnicodeCategory::Math),
    entry("√", "Square Root", "sqrt radical root", 0x221A, UnicodeCategory::Math),
    entry("∑", "N-Ary Summation", "sum sigma total", 0x2211, UnicodeCategory::Math),
    entry("∏", "N-Ary Product", "product pi multiply", 0x220F, UnicodeCategory::Math),
    entry("∫", "Integral", "calculus integrate", 0x222B, UnicodeCategory::Math),
    entry("∂", "Partial Differential", "derivative partial del", 0x2202, UnicodeCategory::Math),
    entry("∇", "Nabla", "gradient divergence curl del", 0x2207, UnicodeCategory::Math),
    entry("∈", "Element Of", "in member set", 0x2208, UnicodeCategory::Math),
    entry("∉", "Not An Element Of", "not in set", 0x2209, UnicodeCategory::Math),
    entry("⊂", "Subset Of", "subset set", 0x2282, UnicodeCategory::Math),
    entry("⊆", "Subset Of Or Equal To", "subset equal set", 0x2286, UnicodeCategory::Math),
    entry("∪", "Union", "union cup set or", 0x222A, UnicodeCategory::Math),
    entry("∩", "Intersection", "intersect cap set and", 0x2229, UnicodeCategory::Math),
    entry("∅", "Empty Set", "null empty void zero", 0x2205, UnicodeCategory::Math),
    entry("∀", "For All", "universal quantifier logic", 0x2200, UnicodeCategory::Math),
    entry("∃", "There Exists", "existential quantifier logic", 0x2203, UnicodeCategory::Math),
    entry("¬", "Not Sign", "negation logic not", 0x00AC, UnicodeCategory::Math),
    entry("∧", "Logical And", "and conjunction logic", 0x2227, UnicodeCategory::Math),
    entry("∨", "Logical Or", "or disjunction logic", 0x2228, UnicodeCategory::Math),
    entry("⊕", "Circled Plus", "xor direct sum", 0x2295, UnicodeCategory::Math),
    entry("≡", "Identical To", "equivalent congruent mod", 0x2261, UnicodeCategory::Math),
    entry("∝", "Proportional To", "proportional alpha", 0x221D, UnicodeCategory::Math),
    entry("°", "Degree Sign", "degree angle temperature", 0x00B0, UnicodeCategory::Math),
    entry("′", "Prime", "minute feet derivative", 0x2032, UnicodeCategory::Math),
    entry("″", "Double Prime", "second inches", 0x2033, UnicodeCategory::Math),
    entry("‰", "Per Mille Sign", "permille thousand percent", 0x2030, UnicodeCategory::Math),
    entry("½", "Vulgar Fraction One Half", "half fraction 1/2", 0x00BD, UnicodeCategory::Math),
    entry("¼", "Vulgar Fraction One Quarter", "quarter fraction 1/4", 0x00BC, UnicodeCategory::Math),
    entry("¾", "Vulgar Fraction Three Quarters", "three quarters fraction 3/4", 0x00BE, UnicodeCategory::Math),

    // --- Currency ---
    entry("₫", "Dong Sign", "vnd vietnam vietnamese dong currency money", 0x20AB, UnicodeCategory::Currency),
    entry("$", "Dollar Sign", "usd dollar money currency", 0x0024, UnicodeCategory::Currency),
    entry("€", "Euro Sign", "eur euro europe currency", 0x20AC, UnicodeCategory::Currency),
    entry("£", "Pound Sign", "gbp pound sterling uk currency", 0x00A3, UnicodeCategory::Currency),
    entry("¥", "Yen Sign", "jpy cny yen yuan japan china currency", 0x00A5, UnicodeCategory::Currency),
    entry("₩", "Won Sign", "krw won korea currency", 0x20A9, UnicodeCategory::Currency),
    entry("₹", "Indian Rupee Sign", "inr rupee india currency", 0x20B9, UnicodeCategory::Currency),
    entry("฿", "Thai Baht Sign", "thb baht thailand currency", 0x0E3F, UnicodeCategory::Currency),
    entry("₱", "Peso Sign", "php peso philippines currency", 0x20B1, UnicodeCategory::Currency),
    entry("₽", "Ruble Sign", "rub ruble russia currency", 0x20BD, UnicodeCategory::Currency),
    entry("₺", "Turkish Lira Sign", "try lira turkey currency", 0x20BA, UnicodeCategory::Currency),
    entry("₴", "Hryvnia Sign", "uah hryvnia ukraine currency", 0x20B4, UnicodeCategory::Currency),
    entry("₪", "New Sheqel Sign", "ils shekel israel currency", 0x20AA, UnicodeCategory::Currency),
    entry("₦", "Naira Sign", "ngn naira nigeria currency", 0x20A6, UnicodeCategory::Currency),
    entry("₿", "Bitcoin Sign", "btc bitcoin crypto currency", 0x20BF, UnicodeCategory::Currency),
    entry("¢", "Cent Sign", "cent penny coin", 0x00A2, UnicodeCategory::Currency),
    entry("¤", "Currency Sign", "generic currency money", 0x00A4, UnicodeCategory::Currency),

    // --- Programming ---
    entry("{", "Left Curly Bracket", "open brace block json code", 0x007B, UnicodeCategory::Programming),
    entry("}", "Right Curly Bracket", "close brace block json code", 0x007D, UnicodeCategory::Programming),
    entry("[", "Left Square Bracket", "open bracket array index", 0x005B, UnicodeCategory::Programming),
    entry("]", "Right Square Bracket", "close bracket array index", 0x005D, UnicodeCategory::Programming),
    entry("<", "Less-Than Sign", "angle bracket generic tag lt", 0x003C, UnicodeCategory::Programming),
    entry(">", "Greater-Than Sign", "angle bracket generic tag gt", 0x003E, UnicodeCategory::Programming),
    entry("|", "Vertical Line", "pipe bitwise or union", 0x007C, UnicodeCategory::Programming),
    entry("\\", "Reverse Solidus", "backslash escape path", 0x005C, UnicodeCategory::Programming),
    entry("~", "Tilde", "home approx bitwise not", 0x007E, UnicodeCategory::Programming),
    entry("`", "Grave Accent", "backtick markdown template code", 0x0060, UnicodeCategory::Programming),
    entry("^", "Circumflex Accent", "caret xor power regex", 0x005E, UnicodeCategory::Programming),
    entry("&", "Ampersand", "and reference borrow pointer", 0x0026, UnicodeCategory::Programming),
    entry("=>", "Fat Arrow", "lambda closure match rust js", 0x21D2, UnicodeCategory::Programming),
    entry("->", "Thin Arrow", "return type pointer rust c", 0x2192, UnicodeCategory::Programming),
    entry("::", "Double Colon", "path scope namespace rust cpp", 0x003A, UnicodeCategory::Programming),
    entry("!=", "Not Equal Operator", "neq inequality code", 0x2260, UnicodeCategory::Programming),
    entry("&&", "Logical And Operator", "and boolean short-circuit", 0x0026, UnicodeCategory::Programming),
    entry("||", "Logical Or Operator", "or boolean fallback", 0x007C, UnicodeCategory::Programming),
    entry("«", "Left-Pointing Double Angle Quotation", "guillemet chevron quote", 0x00AB, UnicodeCategory::Programming),
    entry("»", "Right-Pointing Double Angle Quotation", "guillemet chevron quote", 0x00BB, UnicodeCategory::Programming),
    entry("§", "Section Sign", "section paragraph legal", 0x00A7, UnicodeCategory::Programming),
    entry("¶", "Pilcrow Sign", "paragraph newline", 0x00B6, UnicodeCategory::Programming),

    // --- Arrows ---
    entry("←", "Leftwards Arrow", "left arrow back", 0x2190, UnicodeCategory::Arrows),
    entry("→", "Rightwards Arrow", "right arrow next forward", 0x2192, UnicodeCategory::Arrows),
    entry("↑", "Upwards Arrow", "up arrow north", 0x2191, UnicodeCategory::Arrows),
    entry("↓", "Downwards Arrow", "down arrow south", 0x2193, UnicodeCategory::Arrows),
    entry("↔", "Left Right Arrow", "horizontal bidirectional both", 0x2194, UnicodeCategory::Arrows),
    entry("↕", "Up Down Arrow", "vertical bidirectional", 0x2195, UnicodeCategory::Arrows),
    entry("↖", "North West Arrow", "diagonal up left", 0x2196, UnicodeCategory::Arrows),
    entry("↗", "North East Arrow", "diagonal up right external", 0x2197, UnicodeCategory::Arrows),
    entry("↘", "South East Arrow", "diagonal down right", 0x2198, UnicodeCategory::Arrows),
    entry("↙", "South West Arrow", "diagonal down left", 0x2199, UnicodeCategory::Arrows),
    entry("⇐", "Leftwards Double Arrow", "implied by double left", 0x21D0, UnicodeCategory::Arrows),
    entry("⇒", "Rightwards Double Arrow", "implies fat arrow double right", 0x21D2, UnicodeCategory::Arrows),
    entry("⇔", "Left Right Double Arrow", "iff equivalent bidirectional", 0x21D4, UnicodeCategory::Arrows),
    entry("↩", "Leftwards Arrow With Hook", "return undo reply", 0x21A9, UnicodeCategory::Arrows),
    entry("↪", "Rightwards Arrow With Hook", "forward redo", 0x21AA, UnicodeCategory::Arrows),
    entry("↺", "Anticlockwise Open Circle Arrow", "undo refresh rotate left", 0x21BA, UnicodeCategory::Arrows),
    entry("↻", "Clockwise Open Circle Arrow", "redo reload rotate right", 0x21BB, UnicodeCategory::Arrows),
    entry("➜", "Heavy Round-Tipped Rightwards Arrow", "arrow bullet pointer", 0x279C, UnicodeCategory::Arrows),
    entry("➤", "Black Rightwards Arrowhead", "pointer chevron arrow", 0x27A4, UnicodeCategory::Arrows),
    entry("⇥", "Rightwards Arrow To Bar", "tab indent", 0x21E5, UnicodeCategory::Arrows),
    entry("⏎", "Return Symbol", "enter newline return", 0x23CE, UnicodeCategory::Arrows),

    // --- Superscript & Subscript ---
    entry("⁰", "Superscript Zero", "sup 0 power zero", 0x2070, UnicodeCategory::SuperscriptSubscript),
    entry("¹", "Superscript One", "sup 1 power one", 0x00B9, UnicodeCategory::SuperscriptSubscript),
    entry("²", "Superscript Two", "sup 2 squared power", 0x00B2, UnicodeCategory::SuperscriptSubscript),
    entry("³", "Superscript Three", "sup 3 cubed power", 0x00B3, UnicodeCategory::SuperscriptSubscript),
    entry("⁴", "Superscript Four", "sup 4 power", 0x2074, UnicodeCategory::SuperscriptSubscript),
    entry("⁵", "Superscript Five", "sup 5 power", 0x2075, UnicodeCategory::SuperscriptSubscript),
    entry("⁶", "Superscript Six", "sup 6 power", 0x2076, UnicodeCategory::SuperscriptSubscript),
    entry("⁷", "Superscript Seven", "sup 7 power", 0x2077, UnicodeCategory::SuperscriptSubscript),
    entry("⁸", "Superscript Eight", "sup 8 power", 0x2078, UnicodeCategory::SuperscriptSubscript),
    entry("⁹", "Superscript Nine", "sup 9 power", 0x2079, UnicodeCategory::SuperscriptSubscript),
    entry("⁺", "Superscript Plus", "sup plus positive", 0x207A, UnicodeCategory::SuperscriptSubscript),
    entry("⁻", "Superscript Minus", "sup minus negative", 0x207B, UnicodeCategory::SuperscriptSubscript),
    entry("ⁿ", "Superscript Latin Small Letter N", "sup n power", 0x207F, UnicodeCategory::SuperscriptSubscript),
    entry("₀", "Subscript Zero", "sub 0 zero chemistry", 0x2080, UnicodeCategory::SuperscriptSubscript),
    entry("₁", "Subscript One", "sub 1 one chemistry", 0x2081, UnicodeCategory::SuperscriptSubscript),
    entry("₂", "Subscript Two", "sub 2 two h2o co2", 0x2082, UnicodeCategory::SuperscriptSubscript),
    entry("₃", "Subscript Three", "sub 3 three", 0x2083, UnicodeCategory::SuperscriptSubscript),
    entry("₄", "Subscript Four", "sub 4 four", 0x2084, UnicodeCategory::SuperscriptSubscript),
    entry("₅", "Subscript Five", "sub 5 five", 0x2085, UnicodeCategory::SuperscriptSubscript),
    entry("₆", "Subscript Six", "sub 6 six", 0x2086, UnicodeCategory::SuperscriptSubscript),
    entry("₇", "Subscript Seven", "sub 7 seven", 0x2087, UnicodeCategory::SuperscriptSubscript),
    entry("₈", "Subscript Eight", "sub 8 eight", 0x2088, UnicodeCategory::SuperscriptSubscript),
    entry("₉", "Subscript Nine", "sub 9 nine", 0x2089, UnicodeCategory::SuperscriptSubscript),
    entry("₊", "Subscript Plus", "sub plus", 0x208A, UnicodeCategory::SuperscriptSubscript),
    entry("₋", "Subscript Minus", "sub minus", 0x208B, UnicodeCategory::SuperscriptSubscript),

    // --- Combining Marks (rendered with dotted circle U+25CC, inserted raw) ---
    combining("\u{0300}", "◌\u{0300}", "Combining Grave Accent", "huyen grave diacritic tone", 0x0300),
    combining("\u{0301}", "◌\u{0301}", "Combining Acute Accent", "sac acute diacritic tone", 0x0301),
    combining("\u{0302}", "◌\u{0302}", "Combining Circumflex Accent", "mu hat circumflex diacritic", 0x0302),
    combining("\u{0303}", "◌\u{0303}", "Combining Tilde", "nga tilde diacritic tone", 0x0303),
    combining("\u{0304}", "◌\u{0304}", "Combining Macron", "macron overbar long vowel", 0x0304),
    combining("\u{0306}", "◌\u{0306}", "Combining Breve", "trang breve diacritic", 0x0306),
    combining("\u{0308}", "◌\u{0308}", "Combining Diaeresis", "umlaut trema dots", 0x0308),
    combining("\u{0309}", "◌\u{0309}", "Combining Hook Above", "hoi hook vietnamese tone", 0x0309),
    combining("\u{030A}", "◌\u{030A}", "Combining Ring Above", "ring angstrom", 0x030A),
    combining("\u{030C}", "◌\u{030C}", "Combining Caron", "hacek caron v", 0x030C),
    combining("\u{031B}", "◌\u{031B}", "Combining Horn", "moc horn vietnamese", 0x031B),
    combining("\u{0323}", "◌\u{0323}", "Combining Dot Below", "nang dot below vietnamese tone", 0x0323),
    combining("\u{0327}", "◌\u{0327}", "Combining Cedilla", "cedilla french", 0x0327),
    combining("\u{0336}", "◌\u{0336}", "Combining Long Stroke Overlay", "strikethrough strike cross out", 0x0336),
    combining("\u{0332}", "◌\u{0332}", "Combining Low Line", "underline underbar", 0x0332),

    // --- Punctuation & Symbols ---
    entry("—", "Em Dash", "em dash long hyphen", 0x2014, UnicodeCategory::PunctuationAndSymbols),
    entry("–", "En Dash", "en dash range", 0x2013, UnicodeCategory::PunctuationAndSymbols),
    entry("…", "Horizontal Ellipsis", "dots ellipsis three", 0x2026, UnicodeCategory::PunctuationAndSymbols),
    entry("•", "Bullet", "dot bullet list point", 0x2022, UnicodeCategory::PunctuationAndSymbols),
    entry("·", "Middle Dot", "interpunct center dot", 0x00B7, UnicodeCategory::PunctuationAndSymbols),
    entry("©", "Copyright Sign", "copyright legal", 0x00A9, UnicodeCategory::PunctuationAndSymbols),
    entry("®", "Registered Sign", "registered trademark", 0x00AE, UnicodeCategory::PunctuationAndSymbols),
    entry("™", "Trade Mark Sign", "tm trademark", 0x2122, UnicodeCategory::PunctuationAndSymbols),
    entry("✓", "Check Mark", "check tick yes done ok", 0x2713, UnicodeCategory::PunctuationAndSymbols),
    entry("✕", "Multiplication X", "cross close cancel no", 0x2715, UnicodeCategory::PunctuationAndSymbols),
    entry("★", "Black Star", "star favorite rating", 0x2605, UnicodeCategory::PunctuationAndSymbols),
    entry("☆", "White Star", "star outline", 0x2606, UnicodeCategory::PunctuationAndSymbols),
    entry("♥", "Black Heart Suit", "heart love card", 0x2665, UnicodeCategory::PunctuationAndSymbols),
    entry("♪", "Eighth Note", "music note song", 0x266A, UnicodeCategory::PunctuationAndSymbols),
    entry("“", "Left Double Quotation Mark", "smart quote open", 0x201C, UnicodeCategory::PunctuationAndSymbols),
    entry("”", "Right Double Quotation Mark", "smart quote close", 0x201D, UnicodeCategory::PunctuationAndSymbols),
    entry("‘", "Left Single Quotation Mark", "single smart quote open", 0x2018, UnicodeCategory::PunctuationAndSymbols),
    entry("’", "Right Single Quotation Mark", "apostrophe single quote close", 0x2019, UnicodeCategory::PunctuationAndSymbols),
    entry("№", "Numero Sign", "number no", 0x2116, UnicodeCategory::PunctuationAndSymbols),
    entry("°C", "Degree Celsius", "celsius temperature", 0x2103, UnicodeCategory::PunctuationAndSymbols),
    entry("°F", "Degree Fahrenheit", "fahrenheit temperature", 0x2109, UnicodeCategory::PunctuationAndSymbols),

    // --- Greek ---
    entry("α", "Greek Small Letter Alpha", "alpha greek angle", 0x03B1, UnicodeCategory::Greek),
    entry("β", "Greek Small Letter Beta", "beta greek", 0x03B2, UnicodeCategory::Greek),
    entry("γ", "Greek Small Letter Gamma", "gamma greek", 0x03B3, UnicodeCategory::Greek),
    entry("δ", "Greek Small Letter Delta", "delta greek change", 0x03B4, UnicodeCategory::Greek),
    entry("ε", "Greek Small Letter Epsilon", "epsilon greek small", 0x03B5, UnicodeCategory::Greek),
    entry("θ", "Greek Small Letter Theta", "theta greek angle", 0x03B8, UnicodeCategory::Greek),
    entry("λ", "Greek Small Letter Lambda", "lambda greek function wavelength", 0x03BB, UnicodeCategory::Greek),
    entry("μ", "Greek Small Letter Mu", "mu micro greek mean", 0x03BC, UnicodeCategory::Greek),
    entry("π", "Greek Small Letter Pi", "pi circle 3.14 greek", 0x03C0, UnicodeCategory::Greek),
    entry("ρ", "Greek Small Letter Rho", "rho density greek", 0x03C1, UnicodeCategory::Greek),
    entry("σ", "Greek Small Letter Sigma", "sigma std deviation greek", 0x03C3, UnicodeCategory::Greek),
    entry("τ", "Greek Small Letter Tau", "tau torque greek", 0x03C4, UnicodeCategory::Greek),
    entry("φ", "Greek Small Letter Phi", "phi golden ratio greek", 0x03C6, UnicodeCategory::Greek),
    entry("ω", "Greek Small Letter Omega", "omega frequency greek", 0x03C9, UnicodeCategory::Greek),
    entry("Δ", "Greek Capital Letter Delta", "delta difference triangle uppercase", 0x0394, UnicodeCategory::Greek),
    entry("Σ", "Greek Capital Letter Sigma", "sigma sum uppercase", 0x03A3, UnicodeCategory::Greek),
    entry("Φ", "Greek Capital Letter Phi", "phi flux uppercase", 0x03A6, UnicodeCategory::Greek),
    entry("Ω", "Greek Capital Letter Omega", "omega ohm resistance uppercase", 0x03A9, UnicodeCategory::Greek),
];
