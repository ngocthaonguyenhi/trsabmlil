#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

cargo build -p pluriaboard-ffi --lib

LIB_PATH="target/debug/libpluriaboard_ffi.so"
if [[ ! -f "$LIB_PATH" && -f "target/debug/libpluriaboard_ffi.dylib" ]]; then
  LIB_PATH="target/debug/libpluriaboard_ffi.dylib"
fi

echo "Generating Kotlin bindings -> apps/android/app/src/main/java"
cargo run -p pluriaboard-ffi --features bindgen-cli --bin uniffi-bindgen -- \
  generate --library "$LIB_PATH" \
  --language kotlin \
  --out-dir apps/android/app/src/main/java

echo "Generating Swift bindings -> apps/ios/PluriaboardKeyboard/Generated"
cargo run -p pluriaboard-ffi --features bindgen-cli --bin uniffi-bindgen -- \
  generate --library "$LIB_PATH" \
  --language swift \
  --out-dir apps/ios/PluriaboardKeyboard/Generated

echo "Copying HarmonyOS C-ABI header -> apps/harmonyos/entry/src/main/cpp/include"
mkdir -p apps/harmonyos/entry/src/main/cpp/include
cp interfaces/ffi/include/pluriaboard_c_abi.h apps/harmonyos/entry/src/main/cpp/include/pluriaboard_c_abi.h

echo "All three platform bindings updated."
