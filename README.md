# Pluriaboard

<p align="center">
  <img src="https://img.shields.io/badge/Project-Pluriaboard-blueviolet" alt="Pluriaboard" />
  <img src="https://img.shields.io/badge/License-MIT AND APACHE-lightgreen" alt="License" />
  <img src="https://img.shields.io/badge/Status-Development-orange" alt="Development" />
</p><p align="center">
  <img src="https://img.shields.io/badge/Rust-Core-black?logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/Kotlin-Android-7F52FF?logo=kotlin" alt="Kotlin" />
  <img src="https://img.shields.io/badge/Swift-iOS-F05138?logo=swift" alt="Swift" />
  <img src="https://img.shields.io/badge/ArkTS-HarmonyOS-blue" alt="ArkTS" />
</p><p align="center">
  <img src="https://img.shields.io/github/last-commit/ngocthaonguyenhi/Pluriaboard" alt="Last Commit" />
  <img src="https://img.shields.io/github/repo-size/ngocthaonguyenhi/Pluriaboard" alt="Repository Size" />
  <img src="https://img.shields.io/github/issues/ngocthaonguyenhi/Pluriaboard" alt="Issues" />
  <img src="https://img.shields.io/github/stars/ngocthaonguyenhi/Pluriaboard" alt="Stars" />
</p>

> **One Keyboard, Multiple Languages, Infinite Possibilities.**

**Pluriaboard** is a privacy-first, modular, cross-platform virtual keyboard (Input Method Editor) engineered around a shared `#![forbid(unsafe_code)]` Rust core with coarse-grained native bindings for **Android (Kotlin)**, **iOS (Swift)**, and **HarmonyOS (ArkTS / N-API)**.

It is designed to combine expressive visual customization with low-latency multilingual typing while respecting strict mobile memory and privacy boundaries.

---

## Architectural Pillars

1. **Sub-16ms Keystroke Budget & Single-Roundtrip FFI**
   - Every keystroke, focus transition, or event burst crosses the FFI boundary **once** via `PluriaboardSession::dispatch` or `PluriaboardSession::dispatch_batch`.
   - Touch key taps transmit a compact `u16` `LayoutKey` ID (zero per-keystroke string allocations on the inbound path) and return a single `FfiEngineEffect` bundling ordered `TextOp` mutations, an updated `UiStateSnapshot`, optional candidate deltas, audio/haptic hints, and host directives.
   - Keyboard layouts carry a monotonic `layout_revision` counter so native views never re-fetch or re-bind layout geometry on ordinary keystrokes or Shift transitions.

2. **Ultra-Low Memory Footprint (iOS ~50MB Jetsam Safe)**
   - Surrounding cursor context is bounded to a sliding extended-grapheme window (`GraphemeTextBuffer`) rather than mirroring full host documents.
   - Vietnamese vowel tables (144 precomposed NFC forms) and the categorized Unicode catalog live entirely in compile-time `.rodata` (`&'static` slices), adding zero startup heap allocations.
   - Release builds target `opt-level = "z"`, full LTO, `codegen-units = 1`, and symbol stripping.

3. **UAX #29 Extended Grapheme Cluster & NFC Correctness**
   - All cursor movement, backward/forward character and word deletion, and word recomposition operate strictly on **extended grapheme clusters** — never splitting ZWJ emoji sequences (`👨‍👩‍👧‍👦`), regional indicator flags (`🇻🇳`), skin-tone modifiers (`👩🏽‍🔬`), NFD combining marks (`e` + `◌̂` + `◌́`), or complex scripts (Arabic, Thai, Khmer, Devanagari).
   - Rust precomputes exact `(graphemes, utf16_units, utf8_bytes)` metrics on every `DeleteSurrounding` and cursor op:
     - **Android & HarmonyOS (`supports_composing_span = true`):** Uses native `setComposingText` and UTF-16 `deleteSurroundingText` inside a single batch edit.
     - **iOS (`supports_composing_span = false`):** Automatically computes minimal common-grapheme-prefix `deleteBackward()` + `insertText()` diffs in Rust so `UITextDocumentProxy` gets flicker-free composition with zero Swift string diffing.

4. **Privacy-First by Construction**
   - **Zero network access** in the Rust core.
   - **`PrivacyMode::Password`:** Structurally bypasses `InputMethod` modules (even future third-party plugins never observe password keystrokes), stores zero bytes in `TextBuffer`, and delegates deletion via `SendDeleteKey`.
   - **`PrivacyMode::Incognito`:** Automatically activated by OS flags such as Android `IME_FLAG_NO_PERSONALIZED_LEARNING`; keeps composition active while suppressing recents, history, and personalized learning.

