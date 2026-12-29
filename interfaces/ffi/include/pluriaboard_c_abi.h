#ifndef PLURIABOARD_C_ABI_H
#define PLURIABOARD_C_ABI_H

#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

/**
 * Opaque handle to a PluriaboardSession instance.
 * Thread-safe internally via Rust Mutex; destroy with pluriaboard_session_free().
 */
typedef struct PluriaboardSessionHandle PluriaboardSessionHandle;

/** Create a new PluriaboardSession. Caller owns the returned handle. */
PluriaboardSessionHandle *pluriaboard_session_new(void);

/** Destroy a PluriaboardSession handle created by pluriaboard_session_new(). Safe on NULL. */
void pluriaboard_session_free(PluriaboardSessionHandle *handle);

/**
 * Dispatch a single FfiSessionEvent encoded as UTF-8 JSON (camelCase, tagged by "type").
 * Returns a newly allocated UTF-8 JSON string encoding FfiEngineEffect, or NULL on invalid input.
 * Caller MUST free non-NULL strings using pluriaboard_string_free().
 */
char *pluriaboard_session_dispatch_json(
    PluriaboardSessionHandle *handle,
    const char *event_json
);

/**
 * Dispatch a JSON array of FfiSessionEvent objects in one native call.
 * Returns a newly allocated UTF-8 JSON string encoding the coalesced FfiEngineEffect, or NULL.
 * Caller MUST free non-NULL strings using pluriaboard_string_free().
 */
char *pluriaboard_session_dispatch_batch_json(
    PluriaboardSessionHandle *handle,
    const char *events_json
);

/**
 * Fetch the active FfiKeyboardLayout as UTF-8 JSON.
 * Caller should cache and only re-fetch when uiState.layoutRevision changes.
 * Caller MUST free non-NULL strings using pluriaboard_string_free().
 */
char *pluriaboard_session_active_layout_json(PluriaboardSessionHandle *handle);

/**
 * Fetch the current FfiUiStateSnapshot as UTF-8 JSON.
 * Caller MUST free non-NULL strings using pluriaboard_string_free().
 */
char *pluriaboard_session_ui_state_json(PluriaboardSessionHandle *handle);

/** Free a string returned by any pluriaboard_session_*_json function. Safe on NULL. */
void pluriaboard_string_free(char *ptr);

#ifdef __cplusplus
}
#endif

#endif /* PLURIABOARD_C_ABI_H */
