import InputMethodExtensionAbility from '@ohos.InputMethodExtensionAbility';
import inputMethodEngine from '@ohos.inputMethodEngine';
import Want from '@ohos.app.ability.Want';
import {
  FfiCandidate,
  FfiEditorAction,
  FfiEngineEffect,
  FfiInputContext,
  FfiInputFieldType,
  FfiKeyboardLayout,
  FfiPrivacyMode,
  FfiSessionEvent,
  FfiSurroundingSnapshot,
  FfiTextOp,
  FfiUiStateSnapshot,
  PluriaboardBridge,
} from '../bridge/PluriaboardBridge';

const MAX_SURROUNDING_CHARS = 256;

export interface PanelEventDispatcher {
  dispatch(event: FfiSessionEvent): void;
}

/**
 * HarmonyOS InputMethodExtensionAbility backed by Pluriaboard's Rust core via N-API.
 */
export default class PluriaboardService extends InputMethodExtensionAbility
  implements PanelEventDispatcher {
  private readonly bridge: PluriaboardBridge = new PluriaboardBridge();
  private readonly imeAbility: inputMethodEngine.InputMethodAbility =
    inputMethodEngine.getInputMethodAbility();
  private textInputClient: inputMethodEngine.TextInputClient | null = null;
  private panel: inputMethodEngine.Panel | null = null;
  private cachedLayoutRevision: number = 0;
  private hasActivePreview: boolean = false;

  onCreate(_want: Want): void {
    AppStorage.setOrCreate<PanelEventDispatcher>('pluriaboardDispatcher', this);
    const initialLayout = this.bridge.activeLayout();
    this.cachedLayoutRevision = initialLayout.revision;
    AppStorage.setOrCreate<FfiKeyboardLayout>('pluriaboardLayout', initialLayout);
    AppStorage.setOrCreate<FfiUiStateSnapshot>('pluriaboardUiState', this.bridge.uiState());
    AppStorage.setOrCreate<FfiCandidate[]>('pluriaboardCandidates', []);

    this.imeAbility.on('inputStart', (_kbController, client) => {
      this.textInputClient = client;
      this.hasActivePreview = false;
      this.syncFocusIn(client);
      this.ensurePanelShown();
    });

    this.imeAbility.on('inputStop', () => {
      this.hasActivePreview = false;
      this.dispatch({ type: 'focusOut' });
      this.textInputClient = null;
    });
  }

  onDestroy(): void {
    this.imeAbility.off('inputStart');
    this.imeAbility.off('inputStop');
    if (this.panel !== null) {
      this.imeAbility.destroyPanel(this.panel);
      this.panel = null;
    }
  }

  dispatch(event: FfiSessionEvent): void {
    const effect = this.bridge.dispatch(event);
    this.applyEngineEffect(effect);
  }

  private async ensurePanelShown(): Promise<void> {
    if (this.panel === null) {
      const panelInfo: inputMethodEngine.PanelInfo = {
        type: inputMethodEngine.PanelType.SOFT_KEYBOARD,
        flag: inputMethodEngine.PanelFlag.FLG_FIXED,
      };
      this.panel = await this.imeAbility.createPanel(this.context, panelInfo);
      await this.panel.setUiContent('pages/KeyboardPanel');
    }
    await this.panel.show();
  }

  private async syncFocusIn(client: inputMethodEngine.TextInputClient): Promise<void> {
    const attr = await client.getEditorAttribute();
    const context = this.mapEditorAttribute(attr);

    let surrounding: FfiSurroundingSnapshot = {
      beforeCursor: '',
      selected: '',
      afterCursor: '',
    };
    if (context.privacy !== 'password') {
      const before = await client.getForward(MAX_SURROUNDING_CHARS);
      const after = await client.getBackward(MAX_SURROUNDING_CHARS);
      surrounding = {
        beforeCursor: before ?? '',
        selected: '',
        afterCursor: after ?? '',
      };
    }

    this.dispatch({
      type: 'focusIn',
      context,
      surrounding,
    });
  }

  private applyEngineEffect(effect: FfiEngineEffect): void {
    const client = this.textInputClient;
    if (client !== null) {
      for (const op of effect.textOps) {
        this.applyTextOp(client, op);
      }
    }

    if (effect.uiState.layoutRevision !== this.cachedLayoutRevision) {
      const layout = this.bridge.activeLayout();
      this.cachedLayoutRevision = layout.revision;
      AppStorage.setOrCreate<FfiKeyboardLayout>('pluriaboardLayout', layout);
    }
    AppStorage.setOrCreate<FfiUiStateSnapshot>('pluriaboardUiState', effect.uiState);
    if (effect.candidates !== undefined && effect.candidates !== null) {
      AppStorage.setOrCreate<FfiCandidate[]>('pluriaboardCandidates', effect.candidates);
    }

    for (const action of effect.hostActions) {
      if (action === 'dismissKeyboard' && this.panel !== null) {
        this.panel.hide();
      }
    }
  }

  private applyTextOp(client: inputMethodEngine.TextInputClient, op: FfiTextOp): void {
    switch (op.type) {
      case 'commitText':
        if (this.hasActivePreview) {
          // Replace active preview span atomically instead of inserting duplicate text after it.
          client.setPreviewTextSync(op.text, { start: -1, end: -1 });
          client.finishTextPreviewSync();
          this.hasActivePreview = false;
        } else if (op.text.length > 0) {
          client.insertTextSync(op.text);
        }
        break;
      case 'setComposingText':
        client.setPreviewTextSync(op.text, { start: -1, end: -1 });
        this.hasActivePreview = op.text.length > 0;
        break;
      case 'finishComposing':
        if (this.hasActivePreview) {
          client.finishTextPreviewSync();
          this.hasActivePreview = false;
        }
        break;
      case 'deleteSurrounding':
        if (op.beforeUtf16 > 0) {
          client.deleteForwardSync(op.beforeUtf16);
        }
        if (op.afterUtf16 > 0) {
          client.deleteBackwardSync(op.afterUtf16);
        }
        break;
      case 'sendDeleteKey':
        client.deleteForwardSync(1);
        break;
      case 'moveCursorGraphemes':
        if (op.deltaGraphemes < 0) {
          for (let i = 0; i < -op.deltaGraphemes; i++) {
            client.moveCursorSync(inputMethodEngine.Direction.CURSOR_LEFT);
          }
        } else if (op.deltaGraphemes > 0) {
          for (let i = 0; i < op.deltaGraphemes; i++) {
            client.moveCursorSync(inputMethodEngine.Direction.CURSOR_RIGHT);
          }
        }
        break;
      case 'performEditorAction':
        if (op.action === 'newline') {
          client.insertTextSync('\n');
        } else {
          client.sendKeyFunction(this.toOhosEnterKeyType(op.action));
        }
        break;
    }
  }

  private toOhosEnterKeyType(action: FfiEditorAction): number {
    switch (action) {
      case 'done':
        return inputMethodEngine.ENTER_KEY_TYPE_DONE;
      case 'go':
        return inputMethodEngine.ENTER_KEY_TYPE_GO;
      case 'search':
        return inputMethodEngine.ENTER_KEY_TYPE_SEARCH;
      case 'send':
        return inputMethodEngine.ENTER_KEY_TYPE_SEND;
      case 'next':
        return inputMethodEngine.ENTER_KEY_TYPE_NEXT;
      case 'previous':
        return inputMethodEngine.ENTER_KEY_TYPE_PREVIOUS;
      default:
        return inputMethodEngine.ENTER_KEY_TYPE_NEWLINE;
    }
  }

  private mapEditorAttribute(attr: inputMethodEngine.EditorAttribute): FfiInputContext {
    let fieldType: FfiInputFieldType = 'text';
    let privacy: FfiPrivacyMode = 'standard';

    switch (attr.inputPattern) {
      case inputMethodEngine.PATTERN_PASSWORD:
      case inputMethodEngine.PATTERN_NUMBER_PASSWORD:
        fieldType = 'password';
        privacy = 'password';
        break;
      case inputMethodEngine.PATTERN_NUMBER:
      case inputMethodEngine.PATTERN_NUMBER_DECIMAL:
        fieldType = 'number';
        break;
      case inputMethodEngine.PATTERN_PHONE:
        fieldType = 'phone';
        break;
      case inputMethodEngine.PATTERN_EMAIL:
        fieldType = 'email';
        break;
      case inputMethodEngine.PATTERN_URI:
        fieldType = 'uri';
        break;
      default:
        fieldType = 'text';
        break;
    }

    let enterAction: FfiEditorAction = 'newline';
    switch (attr.enterKeyType) {
      case inputMethodEngine.ENTER_KEY_TYPE_DONE:
        enterAction = 'done';
        break;
      case inputMethodEngine.ENTER_KEY_TYPE_GO:
        enterAction = 'go';
        break;
      case inputMethodEngine.ENTER_KEY_TYPE_SEARCH:
        enterAction = 'search';
        break;
      case inputMethodEngine.ENTER_KEY_TYPE_SEND:
        enterAction = 'send';
        break;
      case inputMethodEngine.ENTER_KEY_TYPE_NEXT:
        enterAction = 'next';
        break;
      case inputMethodEngine.ENTER_KEY_TYPE_PREVIOUS:
        enterAction = 'previous';
        break;
      default:
        enterAction = 'newline';
        break;
    }

    return {
      fieldType,
      enterAction,
      autoCapitalize: 'sentences',
      privacy,
      hostCaps: {
        supportsComposingSpan: true,
        maxSurroundingGraphemes: MAX_SURROUNDING_CHARS,
      },
    };
  }
}
