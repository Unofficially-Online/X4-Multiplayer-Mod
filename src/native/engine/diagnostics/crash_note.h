/* Crash note: one line in the gate's log when X4 crashes, and the shared file the gate's watches write to.
 * An unhandled exception in X4 ends the process without a word in the log; this leaves its last words.
 * Armed, X4's last-chance filter first writes a CRASH line: code, place, registers, call chain, tick, thread.
 * Then X4's own crash handling runs, so X4 ends as it would. Access violations get first-chance lines too.
 * Turn on: native_gate_crash_note, on in every session (the probe arms it with gate.crash_note).
 * Limits: first-chance lines have budgets (4 in X4, 4 outside it, 2 in the gate, 12 after a teardown).
 * History: docs/native/history/crash_note.md */

#ifndef X4MP_RUST_CRASH_NOTE /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Nothing here runs unless the process is already ending or an exception is being dispatched.
 * It uses no heap: each line is built in a static buffer. The note file is opened per write and appended to.
 * The vectored handler is called before any frame handler and handles nothing: the search goes on.
 * From a session world's teardown on, any first-chance exception is a line, with a budget of its own. */

/* Entry points (callers in core/gate.c unless named).
 *   crash_note_arm(note, log)       diagnostics/lua/crash_note_lua.h lua_crash_note: filter and handler
 *   crash_note_filter(info)         called by Windows: the last-chance filter, once
 *   crash_note_first_chance(info)   called by Windows: the vectored handler, before any frame handler
 *   crash_note_process_exit()       DllMain at process detach: the EXIT_NOTE line
 *   crash_note_write(text, n)       every module that writes to the note file: session/join/join.h and
 *                                   join_world.h dumps, diagnostics/watches/step_watch.h, session/leave.h,
 *                                   players/player_gone.h, the mass traffic teardown, core/gate.c's sinks
 *   crash_note_write_out()          determinism/physics/mass_traffic/quit.h, before it ends the process
 *   crash_note_teardown_seen()      diagnostics/watches/step_watch.h: has the session's world begun to go
 *   crash_note_quiet, crash_note_left, crash_note_armed   set or read by step_watch.h and session/leave.h */

/* Switches and status (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_crash_note   on: arm the note; native_gate_step_watch and the player-gone guard need it
 *   No stop reason: the process is ending. No status row: the lines go to the note file. */

/* ---- Paths, budgets and state ---- */

#include "diagnostics/crash_note/types.h"
static WCHAR crash_note_path[2][MAX_PATH]; /* the note file and the debug log (UI thread, at arm) */
static LPTOP_LEVEL_EXCEPTION_FILTER crash_note_previous; /* X4's filter, run after ours */
static volatile LONG crash_note_armed, crash_note_entered;
static char crash_note_line[2048], crash_note_first_line[2048];
static volatile LONG crash_note_first_count, crash_note_outside_count, crash_note_gate_count;
static PVOID crash_note_vectored;
/* The thread whose access violations its own __try handles: they write no line (the step watch's stack walk).
 * They would use up the outside budget kept for a real crash. 0: none. */
static volatile LONG crash_note_quiet;

/* ---- Teardown ---- */

static int mt_world_going(void);
/* Seen a session world's teardown (kept once seen); the first-chance lines after it. */
static volatile LONG crash_note_teardown, crash_note_after_count;
/* The gate stopped because X4 ends the game (session/leave.h): the teardown that follows is the session's. */
static volatile LONG crash_note_left;
static char crash_note_after_line[2048];
/* A debugger's notices (thread names, debug strings) and stack growth are no line after a teardown. */
static int crash_note_after_kind(DWORD code) {
    return code != 0x406D1388u && code != 0x40010006u && code != 0x4001000Au && code != EXCEPTION_GUARD_PAGE;
}
/* Only a teardown of a session's world counts (the gate active or just left, past its first tick),
 * not the start menu's at the session's own load. */
static int crash_note_teardown_seen(void) {
    if (InterlockedCompareExchange(&crash_note_teardown, 0, 0)) {
        return 1;
    }
    if ((!InterlockedCompareExchange((volatile LONG *)&stats.active, 0, 0) &&
         !InterlockedCompareExchange(&crash_note_left, 0, 0)) ||
        !stats.issued || !mt_world_going()) {
        return 0;
    }
    InterlockedExchange(&crash_note_teardown, 1);
    return 1;
}

/* ---- The line ---- */

