import {
  FfiCandidate,
  FfiKeySpec,
  FfiKeyboardLayout,
  FfiLayerSpec,
  FfiRowSpec,
  FfiUiStateSnapshot,
} from '../bridge/PluriaboardBridge';
import { PanelEventDispatcher } from '../InputMethodExtensionAbility/PluriaboardService';

@Entry
@Component
struct KeyboardPanel {
  @StorageLink('pluriaboardLayout') layout: FfiKeyboardLayout | null = null;
  @StorageLink('pluriaboardUiState') uiState: FfiUiStateSnapshot | null = null;
  @StorageLink('pluriaboardCandidates') candidates: FfiCandidate[] = [];
  @StorageLink('pluriaboardDispatcher') dispatcher: PanelEventDispatcher | null = null;
  private lastShiftTapMs: number = 0;

  private activeLayerSpec(): FfiLayerSpec | undefined {
    if (this.layout === null) {
      return undefined;
    }
    const target = this.uiState?.activeLayer ?? 'alphabetic';
    return this.layout.layers.find((spec) => spec.layer === target);
  }

  private resolveLabel(spec: FfiKeySpec): string {
    const state = this.uiState;
    if (state === null) {
      return spec.label;
    }
    switch (spec.behaviorKind.type) {
      case 'shift':
        if (state.shiftState === 'capsLock') {
          return '⇪';
        }
        return state.shiftState === 'oneShot' ? '⬆' : '⇧';
      case 'enter':
        switch (state.enterAction) {
          case 'done':
            return 'Done';
          case 'go':
            return 'Go';
          case 'search':
            return 'Search';
          case 'send':
            return 'Send';
          case 'next':
            return 'Next';
          case 'previous':
            return 'Prev';
          default:
            return '↵';
        }
      case 'space':
        return state.activeImeDisplayName;
      default:
        if (state.shiftState !== 'off' && spec.shiftedLabel) {
          return spec.shiftedLabel;
        }
        return spec.label;
    }
  }

  private keyBackground(spec: FfiKeySpec): string {
    switch (spec.role) {
      case 'action':
        return '#3B82F6';
      case 'modifier':
        return '#22252E';
      default:
        return '#2B2F3A';
    }
  }

  private onKeyTap(spec: FfiKeySpec): void {
    if (this.dispatcher === null) {
      return;
    }
    if (spec.behaviorKind.type === 'shift') {
      const now = Date.now();
      if (now - this.lastShiftTapMs <= 350) {
        this.lastShiftTapMs = 0;
        this.dispatcher.dispatch({
          type: 'keyPress',
          action: { type: 'shiftDoubleTap' },
          isRepeat: false,
        });
      } else {
        this.lastShiftTapMs = now;
        this.dispatcher.dispatch({
          type: 'keyPress',
          action: { type: 'shiftTap' },
          isRepeat: false,
        });
      }
      return;
    }

    this.dispatcher.dispatch({
      type: 'keyPress',
      action: { type: 'layoutKey', id: spec.id },
      isRepeat: false,
    });
  }

  build() {
    Column({ space: 6 }) {
      if (this.candidates.length > 0) {
        Row({ space: 8 }) {
          ForEach(this.candidates, (cand: FfiCandidate, index: number) => {
            Button(cand.text)
              .fontColor('#FFFFFF')
              .backgroundColor('#2B2F3A')
              .fontSize(14)
              .height(32)
              .onClick(() => {
                this.dispatcher?.dispatch({ type: 'selectCandidate', index });
              })
          })
        }
        .width('100%')
        .padding({ left: 8, right: 8 })
      }

      if (this.activeLayerSpec() !== undefined) {
        ForEach(this.activeLayerSpec()!.rows, (row: FfiRowSpec) => {
          Row({ space: 4 }) {
            ForEach(row.keys, (spec: FfiKeySpec) => {
              Button(this.resolveLabel(spec))
                .fontColor('#FFFFFF')
                .backgroundColor(this.keyBackground(spec))
                .borderRadius(6)
                .fontSize(16)
                .height(46)
                .layoutWeight(spec.widthMilli)
                .onClick(() => this.onKeyTap(spec))
            }, (spec: FfiKeySpec) => `${spec.id}`)
          }
          .width('100%')
        })
      }
    }
    .width('100%')
    .padding({ top: 6, bottom: 8, left: 4, right: 4 })
    .backgroundColor('#181A20')
  }
}
