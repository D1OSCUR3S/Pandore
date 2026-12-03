/*
 * C ABI for Pandore native addons (docs/specs/ADDON-ABI.md).
 * Unstable 0.x ABI, versioned by the host API (the Pandore version).
 *
 * A native addon is an executable that Pandore starts as a child process.
 * This library, libpandore_native_sdk.a, speaks the wire protocol on stdin
 * and stdout for it. The manifest sets binaries[].entry = "pandore-process-1".
 *
 * Rules:
 * - stdout belongs to the protocol: never write to it. Log with
 *   pandore_native_log or stderr.
 * - on_event runs on the thread that called pandore_native_run, one event at
 *   a time. Its bytes are borrowed for the call only: copy them.
 * - pandore_native_render, pandore_native_call and pandore_native_log may be
 *   called from any thread once pandore_native_run has started.
 * - No panic crosses this boundary: every function returns a code instead.
 * - Codes: 0 ok, -1 not found, -2 not declared or not granted, -3 not
 *   provided, -4 bad input, -5 storage error, -6 rate limited, -7 invalid
 *   argument, -8 needs a user action, -9 busy, -10 platform error, -11 the
 *   host is gone.
 *
 * Running as a separate process is not a sandbox: the addon runs with the
 * user's rights. Only calls through this library are checked by the host.
 */
#ifndef PANDORE_NATIVE_H
#define PANDORE_NATIVE_H

#include <stddef.h>
#include <stdint.h>

typedef struct {
    void *ctx;
    /* One event as JSON, the same shape as for WASM addons:
     * {"type":"start"}, {"type":"stop"}, {"type":"widget","node":..,"kind":..}. */
    void (*on_event)(void *ctx, const uint8_t *json, size_t len);
} PandoreNativeAddon;

/* Bytes owned by the library. Free with pandore_native_bytes_free. */
typedef struct {
    uint8_t *ptr;
    size_t len;
} PandoreNativeBytes;

/* Runs the protocol until a stop event or the end of input. */
int32_t pandore_native_run(const PandoreNativeAddon *addon);

/* Sends a whole widget tree as JSON. */
int32_t pandore_native_render(const uint8_t *json, size_t len);

/* One host call: name ("kv_get", "clipboard_write", "timer_set", ...) and a
 * JSON object of arguments. On 0, the JSON result is in *out (may be null). */
int32_t pandore_native_call(const char *name, const uint8_t *args, size_t len,
                            PandoreNativeBytes *out);

void pandore_native_bytes_free(PandoreNativeBytes bytes);

int32_t pandore_native_log(const uint8_t *text, size_t len);

#endif
