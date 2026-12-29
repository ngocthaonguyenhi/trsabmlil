//! `KeyboardEngine` trait and `PluriaboardEngine` state machine implementation.

use pluriaboard_text_engine::{
    EditorAction, GraphemeTextBuffer, SurroundingSnapshot, TextBuffer, TextOp,
};

use crate::input_method::{DirectInputMethod, ImeDecision, ImeViewContext, InputMethod};
use crate::layout::{KeyBehavior, KeyboardLayout};
use crate::types::{
    AutoCapMode, Candidate, EngineEffect, FeedbackHint, HapticKind, HostAction, InputContext,
    InputFieldType, KeyAction, KeyEvent, KeyboardLayer, LogicalKey, Modifiers, PrivacyMode,
    ShiftState, SoundKind, UiStateSnapshot,
};

/// Maximum committed graphemes before the cursor exposed to an `InputMethod` per keystroke.
const IME_CONTEXT_TAIL_GRAPHEMES: usize = 64;

/// Central IME orchestrator trait bridging layout, privacy, `InputMethod`, and `TextBuffer`.
pub trait KeyboardEngine: Send {
    fn on_focus_in(
        &mut self,
        context: InputContext,
        surrounding: SurroundingSnapshot,
    ) -> EngineEffect;

    fn on_focus_out(&mut self) -> EngineEffect;

    fn on_surrounding_changed(&mut self, surrounding: SurroundingSnapshot) -> EngineEffect;

    fn handle_key(&mut self, event: KeyEvent) -> EngineEffect;

    fn select_candidate(&mut self, index: usize) -> EngineEffect;

    /// Hot-swap the active `InputMethod`, flushing any pending composition cleanly first.
    fn switch_input_method(&mut self, ime: Box<dyn InputMethod>) -> EngineEffect;

    /// Swap the active declarative `KeyboardLayout`, bumping `layout_revision`.
    fn set_layout(&mut self, layout: KeyboardLayout) -> EngineEffect;

    fn ui_state(&self) -> UiStateSnapshot;
    fn active_layout(&self) -> &KeyboardLayout;
}

/// Default Phase 1 `KeyboardEngine` implementation.
pub struct PluriaboardEngine {
    buffer: Box<dyn TextBuffer>,
    ime: Box<dyn InputMethod>,
    layout: KeyboardLayout,
    context: InputContext,
    active_layer: KeyboardLayer,
    shift_state: ShiftState,
    shift_is_auto: bool,
    layout_revision: u64,
    candidates_visible: bool,
}

impl std::fmt::Debug for PluriaboardEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluriaboardEngine")
            .field("active_ime_id", &self.ime.descriptor().id)
            .field("layout_id", &self.layout.id)
            .field("context", &self.context)
            .field("active_layer", &self.active_layer)
            .field("shift_state", &self.shift_state)
            .field("layout_revision", &self.layout_revision)
            .field("is_composing", &self.ime.is_composing())
            .finish_non_exhaustive()
    }
}

impl Default for PluriaboardEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl PluriaboardEngine {
    pub fn new() -> Self {
        Self::with_components(
            Box::new(GraphemeTextBuffer::default()),
            Box::new(DirectInputMethod::english_qwerty()),
            KeyboardLayout::qwerty_en(),
        )
    }

    pub fn with_components(
        buffer: Box<dyn TextBuffer>,
        ime: Box<dyn InputMethod>,
        layout: KeyboardLayout,
    ) -> Self {
        Self {
            buffer,
            ime,
            layout,
            context: InputContext::default(),
            active_layer: KeyboardLayer::Alphabetic,
            shift_state: ShiftState::Off,
            shift_is_auto: false,
            layout_revision: 1,
            candidates_visible: false,
        }
    }

    /// Read-only access to the underlying `TextBuffer` (useful for diagnostics and tests).
    pub fn buffer(&self) -> &dyn TextBuffer {
        self.buffer.as_ref()
    }

    fn modifiers(&self) -> Modifiers {
        Modifiers {
            shift: !matches!(self.shift_state, ShiftState::Off),
            caps_lock: matches!(self.shift_state, ShiftState::CapsLock),
            alt: false,
        }
    }

    fn is_shifted(&self) -> bool {
        !matches!(self.shift_state, ShiftState::Off)
    }

    fn resolve_candidate_delta(&mut self, incoming: Vec<Candidate>) -> Option<Vec<Candidate>> {
        if incoming.is_empty() {
            if self.candidates_visible {
                self.candidates_visible = false;
                Some(Vec::new())
            } else {
                None
            }
        } else {
            self.candidates_visible = true;
            Some(incoming)
        }
    }

    fn clear_candidates_delta(&mut self) -> Option<Vec<Candidate>> {
        if self.candidates_visible {
            self.candidates_visible = false;
            Some(Vec::new())
        } else {
            None
        }
    }

    fn should_auto_capitalize(&self) -> bool {
        if self.active_layer != KeyboardLayer::Alphabetic {
            return false;
        }
        if !self.context.effective_privacy().allows_composition() {
            return false;
        }
        if !matches!(
            self.context.field_type,
            InputFieldType::Text | InputFieldType::Search
        ) {
            return false;
        }
        if self.ime.is_composing() {
            return false;
        }

        let before = self.buffer.text_before_cursor();
        match self.context.auto_capitalize {
            AutoCapMode::None => false,
            AutoCapMode::Characters => true,
            AutoCapMode::Words => {
                before.is_empty() || before.chars().last().is_some_and(char::is_whitespace)
            }
            AutoCapMode::Sentences => {
                if before.is_empty() || before.ends_with('\n') {
                    return true;
                }
                let trimmed = before.trim_end_matches([' ', '\t']);
                if trimmed.len() == before.len() {
                    return false;
                }
                trimmed.ends_with(['.', '!', '?'])
            }
        }
    }

