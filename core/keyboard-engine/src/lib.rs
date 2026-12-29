//! Pluriaboard Keyboard Engine.
//!
//! Central IME state machine, declarative layout resolver, structural privacy enforcement,
//! and pluggable `InputMethod` trait contract.

pub mod engine;
pub mod input_method;
pub mod layout;
pub mod types;

pub use engine::{KeyboardEngine, PluriaboardEngine};
pub use input_method::{
    DirectInputMethod, ImeCapabilities, ImeDecision, ImeViewContext, InputMethod,
    InputMethodDescriptor,
};
pub use layout::{KeyBehavior, KeySpec, KeyVisualRole, KeyboardLayout, LayerSpec, RowSpec};
pub use types::{
    AutoCapMode, Candidate, CandidateKind, EngineEffect, FeedbackHint, HapticKind, HostAction,
    InputContext, InputFieldType, KeyAction, KeyEvent, KeyboardLayer, LogicalKey, Modifiers,
    PrivacyMode, ShiftState, SoundKind, UiStateSnapshot, KeyId,
};