/* Where an address is: an X4 RVA, module+offset, or @address. */
static void crash_note_where(uintptr_t at, char *out, size_t capacity) {
    uintptr_t base = (uintptr_t)image;
    HMODULE module = NULL;
    WCHAR name[MAX_PATH];
    if (base && at >= base && X4RB(base, at) < VPL_IMAGE_SPAN) {
        snprintf(out, capacity, "%llx", (unsigned long long)(X4RB(base, at)));
        return;
    }
    if (GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                                   GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                           (LPCWSTR)at, &module) &&
        module && GetModuleFileNameW(module, name, MAX_PATH)) {
        const WCHAR *leaf = name;
        for (const WCHAR *c = name; *c; c++) {
            if (*c == '\\' || *c == '/') {
                leaf = c + 1;
            }
        }
        snprintf(out, capacity, "%ls+%llx", leaf, (unsigned long long)(at - (uintptr_t)module));
        return;
    }
    snprintf(out, capacity, "@%llx", (unsigned long long)at);
}
/* What Windows says of the page at `at`: memory that was given back is "reserved" or "free". */
static const char *crash_note_memory(uintptr_t at) {
    MEMORY_BASIC_INFORMATION page;
    if (!VirtualQuery((LPCVOID)at, &page, sizeof(page))) {
        return "none";
    }
    return page.State == MEM_COMMIT ? "used" : page.State == MEM_RESERVE ? "reserved" : "free";
}
/* The line, without writing it (tests call this directly). */
static int crash_note_text_as(const char *label, const EXCEPTION_POINTERS *info, char *out, size_t capacity) {
    const EXCEPTION_RECORD *e = info->ExceptionRecord;
    const CONTEXT *c = info->ContextRecord;
    char where[96];
    DWORD thread = GetCurrentThreadId();
    crash_note_where((uintptr_t)e->ExceptionAddress, where, sizeof(where));
    status_row row = status_begin(out, capacity);
    status_word(&row, "[X4LAN]");
    status_word(&row, "NATIVE_GATE");
    status_word(&row, label);
    status_u64(&row, "tick", stats.issued);
    status_hex_digits(&row, "code", e->ExceptionCode, 8);
    status_text(&row, "at", where);
    status_u64(&row, "access", e->NumberParameters > 0 ? e->ExceptionInformation[0] : 0ull);
    status_hex_u64(&row, "data", e->NumberParameters > 1 ? e->ExceptionInformation[1] : 0ull);
    status_text(&row, "thread", thread == ui_thread ? "frame" : thread == main_thread ? "main" : "other");
    status_hex_u64(&row, "rax", c->Rax);
    status_hex_u64(&row, "rbx", c->Rbx);
    status_hex_u64(&row, "rcx", c->Rcx);
    status_hex_u64(&row, "rdx", c->Rdx);
    status_hex_u64(&row, "rsi", c->Rsi);
    status_hex_u64(&row, "rdi", c->Rdi);
    status_hex_u64(&row, "r8", c->R8);
    status_hex_u64(&row, "r9", c->R9);
    status_hex_u64(&row, "rsp", c->Rsp);
    status_hex_u64(&row, "rbp", c->Rbp);
    status_hex_u64(&row, "r10", c->R10);
    status_hex_u64(&row, "r11", c->R11);
    status_hex_u64(&row, "r12", c->R12);
    status_hex_u64(&row, "r13", c->R13);
    status_hex_u64(&row, "r14", c->R14);
    status_hex_u64(&row, "r15", c->R15);
    status_text(&row, "mem",
                e->NumberParameters > 1 ? crash_note_memory(e->ExceptionInformation[1]) : "-");
    status_text(&row, "pilot", pilot_stage);
    status_key(&row, "chain");
    CONTEXT walk = *c;
    /* each frame while a long one still fits (crash_note_where's text is under 96 bytes) */
    for (unsigned frame = 0; frame < CRASH_NOTE_CHAIN && status_has_room(&row, 100) && walk.Rip; frame++) {
        crash_note_where((uintptr_t)walk.Rip, where, sizeof(where));
        status_append_text(&row, frame ? ">" : "");
        status_append_text(&row, where);
        DWORD64 module = 0;
        PRUNTIME_FUNCTION fn = RtlLookupFunctionEntry(walk.Rip, &module, NULL);
        if (fn) {
            PVOID handler = NULL;
            DWORD64 frame_base = 0;
            RtlVirtualUnwind(UNW_FLAG_NHANDLER, module, walk.Rip, fn, &walk, &handler, &frame_base, NULL);
        } else {
            DWORD64 back = 0;
            if (!read_local((const void *)(uintptr_t)walk.Rsp, &back, 8)) {
                break;
            }
            walk.Rip = back;
            walk.Rsp += 8;
        }
    }
    if (status_has_room(&row, 2)) {
        status_append_text(&row, "\r\n");
    }
    return status_end(&row);
}
static int crash_note_text(const EXCEPTION_POINTERS *info, char *out, size_t capacity) {
    return crash_note_text_as("CRASH", info, out, capacity);
}