    fn refresh_auto_cap(&mut self) {
        if self.shift_state == ShiftState::CapsLock {
            return;
        }
        let should_cap = self.should_auto_capitalize();
        if self.shift_state == ShiftState::Off && should_cap {
            self.shift_state = ShiftState::OneShot;
            self.shift_is_auto = true;
        } else if self.shift_state == ShiftState::OneShot && self.shift_is_auto && !should_cap {
            self.shift_state = ShiftState::Off;
            self.shift_is_auto = false;
        }
    }

    fn consume_oneshot_shift(&mut self) {
        if self.shift_state == ShiftState::OneShot {
            self.shift_state = ShiftState::Off;
            self.shift_is_auto = false;
        }
    }

    fn apply_default_key(&mut self, key: &LogicalKey, text_ops: &mut Vec<TextOp>) {
        let caps = self.context.host_caps;
        let is_password = matches!(self.context.effective_privacy(), PrivacyMode::Password);

        match key {
            LogicalKey::Char(ch) => {
                let text = ch.to_string();
                if is_password {
                    text_ops.push(TextOp::CommitText {
                        text,
                        relative_cursor_graphemes: 0,
                    });
                } else {
                    text_ops.extend(self.buffer.commit_text(&text, caps));
                }
            }
            LogicalKey::Text(text) => {
                if is_password {
                    text_ops.push(TextOp::CommitText {
                        text: text.clone(),
                        relative_cursor_graphemes: 0,
                    });
                } else {
                    text_ops.extend(self.buffer.commit_text(text, caps));
                }
            }
            LogicalKey::Space => {
                if is_password {
                    text_ops.push(TextOp::CommitText {
                        text: " ".to_owned(),
                        relative_cursor_graphemes: 0,
                    });
                } else {
                    text_ops.extend(self.buffer.commit_text(" ", caps));
                }
            }
            LogicalKey::Tab => {
                if is_password {
                    text_ops.push(TextOp::CommitText {
                        text: "\t".to_owned(),
                        relative_cursor_graphemes: 0,
                    });
                } else {
                    text_ops.extend(self.buffer.commit_text("\t", caps));
                }
            }
            LogicalKey::Backspace => {
                if is_password {
                    text_ops.push(TextOp::SendDeleteKey);
                } else {
                    text_ops.extend(self.buffer.delete_backward_graphemes(1));
                }
            }
            LogicalKey::Enter => {
                if self.context.enter_action == EditorAction::Newline {
                    if is_password {
                        text_ops.push(TextOp::CommitText {
                            text: "\n".to_owned(),
                            relative_cursor_graphemes: 0,
                        });
                    } else {
                        text_ops.extend(self.buffer.commit_text("\n", caps));
                    }
                } else {
                    text_ops.push(TextOp::PerformEditorAction(self.context.enter_action));
                }
            }
            LogicalKey::Escape => {
                if !is_password {
                    text_ops.extend(self.buffer.clear_preedit(caps));
                }
            }
        }
    }

    fn apply_ime_decision(
        &mut self,
        decision: ImeDecision,
        trigger_key: Option<&LogicalKey>,
        text_ops: &mut Vec<TextOp>,
    ) -> Option<Vec<Candidate>> {
        let caps = self.context.host_caps;
        let allow_candidates = self.context.effective_privacy().allows_suggestions();

        match decision {
            ImeDecision::PassThrough => {
                if let Some(key) = trigger_key {
                    self.apply_default_key(key, text_ops);
                }
                None
            }
            ImeDecision::UpdatePreedit {
                preedit,
                candidates,
            } => {
                text_ops.extend(self.buffer.set_preedit(preedit, caps));
                let filtered = if allow_candidates {
                    candidates
                } else {
                    Vec::new()
                };
                self.resolve_candidate_delta(filtered)
            }
            ImeDecision::RecomposeWord {
                delete_before_graphemes,
                preedit,
                candidates,
            } => {
                text_ops.extend(
                    self.buffer
                        .recompose_backward(delete_before_graphemes, preedit, caps),
                );
                let filtered = if allow_candidates {
                    candidates
                } else {
                    Vec::new()
                };
                self.resolve_candidate_delta(filtered)
            }
            ImeDecision::Commit {
                text,
                remaining_preedit,
                candidates,
                passthrough_trigger,
            } => {
                text_ops.extend(self.buffer.commit_text(&text, caps));
                if let Some(next_preedit) = remaining_preedit {
                    text_ops.extend(self.buffer.set_preedit(next_preedit, caps));
                }
                if passthrough_trigger {
                    if let Some(key) = trigger_key {
                        self.apply_default_key(key, text_ops);
                    }
                }
                let filtered = if allow_candidates {
                    candidates
                } else {
                    Vec::new()
                };
                self.resolve_candidate_delta(filtered)
            }
            ImeDecision::CancelPreedit => {
                text_ops.extend(self.buffer.clear_preedit(caps));
                self.clear_candidates_delta()
            }
            ImeDecision::ConsumedNoChange { candidates } => match candidates {
                Some(list) => {
                    let filtered = if allow_candidates { list } else { Vec::new() };
                    self.resolve_candidate_delta(filtered)
                }
                None => None,
            },
        }
    }

