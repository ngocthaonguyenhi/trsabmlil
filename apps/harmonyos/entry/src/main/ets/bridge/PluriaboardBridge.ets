import nativePluriaboard from 'libpluriaboard_ohos.so';

export type FfiPrivacyMode = 'standard' | 'incognito' | 'password';
export type FfiInputFieldType = 'text' | 'email' | 'uri' | 'number' | 'phone' | 'search' | 'password';
export type FfiAutoCapMode = 'none' | 'sentences' | 'words' | 'characters';
export type FfiEditorAction = 'newline' | 'done' | 'go' | 'search' | 'send' | 'next' | 'previous';
export type FfiKeyboardLayer = 'alphabetic' | 'symbols' | 'symbolsShift' | 'numpad';
export type FfiShiftState = 'off' | 'oneShot' | 'capsLock';
export type FfiCandidateKind = 'conversion' | 'completion' | 'correction' | 'prediction';
export type FfiHapticKind = 'none' | 'keyTap' | 'modifier' | 'delete' | 'error';
export type FfiSoundKind = 'none' | 'standard' | 'delete' | 'space' | 'return';
export type FfiHostAction = 'dismissKeyboard' | 'requestNextInputMethod';
export type FfiKeyVisualRole = 'character' | 'modifier' | 'action' | 'spacebar';
export type FfiVietnameseToneStyle = 'modern' | 'traditional';
export type FfiUnicodeCategory =
  | 'math'
  | 'currency'
  | 'programming'
  | 'arrows'
  | 'superscriptSubscript'
  | 'combiningMarks'
  | 'punctuationAndSymbols'
  | 'greek';

export interface FfiUnicodeCategoryInfo {
  category: FfiUnicodeCategory;
  id: string;
  displayName: string;
  icon: string;
}

export interface FfiUnicodeItem {
  value: string;
  display: string;
  name: string;
  codepoint: number;
  category: FfiUnicodeCategory;
  isFavorite: boolean;
}

export interface FfiInputMethodInfo {
  id: string;
  languageTag: string;
  displayName: string;
  usesComposition: boolean;
}

export interface FfiHostCapabilities {
  supportsComposingSpan: boolean;
  maxSurroundingGraphemes: number;
}

export interface FfiInputContext {
  fieldType: FfiInputFieldType;
  enterAction: FfiEditorAction;
  autoCapitalize: FfiAutoCapMode;
  privacy: FfiPrivacyMode;
  hostCaps: FfiHostCapabilities;
}

export interface FfiSurroundingSnapshot {
  beforeCursor: string;
  selected: string;
  afterCursor: string;
}

export type FfiKeyAction =
  | { type: 'layoutKey'; id: number }
  | { type: 'codePoint'; scalar: number }
  | { type: 'text'; value: string }
  | { type: 'backspace' }
  | { type: 'space' }
  | { type: 'enter' }
  | { type: 'tab' }
  | { type: 'escape' }
  | { type: 'shiftTap' }
  | { type: 'shiftDoubleTap' }
  | { type: 'switchLayer'; layer: FfiKeyboardLayer }
  | { type: 'nextInputMethod' }
  | { type: 'dismissKeyboard' };

export type FfiSessionEvent =
  | { type: 'focusIn'; context: FfiInputContext; surrounding: FfiSurroundingSnapshot }
  | { type: 'focusOut' }
  | { type: 'surroundingChanged'; surrounding: FfiSurroundingSnapshot }
  | { type: 'keyPress'; action: FfiKeyAction; isRepeat: boolean }
  | { type: 'commitAlternate'; text: string }
  | { type: 'commitUnicodeSymbol'; symbol: string }
  | { type: 'moveCursor'; deltaGraphemes: number }
  | { type: 'deleteWordBackward' }
  | { type: 'selectCandidate'; index: number }
  | { type: 'switchInputMethod'; imeId: string }
  | { type: 'cycleInputMethod' }
  | { type: 'setVietnameseToneStyle'; style: FfiVietnameseToneStyle };

export interface FfiCandidate {
  text: string;
  annotation?: string | null;
  kind: FfiCandidateKind;
}

export interface FfiFeedbackHint {
  haptic: FfiHapticKind;
  sound: FfiSoundKind;
}

export type FfiTextOp =
  | { type: 'commitText'; text: string; relativeCursorGraphemes: number }
  | { type: 'setComposingText'; text: string; cursorGrapheme: number; cursorUtf16: number }
  | { type: 'finishComposing' }
  | {
      type: 'deleteSurrounding';
      beforeGraphemes: number;
      beforeUtf16: number;
      afterGraphemes: number;
      afterUtf16: number;
    }
  | { type: 'sendDeleteKey' }
  | { type: 'moveCursorGraphemes'; deltaGraphemes: number; deltaUtf16: number }
  | { type: 'performEditorAction'; action: FfiEditorAction };

export interface FfiUiStateSnapshot {
  activeLayer: FfiKeyboardLayer;
  shiftState: FfiShiftState;
  activeImeId: string;
  activeLanguageTag: string;
  activeImeDisplayName: string;
  enterAction: FfiEditorAction;
  isComposing: boolean;
  privacyMode: FfiPrivacyMode;
  layoutRevision: number;
}

