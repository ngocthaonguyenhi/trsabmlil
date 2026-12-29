//! Coarse-grained UniFFI bridge between Pluriaboard's Rust core and native mobile hosts
//! (Kotlin/Android, Swift/iOS, ArkTS/HarmonyOS).
//!
//! Design invariant: every keystroke or burst crosses FFI **once** via
//! `PluriaboardSession::dispatch` or `PluriaboardSession::dispatch_batch`, returning a single
//! `FfiEngineEffect` containing ordered host `TextOp`s, the updated `UiStateSnapshot`,
//! optional candidate updates, feedback hints, and host actions.

use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

pub mod c_abi;

use pluriaboard_keyboard_engine::{
    AutoCapMode, Candidate, CandidateKind, EngineEffect, FeedbackHint, HapticKind, HostAction,
    InputContext, InputFieldType, KeyAction, KeyBehavior, KeyEvent, KeyId, KeySpec, KeyVisualRole,
    KeyboardEngine, KeyboardLayer, KeyboardLayout, LayerSpec, PluriaboardEngine, PrivacyMode,
    RowSpec, ShiftState, SoundKind, UiStateSnapshot,
};
use pluriaboard_text_engine::{
    EditorAction, HostCapabilities, SurroundingSnapshot, TextOp, DEFAULT_MAX_SURROUNDING_GRAPHEMES,
};

uniffi::setup_scaffolding!();