    fn flush_active_composition(&mut self, text_ops: &mut Vec<TextOp>) -> Option<Vec<Candidate>> {
        let caps = self.context.host_caps;
        if let Some(committed) = self.ime.flush_composition() {
            text_ops.extend(self.buffer.commit_text(&committed, caps));
        } else if self.buffer.preedit().is_some() {
            text_ops.extend(self.buffer.finish_preedit(caps));
        }
        self.clear_candidates_delta()
    }

    fn resolve_layout_action(&self, action: KeyAction) -> Option<(KeyAction, bool)> {
        match action {
            KeyAction::LayoutKey(id) => {
                let spec = self.layout.resolve_key(self.active_layer, id)?;
                let shifted = self.is_shifted();
                match &spec.behavior {
                    KeyBehavior::Char { normal, shifted: s } => {
                        if shifted {
                            if let Some(upper) = s {
                                Some((KeyAction::Character(*upper), true))
                            } else {
                                Some((KeyAction::Character(*normal), false))
                            }
                        } else {
                            Some((KeyAction::Character(*normal), false))
                        }
                    }
                    KeyBehavior::Text(t) => Some((KeyAction::Text(t.clone()), false)),
                    KeyBehavior::Backspace => Some((KeyAction::Backspace, false)),
                    KeyBehavior::Space => Some((KeyAction::Space, false)),
                    KeyBehavior::Enter => Some((KeyAction::Enter, false)),
                    KeyBehavior::Shift => Some((KeyAction::ShiftTap, false)),
                    KeyBehavior::SwitchLayer(layer) => Some((KeyAction::SwitchLayer(*layer), false)),
                    KeyBehavior::NextInputMethod => Some((KeyAction::NextInputMethod, false)),
                }
            }
            KeyAction::Character(ch) => {
                if self.is_shifted() && ch.is_lowercase() {
                    let mut upper_chars = ch.to_uppercase();
                    if let (Some(first), None) = (upper_chars.next(), upper_chars.next()) {
                        Some((KeyAction::Character(first), true))
                    } else {
                        Some((KeyAction::Text(ch.to_uppercase().collect()), true))
                    }
                } else {
                    Some((KeyAction::Character(ch), self.is_shifted() && ch.is_alphabetic()))
                }
            }
            other => Some((other, false)),
        }
    }

    fn feedback_for_logical_key(key: &LogicalKey) -> FeedbackHint {
        match key {
            LogicalKey::Backspace => FeedbackHint {
                haptic: HapticKind::Delete,
                sound: SoundKind::Delete,
            },
            LogicalKey::Space => FeedbackHint {
                haptic: HapticKind::KeyTap,
                sound: SoundKind::Space,
            },
            LogicalKey::Enter => FeedbackHint {
                haptic: HapticKind::KeyTap,
                sound: SoundKind::Return,
            },
            LogicalKey::Char(_) | LogicalKey::Text(_) | LogicalKey::Tab => FeedbackHint {
                haptic: HapticKind::KeyTap,
                sound: SoundKind::Standard,
            },
            LogicalKey::Escape => FeedbackHint {
                haptic: HapticKind::Modifier,
                sound: SoundKind::Standard,
            },
        }
    }

    fn build_effect(
        &self,
        text_ops: Vec<TextOp>,
        candidates: Option<Vec<Candidate>>,
        feedback: FeedbackHint,
        host_actions: Vec<HostAction>,
    ) -> EngineEffect {
        EngineEffect {
            text_ops,
            ui_state: self.ui_state(),
            candidates,
            feedback,
            host_actions,
        }
    }

    fn modifier_effect(
        &self,
        text_ops: Vec<TextOp>,
        candidates: Option<Vec<Candidate>>,
        sound: SoundKind,
        host_actions: Vec<HostAction>,
    ) -> EngineEffect {
        self.build_effect(
            text_ops,
            candidates,
            FeedbackHint {
                haptic: HapticKind::Modifier,
                sound,
            },
            host_actions,
        )
    }

    fn handle_key_press(&mut self, action: KeyAction, is_repeat: bool) -> EngineEffect {
        let mut text_ops = Vec::new();
        let mut host_actions = Vec::new();

        let Some((resolved_action, consumed_shift)) = self.resolve_layout_action(action) else {
            return self.build_effect(
                text_ops,
                None,
                FeedbackHint {
                    haptic: HapticKind::Error,
                    sound: SoundKind::None,
                },
                host_actions,
            );
        };

        match resolved_action {
            KeyAction::ShiftTap => {
                self.shift_state = match self.shift_state {
                    ShiftState::Off => ShiftState::OneShot,
                    ShiftState::OneShot | ShiftState::CapsLock => ShiftState::Off,
                };
                self.shift_is_auto = false;
                self.modifier_effect(text_ops, None, SoundKind::Standard, host_actions)
            }
            KeyAction::ShiftDoubleTap => {
                self.shift_state = ShiftState::CapsLock;
                self.shift_is_auto = false;
                self.modifier_effect(text_ops, None, SoundKind::Standard, host_actions)
            }
            KeyAction::SwitchLayer(layer) => {
                self.active_layer = layer;
                if layer == KeyboardLayer::Alphabetic {
                    self.refresh_auto_cap();
                } else {
                    self.shift_state = ShiftState::Off;
                    self.shift_is_auto = false;
                }
                self.modifier_effect(text_ops, None, SoundKind::Standard, host_actions)
            }
            KeyAction::NextInputMethod => {
                let candidates = self.flush_active_composition(&mut text_ops);
                host_actions.push(HostAction::RequestNextInputMethod);
                self.modifier_effect(text_ops, candidates, SoundKind::Standard, host_actions)
            }
            KeyAction::DismissKeyboard => {
                let candidates = self.flush_active_composition(&mut text_ops);
                host_actions.push(HostAction::DismissKeyboard);
                self.modifier_effect(text_ops, candidates, SoundKind::None, host_actions)
            }
            KeyAction::LayoutKey(_) => unreachable!("LayoutKey already resolved"),
            other => {
                let logical_key = match other {
                    KeyAction::Character(c) => LogicalKey::Char(c),
                    KeyAction::Text(t) => LogicalKey::Text(t),
                    KeyAction::Backspace => LogicalKey::Backspace,
                    KeyAction::Space => LogicalKey::Space,
                    KeyAction::Enter => LogicalKey::Enter,
                    KeyAction::Tab => LogicalKey::Tab,
                    KeyAction::Escape => LogicalKey::Escape,
                    _ => unreachable!("non-logical key already handled"),
                };
                self.handle_logical_key(&logical_key, consumed_shift, is_repeat)
            }
        }
    }

