//! Coarse-grained C-ABI entrypoint for HarmonyOS N-API (`libpluriaboard_ohos.so`)
//! and any C/C++ host that does not consume UniFFI directly.
//!
//! Shares the exact same `PluriaboardSession` and `Ffi*` wire types as Kotlin and Swift.

use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::sync::Arc;

use crate::{FfiSessionEvent, FfiUnicodeCategory, PluriaboardSession};

/// Opaque C handle owning an `Arc<PluriaboardSession>`.
pub struct PluriaboardSessionHandle {
    session: Arc<PluriaboardSession>,
}

fn to_c_string(json: String) -> *mut c_char {
    CString::new(json).map_or(ptr::null_mut(), CString::into_raw)
}

unsafe fn read_utf8<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    CStr::from_ptr(ptr).to_str().ok()
}

/// Create a new `PluriaboardSession` handle. Must be freed with `pluriaboard_session_free`.
#[no_mangle]
pub extern "C" fn pluriaboard_session_new() -> *mut PluriaboardSessionHandle {
    catch_unwind(|| {
        let handle = PluriaboardSessionHandle {
            session: PluriaboardSession::new(),
        };
        Box::into_raw(Box::new(handle))
    })
    .unwrap_or(ptr::null_mut())
}

/// Destroy a handle allocated by `pluriaboard_session_new`. Safe to call with NULL.
///
/// # Safety
/// `handle` must either be null or a valid pointer previously returned by
/// `pluriaboard_session_new` and not yet freed.
#[no_mangle]
pub unsafe extern "C" fn pluriaboard_session_free(handle: *mut PluriaboardSessionHandle) {
    if !handle.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            drop(Box::from_raw(handle));
        }));
    }
}

/// Dispatch a single UTF-8 JSON `FfiSessionEvent` and return UTF-8 JSON `FfiEngineEffect`.
///
/// # Safety
/// `handle` must be a live handle from `pluriaboard_session_new` and `event_json` must be
/// a valid null-terminated UTF-8 C string.
#[no_mangle]
pub unsafe extern "C" fn pluriaboard_session_dispatch_json(
    handle: *mut PluriaboardSessionHandle,
    event_json: *const c_char,
) -> *mut c_char {
    if handle.is_null() {
        return ptr::null_mut();
    }
    catch_unwind(AssertUnwindSafe(|| {
        let session = &(*handle).session;
        let Some(raw) = read_utf8(event_json) else {
            return ptr::null_mut();
        };
        let Ok(event) = serde_json::from_str::<FfiSessionEvent>(raw) else {
            return ptr::null_mut();
        };
        let effect = session.dispatch(event);
        serde_json::to_string(&effect).map_or(ptr::null_mut(), to_c_string)
    }))
    .unwrap_or(ptr::null_mut())
}

/// Dispatch a UTF-8 JSON array of `FfiSessionEvent`s in one native crossing.
///
/// # Safety
/// `handle` must be a live handle from `pluriaboard_session_new` and `events_json` must be
/// a valid null-terminated UTF-8 C string.
#[no_mangle]
pub unsafe extern "C" fn pluriaboard_session_dispatch_batch_json(
    handle: *mut PluriaboardSessionHandle,
    events_json: *const c_char,
) -> *mut c_char {
    if handle.is_null() {
        return ptr::null_mut();
    }
    catch_unwind(AssertUnwindSafe(|| {
        let session = &(*handle).session;
        let Some(raw) = read_utf8(events_json) else {
            return ptr::null_mut();
        };
        let Ok(events) = serde_json::from_str::<Vec<FfiSessionEvent>>(raw) else {
            return ptr::null_mut();
        };
        let effect = session.dispatch_batch(events);
        serde_json::to_string(&effect).map_or(ptr::null_mut(), to_c_string)
    }))
    .unwrap_or(ptr::null_mut())
}

/// Serialize the active `FfiKeyboardLayout` to UTF-8 JSON.
///
/// # Safety
/// `handle` must be a live handle from `pluriaboard_session_new`.
#[no_mangle]
pub unsafe extern "C" fn pluriaboard_session_active_layout_json(
    handle: *mut PluriaboardSessionHandle,
) -> *mut c_char {
    if handle.is_null() {
        return ptr::null_mut();
    }
    catch_unwind(AssertUnwindSafe(|| {
        let layout = (*handle).session.active_layout();
        serde_json::to_string(&layout).map_or(ptr::null_mut(), to_c_string)
    }))
    .unwrap_or(ptr::null_mut())
}