5. **App-Store-Compliant Modularity**
   - All input methods implement a pure deterministic state-machine trait (`InputMethod`: `(LogicalKey, ImeViewContext) -> ImeDecision`) with no dynamic native code loading (`dlopen`), preparing cleanly for declarative layouts/themes and optional no-JIT sandboxed runtimes (`wasmi` / `Rhai`).

---

## System Architecture

```mermaid
flowchart TB
    subgraph Hosts["Native IME Hosts (apps/)"]
        Android["Android (Kotlin)<br/>InputMethodService + PluriaboardKeyboardView"]
        iOS["iOS (Swift / SwiftUI)<br/>UIInputViewController + KeyboardSurfaceView"]
        Harmony["HarmonyOS (ArkTS / ArkUI)<br/>InputMethodExtensionAbility + KeyboardPanel"]
    end

    subgraph Bridge["Coarse-Grained FFI Layer (interfaces/ffi)"]
        UniFFI["UniFFI Proc-Macro Scaffolding<br/>PluriaboardSession::dispatch / dispatch_batch"]
        CABI["C-ABI JSON + OHOS N-API Bridge<br/>pluriaboard_c_abi.h + pluriaboard_napi.cpp"]
    end

    subgraph Core["Shared Rust Workspace (core/ & modules/)"]
        KE["keyboard-engine<br/>PluriaboardEngine, 4-Layer Layout, Shift/AutoCap, Privacy Guard"]
        TE["text-engine<br/>GraphemeTextBuffer, NFC, Preedit Diffing, RecomposeWord"]
        UE["unicode-engine<br/>Static .rodata Catalog, Ranked Search, Favorites & Recents"]
        VI["ime-vietnamese & ime-hannom<br/>Telex, VNI & Sino-Nôm (漢喃)"]
        CJK["ime-chinese / ime-japanese / ime-korean<br/>Pinyin, Romaji-Kana-Kanji, Dubeolsik Hangul"]
    end

    Android -->|1 JNI call / key| UniFFI
    iOS -->|1 C-FFI call / key| UniFFI
    Harmony -->|1 N-API call / key| CABI
    CABI --> UniFFI
    UniFFI --> KE
    UniFFI --> UE
    KE --> TE
    KE --> VI
    KE --> CJK
    VI --> TE
    CJK --> TE
```

---

## Monorepo Structure

```text
pluriaboard/
├── Cargo.toml                       # Rust workspace (resolver = "2", clippy::pedantic, release LTO)
├── apps/
│   ├── android/                     # Android IME service, native keyboard view, UniFFI Kotlin bindings
│   ├── ios/                         # iOS Keyboard Extension, SwiftUI surface, UniFFI Swift bindings
│   └── harmonyos/                   # HarmonyOS InputMethodExtensionAbility, ArkUI panel, N-API C++ glue
├── core/
│   ├── text-engine/                 # Extended grapheme cluster ops, NFC, bounded buffer, Android/iOS diffs
│   ├── keyboard-engine/             # Central IME state machine, 4-layer QWERTY layout, InputMethod trait
│   └── unicode-engine/              # Categorized special-character picker, search index, favorites/recents
├── modules/
│   └── input-methods/
│       ├── vietnamese/              # Vietnamese Telex & VNI InputMethod implementations
│       ├── hannom/                  # Vietnamese Sino-Nôm (漢喃) Quốc ngữ Telex -> Ideograph IME
│       ├── chinese/                 # Chinese Mandarin Pinyin segmenter & multi-clause Hanzi IME
│       ├── japanese/                # Japanese Romaji -> Hiragana / Katakana / Kanji IME
│       └── korean/                  # Korean 2-Set (Dubeolsik) Hangul Jamo automaton IME
├── interfaces/
│   └── ffi/                         # UniFFI exports + C-ABI JSON entrypoint + uniffi-bindgen CLI
└── scripts/
    └── generate-bindings.sh         # One-command regeneration for Kotlin, Swift, and HarmonyOS headers
```

---

## Implemented Capabilities

### 1. Multilingual Input Methods (`7 Built-In Modules`)
All seven input methods plug cleanly into `KeyboardEngine`'s `InputMethod` trait and can be hot-switched via `SwitchInputMethod` or cycled via the `🌐` globe key (`core.direct` → `vi.telex` → `vi.vni` → `vi.hannom` → `zh.pinyin` → `ja.romaji` → `ko.hangul`):

