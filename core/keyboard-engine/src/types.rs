//! Core types shared across `keyboard-engine` and `interfaces/ffi`.

use pluriaboard_text_engine::{EditorAction, HostCapabilities, TextOp};

/// Privacy posture enforced structurally by `KeyboardEngine`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrivacyMode {
    /// Normal typing: local learning and personal dictionary updates permitted.
    #[default]
    Standard,
    /// OS `noPersonalizedLearning` / incognito toggle: composition works normally,
    /// while learning, history, clipboard logging, and cloud providers are disabled.
    Incognito,
    /// Strictest mode (password / PIN / OTP): disables learning, suggestions,
    /// surrounding-text retention, AND composition (bypasses `InputMethod` completely).
    Password,
}

impl PrivacyMode {
    pub const fn allows_learning(self) -> bool {
        matches!(self, Self::Standard)
    }

    pub const fn allows_suggestions(self) -> bool {
        !matches!(self, Self::Password)
    }

    pub const fn allows_composition(self) -> bool {
        !matches!(self, Self::Password)
    }
}

/// Semantic category of the currently focused OS text field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputFieldType {
    #[default]
    Text,
    Email,
    Uri,
    Number,
    Phone,
    Search,
    Password,
}

/// Auto-capitalization policy requested by the host editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AutoCapMode {
    None,
    #[default]
    Sentences,
    Words,
    Characters,
}

/// Active modifier flags at the moment a key is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub caps_lock: bool,
    pub alt: bool,
}

/// Post-layout, post-shift logical key routed to an `InputMethod`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogicalKey {
    Char(char),
    Text(String),
    Backspace,
    Space,
    Enter,
    Tab,
    Escape,
}

/// Semantic category of a candidate chip displayed above the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateKind {
    /// IME conversion candidate (e.g., Pinyin, Kana, Hán-Nôm).
    Conversion,
    Completion,
    Correction,
    Prediction,
}

/// Candidate item displayed in the suggestion / conversion strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub text: String,
    pub annotation: Option<String>,
    pub kind: CandidateKind,
}

/// Active virtual keyboard layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum KeyboardLayer {
    #[default]
    Alphabetic,
    Symbols,
    SymbolsShift,
    Numpad,
}

/// Shift state machine for the alphabetic layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShiftState {
    #[default]
    Off,
    OneShot,
    CapsLock,
}

/// Compact identifier referencing a key in the active `KeyboardLayout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyId(pub u16);

/// Key action triggered by touch UI or hardware input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyAction {
    /// Touch key resolved via active `KeyboardLayout`, `KeyboardLayer`, and `ShiftState`.
    LayoutKey(KeyId),
    /// Direct Unicode scalar character (hardware keyboard, tests, or direct dispatch).
    Character(char),
    /// Direct multi-codepoint string or grapheme cluster (emoji, `.com`, combining mark).
    Text(String),
    Backspace,
    Space,
    Enter,
    Tab,
    Escape,
    ShiftTap,
    ShiftDoubleTap,
    SwitchLayer(KeyboardLayer),
    NextInputMethod,
    DismissKeyboard,
}

/// Inbound keyboard interaction event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyEvent {
    KeyPress { action: KeyAction, is_repeat: bool },
    CommitAlternate(String),
    MoveCursor(i32),
    DeleteWordBackward,
}

/// Host editor configuration captured on focus-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InputContext {
    pub field_type: InputFieldType,
    pub enter_action: EditorAction,
    pub auto_capitalize: AutoCapMode,
    pub privacy: PrivacyMode,
    pub host_caps: HostCapabilities,
}

impl InputContext {
    /// Resolve effective privacy posture, guaranteeing password fields always enforce
    /// `PrivacyMode::Password` regardless of caller flags.
    pub const fn effective_privacy(&self) -> PrivacyMode {
        if matches!(self.field_type, InputFieldType::Password) {
            PrivacyMode::Password
        } else {
            self.privacy
        }
    }
}

/// Tactile feedback class requested from the native host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HapticKind {
    #[default]
    None,
    KeyTap,
    Modifier,
    Delete,
    Error,
}

/// Keypress sound effect class requested from the native host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SoundKind {
    #[default]
    None,
    Standard,
    Delete,
    Space,
    Return,
}

/// Combined audio/haptic feedback hint emitted per interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FeedbackHint {
    pub haptic: HapticKind,
    pub sound: SoundKind,
}

/// Non-text directive for the native host shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostAction {
    DismissKeyboard,
    RequestNextInputMethod,
}

/// Lightweight UI state snapshot embedded in every `EngineEffect`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiStateSnapshot {
    pub active_layer: KeyboardLayer,
    pub shift_state: ShiftState,
    pub active_ime_id: String,
    pub active_language_tag: String,
    pub active_ime_display_name: String,
    pub enter_action: EditorAction,
    pub is_composing: bool,
    pub privacy_mode: PrivacyMode,
    /// Monotonic revision bumped only when the active `KeyboardLayout` changes.
    pub layout_revision: u64,
}

/// Single batched output returned for every engine interaction (1 FFI crossing per keystroke).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineEffect {
    pub text_ops: Vec<TextOp>,
    pub ui_state: UiStateSnapshot,
    /// `None` = candidate bar unchanged; `Some(vec![])` = clear bar; `Some(items)` = replace.
    pub candidates: Option<Vec<Candidate>>,
    pub feedback: FeedbackHint,
    pub host_actions: Vec<HostAction>,
}