/// Serialize the current `FfiUiStateSnapshot` to UTF-8 JSON.
///
/// # Safety
/// `handle` must be a live handle from `pluriaboard_session_new`.
#[no_mangle]
pub unsafe extern "C" fn pluriaboard_session_ui_state_json(
    handle: *mut PluriaboardSessionHandle,
) -> *mut c_char {
    if handle.is_null() {
        return ptr::null_mut();
    }
    catch_unwind(AssertUnwindSafe(|| {
        let state = (*handle).session.ui_state();
        serde_json::to_string(&state).map_or(ptr::null_mut(), to_c_string)
    }))
    .unwrap_or(ptr::null_mut())
}

/// Serialize all built-in `FfiInputMethodInfo` entries to UTF-8 JSON.
///
/// # Safety
/// `handle` must be a live handle from `pluriaboard_session_new`.
#[no_mangle]
pub unsafe extern "C" fn pluriaboard_session_available_imes_json(
    handle: *mut PluriaboardSessionHandle,
) -> *mut c_char {
    if handle.is_null() {
        return ptr::null_mut();
    }
    catch_unwind(AssertUnwindSafe(|| {
        let imes = (*handle).session.available_input_methods();
        serde_json::to_string(&imes).map_or(ptr::null_mut(), to_c_string)
    }))
    .unwrap_or(ptr::null_mut())
}

/// Serialize all `FfiUnicodeCategoryInfo` tabs to UTF-8 JSON.
///
/// # Safety
/// `handle` must be a live handle from `pluriaboard_session_new`.
#[no_mangle]
pub unsafe extern "C" fn pluriaboard_session_unicode_categories_json(
    handle: *mut PluriaboardSessionHandle,
) -> *mut c_char {
    if handle.is_null() {
        return ptr::null_mut();
    }
    catch_unwind(AssertUnwindSafe(|| {
        let cats = (*handle).session.unicode_categories();
        serde_json::to_string(&cats).map_or(ptr::null_mut(), to_c_string)
    }))
    .unwrap_or(ptr::null_mut())
}

/// Serialize `FfiUnicodeItem` entries for a JSON-quoted `FfiUnicodeCategory` (e.g. `"currency"`).
///
/// # Safety
/// `handle` must be a live handle and `category_json` a valid UTF-8 C string.
#[no_mangle]
pub unsafe extern "C" fn pluriaboard_session_unicode_category_entries_json(
    handle: *mut PluriaboardSessionHandle,
    category_json: *const c_char,
) -> *mut c_char {
    if handle.is_null() {
        return ptr::null_mut();
    }
    catch_unwind(AssertUnwindSafe(|| {
        let Some(raw) = read_utf8(category_json) else {
            return ptr::null_mut();
        };
        let Ok(category) = serde_json::from_str::<FfiUnicodeCategory>(raw) else {
            return ptr::null_mut();
        };
        let items = (*handle).session.unicode_entries_by_category(category);
        serde_json::to_string(&items).map_or(ptr::null_mut(), to_c_string)
    }))
    .unwrap_or(ptr::null_mut())
}

/// Search Unicode special characters and return a JSON array of `FfiUnicodeItem`.
///
/// # Safety
/// `handle` must be a live handle and `query` a valid UTF-8 C string.
#[no_mangle]
pub unsafe extern "C" fn pluriaboard_session_unicode_search_json(
    handle: *mut PluriaboardSessionHandle,
    query: *const c_char,
    limit: u32,
) -> *mut c_char {
    if handle.is_null() {
        return ptr::null_mut();
    }
    catch_unwind(AssertUnwindSafe(|| {
        let Some(q) = read_utf8(query) else {
            return ptr::null_mut();
        };
        let items = (*handle).session.unicode_search(q.to_owned(), limit);
        serde_json::to_string(&items).map_or(ptr::null_mut(), to_c_string)
    }))
    .unwrap_or(ptr::null_mut())
}

/// Serialize favorite `FfiUnicodeItem`s to UTF-8 JSON.
///
/// # Safety
/// `handle` must be a live handle from `pluriaboard_session_new`.
#[no_mangle]
pub unsafe extern "C" fn pluriaboard_session_unicode_favorites_json(
    handle: *mut PluriaboardSessionHandle,
) -> *mut c_char {
    if handle.is_null() {
        return ptr::null_mut();
    }
    catch_unwind(AssertUnwindSafe(|| {
        let items = (*handle).session.unicode_favorites();
        serde_json::to_string(&items).map_or(ptr::null_mut(), to_c_string)
    }))
    .unwrap_or(ptr::null_mut())
}

