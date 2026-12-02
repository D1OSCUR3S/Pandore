// Reads the system Now Playing for the Music addon (exception in
// docs/DECISIONS.md, 2026-11-29). MediaRemote is a private framework: it is
// looked up at run time, and nothing is linked against it. macOS answers this
// call only inside some Apple processes, so the addon loads this library into
// /usr/bin/perl, which then calls `pandore_now_playing`. It prints two lines,
// `title=` and `artist=`, then `playing=0|1`. Empty output: nothing playing.
// The work runs after the load, not in a constructor: under the loader lock
// MediaRemote answers one request only, and the cover comes in a later one.
// With PANDORE_NOW_PLAYING_COMMAND set (2 toggle, 4 next, 5 previous), it
// first sends that command to the player, then reads. With
// PANDORE_NOW_PLAYING_ARTWORK set to a file path, it writes the cover there
// (the file is removed first, so it is absent when there is no cover).
#include <CoreFoundation/CoreFoundation.h>
#include <dispatch/dispatch.h>
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

typedef void (*GetInfo)(dispatch_queue_t, void (^)(CFDictionaryRef));
typedef Boolean (*SendCommand)(int, CFDictionaryRef);

static void line(CFDictionaryRef d, const char *name, CFStringRef key) {
    CFTypeRef v = CFDictionaryGetValue(d, key);
    char buf[1024];
    if (v && CFGetTypeID(v) == CFStringGetTypeID() &&
        CFStringGetCString(v, buf, sizeof buf, kCFStringEncodingUTF8)) {
        // One line per field: line breaks inside a title are dropped.
        for (char *c = buf; *c; c++) if (*c == '\n' || *c == '\r') *c = ' ';
        printf("%s=%s\n", name, buf);
    }
}

/// One read; `d` is retained, or NULL.
static CFDictionaryRef info(GetInfo get) {
    __block CFDictionaryRef out = NULL;
    dispatch_semaphore_t done = dispatch_semaphore_create(0);
    get(dispatch_get_global_queue(0, 0), ^(CFDictionaryRef d) {
        if (d) out = CFRetain(d);
        dispatch_semaphore_signal(done);
    });
    dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 3 * NSEC_PER_SEC));
    return out;
}

static Boolean has_art(CFDictionaryRef d) {
    CFTypeRef art = CFDictionaryGetValue(d, CFSTR("kMRMediaRemoteNowPlayingInfoArtworkData"));
    return art && CFGetTypeID(art) == CFDataGetTypeID();
}

// Called by perl after the load (DynaLoader::dl_install_xsub); it ignores the
// XSUB arguments.
void pandore_now_playing(void) {
    void *h = dlopen("/System/Library/PrivateFrameworks/MediaRemote.framework/MediaRemote", RTLD_NOW);
    GetInfo get = h ? (GetInfo)dlsym(h, "MRMediaRemoteGetNowPlayingInfo") : NULL;
    if (!get) return;
    const char *command = getenv("PANDORE_NOW_PLAYING_COMMAND");
    SendCommand send = (SendCommand)dlsym(h, "MRMediaRemoteSendCommand");
    // Only the three commands the addon offers.
    if (command && send) {
        int c = atoi(command);
        if (c == 2 || c == 4 || c == 5) {
            send(c, NULL);
            usleep(300 * 1000); // let the player update before reading
        }
    }
    const char *path = getenv("PANDORE_NOW_PLAYING_ARTWORK");
    CFDictionaryRef d = info(get);
    // The first answer has the cover's type and size but not its bytes:
    // ask again a few times when a cover is announced.
    for (int i = 0; path && d && !has_art(d) && i < 4 &&
         CFDictionaryContainsKey(d, CFSTR("kMRMediaRemoteNowPlayingInfoArtworkMIMEType")); i++) {
        usleep(150 * 1000);
        CFDictionaryRef next = info(get);
        if (!next) break;
        CFRelease(d);
        d = next;
    }
    if (!d) return;
    line(d, "title", CFSTR("kMRMediaRemoteNowPlayingInfoTitle"));
    line(d, "artist", CFSTR("kMRMediaRemoteNowPlayingInfoArtist"));
    CFTypeRef rate = CFDictionaryGetValue(d, CFSTR("kMRMediaRemoteNowPlayingInfoPlaybackRate"));
    double r = 0;
    if (rate && CFGetTypeID(rate) == CFNumberGetTypeID()) CFNumberGetValue(rate, kCFNumberDoubleType, &r);
    printf("playing=%d\n", r > 0);
    if (path) {
        unlink(path);
        CFTypeRef art = CFDictionaryGetValue(d, CFSTR("kMRMediaRemoteNowPlayingInfoArtworkData"));
        FILE *f = has_art(d) ? fopen(path, "wb") : NULL;
        if (f) {
            fwrite(CFDataGetBytePtr(art), 1, (size_t)CFDataGetLength(art), f);
            fclose(f);
        }
    }
    fflush(stdout);
    CFRelease(d);
}

static void changed(CFNotificationCenterRef c, void *o, CFNotificationName n, const void *obj, CFDictionaryRef info) {
    (void)c; (void)o; (void)n; (void)obj; (void)info;
    // The addon reads again on each line; a closed pipe ends this process.
    if (printf("changed\n") < 0 || fflush(stdout) != 0) exit(0);
}

// Called by perl like `pandore_now_playing`, for the life of the addon: prints
// `changed` each time the system Now Playing changes (track, play state or
// player), so the addon reads only then instead of every few seconds. Exits
// when its input closes, that is when the addon is gone, and at once when the
// route is not there (the addon then keeps reading on a timer).
void pandore_now_playing_watch(void) {
    void *h = dlopen("/System/Library/PrivateFrameworks/MediaRemote.framework/MediaRemote", RTLD_NOW);
    void (*reg)(dispatch_queue_t) = h ? (void (*)(dispatch_queue_t))dlsym(h, "MRMediaRemoteRegisterForNowPlayingNotifications") : NULL;
    if (!reg) return;
    const char *names[] = {
        "kMRMediaRemoteNowPlayingInfoDidChangeNotification",
        "kMRMediaRemoteNowPlayingApplicationIsPlayingDidChangeNotification",
        "kMRMediaRemoteNowPlayingApplicationDidChangeNotification",
    };
    int observed = 0;
    for (size_t i = 0; i < sizeof names / sizeof *names; i++) {
        CFStringRef *name = (CFStringRef *)dlsym(h, names[i]);
        if (!name || !*name) continue;
        CFNotificationCenterAddObserver(CFNotificationCenterGetLocalCenter(), NULL, changed, *name, NULL,
                                        CFNotificationSuspensionBehaviorDeliverImmediately);
        observed++;
    }
    if (!observed) return;
    reg(dispatch_get_main_queue());
    printf("ready\n");
    fflush(stdout);
    // EOF on stdin: the addon closed its end or exited.
    dispatch_source_t in = dispatch_source_create(DISPATCH_SOURCE_TYPE_READ, STDIN_FILENO, 0, dispatch_get_main_queue());
    dispatch_source_set_event_handler(in, ^{
        char buf[64];
        if (read(STDIN_FILENO, buf, sizeof buf) <= 0) exit(0);
    });
    dispatch_resume(in);
    CFRunLoopRun();
}
