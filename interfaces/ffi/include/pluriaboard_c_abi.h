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

/** Fetch available built-in input methods (JSON array of FfiInputMethodInfo). */
char *pluriaboard_session_available_imes_json(PluriaboardSessionHandle *handle);

/** Fetch Unicode picker category tabs (JSON array of FfiUnicodeCategoryInfo). */
char *pluriaboard_session_unicode_categories_json(PluriaboardSessionHandle *handle);

/** Fetch Unicode items in a category (category_json is a JSON string like "\"currency\""). */
char *pluriaboard_session_unicode_category_entries_json(
    PluriaboardSessionHandle *handle,
    const char *category_json
);

/** Search Unicode symbols by symbol, U+XXXX codepoint, name, or keyword. */
char *pluriaboard_session_unicode_search_json(
    PluriaboardSessionHandle *handle,
    const char *query,
    unsigned int limit
);

/** Fetch pinned favorite Unicode symbols as UTF-8 JSON. */
char *pluriaboard_session_unicode_favorites_json(PluriaboardSessionHandle *handle);

/** Fetch privacy-aware recent Unicode symbols as UTF-8 JSON. */
char *pluriaboard_session_unicode_recents_json(PluriaboardSessionHandle *handle);

/** Toggle a favorite symbol. Returns 1 if now favorited, 0 otherwise. */
int pluriaboard_session_unicode_toggle_favorite(
    PluriaboardSessionHandle *handle,
    const char *symbol
);

/** Free a string returned by any pluriaboard_session_*_json function. Safe on NULL. */
void pluriaboard_string_free(char *ptr);

#ifdef __cplusplus
}
#endif

#endif /* PLURIABOARD_C_ABI_H */