/// Serialize recent `FfiUnicodeItem`s to UTF-8 JSON.
///
/// # Safety
/// `handle` must be a live handle from `pluriaboard_session_new`.
#[no_mangle]
pub unsafe extern "C" fn pluriaboard_session_unicode_recents_json(
    handle: *mut PluriaboardSessionHandle,
) -> *mut c_char {
    if handle.is_null() {
        return ptr::null_mut();
    }
    catch_unwind(AssertUnwindSafe(|| {
        let items = (*handle).session.unicode_recents();
        serde_json::to_string(&items).map_or(ptr::null_mut(), to_c_string)
    }))
    .unwrap_or(ptr::null_mut())
}

/// Toggle favorite state for `symbol`. Returns `1` if now favorited, `0` otherwise.
///
/// # Safety
/// `handle` must be a live handle and `symbol` a valid UTF-8 C string.
#[no_mangle]
pub unsafe extern "C" fn pluriaboard_session_unicode_toggle_favorite(
    handle: *mut PluriaboardSessionHandle,
    symbol: *const c_char,
) -> i32 {
    if handle.is_null() {
        return 0;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let Some(sym) = read_utf8(symbol) else {
            return 0;
        };
        i32::from((*handle).session.unicode_toggle_favorite(sym.to_owned()))
    }))
    .unwrap_or(0)
}

/// Free a UTF-8 C string previously returned by `pluriaboard_session_*_json`. Safe on NULL.
///
/// # Safety
/// `ptr` must either be null or a pointer returned by one of the `pluriaboard_session_*_json`
/// functions and not yet freed.
#[no_mangle]
pub unsafe extern "C" fn pluriaboard_string_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        let _ = catch_unwind(AssertUnwindSafe(|| {
            drop(CString::from_raw(ptr));
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FfiEngineEffect, FfiKeyboardLayout, FfiTextOp};

    #[test]
    fn c_abi_roundtrip_layout_and_zwj_backspace() {
        unsafe {
            let handle = pluriaboard_session_new();
            assert!(!handle.is_null());

            let layout_ptr = pluriaboard_session_active_layout_json(handle);
            assert!(!layout_ptr.is_null());
            let layout_json = CStr::from_ptr(layout_ptr).to_str().unwrap().to_owned();
            pluriaboard_string_free(layout_ptr);

            let layout: FfiKeyboardLayout = serde_json::from_str(&layout_json).unwrap();
            assert_eq!(layout.id, "core.qwerty.en");
            assert_eq!(layout.layers.len(), 4);

            let batch_payload = CString::new(
                r#"[
                    {
                        "type": "focusIn",
                        "context": {
                            "fieldType": "text",
                            "enterAction": "newline",
                            "autoCapitalize": "sentences",
                            "privacy": "standard",
                            "hostCaps": {
                                "supportsComposingSpan": true,
                                "maxSurroundingGraphemes": 256
                            }
                        },
                        "surrounding": {
                            "beforeCursor": "Hi 👨‍👩‍👧‍👦",
                            "selected": "",
                            "afterCursor": ""
                        }
                    },
                    {
                        "type": "keyPress",
                        "action": { "type": "backspace" },
                        "isRepeat": false
                    }
                ]"#,
            )
            .unwrap();

            let eff_ptr = pluriaboard_session_dispatch_batch_json(handle, batch_payload.as_ptr());
            assert!(!eff_ptr.is_null());
            let eff_json = CStr::from_ptr(eff_ptr).to_str().unwrap().to_owned();
            pluriaboard_string_free(eff_ptr);

            let effect: FfiEngineEffect = serde_json::from_str(&eff_json).unwrap();
            assert_eq!(
                effect.text_ops,
                vec![FfiTextOp::DeleteSurrounding {
                    before_graphemes: 1,
                    before_utf16: 11,
                    after_graphemes: 0,
                    after_utf16: 0,
                }]
            );

            // Invalid JSON safely returns NULL rather than panicking across FFI.
            let bad = CString::new("{bad json").unwrap();
            assert!(pluriaboard_session_dispatch_json(handle, bad.as_ptr()).is_null());

            pluriaboard_session_free(handle);
        }
    }
}