| Module ID | Language / Script | Highlights |
| --- | --- | --- |
| `core.direct` | **English (US QWERTY)** | Zero-allocation direct pass-through, 4-layer layout, Shift/CapsLock, sentence auto-cap |
| `vi.telex` | **Tiếng Việt (Telex)** | Modern & Traditional tones, `qu`/`gi` glides, `ươ` & `ưa`, `RecomposeWord`, English auto-restore |
| `vi.vni` | **Tiếng Việt (VNI)** | Numeric tone/shape modifiers (`0..9`), double-digit escape (`a11` → `a1`), standalone numbers |
| `vi.hannom` | **Hán-Nôm (`漢喃`)** | Telex Quốc ngữ preedit → Sino-Vietnamese (`越`, `南`) & astral Extension B Chữ Nôm (`𡨸`, `𠊛`, `𡗶`) |
| `zh.pinyin` | **中文 (拼音 / Pinyin)** | Greedy syllable segmentation (`ni'hao'shi'jie`), `v` → `ü` (`女`, `绿`), partial multi-clause commit |
| `ja.romaji` | **日本語 (ローマ字)** | Hepburn/Kunrei Romaji → Hiragana (`っ`, `きゃ/しゃ/ちゃ`, `ん`), Kanji & algorithmic Katakana candidates |
| `ko.hangul` | **한국어 (두벌식 / 2-Set)** | Pure Unicode Jamo automaton (`U+AC00..D7A3`), compound batchim (`ㄺ`, `ㅄ`), Jongseong syllable split (`한`+`ㅏ`→`하나`), sub-Jamo backspace |

- **Vietnamese Linguistic Accuracy (`pluriaboard-ime-vietnamese`):**
  - **Orthography Styles:** Toggleable **Modern** (`hoà`, `khoẻ`, `thuý`) and **Traditional** (`hòa`, `khỏe`, `thúy`) tone placement, with automatic retroactive tone shifting when codas are added or removed (`hòa` + `n` → `hoàn`, `hoàn` + `⌫` → `hòa`).
  - **Special Onsets & Compounds:** Proper `qu-` and `gi-` glide handling (`quá`, `quốc`, `quý`, `giá`, `giường`, `gì`), compound `ươ` in any key order (`truongwf` / `truwongf` → `trường`, `ruouwj` → `rượu`, `dduocwj` / `duocwdj` / `duoc795` → `được`), and `ua` + `w` → `ưa` (`muaw` → `mưa`, `cuawr` → `cửa`, `giuawx` → `giữa`) while preserving `quanw` → `quăn` and `hoanw` → `hoăn`.
  - **Grapheme-Safe `RecomposeWord`:** Backspacing into or continuing a committed Vietnamese word (in either NFC or NFD host encoding) pulls the word back into active composition and re-places tones without disturbing adjacent ZWJ emojis or combining clusters.
  - **Bilingual English Coexistence:** Supports double-key escapes (`tesst` → `test`, `boook` → `book`, `ddd` → `dd`, `ww` → `w`, `a11` → `a1`, `a66` → `a6`, `d99` → `d9`), `z`/`0` tone clearing, phonotactic auto-restoration for English words (`server`, `window`, `world`, `user`, `case`, `teams`, `coins`), and automatic pass-through in `Email`, `Uri`, `Number`, `Phone`, and `Password` fields.

| Effect | Telex | VNI | Examples |
| --- | --- | --- | --- |
| Circumflex (`â`, `ê`, `ô`) | `aa`, `ee`, `oo` | `6` | `tienges` / `tieng61` → `tiếng` |
| Breve (`ă`) | `aw` | `8` | `ngoanwf` / `ngoan82` → `ngoằn` |
| Horn (`ơ`, `ư`, `ươ`, `ưa`) | `ow`, `uw`, `w` | `7` | `truongwf` / `truong72` → `trường` |
| Stroked D (`đ` / `Đ`) | `dd` (or delayed `d`) | `9` | `dangds` / `d9ang1` → `đáng` |
| Tones (sắc, huyền, hỏi, ngã, nặng) | `s`, `f`, `r`, `x`, `j` | `1`, `2`, `3`, `4`, `5` | `ngoaif` / `ngoai2` → `ngoài` |
| Clear Tone | `z` | `0` | `tiengesz` / `tieng610` → `tiêng` |

### 2. Unicode & Special Character Picker (`pluriaboard-unicode-engine`)
- **8 Categories:** `Math` (`∑`, `∫`, `≠`, `∞`), `Currency` (`₫`, `$`, `€`, `£`, `¥`, `₿`), `Programming` (`=>`, `->`, `::`, `!=`), `Arrows` (`←`, `→`, `⇒`, `⇔`), `Superscript/Subscript` (`⁰..⁹`, `₀..₉`), `Combining Marks` (rendered with dotted circle `◌́`, inserted as raw combining codepoints), `Punctuation & Symbols`, and `Greek` (`α..Ω`).
- **Ranked Search:** Matches exact symbols, Unicode hex codepoints (`U+20AB` → `₫`), names, and keywords.
- **Favorites & Privacy-Gated Recents:** Pin/unpin favorites with import/export support; recents automatically skip recording in `Incognito` and `Password` modes.

