//! Pluggable `InputMethod` trait and Phase 1 `DirectInputMethod`.

use pluriaboard_text_engine::Preedit;

use crate::types::{Candidate, InputFieldType, LogicalKey, Modifiers, PrivacyMode};

/// Feature flags advertised by an `InputMethod`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImeCapabilities {
    pub uses_composition: bool,
    pub provides_candidates: bool,
    pub supports_word_recomposition: bool,
}

/// Stable metadata identifying an `InputMethod` module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputMethodDescriptor {
    /// Namespaced ID (e.g., `"core.direct"`, `"vi.telex"`, `"vi.vni"`, `"zh.pinyin"`).
    pub id: String,
    /// BCP-47 language tag (e.g., `"en-US"`, `"vi-VN"`).
    pub language_tag: String,
    pub display_name: String,
    pub capabilities: ImeCapabilities,
}

/// Read-only context snapshot exposed to an `InputMethod` during key processing.
#[derive(Debug, Clone, Copy)]
pub struct ImeViewContext<'a> {
    /// Immediate committed text before the active composition (always `""` in Password mode).
    pub committed_before: &'a str,
    pub field_type: InputFieldType,
    pub privacy: PrivacyMode,
    pub modifiers: Modifiers,
}

/// Pure directive returned by an `InputMethod`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImeDecision {
    /// IME did not consume the key; `KeyboardEngine` executes default editing behavior.
    PassThrough,

    /// IME updated the active preedit span and optional IME-native conversion candidates.
    UpdatePreedit {
        preedit: Preedit,
        candidates: Vec<Candidate>,
    },

    /// IME committed finalized text, optionally starting a new preedit (e.g., Hangul split or
    /// partial Pinyin selection) and optionally letting `KeyboardEngine` also execute the trigger key
    /// (e.g., Telex commits `"trường"` on Space and passes Space through).
    Commit {
        text: String,
        remaining_preedit: Option<Preedit>,
        candidates: Vec<Candidate>,
        passthrough_trigger: bool,
    },

    /// Pull `delete_before_graphemes` committed extended grapheme clusters immediately before
    /// the cursor back into composition (e.g., Vietnamese Telex/VNI word backtracking and
    /// retroactive tone-mark re-placement).
    RecomposeWord {
        delete_before_graphemes: usize,
        preedit: Preedit,
        candidates: Vec<Candidate>,
    },

    /// Cancel the active preedit without committing it.
    CancelPreedit,

    /// Key was consumed without modifying text (e.g., candidate page navigation).
    ConsumedNoChange { candidates: Option<Vec<Candidate>> },
}

/// Pluggable input method contract.
///
/// Phase 1 ships `DirectInputMethod`. Phase 2 drops in `TelexInputMethod` & `VniInputMethod`,
/// and Phase 6 wraps sandboxed `wasmi`/`Rhai` plugins behind this identical trait.
pub trait InputMethod: Send {
    fn descriptor(&self) -> &InputMethodDescriptor;
    fn is_composing(&self) -> bool;
    fn current_preedit(&self) -> Option<&Preedit>;

    fn process_key(&mut self, key: &LogicalKey, ctx: &ImeViewContext<'_>) -> ImeDecision;

    /// Handle candidate selection for conversion-based IMEs (Pinyin, Kana, Hán-Nôm).
    fn select_candidate(&mut self, _index: usize, _ctx: &ImeViewContext<'_>) -> ImeDecision {
        ImeDecision::ConsumedNoChange { candidates: None }
    }

    /// Commit any pending composition and return finalized text, resetting internal state.
    fn flush_composition(&mut self) -> Option<String>;

    /// Discard pending composition without committing.
    fn reset(&mut self);
}

/// Zero-allocation pass-through `InputMethod` for direct alphabetic layouts (English QWERTY).
#[derive(Debug, Clone)]
pub struct DirectInputMethod {
    descriptor: InputMethodDescriptor,
}

impl DirectInputMethod {
    pub fn english_qwerty() -> Self {
        Self::new("core.direct", "en-US", "English (US)")
    }

    pub fn new(
        id: impl Into<String>,
        language_tag: impl Into<String>,
        display_name: impl Into<String>,
    ) -> Self {
        Self {
            descriptor: InputMethodDescriptor {
                id: id.into(),
                language_tag: language_tag.into(),
                display_name: display_name.into(),
                capabilities: ImeCapabilities::default(),
            },
        }
    }
}

impl Default for DirectInputMethod {
    fn default() -> Self {
        Self::english_qwerty()
    }
}

impl InputMethod for DirectInputMethod {
    fn descriptor(&self) -> &InputMethodDescriptor {
        &self.descriptor
    }

    fn is_composing(&self) -> bool {
        false
    }

    fn current_preedit(&self) -> Option<&Preedit> {
        None
    }

    fn process_key(&mut self, _key: &LogicalKey, _ctx: &ImeViewContext<'_>) -> ImeDecision {
        ImeDecision::PassThrough
    }

    fn flush_composition(&mut self) -> Option<String> {
        None
    }

    fn reset(&mut self) {}
}
