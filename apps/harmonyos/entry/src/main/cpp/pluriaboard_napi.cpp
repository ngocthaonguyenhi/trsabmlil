#include <napi/native_api.h>
#include <string>

#include "pluriaboard_c_abi.h"

namespace {

void SessionFinalize(napi_env /*env*/, void *data, void * /*hint*/) {
    auto *handle = static_cast<PluriaboardSessionHandle *>(data);
    pluriaboard_session_free(handle);
}

PluriaboardSessionHandle *UnwrapSession(napi_env env, napi_value value) {
    void *data = nullptr;
    if (napi_get_value_external(env, value, &data) != napi_ok) {
        return nullptr;
    }
    return static_cast<PluriaboardSessionHandle *>(data);
}

bool ReadUtf8String(napi_env env, napi_value value, std::string &out) {
    size_t len = 0;
    if (napi_get_value_string_utf8(env, value, nullptr, 0, &len) != napi_ok) {
        return false;
    }
    out.resize(len);
    size_t written = 0;
    if (napi_get_value_string_utf8(env, value, out.data(), len + 1, &written) != napi_ok) {
        return false;
    }
    out.resize(written);
    return true;
}

napi_value ReturnOwnedJson(napi_env env, char *raw) {
    if (raw == nullptr) {
        napi_value null_val = nullptr;
        napi_get_null(env, &null_val);
        return null_val;
    }
    napi_value result = nullptr;
    napi_create_string_utf8(env, raw, NAPI_AUTO_LENGTH, &result);
    pluriaboard_string_free(raw);
    return result;
}

napi_value CreateSession(napi_env env, napi_callback_info /*info*/) {
    PluriaboardSessionHandle *handle = pluriaboard_session_new();
    if (handle == nullptr) {
        napi_throw_error(env, "ERR_SESSION_INIT", "Failed to create PluriaboardSession");
        return nullptr;
    }
    napi_value ext = nullptr;
    napi_create_external(env, handle, SessionFinalize, nullptr, &ext);
    return ext;
}

napi_value DispatchJson(napi_env env, napi_callback_info info) {
    size_t argc = 2;
    napi_value args[2] = {nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    if (argc < 2) {
        napi_throw_type_error(env, "ERR_ARGS", "dispatchJson(session, eventJson) requires 2 args");
        return nullptr;
    }
    auto *handle = UnwrapSession(env, args[0]);
    std::string payload;
    if (handle == nullptr || !ReadUtf8String(env, args[1], payload)) {
        napi_throw_type_error(env, "ERR_ARGS", "Invalid session handle or JSON string");
        return nullptr;
    }
    return ReturnOwnedJson(env, pluriaboard_session_dispatch_json(handle, payload.c_str()));
}

napi_value DispatchBatchJson(napi_env env, napi_callback_info info) {
    size_t argc = 2;
    napi_value args[2] = {nullptr, nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    if (argc < 2) {
        napi_throw_type_error(
            env,
            "ERR_ARGS",
            "dispatchBatchJson(session, eventsJson) requires 2 args"
        );
        return nullptr;
    }
    auto *handle = UnwrapSession(env, args[0]);
    std::string payload;
    if (handle == nullptr || !ReadUtf8String(env, args[1], payload)) {
        napi_throw_type_error(env, "ERR_ARGS", "Invalid session handle or JSON array string");
        return nullptr;
    }
    return ReturnOwnedJson(env, pluriaboard_session_dispatch_batch_json(handle, payload.c_str()));
}

napi_value ActiveLayoutJson(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    if (argc < 1) {
        napi_throw_type_error(env, "ERR_ARGS", "activeLayoutJson(session) requires 1 arg");
        return nullptr;
    }
    auto *handle = UnwrapSession(env, args[0]);
    if (handle == nullptr) {
        napi_throw_type_error(env, "ERR_ARGS", "Invalid session handle");
        return nullptr;
    }
    return ReturnOwnedJson(env, pluriaboard_session_active_layout_json(handle));
}

napi_value UiStateJson(napi_env env, napi_callback_info info) {
    size_t argc = 1;
    napi_value args[1] = {nullptr};
    napi_get_cb_info(env, info, &argc, args, nullptr, nullptr);
    if (argc < 1) {
        napi_throw_type_error(env, "ERR_ARGS", "uiStateJson(session) requires 1 arg");
        return nullptr;
    }
    auto *handle = UnwrapSession(env, args[0]);
    if (handle == nullptr) {
        napi_throw_type_error(env, "ERR_ARGS", "Invalid session handle");
        return nullptr;
    }
    return ReturnOwnedJson(env, pluriaboard_session_ui_state_json(handle));
}

}  // namespace

EXTERN_C_START
static napi_value Init(napi_env env, napi_value exports) {
    napi_property_descriptor desc[] = {
        {"createSession", nullptr, CreateSession, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"dispatchJson", nullptr, DispatchJson, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"dispatchBatchJson", nullptr, DispatchBatchJson, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"activeLayoutJson", nullptr, ActiveLayoutJson, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"uiStateJson", nullptr, UiStateJson, nullptr, nullptr, nullptr, napi_default, nullptr},
    };
    napi_define_properties(env, exports, sizeof(desc) / sizeof(desc[0]), desc);
    return exports;
}
EXTERN_C_END

static napi_module pluriaboardModule = {
    .nm_version = 1,
    .nm_flags = 0,
    .nm_filename = nullptr,
    .nm_register_func = Init,
    .nm_modname = "pluriaboard_ohos",
    .nm_priv = nullptr,
    .reserved = {0},
};

extern "C" __attribute__((constructor)) void RegisterPluriaboardOhosModule(void) {
    napi_module_register(&pluriaboardModule);
}