/* ---- The note file ---- */

/* Appends to the note file and the debug log; opened per call, so it works while the process ends. */
static void crash_note_write(const char *text, int length) {
    for (unsigned i = 0; i < 2; i++) {
        if (!crash_note_path[i][0]) {
            continue;
        }
        HANDLE file = CreateFileW(crash_note_path[i], FILE_APPEND_DATA,
                                  FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL, OPEN_ALWAYS,
                                  FILE_ATTRIBUTE_NORMAL, NULL);
        if (file == INVALID_HANDLE_VALUE) {
            continue;
        }
        DWORD done = 0;
        WriteFile(file, text, (DWORD)length, &done, NULL);
        FlushFileBuffers(file);
        CloseHandle(file);
    }
}
/* Before the process is ended from inside: the rows the Rust module has put aside. Here each is written at once. */
static void crash_note_write_out(void) {
}

/* ---- Last chance ---- */

/* One CRASH line, then the previous filter (X4's crash reporter). */
static LONG WINAPI crash_note_filter(EXCEPTION_POINTERS *info) {
    if (InterlockedCompareExchange(&crash_note_armed, 0, 0) && !InterlockedExchange(&crash_note_entered, 1)) {
        int n = crash_note_text(info, crash_note_line, sizeof(crash_note_line));
        if (n) {
            crash_note_write(crash_note_line, n);
        }
    }
    return crash_note_previous ? crash_note_previous(info) : EXCEPTION_CONTINUE_SEARCH;
}

/* ---- First chance ---- */

/* The vectored handler; nothing handled. After a teardown: any exception kind, CRASH_NOTE_AFTER lines.
 * Before: access violations only, with a budget per place: X4's image, outside it, the gate's module. */