    fn handle_logical_key(
        &mut self,
        logical_key: &LogicalKey,
        consumed_shift: bool,
        is_repeat: bool,
    ) -> EngineEffect {
        let mut text_ops = Vec::new();
        let privacy = self.context.effective_privacy();

        let candidates = if privacy.allows_composition() {
            let modifiers = self.modifiers();
            let committed_before = self.buffer.tail_graphemes(IME_CONTEXT_TAIL_GRAPHEMES);
            let view_ctx = ImeViewContext {
                committed_before,
                field_type: self.context.field_type,
                privacy,
                modifiers,
            };
            let decision = self.ime.process_key(logical_key, &view_ctx);
            self.apply_ime_decision(decision, Some(logical_key), &mut text_ops)
        } else {
            // PrivacyMode::Password: strictly bypass InputMethod.
            self.apply_default_key(logical_key, &mut text_ops);
            None
        };

        if consumed_shift {
            self.consume_oneshot_shift();
        }
        if matches!(
            logical_key,
            LogicalKey::Space | LogicalKey::Enter | LogicalKey::Backspace
        ) {
            self.refresh_auto_cap();
        }

        let mut feedback = Self::feedback_for_logical_key(logical_key);
        if is_repeat {
            feedback.sound = SoundKind::None;
        }
        self.build_effect(text_ops, candidates, feedback, Vec::new())
    }
}

impl KeyboardEngine for PluriaboardEngine {
    fn on_focus_in(
        &mut self,
        context: InputContext,
        surrounding: SurroundingSnapshot,
    ) -> EngineEffect {
        self.ime.reset();
        self.context = context;

        if matches!(context.effective_privacy(), PrivacyMode::Password) {
            self.buffer.clear_all();
        } else {
            self.buffer
                .sync_from_host(surrounding, context.host_caps.max_surrounding_graphemes);
        }

        self.active_layer = match context.field_type {
            InputFieldType::Number | InputFieldType::Phone => KeyboardLayer::Numpad,
            _ => KeyboardLayer::Alphabetic,
        };

        if self.should_auto_capitalize() {
            self.shift_state = ShiftState::OneShot;
            self.shift_is_auto = true;
        } else {
            self.shift_state = ShiftState::Off;
            self.shift_is_auto = false;
        }

        let candidates = self.clear_candidates_delta();
        self.build_effect(Vec::new(), candidates, FeedbackHint::default(), Vec::new())
    }

    fn on_focus_out(&mut self) -> EngineEffect {
        let mut text_ops = Vec::new();
        let caps = self.context.host_caps;

        if self.ime.is_composing() || self.buffer.preedit().is_some() {
            self.ime.reset();
            text_ops.extend(self.buffer.finish_preedit(caps));
        }

        self.buffer.clear_all();
        self.shift_state = ShiftState::Off;
        self.shift_is_auto = false;
        let candidates = self.clear_candidates_delta();

        self.build_effect(text_ops, candidates, FeedbackHint::default(), Vec::new())
    }

    fn on_surrounding_changed(&mut self, surrounding: SurroundingSnapshot) -> EngineEffect {
        self.ime.reset();

        if matches!(self.context.effective_privacy(), PrivacyMode::Password) {
            self.buffer.clear_all();
        } else {
            self.buffer
                .sync_from_host(surrounding, self.context.host_caps.max_surrounding_graphemes);
        }

        if self.shift_state != ShiftState::CapsLock {
            if self.should_auto_capitalize() {
                self.shift_state = ShiftState::OneShot;
                self.shift_is_auto = true;
            } else {
                self.shift_state = ShiftState::Off;
                self.shift_is_auto = false;
            }
        }

        let candidates = self.clear_candidates_delta();
        self.build_effect(Vec::new(), candidates, FeedbackHint::default(), Vec::new())
    }

