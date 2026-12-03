/*
 * C ABI between the Pandore core and the macOS shell. Unstable 0.x ABI.
 *
 * Rules (docs/DECISIONS.md, "Rust to Swift bridge"):
 * - Callbacks run on core or addon threads, never on the main thread.
 * - Bytes passed to a callback are borrowed for the call only: copy them.
 * - No panic crosses the boundary: every function returns an error instead.
 * - pandore_free joins every core and addon thread: no callback runs after
 *   it returns.
 *
 * Messages are UTF-8 JSON: ShellMessage from the core, ShellInput to it, as
 * serde writes and reads them (externally tagged enums).
 */
#ifndef PANDORE_H
#define PANDORE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct PandoreHandle PandoreHandle;
/* A buffer owned by Rust that a callback fills with pandore_buf_set. */
typedef struct PandoreBuf PandoreBuf;
/* One HTTP response in progress. Owned by the shell once given to it: call
 * pandore_http_sink_free exactly once. */
typedef struct PandoreHttpSink PandoreHttpSink;
/* One addon store download in progress. Owned by the shell once given to it:
 * call pandore_fetch_sink_free exactly once. */
typedef struct PandoreFetchSink PandoreFetchSink;

enum {
    PANDORE_OK = 0,
    PANDORE_ERR_NULL = -1,
    PANDORE_ERR_INPUT = -2,
    PANDORE_ERR_PANIC = -3,
    PANDORE_ERR_START = -4,
};

/* Bits for metrics_sample. */
enum {
    PANDORE_METRIC_CPU = 1,
    PANDORE_METRIC_MEMORY = 2,
    PANDORE_METRIC_NETWORK = 4,
    PANDORE_METRIC_DISK = 8,
    PANDORE_METRIC_PROCESSES = 16, /* read with metrics_processes */
};

typedef struct {
    bool has_cpu;
    double cpu_load; /* 0 to 1, over every core */
    bool has_memory;
    uint64_t memory_used;
    uint64_t memory_total;
    bool has_network;
    uint64_t network_rx; /* bytes per second */
    uint64_t network_tx;
    bool has_disk;
    uint64_t disk_used;
    uint64_t disk_total;
} PandoreMetrics;

/*
 * Callbacks from the core. `deliver` is required. A null service callback
 * means the service is not provided: its capability is removed from the
 * provided set. Every callback may run on any core or addon thread, at the
 * same time as others, and must not wait for the main thread.
 */
typedef struct {
    void *ctx;
    void (*deliver)(void *ctx, const uint8_t *json, size_t len);
    /* clipboard.write. Returns false on failure. */
    bool (*clipboard_write)(void *ctx, const uint8_t *text, size_t len);
    /* storage.secret. get: 1 found (value written to out), 0 absent, -1 error.
     * delete: 1 deleted, 0 absent, -1 error. set: false on error. */
    int32_t (*secret_get)(void *ctx, const uint8_t *addon, size_t addon_len,
                          const uint8_t *key, size_t key_len, PandoreBuf *out);
    bool (*secret_set)(void *ctx, const uint8_t *addon, size_t addon_len,
                       const uint8_t *key, size_t key_len,
                       const uint8_t *value, size_t value_len);
    int32_t (*secret_delete)(void *ctx, const uint8_t *addon, size_t addon_len,
                             const uint8_t *key, size_t key_len);
    /* system.metrics. Fills what `kinds` asks for. Returns false on failure. */
    bool (*metrics_sample)(void *ctx, uint32_t kinds, PandoreMetrics *out);
    /* net.http. `request` is JSON {method, url, headers: [[name, value]], body},
     * already checked by the core. Returns at once; report through `sink`. */
    void (*http_start)(void *ctx, const uint8_t *request, size_t len, PandoreHttpSink *sink);
    /* Native tier. `request` is JSON {binary, package} (paths). Reads the
     * binary without running it and hashes every file of the package, then
     * writes JSON to `out`: {signature: "none"|"ad-hoc"|"valid"|"invalid",
     * team_id, identifier, hardened_runtime, app_sandbox,
     * download_quarantine, sha256, package_sha256 (lowercase hex)}: the
     * package hash covers each regular file's relative path and bytes, in
     * path order. Returns false on failure. Null: nothing is pinned. */
    bool (*inspect_binary)(void *ctx, const uint8_t *request, size_t len, PandoreBuf *out);
    /* Addon sources. GET `url` (UTF-8, https) and report the body as bytes
     * through `sink`. Unlike http_start, follows redirects, to https only.
     * Called only after a user action in the store. Returns at once. Null:
     * the store works from its cache only. */
    void (*fetch_start)(void *ctx, const uint8_t *url, size_t len, PandoreFetchSink *sink);
    /* system.metrics kind `processes`. Writes a JSON list to `out`, one
     * entry per process the shell can read: {name, cpu (share of the whole
     * processor since the previous call, 0 to 1), memory (bytes), icon
     * (optional, base64 PNG)}. The core
     * keeps the top few. Returns false on failure. Null: a request for
     * `processes` is a service error. */
    bool (*metrics_processes)(void *ctx, PandoreBuf *out);
} PandoreCallbacks;

/*
 * Starts the core. `config` is JSON: {data_dir, bundled_dir (or null),
 * user_locales: [..], os, arch, provided: [capability names]}. The callbacks
 * struct is copied; `ctx` must stay valid until pandore_free returns.
 * Returns null on failure (details on standard error).
 */
PandoreHandle *pandore_start(const uint8_t *config, size_t len, const PandoreCallbacks *callbacks);

/* Sends one ShellInput (JSON). Never blocks. */
int32_t pandore_send(PandoreHandle *handle, const uint8_t *input, size_t len);

/* Stops every addon and joins every thread. The handle is invalid after. */
void pandore_free(PandoreHandle *handle);

/* Copies bytes into a buffer the core gave a callback. */
void pandore_buf_set(PandoreBuf *buf, const uint8_t *bytes, size_t len);

/* HTTP progress, in order: head, any chunks, then end or error. Each returns
 * false once the request is closed (cancelled, over a limit, addon stopped):
 * the shell should cancel its task. `headers` is JSON [[name, value]]. */
bool pandore_http_head(PandoreHttpSink *sink, uint16_t status, const uint8_t *headers, size_t len);
bool pandore_http_chunk(PandoreHttpSink *sink, const uint8_t *data, size_t len);
void pandore_http_end(PandoreHttpSink *sink);
/* reason: 0 network, 1 timeout. */
void pandore_http_error(PandoreHttpSink *sink, int32_t reason);
bool pandore_http_is_closed(const PandoreHttpSink *sink);
void pandore_http_sink_free(PandoreHttpSink *sink);

/* Store download progress: any chunks, then end (with the final HTTP status)
 * or error. chunk returns false once the download is closed (over the size
 * cap): the shell should cancel its task. Freeing an unfinished sink counts
 * as a network error. */
bool pandore_fetch_chunk(PandoreFetchSink *sink, const uint8_t *data, size_t len);
void pandore_fetch_end(PandoreFetchSink *sink, uint16_t status);
void pandore_fetch_error(PandoreFetchSink *sink);
void pandore_fetch_sink_free(PandoreFetchSink *sink);

#endif