static LONG WINAPI crash_note_first_chance(EXCEPTION_POINTERS *info) {
    const EXCEPTION_RECORD *e = info ? info->ExceptionRecord : NULL;
    uintptr_t base = (uintptr_t)image, at = e ? (uintptr_t)e->ExceptionAddress : 0;
    if (e && crash_note_guarded(e->ExceptionCode)) {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    if (e && crash_note_after_kind(e->ExceptionCode) && base &&
        InterlockedCompareExchange(&crash_note_armed, 0, 0) && crash_note_teardown_seen()) {
        const LONG quiet = InterlockedCompareExchange(&crash_note_quiet, 0, 0);
        if ((!quiet || (DWORD)quiet != GetCurrentThreadId()) &&
            (unsigned)InterlockedIncrement(&crash_note_after_count) <= CRASH_NOTE_AFTER) {
            const int n = crash_note_text_as("CRASH_FIRST_CHANCE_AFTER", info, crash_note_after_line,
                                             sizeof(crash_note_after_line));
            if (n) {
                crash_note_write(crash_note_after_line, n);
            }
        }
        return EXCEPTION_CONTINUE_SEARCH;
    }
    if (!e || e->ExceptionCode != EXCEPTION_ACCESS_VIOLATION ||
        !InterlockedCompareExchange(&crash_note_armed, 0, 0) || !base) {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    const LONG quiet = InterlockedCompareExchange(&crash_note_quiet, 0, 0);
    if (quiet && (DWORD)quiet == GetCurrentThreadId()) {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    const int inside = at >= base && X4RB(base, at) < VPL_IMAGE_SPAN;
    int own = 0;
    if (!inside) {
        HMODULE mine = NULL, theirs = NULL;
        const DWORD how =
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
        own = GetModuleHandleExW(how, (LPCWSTR)(uintptr_t)crash_note_first_chance, &mine) &&
              GetModuleHandleExW(how, (LPCWSTR)at, &theirs) && mine && mine == theirs;
    }
    if (own) {
        if ((unsigned)InterlockedIncrement(&crash_note_gate_count) > CRASH_NOTE_GATE) {
            return EXCEPTION_CONTINUE_SEARCH;
        }
    } else if ((unsigned)InterlockedIncrement(inside ? &crash_note_first_count : &crash_note_outside_count) >
               CRASH_NOTE_FIRST) {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    int n = crash_note_text_as(inside ? "CRASH_FIRST_CHANCE"
                               : own  ? "CRASH_FIRST_CHANCE_GATE"
                                      : "CRASH_FIRST_CHANCE_OUTSIDE",
                               info, crash_note_first_line, sizeof(crash_note_first_line));
    if (n) {
        crash_note_write(crash_note_first_line, n);
    }
    return EXCEPTION_CONTINUE_SEARCH;
}

/* ---- Exit ---- */

/* The process ending by ExitProcess (DllMain, core/gate.c): one EXIT_NOTE line with this thread's chain.
 * No EXIT_NOTE at an end means TerminateProcess or a fail-fast. */
static int crash_note_exit_text(char *out, size_t capacity) {
    CONTEXT c;
    RtlCaptureContext(&c);
    EXCEPTION_RECORD r;
    memset(&r, 0, sizeof(r));
    r.ExceptionAddress = (PVOID)(uintptr_t)c.Rip;
    EXCEPTION_POINTERS info = {&r, &c};
    LPTOP_LEVEL_EXCEPTION_FILTER now = SetUnhandledExceptionFilter(crash_note_filter);
    SetUnhandledExceptionFilter(now);
    DWORD code = 0;
    GetExitCodeProcess(GetCurrentProcess(), &code);
    char label[128];
    snprintf(label, sizeof(label), "EXIT_NOTE what=process_exit exit_code=%lu teardown=%d filter=%s",
             (unsigned long)code, crash_note_teardown_seen(),
             now == crash_note_filter            ? "gate"
             : now && now == crash_note_previous ? "x4"
             : now                               ? "other"
                                                 : "none");
    return crash_note_text_as(label, &info, out, capacity);
}
static void crash_note_process_exit(void) {
    if (!InterlockedCompareExchange(&crash_note_armed, 0, 0)) {
        return;
    }
    const int n = crash_note_exit_text(crash_note_line, sizeof(crash_note_line));
    if (n) {
        crash_note_write(crash_note_line, n);
    }
}

/* ---- Arm ---- */

/* gate.crash_note(note, log): the note file and (optional) the debug log, as UTF-8 paths.
 * Each arm (a UI reload) puts the gate's filter back if another took its place (a CRASH_FILTER line). */
static int crash_note_arm(const char *note, const char *log) {
    if (!note || !*note ||
        !MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, note, -1, crash_note_path[0], MAX_PATH)) {
        return 0;
    }
    crash_note_path[1][0] = 0;
    if (log && *log &&
        !MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, log, -1, crash_note_path[1], MAX_PATH)) {
        crash_note_path[1][0] = 0;
    }
    if (!gate_pin_module()) {
        return 0;
    }
    if (!InterlockedCompareExchange(&crash_note_armed, 1, 0)) {
        LPTOP_LEVEL_EXCEPTION_FILTER previous = SetUnhandledExceptionFilter(crash_note_filter);
        if (previous != crash_note_filter) {
            crash_note_previous = previous; /* a UI reload arms again: keep X4's */
        }
        if (!crash_note_vectored) {
            crash_note_vectored = AddVectoredExceptionHandler(1, crash_note_first_chance);
        }
    } else { /* a UI reload: the gate's filter back if another took its place, that one kept as the previous */
        LPTOP_LEVEL_EXCEPTION_FILTER previous = SetUnhandledExceptionFilter(crash_note_filter);
        if (previous != crash_note_filter) {
            char line[200];
            const int n =
                    snprintf(line, sizeof(line),
                             "[X4LAN] NATIVE_GATE CRASH_FILTER tick=%llu replaced_by=%s teardown=%d\r\n",
                             (unsigned long long)stats.issued,
                             previous == crash_note_previous ? "x4"
                             : previous                      ? "other"
                                                             : "none",
                             crash_note_teardown_seen());
            if (n > 0 && (size_t)n < sizeof(line)) {
                crash_note_write(line, n);
            }
            if (previous) {
                crash_note_previous = previous;
            }
        }
    }
    return 1;
}
/* Disarm during an in-place AGAIN unhook: stop further VEH/EXIT_NOTE lines from this spent DLL copy. */
static void crash_note_disarm(void) {
    const LONG was_armed = InterlockedExchange(&crash_note_armed, 0);
    PVOID vectored = crash_note_vectored;
    if (vectored) {
        crash_note_vectored = NULL;
        RemoveVectoredExceptionHandler(vectored);
    }
    if (was_armed) {
        LPTOP_LEVEL_EXCEPTION_FILTER now = SetUnhandledExceptionFilter(crash_note_previous);
        if (now != crash_note_filter) {
            SetUnhandledExceptionFilter(now);
        }
    }
}
#else
#include "diagnostics/crash_note/rust.h"
#endif