export interface FfiEngineEffect {
  textOps: FfiTextOp[];
  uiState: FfiUiStateSnapshot;
  candidates?: FfiCandidate[] | null;
  feedback: FfiFeedbackHint;
  hostActions: FfiHostAction[];
}

export type FfiKeyBehaviorKind =
  | { type: 'character' }
  | { type: 'text' }
  | { type: 'backspace' }
  | { type: 'space' }
  | { type: 'enter' }
  | { type: 'shift' }
  | { type: 'switchLayer'; layer: FfiKeyboardLayer }
  | { type: 'nextInputMethod' };

export interface FfiKeySpec {
  id: number;
  label: string;
  shiftedLabel?: string | null;
  behaviorKind: FfiKeyBehaviorKind;
  longPressAlts: string[];
  widthMilli: number;
  role: FfiKeyVisualRole;
}

export interface FfiRowSpec {
  keys: FfiKeySpec[];
}

export interface FfiLayerSpec {
  layer: FfiKeyboardLayer;
  rows: FfiRowSpec[];
}

export interface FfiKeyboardLayout {
  id: string;
  displayName: string;
  revision: number;
  layers: FfiLayerSpec[];
}

/**
 * Typed ArkTS wrapper over the HarmonyOS N-API bridge (`libpluriaboard_ohos.so`).
 */
export class PluriaboardBridge {
  private readonly handle: Object;

  constructor() {
    this.handle = nativePluriaboard.createSession();
  }

  dispatch(event: FfiSessionEvent): FfiEngineEffect {
    const raw = nativePluriaboard.dispatchJson(this.handle, JSON.stringify(event));
    if (raw === null) {
      throw new Error('Pluriaboard native dispatch failed');
    }
    return JSON.parse(raw) as FfiEngineEffect;
  }

  dispatchBatch(events: FfiSessionEvent[]): FfiEngineEffect {
    const raw = nativePluriaboard.dispatchBatchJson(this.handle, JSON.stringify(events));
    if (raw === null) {
      throw new Error('Pluriaboard native batch dispatch failed');
    }
    return JSON.parse(raw) as FfiEngineEffect;
  }

  activeLayout(): FfiKeyboardLayout {
    const raw = nativePluriaboard.activeLayoutJson(this.handle);
    if (raw === null) {
      throw new Error('Pluriaboard native activeLayout failed');
    }
    return JSON.parse(raw) as FfiKeyboardLayout;
  }

  uiState(): FfiUiStateSnapshot {
    const raw = nativePluriaboard.uiStateJson(this.handle);
    if (raw === null) {
      throw new Error('Pluriaboard native uiState failed');
    }
    return JSON.parse(raw) as FfiUiStateSnapshot;
  }

  availableInputMethods(): FfiInputMethodInfo[] {
    const raw = nativePluriaboard.availableImesJson(this.handle);
    if (raw === null) {
      throw new Error('Pluriaboard native availableInputMethods failed');
    }
    return JSON.parse(raw) as FfiInputMethodInfo[];
  }

  unicodeCategories(): FfiUnicodeCategoryInfo[] {
    const raw = nativePluriaboard.unicodeCategoriesJson(this.handle);
    if (raw === null) {
      throw new Error('Pluriaboard native unicodeCategories failed');
    }
    return JSON.parse(raw) as FfiUnicodeCategoryInfo[];
  }

  unicodeEntriesByCategory(category: FfiUnicodeCategory): FfiUnicodeItem[] {
    const raw = nativePluriaboard.unicodeCategoryEntriesJson(this.handle, JSON.stringify(category));
    if (raw === null) {
      throw new Error('Pluriaboard native unicodeEntriesByCategory failed');
    }
    return JSON.parse(raw) as FfiUnicodeItem[];
  }

  unicodeSearch(query: string, limit: number): FfiUnicodeItem[] {
    const raw = nativePluriaboard.unicodeSearchJson(this.handle, query, limit);
    if (raw === null) {
      throw new Error('Pluriaboard native unicodeSearch failed');
    }
    return JSON.parse(raw) as FfiUnicodeItem[];
  }

  unicodeFavorites(): FfiUnicodeItem[] {
    const raw = nativePluriaboard.unicodeFavoritesJson(this.handle);
    if (raw === null) {
      throw new Error('Pluriaboard native unicodeFavorites failed');
    }
    return JSON.parse(raw) as FfiUnicodeItem[];
  }

  unicodeRecents(): FfiUnicodeItem[] {
    const raw = nativePluriaboard.unicodeRecentsJson(this.handle);
    if (raw === null) {
      throw new Error('Pluriaboard native unicodeRecents failed');
    }
    return JSON.parse(raw) as FfiUnicodeItem[];
  }

  unicodeToggleFavorite(symbol: string): boolean {
    return nativePluriaboard.unicodeToggleFavorite(this.handle, symbol);
  }
}