### 3. Native Platform Shells (`apps/`)
- **Android (`apps/android/`):** `PluriaboardInputMethodService` (`beginBatchEdit`/`endBatchEdit`, UTF-16 `deleteSurroundingText`, async Binder selection echo filtering, `en_US` & `vi_VN` subtypes) + low-latency `PluriaboardKeyboardView`.
- **iOS (`apps/ios/`):** `KeyboardViewController` (`UIInputViewController` with differential preedit, async WebKit `textDidChange` echo guard, `RequestsOpenAccess = false`) + SwiftUI `KeyboardSurfaceView`.
- **HarmonyOS (`apps/harmonyos/`):** `PluriaboardService` (`InputMethodExtensionAbility` with atomic preview replacement) + ArkUI `KeyboardPanel` + N-API C++ module (`libpluriaboard_ohos.so`).

---

## Development & Verification

### Prerequisites
- **Rust:** `1.77+` (`rustup` stable toolchain with `clippy`)
- **C Compiler (optional):** `clang` or `gcc` to syntax-check C-ABI headers
- **Mobile Packaging (per target):** Android SDK/NDK (`compileSdk 35`), Xcode (`iOS 16+`), or HarmonyOS DevEco Studio

### Build, Test & Lint

```bash
# Run all unit tests across text-engine, keyboard-engine, unicode-engine, vietnamese IME, and FFI
cargo test --workspace

# Enforce zero warnings (unsafe_code = "forbid" in core/ & modules/, clippy::pedantic)
cargo clippy --workspace --all-targets -- -D warnings

# Build size-optimized FFI library (.so / .a)
cargo build -p pluriaboard-ffi --release
```

### Regenerate Cross-Platform Bindings

`uniffi-bindgen` is feature-gated behind `bindgen-cli` so production mobile binaries never link CLI dependencies:

```bash
./scripts/generate-bindings.sh
```

This updates:
- `apps/android/app/src/main/java/uniffi/pluriaboard_ffi/pluriaboard_ffi.kt`
- `apps/ios/PluriaboardKeyboard/Generated/{pluriaboard_ffi.swift,pluriaboard_ffiFFI.h,pluriaboard_ffiFFI.modulemap}`
- `apps/harmonyos/entry/src/main/cpp/include/pluriaboard_c_abi.h`

---

## Roadmap

- [x] **Phase 1 — Foundation:** Rust workspace, grapheme-safe `text-engine`, `keyboard-engine` (4-layer QWERTY, Shift/AutoCap, privacy guardrails), coarse-grained UniFFI & C-ABI bridges, and Android/iOS/HarmonyOS IME host prototypes.
- [x] **Phase 2 — Multilingual Core:** Pluggable `InputMethod` protocol, English (`core.direct`), Vietnamese (`vi.telex`, `vi.vni`), Vietnamese Sino-Nôm (`vi.hannom`), Chinese Pinyin (`zh.pinyin`), Japanese Romaji-Kana-Kanji (`ja.romaji`), Korean 2-Set Hangul (`ko.hangul`), and categorized Unicode/Special Character picker.
- [ ] **Phase 3 — Customization & Media:** Declarative JSON/TOML Theme Engine, custom layout parser, live preview UI, Emoji/Kaomoji picker, and personal dictionary.
- [ ] **Phase 4 — Intelligence & Services:** Full-scale memory-mapped (`mmap`) FST dictionaries (expanding built-in `.rodata` CJK & Hán-Nôm lexicons), autocorrect, context suggestion ranker, and opt-in Translation & Voice (STT/TTS) provider traits.
- [ ] **Phase 5 — Companion Apps & Cross-Platform Packaging:** Full Jetpack Compose, SwiftUI, and ArkUI companion configuration apps and multi-arch CI artifacts.
- [ ] **Phase 6 — Ecosystem:** Public Module SDK, no-JIT sandboxed IME runtime (`wasmi` / `Rhai`), developer docs, and community module registry.

---

## License

Dual-licensed under either of:

- **Apache License, Version 2.0** ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- **MIT License** ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in Pluriaboard by you, as defined in the Apache-2.0 license, shall be dual-licensed as above, without any additional terms or conditions.