    fn handle_key(&mut self, event: KeyEvent) -> EngineEffect {
        let mut text_ops = Vec::new();
        let host_actions = Vec::new();

        match event {
            KeyEvent::MoveCursor(delta) => {
                let candidates = self.flush_active_composition(&mut text_ops);
                if let Some(op) = self.buffer.move_cursor_graphemes(delta) {
                    text_ops.push(op);
                }
                if self.shift_state != ShiftState::CapsLock {
                    self.shift_state = ShiftState::Off;
                    self.shift_is_auto = false;
                    self.refresh_auto_cap();
                }
                self.build_effect(text_ops, candidates, FeedbackHint::default(), host_actions)
            }
            KeyEvent::DeleteWordBackward => {
                let caps = self.context.host_caps;
                let candidates = if self.ime.is_composing() {
                    self.ime.reset();
                    text_ops.extend(self.buffer.clear_preedit(caps));
                    self.clear_candidates_delta()
                } else {
                    if matches!(self.context.effective_privacy(), PrivacyMode::Password) {
                        text_ops.push(TextOp::SendDeleteKey);
                    } else {
                        text_ops.extend(self.buffer.delete_word_backward());
                    }
                    None
                };
                self.refresh_auto_cap();
                self.build_effect(
                    text_ops,
                    candidates,
                    FeedbackHint {
                        haptic: HapticKind::Delete,
                        sound: SoundKind::Delete,
                    },
                    host_actions,
                )
            }
            KeyEvent::CommitAlternate(alt) => {
                let caps = self.context.host_caps;
                let candidates = self.flush_active_composition(&mut text_ops);
                let is_password = matches!(self.context.effective_privacy(), PrivacyMode::Password);

                let final_text = if self.is_shifted() {
                    alt.to_uppercase()
                } else {
                    alt
                };
                if is_password {
                    text_ops.push(TextOp::CommitText {
                        text: final_text,
                        relative_cursor_graphemes: 0,
                    });
                } else {
                    text_ops.extend(self.buffer.commit_text(&final_text, caps));
                }
                self.consume_oneshot_shift();
                self.refresh_auto_cap();
                self.build_effect(
                    text_ops,
                    candidates,
                    FeedbackHint {
                        haptic: HapticKind::KeyTap,
                        sound: SoundKind::Standard,
                    },
                    host_actions,
                )
            }
            KeyEvent::KeyPress { action, is_repeat } => self.handle_key_press(action, is_repeat),
        }
    }

    fn select_candidate(&mut self, index: usize) -> EngineEffect {
        let mut text_ops = Vec::new();
        let privacy = self.context.effective_privacy();
        if !privacy.allows_suggestions() {
            return self.build_effect(text_ops, None, FeedbackHint::default(), Vec::new());
        }

        let modifiers = self.modifiers();
        let committed_before = self.buffer.tail_graphemes(IME_CONTEXT_TAIL_GRAPHEMES);
        let view_ctx = ImeViewContext {
            committed_before,
            field_type: self.context.field_type,
            privacy,
            modifiers,
        };
        let decision = self.ime.select_candidate(index, &view_ctx);
        let candidates = self.apply_ime_decision(decision, None, &mut text_ops);
        self.refresh_auto_cap();

        self.build_effect(
            text_ops,
            candidates,
            FeedbackHint {
                haptic: HapticKind::KeyTap,
                sound: SoundKind::Standard,
            },
            Vec::new(),
        )
    }

    fn switch_input_method(&mut self, ime: Box<dyn InputMethod>) -> EngineEffect {
        let mut text_ops = Vec::new();
        let candidates = self.flush_active_composition(&mut text_ops);
        self.ime = ime;
        self.refresh_auto_cap();
        self.build_effect(
            text_ops,
            candidates,
            FeedbackHint {
                haptic: HapticKind::Modifier,
                sound: SoundKind::None,
            },
            Vec::new(),
        )
    }

    fn set_layout(&mut self, layout: KeyboardLayout) -> EngineEffect {
        self.layout = layout;
        self.layout_revision = self.layout_revision.saturating_add(1);
        self.active_layer = KeyboardLayer::Alphabetic;
        self.build_effect(Vec::new(), None, FeedbackHint::default(), Vec::new())
    }

    fn ui_state(&self) -> UiStateSnapshot {
        let desc = self.ime.descriptor();
        UiStateSnapshot {
            active_layer: self.active_layer,
            shift_state: self.shift_state,
            active_ime_id: desc.id.clone(),
            active_language_tag: desc.language_tag.clone(),
            active_ime_display_name: desc.display_name.clone(),
            enter_action: self.context.enter_action,
            is_composing: self.ime.is_composing(),
            privacy_mode: self.context.effective_privacy(),
            layout_revision: self.layout_revision,
        }
    }

