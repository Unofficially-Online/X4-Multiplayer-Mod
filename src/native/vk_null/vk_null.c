/* vulkan-1.dll for a PC without a graphics card: a Vulkan that draws nothing. It lies beside the X4.exe of
 * a test copy, where Windows finds it before its own; no driver, no registry, no rights are needed. X4
 * records and hands over its pictures as ever, every batch is done at once, and nothing is drawn, copied
 * or computed. Settings: X4NULL_LOG_DIR (the journal's folder), X4NULL_FPS (most pictures a second, 120; 0:
 * no limit), X4NULL_MEMORY_MB (the card's size, 8192), X4NULL_LATE_MS (a test: X4's loaders hear so much
 * later that a batch is done); each also as X4MP_VK_NULL_... */
#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

#include "vulkan_abi.h"

#include "journal.h"

#include "state.h"

#include "device_facts.h"

static void journal_begin(void);

#include "sync.h"

#include "commands.h"

#include "memory.h"

#include "formats.h"

#include "names_only.h"

#include "window.h"

#include "device.h"

#define REPORT_EVERY 120 /* half seconds */

typedef void(VKCALL *function)(void);

VKAPI function VKCALL vkGetInstanceProcAddr(VkInstance instance, const char *name);
VKAPI function VKCALL vkGetDeviceProcAddr(VkDevice device, const char *name);

typedef struct {
    const char *name;
    function call;
} named_function;

static const named_function functions[] = {
#define EXPORTED(name) {"vk" #name, (function)vk##name},
#define BY_NAME(name) {"vk" #name, (function)vk##name},
#include "function_list.h"
#undef EXPORTED
#undef BY_NAME
        {"vkGetBufferMemoryRequirements2KHR", (function)vkGetBufferMemoryRequirements2},
};

static function find(const char *name) {
    for (size_t i = 0; i < sizeof(functions) / sizeof(functions[0]); ++i) {
        if (!strcmp(functions[i].name, name)) {
            return functions[i].call;
        }
    }
    InterlockedIncrement64(&vk.unknown_names);
    say("asked for a function we do not have: %s", name);
    return 0;
}

VKAPI function VKCALL vkGetInstanceProcAddr(VkInstance instance, const char *name) {
    USED(GetInstanceProcAddr);
    (void)instance;
    return find(name);
}

VKAPI function VKCALL vkGetDeviceProcAddr(VkDevice device, const char *name) {
    USED(GetDeviceProcAddr);
    (void)device;
    return find(name);
}

static void tell_first_uses(void) {
    for (int i = 0; i < F_ALL; ++i) {
        if (vk.used[i] && !vk.told[i]) {
            vk.told[i] = 1;
            say("first use of %s", functions[i].name);
        }
    }
}

/* Seconds of processor time this X4 has taken so far, all threads together. */
static double processor_seconds(void) {
    FILETIME born, gone, kernel, user;
    if (!GetProcessTimes(GetCurrentProcess(), &born, &gone, &kernel, &user)) {
        return 0;
    }
    ULARGE_INTEGER k = {{kernel.dwLowDateTime, kernel.dwHighDateTime}};
    ULARGE_INTEGER u = {{user.dwLowDateTime, user.dwHighDateTime}};
    return (double)(k.QuadPart + u.QuadPart) / 1e7;
}

static void tell_counts(void) {
    say("counts presents=%lld acquires=%lld submits=%lld batches=%lld command_buffers=%lld idle_waits=%lld",
        vk.presents, vk.acquires, vk.submits, vk.batches, vk.command_buffers, vk.idle_waits);
    say("counts fences=%lld fence_asks=%lld fence_waits=%lld images=%lld buffers=%lld pipelines=%lld "
        "unknown=%lld",
        vk.fences, vk.fence_asks, vk.fence_waits, vk.images, vk.buffers, vk.pipelines, vk.unknown_names);
    say("memory card_mb=%lld most=%lld (nothing behind it) shared_mb=%lld most=%lld rows_lost=%u",
        vk.heap_used[HEAP_CARD] >> 20, vk.heap_most[HEAP_CARD] >> 20, vk.heap_used[HEAP_SHARED] >> 20,
        vk.heap_most[HEAP_SHARED] >> 20, journal.lost);
    say("process processor_s=%.1f events_set=%lld", processor_seconds(), vk.events_set);
}

static DWORD WINAPI journal_thread(void *unused) {
    (void)unused;
    journal_open();
    for (unsigned turn = 1;; ++turn) {
        tell_first_uses();
        if (turn % REPORT_EVERY == 0) {
            tell_counts();
        }
        journal_flush();
        Sleep(500);
    }
    return 0;
}

static void journal_begin(void) {
    static volatile LONG begun;
    if (InterlockedExchange(&begun, 1)) {
        return;
    }
    say("stands: X4 draws into nothing (late %lld ms, at most %lld pictures a second, card of %lld MB)",
        vk.late * 1000 / journal.rate.QuadPart, vk.frame ? journal.rate.QuadPart / vk.frame : 0,
        vk.card_bytes >> 20);
    journal.thread = CreateThread(0, 0, journal_thread, 0, 0, 0);
}

static void read_settings(void) {
    int64_t fps = setting(L"FPS", 120);
    QueryPerformanceFrequency(&journal.rate);
    QueryPerformanceCounter(&journal.began);
    vk.late = ticks_of_ms(setting(L"LATE_MS", 0));
    vk.frame = fps > 0 ? journal.rate.QuadPart / fps : 0;
    vk.card_bytes = setting(L"MEMORY_MB", 8192) << 20;
}

BOOL WINAPI DllMain(HINSTANCE self, DWORD reason, void *ending) {
    if (reason == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(self);
        read_settings();
    } else if (reason == DLL_PROCESS_DETACH && ending) {
        journal.ending = 1;
        tell_first_uses();
        tell_counts();
        journal_flush();
    }
    return TRUE;
}