// ---------------------------------------------------------------------------
// Inbound FFI Types (Host -> Rust)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FfiPrivacyMode {
    Standard,
    Incognito,
    Password,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FfiInputFieldType {
    Text,
    Email,
    Uri,
    Number,
    Phone,
    Search,
    Password,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FfiAutoCapMode {
    None,
    Sentences,
    Words,
    Characters,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FfiEditorAction {
    Newline,
    Done,
    Go,
    Search,
    Send,
    Next,
    Previous,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FfiKeyboardLayer {
    Alphabetic,
    Symbols,
    SymbolsShift,
    Numpad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FfiHostCapabilities {
    pub supports_composing_span: bool,
    pub max_surrounding_graphemes: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FfiInputContext {
    pub field_type: FfiInputFieldType,
    pub enter_action: FfiEditorAction,
    pub auto_capitalize: FfiAutoCapMode,
    pub privacy: FfiPrivacyMode,
    pub host_caps: FfiHostCapabilities,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FfiSurroundingSnapshot {
    pub before_cursor: String,
    pub selected: String,
    pub after_cursor: String,
}

/// Compact key action minimizing JNI string allocations on the hot path:
/// touch key taps pass only a `u16` `LayoutKey { id }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FfiKeyAction {
    LayoutKey { id: u16 },
    /// Unicode scalar value (e.g., from a hardware keyboard). Invalid scalars are ignored safely.
    CodePoint { scalar: u32 },
    Text { value: String },
    Backspace,
    Space,
    Enter,
    Tab,
    Escape,
    ShiftTap,
    ShiftDoubleTap,
    SwitchLayer { layer: FfiKeyboardLayer },
    NextInputMethod,
    DismissKeyboard,
}

/// Unified inbound session event processed in a single FFI crossing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FfiSessionEvent {
    FocusIn {
        context: FfiInputContext,
        surrounding: FfiSurroundingSnapshot,
    },
    FocusOut,
    SurroundingChanged {
        surrounding: FfiSurroundingSnapshot,
    },
    #[serde(rename_all = "camelCase")]
    KeyPress {
        action: FfiKeyAction,
        is_repeat: bool,
    },
    CommitAlternate {
        text: String,
    },
    #[serde(rename_all = "camelCase")]
    MoveCursor {
        delta_graphemes: i32,
    },
    DeleteWordBackward,
    SelectCandidate {
        index: u32,
    },
}

// ---------------------------------------------------------------------------
// Outbound FFI Types (Rust -> Host)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FfiShiftState {
    Off,
    OneShot,
    CapsLock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FfiCandidateKind {
    Conversion,
    Completion,
    Correction,
    Prediction,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FfiCandidate {
    pub text: String,
    pub annotation: Option<String>,
    pub kind: FfiCandidateKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FfiHapticKind {
    None,
    KeyTap,
    Modifier,
    Delete,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FfiSoundKind {
    None,
    Standard,
    Delete,
    Space,
    Return,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FfiFeedbackHint {
    pub haptic: FfiHapticKind,
    pub sound: FfiSoundKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FfiHostAction {
    DismissKeyboard,
    RequestNextInputMethod,
}

/// Host-executable editing command with precomputed grapheme and UTF-16 lengths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FfiTextOp {
    #[serde(rename_all = "camelCase")]
    CommitText {
        text: String,
        relative_cursor_graphemes: i32,
    },
    #[serde(rename_all = "camelCase")]
    SetComposingText {
        text: String,
        cursor_grapheme: u32,
        cursor_utf16: u32,
    },
    FinishComposing,
    #[serde(rename_all = "camelCase")]
    DeleteSurrounding {
        before_graphemes: u32,
        before_utf16: u32,
        after_graphemes: u32,
        after_utf16: u32,
    },
    SendDeleteKey,
    #[serde(rename_all = "camelCase")]
    MoveCursorGraphemes {
        delta_graphemes: i32,
        delta_utf16: i32,
    },
    PerformEditorAction {
        action: FfiEditorAction,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FfiUiStateSnapshot {
    pub active_layer: FfiKeyboardLayer,
    pub shift_state: FfiShiftState,
    pub active_ime_id: String,
    pub active_language_tag: String,
    pub enter_action: FfiEditorAction,
    pub is_composing: bool,
    pub privacy_mode: FfiPrivacyMode,
    /// Monotonic counter bumped only when `active_layout()` changes.
    pub layout_revision: u64,
}

/// Complete batched response returned from `dispatch` / `dispatch_batch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FfiEngineEffect {
    pub text_ops: Vec<FfiTextOp>,
    pub ui_state: FfiUiStateSnapshot,
    /// `None` = unchanged; `Some(vec![])` = clear bar; `Some(items)` = replace bar.
    pub candidates: Option<Vec<FfiCandidate>>,
    pub feedback: FfiFeedbackHint,
    pub host_actions: Vec<FfiHostAction>,
}

// ---------------------------------------------------------------------------
// Layout FFI Types (Fetched only on cold start or `layout_revision` bump)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(rename_all = "camelCase")]
pub enum FfiKeyVisualRole {
    Character,
    Modifier,
    Action,
    Spacebar,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Enum)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FfiKeyBehaviorKind {
    Character,
    Text,
    Backspace,
    Space,
    Enter,
    Shift,
    SwitchLayer { layer: FfiKeyboardLayer },
    NextInputMethod,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FfiKeySpec {
    pub id: u16,
    pub label: String,
    pub shifted_label: Option<String>,
    pub behavior_kind: FfiKeyBehaviorKind,
    pub long_press_alts: Vec<String>,
    pub width_milli: u16,
    pub role: FfiKeyVisualRole,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FfiRowSpec {
    pub keys: Vec<FfiKeySpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FfiLayerSpec {
    pub layer: FfiKeyboardLayer,
    pub rows: Vec<FfiRowSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct FfiKeyboardLayout {
    pub id: String,
    pub display_name: String,
    pub revision: u64,
    pub layers: Vec<FfiLayerSpec>,
}

// ---------------------------------------------------------------------------
// UniFFI Session Object
// ---------------------------------------------------------------------------

/// Stateful keyboard session held by the native IME service (e.g., Android `InputMethodService`,
/// iOS `UIInputViewController`, HarmonyOS `InputMethodExtensionAbility`).
#[derive(Debug, uniffi::Object)]
pub struct PluriaboardSession {
    engine: Mutex<PluriaboardEngine>,
}

#[uniffi::export]
impl PluriaboardSession {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            engine: Mutex::new(PluriaboardEngine::new()),
        })
    }

    /// Process a single event in exactly one FFI crossing.
    pub fn dispatch(&self, event: FfiSessionEvent) -> FfiEngineEffect {
        let mut engine = self
            .engine
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        dispatch_single(&mut engine, event).into()
    }

    /// Process a sequence of events under one lock and one FFI crossing,
    /// coalescing text operations and returning the resulting UI state snapshot.
    pub fn dispatch_batch(&self, events: Vec<FfiSessionEvent>) -> FfiEngineEffect {
        let mut engine = self
            .engine
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);

        if events.is_empty() {
            return FfiEngineEffect {
                text_ops: Vec::new(),
                ui_state: engine.ui_state().into(),
                candidates: None,
                feedback: FfiFeedbackHint {
                    haptic: FfiHapticKind::None,
                    sound: FfiSoundKind::None,
                },
                host_actions: Vec::new(),
            };
        }

        let mut text_ops = Vec::new();
        let mut latest_candidates: Option<Vec<FfiCandidate>> = None;
        let mut latest_feedback = FfiFeedbackHint {
            haptic: FfiHapticKind::None,
            sound: FfiSoundKind::None,
        };
        let mut host_actions = Vec::new();

        for event in events {
            let eff: FfiEngineEffect = dispatch_single(&mut engine, event).into();
            text_ops.extend(eff.text_ops);
            if let Some(cands) = eff.candidates {
                latest_candidates = Some(cands);
            }
            if eff.feedback.haptic != FfiHapticKind::None
                || eff.feedback.sound != FfiSoundKind::None
            {
                latest_feedback = eff.feedback;
            }
            host_actions.extend(eff.host_actions);
        }

        FfiEngineEffect {
            text_ops,
            ui_state: engine.ui_state().into(),
            candidates: latest_candidates,
            feedback: latest_feedback,
            host_actions,
        }
    }

    /// Fetch the full active declarative keyboard layout.
    /// Native views should cache this and re-fetch only when `ui_state.layout_revision` changes.
    pub fn active_layout(&self) -> FfiKeyboardLayout {
        let engine = self
            .engine
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let revision = engine.ui_state().layout_revision;
        layout_to_ffi(engine.active_layout(), revision)
    }

    /// Read current UI state (cold-start query; normal interactions already embed `ui_state`).
    pub fn ui_state(&self) -> FfiUiStateSnapshot {
        let engine = self
            .engine
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        engine.ui_state().into()
    }
}

fn dispatch_single(engine: &mut PluriaboardEngine, event: FfiSessionEvent) -> EngineEffect {
    match event {
        FfiSessionEvent::FocusIn {
            context,
            surrounding,
        } => engine.on_focus_in(context.into(), surrounding.into()),
        FfiSessionEvent::FocusOut => engine.on_focus_out(),
        FfiSessionEvent::SurroundingChanged { surrounding } => {
            engine.on_surrounding_changed(surrounding.into())
        }
        FfiSessionEvent::KeyPress { action, is_repeat } => {
            let Some(core_action) = action.into_core() else {
                return EngineEffect {
                    text_ops: Vec::new(),
                    ui_state: engine.ui_state(),
                    candidates: None,
                    feedback: FeedbackHint {
                        haptic: HapticKind::Error,
                        sound: SoundKind::None,
                    },
                    host_actions: Vec::new(),
                };
            };
            engine.handle_key(KeyEvent::KeyPress {
                action: core_action,
                is_repeat,
            })
        }
        FfiSessionEvent::CommitAlternate { text } => {
            engine.handle_key(KeyEvent::CommitAlternate(text))
        }
        FfiSessionEvent::MoveCursor { delta_graphemes } => {
            engine.handle_key(KeyEvent::MoveCursor(delta_graphemes))
        }
        FfiSessionEvent::DeleteWordBackward => engine.handle_key(KeyEvent::DeleteWordBackward),
        FfiSessionEvent::SelectCandidate { index } => engine.select_candidate(index as usize),
    }
}

// ---------------------------------------------------------------------------
// Conversions
// ---------------------------------------------------------------------------

fn saturating_u32(val: usize) -> u32 {
    u32::try_from(val).unwrap_or(u32::MAX)
}

impl From<FfiPrivacyMode> for PrivacyMode {
    fn from(v: FfiPrivacyMode) -> Self {
        match v {
            FfiPrivacyMode::Standard => Self::Standard,
            FfiPrivacyMode::Incognito => Self::Incognito,
            FfiPrivacyMode::Password => Self::Password,
        }
    }
}

impl From<PrivacyMode> for FfiPrivacyMode {
    fn from(v: PrivacyMode) -> Self {
        match v {
            PrivacyMode::Standard => Self::Standard,
            PrivacyMode::Incognito => Self::Incognito,
            PrivacyMode::Password => Self::Password,
        }
    }
}

impl From<FfiInputFieldType> for InputFieldType {
    fn from(v: FfiInputFieldType) -> Self {
        match v {
            FfiInputFieldType::Text => Self::Text,
            FfiInputFieldType::Email => Self::Email,
            FfiInputFieldType::Uri => Self::Uri,
            FfiInputFieldType::Number => Self::Number,
            FfiInputFieldType::Phone => Self::Phone,
            FfiInputFieldType::Search => Self::Search,
            FfiInputFieldType::Password => Self::Password,
        }
    }
}

impl From<FfiAutoCapMode> for AutoCapMode {
    fn from(v: FfiAutoCapMode) -> Self {
        match v {
            FfiAutoCapMode::None => Self::None,
            FfiAutoCapMode::Sentences => Self::Sentences,
            FfiAutoCapMode::Words => Self::Words,
            FfiAutoCapMode::Characters => Self::Characters,
        }
    }
}

impl From<FfiEditorAction> for EditorAction {
    fn from(v: FfiEditorAction) -> Self {
        match v {
            FfiEditorAction::Newline => Self::Newline,
            FfiEditorAction::Done => Self::Done,
            FfiEditorAction::Go => Self::Go,
            FfiEditorAction::Search => Self::Search,
            FfiEditorAction::Send => Self::Send,
            FfiEditorAction::Next => Self::Next,
            FfiEditorAction::Previous => Self::Previous,
        }
    }
}

impl From<EditorAction> for FfiEditorAction {
    fn from(v: EditorAction) -> Self {
        match v {
            EditorAction::Newline => Self::Newline,
            EditorAction::Done => Self::Done,
            EditorAction::Go => Self::Go,
            EditorAction::Search => Self::Search,
            EditorAction::Send => Self::Send,
            EditorAction::Next => Self::Next,
            EditorAction::Previous => Self::Previous,
        }
    }
}

impl From<FfiKeyboardLayer> for KeyboardLayer {
    fn from(v: FfiKeyboardLayer) -> Self {
        match v {
            FfiKeyboardLayer::Alphabetic => Self::Alphabetic,
            FfiKeyboardLayer::Symbols => Self::Symbols,
            FfiKeyboardLayer::SymbolsShift => Self::SymbolsShift,
            FfiKeyboardLayer::Numpad => Self::Numpad,
        }
    }
}

impl From<KeyboardLayer> for FfiKeyboardLayer {
    fn from(v: KeyboardLayer) -> Self {
        match v {
            KeyboardLayer::Alphabetic => Self::Alphabetic,
            KeyboardLayer::Symbols => Self::Symbols,
            KeyboardLayer::SymbolsShift => Self::SymbolsShift,
            KeyboardLayer::Numpad => Self::Numpad,
        }
    }
}

impl From<FfiHostCapabilities> for HostCapabilities {
    fn from(v: FfiHostCapabilities) -> Self {
        let max_graphemes = if v.max_surrounding_graphemes == 0 {
            DEFAULT_MAX_SURROUNDING_GRAPHEMES
        } else {
            v.max_surrounding_graphemes as usize
        };
        Self {
            supports_composing_span: v.supports_composing_span,
            max_surrounding_graphemes: max_graphemes,
        }
    }
}

impl From<FfiInputContext> for InputContext {
    fn from(v: FfiInputContext) -> Self {
        Self {
            field_type: v.field_type.into(),
            enter_action: v.enter_action.into(),
            auto_capitalize: v.auto_capitalize.into(),
            privacy: v.privacy.into(),
            host_caps: v.host_caps.into(),
        }
    }
}

impl From<FfiSurroundingSnapshot> for SurroundingSnapshot {
    fn from(v: FfiSurroundingSnapshot) -> Self {
        Self {
            before_cursor: v.before_cursor,
            selected: v.selected,
            after_cursor: v.after_cursor,
        }
    }
}

impl FfiKeyAction {
    fn into_core(self) -> Option<KeyAction> {
        Some(match self {
            Self::LayoutKey { id } => KeyAction::LayoutKey(KeyId(id)),
            Self::CodePoint { scalar } => KeyAction::Character(char::from_u32(scalar)?),
            Self::Text { value } => KeyAction::Text(value),
            Self::Backspace => KeyAction::Backspace,
            Self::Space => KeyAction::Space,
            Self::Enter => KeyAction::Enter,
            Self::Tab => KeyAction::Tab,
            Self::Escape => KeyAction::Escape,
            Self::ShiftTap => KeyAction::ShiftTap,
            Self::ShiftDoubleTap => KeyAction::ShiftDoubleTap,
            Self::SwitchLayer { layer } => KeyAction::SwitchLayer(layer.into()),
            Self::NextInputMethod => KeyAction::NextInputMethod,
            Self::DismissKeyboard => KeyAction::DismissKeyboard,
        })
    }
}

impl From<ShiftState> for FfiShiftState {
    fn from(v: ShiftState) -> Self {
        match v {
            ShiftState::Off => Self::Off,
            ShiftState::OneShot => Self::OneShot,
            ShiftState::CapsLock => Self::CapsLock,
        }
    }
}

impl From<CandidateKind> for FfiCandidateKind {
    fn from(v: CandidateKind) -> Self {
        match v {
            CandidateKind::Conversion => Self::Conversion,
            CandidateKind::Completion => Self::Completion,
            CandidateKind::Correction => Self::Correction,
            CandidateKind::Prediction => Self::Prediction,
        }
    }
}

impl From<Candidate> for FfiCandidate {
    fn from(v: Candidate) -> Self {
        Self {
            text: v.text,
            annotation: v.annotation,
            kind: v.kind.into(),
        }
    }
}

impl From<HapticKind> for FfiHapticKind {
    fn from(v: HapticKind) -> Self {
        match v {
            HapticKind::None => Self::None,
            HapticKind::KeyTap => Self::KeyTap,
            HapticKind::Modifier => Self::Modifier,
            HapticKind::Delete => Self::Delete,
            HapticKind::Error => Self::Error,
        }
    }
}

impl From<SoundKind> for FfiSoundKind {
    fn from(v: SoundKind) -> Self {
        match v {
            SoundKind::None => Self::None,
            SoundKind::Standard => Self::Standard,
            SoundKind::Delete => Self::Delete,
            SoundKind::Space => Self::Space,
            SoundKind::Return => Self::Return,
        }
    }
}

impl From<FeedbackHint> for FfiFeedbackHint {
    fn from(v: FeedbackHint) -> Self {
        Self {
            haptic: v.haptic.into(),
            sound: v.sound.into(),
        }
    }
}

impl From<HostAction> for FfiHostAction {
    fn from(v: HostAction) -> Self {
        match v {
            HostAction::DismissKeyboard => Self::DismissKeyboard,
            HostAction::RequestNextInputMethod => Self::RequestNextInputMethod,
        }
    }
}

impl From<TextOp> for FfiTextOp {
    fn from(v: TextOp) -> Self {
        match v {
            TextOp::CommitText {
                text,
                relative_cursor_graphemes,
            } => Self::CommitText {
                text,
                relative_cursor_graphemes,
            },
            TextOp::SetComposingText {
                text,
                cursor_grapheme,
                cursor_utf16,
            } => Self::SetComposingText {
                text,
                cursor_grapheme: saturating_u32(cursor_grapheme),
                cursor_utf16: saturating_u32(cursor_utf16),
            },
            TextOp::FinishComposing => Self::FinishComposing,
            TextOp::DeleteSurrounding { before, after } => Self::DeleteSurrounding {
                before_graphemes: saturating_u32(before.graphemes),
                before_utf16: saturating_u32(before.utf16_units),
                after_graphemes: saturating_u32(after.graphemes),
                after_utf16: saturating_u32(after.utf16_units),
            },
            TextOp::SendDeleteKey => Self::SendDeleteKey,
            TextOp::MoveCursorGraphemes {
                delta_graphemes,
                delta_utf16,
            } => Self::MoveCursorGraphemes {
                delta_graphemes,
                delta_utf16,
            },
            TextOp::PerformEditorAction(action) => Self::PerformEditorAction {
                action: action.into(),
            },
        }
    }
}

impl From<UiStateSnapshot> for FfiUiStateSnapshot {
    fn from(v: UiStateSnapshot) -> Self {
        Self {
            active_layer: v.active_layer.into(),
            shift_state: v.shift_state.into(),
            active_ime_id: v.active_ime_id,
            active_language_tag: v.active_language_tag,
            enter_action: v.enter_action.into(),
            is_composing: v.is_composing,
            privacy_mode: v.privacy_mode.into(),
            layout_revision: v.layout_revision,
        }
    }
}

impl From<EngineEffect> for FfiEngineEffect {
    fn from(v: EngineEffect) -> Self {
        Self {
            text_ops: v.text_ops.into_iter().map(Into::into).collect(),
            ui_state: v.ui_state.into(),
            candidates: v
                .candidates
                .map(|list| list.into_iter().map(Into::into).collect()),
            feedback: v.feedback.into(),
            host_actions: v.host_actions.into_iter().map(Into::into).collect(),
        }
    }
}

fn layout_to_ffi(layout: &KeyboardLayout, revision: u64) -> FfiKeyboardLayout {
    FfiKeyboardLayout {
        id: layout.id.clone(),
        display_name: layout.display_name.clone(),
        revision,
        layers: layout.layers.iter().map(layer_to_ffi).collect(),
    }
}

fn layer_to_ffi(layer: &LayerSpec) -> FfiLayerSpec {
    FfiLayerSpec {
        layer: layer.layer.into(),
        rows: layer.rows.iter().map(row_to_ffi).collect(),
    }
}

fn row_to_ffi(row: &RowSpec) -> FfiRowSpec {
    FfiRowSpec {
        keys: row.keys.iter().map(key_to_ffi).collect(),
    }
}

fn key_to_ffi(key: &KeySpec) -> FfiKeySpec {
    let behavior_kind = match &key.behavior {
        KeyBehavior::Char { .. } => FfiKeyBehaviorKind::Character,
        KeyBehavior::Text(_) => FfiKeyBehaviorKind::Text,
        KeyBehavior::Backspace => FfiKeyBehaviorKind::Backspace,
        KeyBehavior::Space => FfiKeyBehaviorKind::Space,
        KeyBehavior::Enter => FfiKeyBehaviorKind::Enter,
        KeyBehavior::Shift => FfiKeyBehaviorKind::Shift,
        KeyBehavior::SwitchLayer(layer) => FfiKeyBehaviorKind::SwitchLayer {
            layer: (*layer).into(),
        },
        KeyBehavior::NextInputMethod => FfiKeyBehaviorKind::NextInputMethod,
    };

    let role = match key.role {
        KeyVisualRole::Character => FfiKeyVisualRole::Character,
        KeyVisualRole::Modifier => FfiKeyVisualRole::Modifier,
        KeyVisualRole::Action => FfiKeyVisualRole::Action,
        KeyVisualRole::Spacebar => FfiKeyVisualRole::Spacebar,
    };

    FfiKeySpec {
        id: key.id.0,
        label: key.label.clone(),
        shifted_label: key.shifted_label.clone(),
        behavior_kind,
        long_press_alts: key.long_press_alts.clone(),
        width_milli: key.width_milli,
        role,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn android_context() -> FfiInputContext {
        FfiInputContext {
            field_type: FfiInputFieldType::Text,
            enter_action: FfiEditorAction::Newline,
            auto_capitalize: FfiAutoCapMode::Sentences,
            privacy: FfiPrivacyMode::Standard,
            host_caps: FfiHostCapabilities {
                supports_composing_span: true,
                max_surrounding_graphemes: 256,
            },
        }
    }

    #[test]
    fn single_dispatch_deletes_zwj_emoji_with_exact_android_utf16_length() {
        let session = PluriaboardSession::new();
        session.dispatch(FfiSessionEvent::FocusIn {
            context: android_context(),
            surrounding: FfiSurroundingSnapshot {
                before_cursor: "Hi 👨‍👩‍👧‍👦".to_owned(),
                selected: String::new(),
                after_cursor: String::new(),
            },
        });

        let eff = session.dispatch(FfiSessionEvent::KeyPress {
            action: FfiKeyAction::Backspace,
            is_repeat: false,
        });

        assert_eq!(
            eff.text_ops,
            vec![FfiTextOp::DeleteSurrounding {
                before_graphemes: 1,
                before_utf16: 11,
                after_graphemes: 0,
                after_utf16: 0,
            }]
        );
        assert_eq!(eff.feedback.haptic, FfiHapticKind::Delete);
    }

    #[test]
    fn dispatch_batch_executes_focus_and_layout_keys_in_single_crossing() {
        let session = PluriaboardSession::new();
        let layout = session.active_layout();
        let alpha = layout
            .layers
            .iter()
            .find(|l| l.layer == FfiKeyboardLayer::Alphabetic)
            .unwrap();
        let find_id = |lbl: &str| {
            alpha
                .rows
                .iter()
                .flat_map(|r| r.keys.iter())
                .find(|k| k.label == lbl)
                .unwrap()
                .id
        };

        let eff = session.dispatch_batch(vec![
            FfiSessionEvent::FocusIn {
                context: android_context(),
                surrounding: FfiSurroundingSnapshot {
                    before_cursor: String::new(),
                    selected: String::new(),
                    after_cursor: String::new(),
                },
            },
            FfiSessionEvent::KeyPress {
                action: FfiKeyAction::LayoutKey { id: find_id("h") },
                is_repeat: false,
            },
            FfiSessionEvent::KeyPress {
                action: FfiKeyAction::LayoutKey { id: find_id("i") },
                is_repeat: false,
            },
        ]);

        assert_eq!(
            eff.text_ops,
            vec![
                FfiTextOp::CommitText {
                    text: "H".to_owned(),
                    relative_cursor_graphemes: 0,
                },
                FfiTextOp::CommitText {
                    text: "i".to_owned(),
                    relative_cursor_graphemes: 0,
                },
            ]
        );
        assert_eq!(eff.ui_state.shift_state, FfiShiftState::Off);
        assert_eq!(eff.ui_state.layout_revision, layout.revision);
    }

    #[test]
    fn invalid_surrogate_codepoint_does_not_panic_across_ffi() {
        let session = PluriaboardSession::new();
        let eff = session.dispatch(FfiSessionEvent::KeyPress {
            action: FfiKeyAction::CodePoint { scalar: 0xD800 },
            is_repeat: false,
        });
        assert_eq!(eff.text_ops, Vec::new());
        assert_eq!(eff.feedback.haptic, FfiHapticKind::Error);
    }
}