    fn active_layout(&self) -> &KeyboardLayout {
        &self.layout
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input_method::{ImeCapabilities, InputMethodDescriptor};
    use pluriaboard_text_engine::{
        normalize_nfc, trailing_word_graphemes, HostCapabilities, Preedit, SpanMetrics,
    };

    /// Compact Phase 2-style Telex test double verifying that non-local diacritic folding,
    /// double-key escape, and `RecomposeWord` backtracking + tone re-placement work seamlessly
    /// through `PluriaboardEngine` without any core changes.
    struct TestTelexIme {
        desc: InputMethodDescriptor,
        preedit: Option<Preedit>,
        seen_keys: Vec<LogicalKey>,
    }

    impl TestTelexIme {
        fn new() -> Self {
            Self {
                desc: InputMethodDescriptor {
                    id: "vi.telex.test".to_owned(),
                    language_tag: "vi-VN".to_owned(),
                    display_name: "Vietnamese (Telex Test)".to_owned(),
                    capabilities: ImeCapabilities {
                        uses_composition: true,
                        provides_candidates: false,
                        supports_word_recomposition: true,
                    },
                },
                preedit: None,
                seen_keys: Vec::new(),
            }
        }
    }

    impl InputMethod for TestTelexIme {
        fn descriptor(&self) -> &InputMethodDescriptor {
            &self.desc
        }

        fn is_composing(&self) -> bool {
            self.preedit.is_some()
        }

        fn current_preedit(&self) -> Option<&Preedit> {
            self.preedit.as_ref()
        }

        fn process_key(&mut self, key: &LogicalKey, ctx: &ImeViewContext<'_>) -> ImeDecision {
            self.seen_keys.push(key.clone());

            match key {
                LogicalKey::Char(ch) if ch.is_alphabetic() => {
                    // Retroactive tone re-placement when cursor sits directly after committed "hòa" (NFC or NFD).
                    if self.preedit.is_none() && *ch == 'n' {
                        let (word, word_graphemes) = trailing_word_graphemes(ctx.committed_before);
                        if normalize_nfc(word) == "hòa" {
                            let next = Preedit::at_end("hoàn");
                            self.preedit = Some(next.clone());
                            return ImeDecision::RecomposeWord {
                                delete_before_graphemes: word_graphemes,
                                preedit: next,
                                candidates: Vec::new(),
                            };
                        }
                    }

                    let current = self
                        .preedit
                        .as_ref()
                        .map_or_else(String::new, |p| p.text.clone());
                    let next_text = match (current.as_str(), *ch) {
                        ("truong", 'w') => "trương".to_owned(),
                        ("trương", 'f') => "trường".to_owned(),
                        ("tiến", 'g') => "tiếng".to_owned(),
                        ("tiếng", 'f') => "tiềng".to_owned(),
                        _ => format!("{current}{ch}"),
                    };
                    let preedit = Preedit::at_end(next_text);
                    self.preedit = Some(preedit.clone());
                    ImeDecision::UpdatePreedit {
                        preedit,
                        candidates: Vec::new(),
                    }
                }
                LogicalKey::Backspace => {
                    if let Some(current) = &self.preedit {
                        let graphemes: Vec<&str> =
                            unicode_grapheme_split(&current.text);
                        if graphemes.len() <= 1 {
                            self.preedit = None;
                            return ImeDecision::CancelPreedit;
                        }
                        let shortened: String = graphemes[..graphemes.len() - 1].concat();
                        let preedit = Preedit::at_end(shortened);
                        self.preedit = Some(preedit.clone());
                        return ImeDecision::UpdatePreedit {
                            preedit,
                            candidates: Vec::new(),
                        };
                    }

                    // Backtracking into a committed Vietnamese word via RecomposeWord.
                    let (word, word_graphemes) = trailing_word_graphemes(ctx.committed_before);
                    if normalize_nfc(word) == "tiếng" {
                        let next = Preedit::at_end("tiến");
                        self.preedit = Some(next.clone());
                        return ImeDecision::RecomposeWord {
                            delete_before_graphemes: word_graphemes,
                            preedit: next,
                            candidates: Vec::new(),
                        };
                    }

                    ImeDecision::PassThrough
                }
                LogicalKey::Space => {
                    if let Some(active) = self.preedit.take() {
                        ImeDecision::Commit {
                            text: active.text,
                            remaining_preedit: None,
                            candidates: Vec::new(),
                            passthrough_trigger: true,
                        }
                    } else {
                        ImeDecision::PassThrough
                    }
                }
                _ => ImeDecision::PassThrough,
            }
        }

        fn flush_composition(&mut self) -> Option<String> {
            self.preedit.take().map(|p| p.text)
        }

        fn reset(&mut self) {
            self.preedit = None;
        }
    }

    fn unicode_grapheme_split(s: &str) -> Vec<&str> {
        let count = pluriaboard_text_engine::grapheme_count(s);
        (0..count)
            .map(|i| {
                let start = pluriaboard_text_engine::grapheme_byte_offset(s, i);
                let end = pluriaboard_text_engine::grapheme_byte_offset(s, i + 1);
                &s[start..end]
            })
            .collect()
    }

    fn key_press(action: KeyAction) -> KeyEvent {
        KeyEvent::KeyPress {
            action,
            is_repeat: false,
        }
    }

    #[test]
    fn qwerty_layout_key_resolution_shift_and_sentence_autocap() {
        let mut engine = PluriaboardEngine::new();
        let focus = engine.on_focus_in(
            InputContext {
                field_type: InputFieldType::Text,
                enter_action: EditorAction::Newline,
                auto_capitalize: AutoCapMode::Sentences,
                privacy: PrivacyMode::Standard,
                host_caps: HostCapabilities::android(),
            },
            SurroundingSnapshot::default(),
        );
        // Empty field with AutoCapMode::Sentences starts in OneShot shift.
        assert_eq!(focus.ui_state.shift_state, ShiftState::OneShot);

        // Locate 'h' key in QWERTY layout and press by KeyId.
        let h_id = engine
            .active_layout()
            .layer(KeyboardLayer::Alphabetic)
            .unwrap()
            .rows
            .iter()
            .flat_map(|r| r.keys.iter())
            .find(|k| k.label == "h")
            .unwrap()
            .id;

        let e1 = engine.handle_key(key_press(KeyAction::LayoutKey(h_id)));
        assert_eq!(
            e1.text_ops,
            vec![TextOp::CommitText {
                text: "H".to_owned(),
                relative_cursor_graphemes: 0,
            }]
        );
        assert_eq!(e1.ui_state.shift_state, ShiftState::Off);

        // Type 'i', '.', ' ' -> auto-cap triggers OneShot again.
        engine.handle_key(key_press(KeyAction::Character('i')));
        engine.handle_key(key_press(KeyAction::Character('.')));
        let after_space = engine.handle_key(key_press(KeyAction::Space));
        assert_eq!(after_space.ui_state.shift_state, ShiftState::OneShot);
        assert_eq!(engine.buffer().text_before_cursor(), "Hi. ");

        // Backspacing the space cancels auto-cap OneShot so mid-sentence typing isn't capitalized.
        let after_bs = engine.handle_key(key_press(KeyAction::Backspace));
        assert_eq!(after_bs.ui_state.shift_state, ShiftState::Off);
        assert_eq!(engine.buffer().text_before_cursor(), "Hi.");
    }

    #[test]
    fn telex_composition_and_space_commit_work_identically_on_android_and_ios() {
        for caps in [HostCapabilities::android(), HostCapabilities::ios()] {
            let mut engine = PluriaboardEngine::with_components(
                Box::new(GraphemeTextBuffer::default()),
                Box::new(TestTelexIme::new()),
                KeyboardLayout::qwerty_en(),
            );
            engine.on_focus_in(
                InputContext {
                    auto_capitalize: AutoCapMode::None,
                    host_caps: caps,
                    ..InputContext::default()
                },
                SurroundingSnapshot::default(),
            );

            for ch in ['t', 'r', 'u', 'o', 'n', 'g', 'w', 'f'] {
                let eff = engine.handle_key(key_press(KeyAction::Character(ch)));
                assert!(eff.ui_state.is_composing);
            }
            assert_eq!(engine.buffer().preedit().map(|p| p.text.as_str()), Some("trường"));

            // Space commits "trường" and passes Space through in a single batched EngineEffect.
            let space_eff = engine.handle_key(key_press(KeyAction::Space));
            assert!(!space_eff.ui_state.is_composing);
            assert_eq!(engine.buffer().text_before_cursor(), "trường ");
            if caps.supports_composing_span {
                assert_eq!(
                    space_eff.text_ops,
                    vec![
                        TextOp::CommitText {
                            text: "trường".to_owned(),
                            relative_cursor_graphemes: 0,
                        },
                        TextOp::CommitText {
                            text: " ".to_owned(),
                            relative_cursor_graphemes: 0,
                        },
                    ]
                );
            } else {
                // On iOS, "trường" is already rendered in-place, so only " " is emitted!
                assert_eq!(
                    space_eff.text_ops,
                    vec![TextOp::CommitText {
                        text: " ".to_owned(),
                        relative_cursor_graphemes: 0,
                    }]
                );
            }
        }
    }

    #[test]
    fn recompose_word_backtracking_and_tone_replacement_preserve_grapheme_clusters() {
        // 1. Backtracking into committed "tiếng" after a ZWJ emoji, then changing tone to "tiềng".
        for caps in [HostCapabilities::android(), HostCapabilities::ios()] {
            let mut engine = PluriaboardEngine::with_components(
                Box::new(GraphemeTextBuffer::default()),
                Box::new(TestTelexIme::new()),
                KeyboardLayout::qwerty_en(),
            );
            engine.on_focus_in(
                InputContext {
                    auto_capitalize: AutoCapMode::None,
                    host_caps: caps,
                    ..InputContext::default()
                },
                SurroundingSnapshot::new("👨‍👩‍👧‍👦 tiếng", "", ""),
            );

            // Backspace triggers RecomposeWord: pulls "tiếng" (5 graphemes) into composing "tiến".
            let eff_bs = engine.handle_key(key_press(KeyAction::Backspace));
            assert!(eff_bs.ui_state.is_composing);
            assert_eq!(engine.buffer().text_before_cursor(), "👨‍👩‍👧‍👦 ");
            assert_eq!(engine.buffer().preedit().map(|p| p.text.as_str()), Some("tiến"));

            if caps.supports_composing_span {
                assert_eq!(
                    eff_bs.text_ops,
                    vec![
                        TextOp::DeleteSurrounding {
                            before: SpanMetrics::of("tiếng"),
                            after: SpanMetrics::ZERO,
                        },
                        TextOp::SetComposingText {
                            text: "tiến".to_owned(),
                            cursor_grapheme: 4,
                            cursor_utf16: 4,
                        },
                    ]
                );
            } else {
                // iOS minimal diff: only deletes 'g' while retaining "tiến" in place!
                assert_eq!(
                    eff_bs.text_ops,
                    vec![TextOp::DeleteSurrounding {
                        before: SpanMetrics::of("g"),
                        after: SpanMetrics::ZERO,
                    }]
                );
            }

            // Re-type 'g' then 'f' -> "tiềng", then commit with Space.
            engine.handle_key(key_press(KeyAction::Character('g')));
            engine.handle_key(key_press(KeyAction::Character('f')));
            assert_eq!(engine.buffer().preedit().map(|p| p.text.as_str()), Some("tiềng"));
            engine.handle_key(key_press(KeyAction::Space));
            assert_eq!(engine.buffer().text_before_cursor(), "👨‍👩‍👧‍👦 tiềng ");
        }

        // 2. Retroactive tone-mark re-placement on NFD host text "🇻🇳 ho\u{0300}a" + 'n' -> "🇻🇳 hoàn".
        let mut engine = PluriaboardEngine::with_components(
            Box::new(GraphemeTextBuffer::default()),
            Box::new(TestTelexIme::new()),
            KeyboardLayout::qwerty_en(),
        );
        engine.on_focus_in(
            InputContext {
                auto_capitalize: AutoCapMode::None,
                host_caps: HostCapabilities::android(),
                ..InputContext::default()
            },
            SurroundingSnapshot::new("🇻🇳 ho\u{0300}a", "", ""),
        );

        let eff = engine.handle_key(key_press(KeyAction::Character('n')));
        assert_eq!(engine.buffer().text_before_cursor(), "🇻🇳 ");
        assert_eq!(engine.buffer().preedit().map(|p| p.text.as_str()), Some("hoàn"));
        assert_eq!(
            eff.text_ops,
            vec![
                TextOp::DeleteSurrounding {
                    // Exact UTF-16 count for NFD "ho\u{0300}a" is 4 (not 3).
                    before: SpanMetrics {
                        graphemes: 3,
                        utf16_units: 4,
                        utf8_bytes: 5,
                    },
                    after: SpanMetrics::ZERO,
                },
                TextOp::SetComposingText {
                    text: "hoàn".to_owned(),
                    cursor_grapheme: 4,
                    cursor_utf16: 4,
                },
            ]
        );
    }

    #[test]
    fn password_mode_structurally_bypasses_ime_and_retains_zero_buffer_text() {
        let mut engine = PluriaboardEngine::with_components(
            Box::new(GraphemeTextBuffer::default()),
            Box::new(TestTelexIme::new()),
            KeyboardLayout::qwerty_en(),
        );

        engine.on_focus_in(
            InputContext {
                field_type: InputFieldType::Password,
                privacy: PrivacyMode::Standard, // Engine must upgrade to Password automatically.
                ..InputContext::default()
            },
            SurroundingSnapshot::new("secret", "", ""),
        );

        assert_eq!(engine.ui_state().privacy_mode, PrivacyMode::Password);
        assert_eq!(engine.buffer().text_before_cursor(), "");

        // Typing 'a' must commit directly without entering TestTelexIme composition.
        let eff = engine.handle_key(key_press(KeyAction::Character('a')));
        assert!(!eff.ui_state.is_composing);
        assert_eq!(
            eff.text_ops,
            vec![TextOp::CommitText {
                text: "a".to_owned(),
                relative_cursor_graphemes: 0,
            }]
        );
        // Zero password characters retained in RAM.
        assert_eq!(engine.buffer().text_before_cursor(), "");

        // Backspace delegates directly to host via SendDeleteKey.
        let bs = engine.handle_key(key_press(KeyAction::Backspace));
        assert_eq!(bs.text_ops, vec![TextOp::SendDeleteKey]);
    }

    #[test]
    fn switching_ime_and_cursor_glide_flush_pending_composition_cleanly() {
        let mut engine = PluriaboardEngine::with_components(
            Box::new(GraphemeTextBuffer::default()),
            Box::new(TestTelexIme::new()),
            KeyboardLayout::qwerty_en(),
        );
        engine.on_focus_in(
            InputContext {
                auto_capitalize: AutoCapMode::None,
                host_caps: HostCapabilities::android(),
                ..InputContext::default()
            },
            SurroundingSnapshot::new("🇻🇳 ", "", ""),
        );

        for ch in ['t', 'r', 'u', 'o', 'n', 'g', 'w', 'f'] {
            engine.handle_key(key_press(KeyAction::Character(ch)));
        }
        assert!(engine.ui_state().is_composing);

        // Switching IME flushes "trường" before activating DirectInputMethod.
        let sw = engine.switch_input_method(Box::new(DirectInputMethod::english_qwerty()));
        assert!(!sw.ui_state.is_composing);
        assert_eq!(sw.ui_state.active_ime_id, "core.direct");
        assert_eq!(engine.buffer().text_before_cursor(), "🇻🇳 trường");
        assert_eq!(
            sw.text_ops,
            vec![TextOp::CommitText {
                text: "trường".to_owned(),
                relative_cursor_graphemes: 0,
            }]
        );

        // Gliding cursor left by 8 graphemes crosses "trường" (6), " " (1), and "🇻🇳" (1, 4 UTF-16 units).
        let glide = engine.handle_key(KeyEvent::MoveCursor(-8));
        assert_eq!(
            glide.text_ops,
            vec![TextOp::MoveCursorGraphemes {
                delta_graphemes: -8,
                delta_utf16: -11,
            }]
        );
        assert_eq!(engine.buffer().text_before_cursor(), "");
        assert_eq!(engine.buffer().text_after_cursor(), "🇻🇳 trường");
    }

    #[test]
    fn commit_alternate_respects_oneshot_shift_and_focus_out_clears_buffer() {
        let mut engine = PluriaboardEngine::new();
        engine.on_focus_in(
            InputContext {
                auto_capitalize: AutoCapMode::Sentences,
                host_caps: HostCapabilities::android(),
                ..InputContext::default()
            },
            SurroundingSnapshot::default(),
        );
        assert_eq!(engine.ui_state().shift_state, ShiftState::OneShot);

        let eff = engine.handle_key(KeyEvent::CommitAlternate("á".to_owned()));
        assert_eq!(
            eff.text_ops,
            vec![TextOp::CommitText {
                text: "Á".to_owned(),
                relative_cursor_graphemes: 0,
            }]
        );
        assert_eq!(eff.ui_state.shift_state, ShiftState::Off);

        engine.on_focus_out();
        assert_eq!(engine.buffer().text_before_cursor(), "");
    }
}
