/* C ABI of the first spike host. Hand-written, matches host/src/ffi.rs. */
#ifndef PANDORE_HOST_H
#define PANDORE_HOST_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct PandoreHost PandoreHost;

/* kind values passed to the callback */
#define PANDORE_KIND_TREE 0  /* bytes: resolved widget tree, JSON */
#define PANDORE_KIND_ERROR 1 /* bytes: host string key, UTF-8 */

/* Return codes of pandore_host_send_event */
#define PANDORE_OK 0
#define PANDORE_ERR_NULL 1
#define PANDORE_ERR_UTF8 2
#define PANDORE_ERR_PANIC 3

/* Runs on the host worker thread, never on the main thread. bytes are valid
   only during the call: copy them before returning. */
typedef void (*pandore_callback)(void *context, int32_t kind,
                                 const uint8_t *bytes, size_t len);

/* Starts the host and loads the package on the worker thread. Returns NULL on
   a bad argument. Load errors arrive through the callback. context is passed
   back to the callback and must stay valid until pandore_host_free returns. */
PandoreHost *pandore_host_new(const char *package_path, const char *locale,
                              pandore_callback callback, void *context);

/* Queues an event and returns at once. node is a widget id, kind an event
   name such as "press". */
int32_t pandore_host_send_event(const PandoreHost *host, const char *node,
                                const char *kind);

/* Stops the worker and waits for it. No callback runs after it returns. */
void pandore_host_free(PandoreHost *host);

#ifdef __cplusplus
}
#endif

#endif
