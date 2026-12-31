/* A video call opens as X4 opens it (native_gate_call_open; docs/native/history/call_open.md).
 * X4 shows noise until the caller's picture has been drawn once and the caller is loaded; then one event tells the scripts
 * and the screen. Loading differs per PC, so the gate gives that event to everybody at the same step, two seconds after the
 * beginning (determinism/attention/cutscene_ready.h). The scripts need that; the screen lost its noise too early by it: an
 * empty window for a second or more, then a head without its body. Here the screen's copy of the event waits, on each PC,
 * until X4's own test says yes there: the picture drawn once, and the caller loaded or the shot older than X4's two seconds.
 * Drawing only: the scripts' event, and all a step reads, stay as they are. */
#ifndef X4MP_CALL_OPEN_H
#define X4MP_CALL_OPEN_H
/* Entry points:
 *   copen_configure(on)          gate.call_open: before the start
 *   copen_arm()                  behind gate.cutscene_ready(), by gate.call_open said again there
 *   copen_restore()              with the left window's (presentation/render/minimize.h)
 *   copen_judge(...)             X4's two camera updates of a scene, in place of its test (0x10d7a40), on the frame thread
 *   copen_event(...)             X4's ready event at the screen's listener, on the same thread
 *   copen_status(out, capacity)  gate.call_open_status */
#define COPEN_TEST 0x10d7a49u /* X4's test (shot, scene, shown object) behind its check for a scene, to COPEN_TEST_END: the */
#define COPEN_TEST_END 0x10d7a7bu /* registers put away; then "already told?", which cutscene_ready.h made always yes; */
#define COPEN_TEST_REST 0x10d7a88u /* then the test itself */
#define COPEN_YES 0x10d7de3u /* the answer is yes: X4 tells everybody from here on (never run since cutscene_ready.h) */
#define COPEN_YES_NEXT 0x10d7deau
#define COPEN_LEAVE 0x10d7e7eu /* the registers back, and out */
#define COPEN_CALL_SHOT 0x10d83c4u /* the two calls of the test */
#define COPEN_CALL_ANIMATED 0x10e2c94u
#define COPEN_TEST_ENTRY 0x10d7a40u
#define COPEN_SLOT 0x2bcc8e8u /* the screen's listener (UI::XAnark::AnarkCutsceneReadyEventInterface), slot 211 */
#define COPEN_SLOT_IN_TABLE 0x698u
#define COPEN_HEAR 0xaf51a0u /* what stands in it: the event goes to the screen's Lua */
#define COPEN_SHOT_WAITS 0x60u /* a shot: X4's test wants the shown object's parts as well; the test clears it */
#define COPEN_SHOT_CLOCK 0xc8u /* a shot: seconds since its beginning */
#define COPEN_X4_LIMIT 2.0 /* so long X4's test waits for a caller who is not loaded */
#define COPEN_CALLS 16u
#define COPEN_LISTENERS 2u

typedef void (*copen_test_fn)(unsigned char *shot, unsigned char *scene, unsigned char *shown);
typedef void (*copen_hear_fn)(void *listener, void *source, uint32_t kind, const void *key, int id, uint64_t extra);
typedef struct {
    void *listener, *source;
    uint64_t name, extra; /* the listener's own number, never given twice */
    uint32_t kind;
} copen_kept;
typedef struct {
    int id, used, open; /* the scene's number; this PC's picture is there */
    unsigned kept;
    unsigned char *shot, waits; /* COPEN_SHOT_WAITS as the test would have it by now */
    uint64_t since, order;
    copen_kept events[COPEN_LISTENERS];
} copen_call;
typedef struct {
    int on, installed;
    copen_test_fn test;
    copen_hear_fn hear;
    volatile unsigned char *yes; /* set by X4's test at COPEN_YES */
    unsigned long thread;
    copen_call calls[COPEN_CALLS];
    uint64_t order, opened, held, given, by_time, lost, strange, longest_ms;
} copen_state;
static copen_state copen;
static unsigned char *copen_page;
static x4_patch_site copen_sites[4];
static const char *copen_why = "off";

static copen_call *copen_find(int id) {
    copen_call *oldest = &copen.calls[0];
    for (unsigned i = 0; i < COPEN_CALLS; i++) {
        copen_call *call = &copen.calls[i];
        if (call->used && call->id == id) {
            return call;
        }
        if (oldest->used && (!call->used || call->order < oldest->order)) {
            oldest = call;
        }
    }
    *oldest = (copen_call){.id = id, .used = 1, .order = ++copen.order};
    return oldest;
}
/* A listener kept over some frames may be gone (X4's screen was loaded anew): its class and its own number say so. */
static int copen_listens(const copen_kept *event) {
    unsigned char *table = NULL;
    uint64_t name = 0;
    return read_local(event->listener, &table, 8) && table == X4P(COPEN_SLOT) - COPEN_SLOT_IN_TABLE &&
           read_local((unsigned char *)event->listener + 8, &name, 8) && name == event->name;
}
static void copen_give(copen_call *call) {
    for (unsigned i = 0; i < call->kept; i++) {
        const copen_kept event = call->events[i];
        if (copen_listens(&event)) {
            ++copen.given;
            copen.hear(event.listener, event.source, event.kind, NULL, call->id, event.extra);
        } else {
            ++copen.lost;
        }
    }
    if (call->kept) {
        const uint64_t waited = GetTickCount64() - call->since;
        copen.longest_ms = waited > copen.longest_ms ? waited : copen.longest_ms;
    }
    call->kept = 0;
}
/* X4's own test, run for this PC's screen alone: what it writes into the shot is taken back, and its yes comes to us. */
static void copen_judge(unsigned char *shot, unsigned char *scene, unsigned char *shown) {
    if (!copen.installed || !shot || !scene || !shown) {
        return; /* as the test answers behind cutscene_ready.h: nothing */
    }
    int id;
    memcpy(&id, scene + CR_ID, 4);
    copen_call *call = copen_find(id);
    copen.thread = GetCurrentThreadId();
    if (call->open) {
        return;
    }
    const unsigned char waits = shot[COPEN_SHOT_WAITS];
    double clock;
    memcpy(&clock, shot + COPEN_SHOT_CLOCK, 8);
    if (call->shot != shot) {
        call->shot = shot;
        call->waits = waits;
    }
    shot[COPEN_SHOT_WAITS] = call->waits;
    *copen.yes = 0;
    copen.test(shot, scene, shown);
    call->waits = shot[COPEN_SHOT_WAITS];
    shot[COPEN_SHOT_WAITS] = waits;
    if (*copen.yes) {
        call->open = 1;
        ++copen.opened;
        copen.by_time += clock > COPEN_X4_LIMIT;
        copen_give(call);
    }
}
/* The ready event at the screen's listener. */
static void copen_event(void *listener, void *source, uint32_t kind, const void *key, int id, uint64_t extra) {
    if (copen.installed && copen.thread && copen.thread != GetCurrentThreadId()) {
        ++copen.strange; /* the table is the frame thread's alone */
    } else if (copen.installed) {
        copen_call *call = copen_find(id);
        if (!call->open && call->kept < COPEN_LISTENERS) {
            copen_kept *event = &call->events[call->kept];
            *event = (copen_kept){.listener = listener, .source = source, .extra = extra, .kind = kind};
            if (read_local((unsigned char *)listener + 8, &event->name, 8)) {
                call->since = call->kept++ ? call->since : GetTickCount64();
                ++copen.held;
                return;
            }
        }
    }
    copen.hear(listener, source, kind, key, id, extra);
}

/* ---- X4's code ---- */

static unsigned char *copen_called(uint32_t call) {
    int32_t away;
    memcpy(&away, X4P(call) + 1, 4);
    return X4P(call)[0] == 0xe8 ? X4P(call) + 5 + away : NULL;
}
static int copen_pins(void) {
    static const unsigned char put_away[] = {0x48, 0x8b, 0xc4, 0x48, 0x89, 0x58, 0x08, 0x4c, 0x89, 0x40, 0x18, 0x48, 0x89,
                                             0x50, 0x10, 0x55, 0x56, 0x57, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57,
                                             0x48, 0x8d, 0xa8, 0x78, 0xfb, 0xff, 0xff, 0x48, 0x81, 0xec, 0x50, 0x05, 0x00,
                                             0x00, 0x0f, 0x29, 0x70, 0xb8, 0x49, 0x8b, 0xd8, 0x4c, 0x8b, 0xe9};
    static const unsigned char hear[] = {0x48, 0x83, 0xec, 0x48, 0x8b, 0x44, 0x24, 0x70, 0x4c, 0x8d, 0x4c, 0x24, 0x50};
    unsigned char *listens = NULL;
    memcpy(&listens, X4P(COPEN_SLOT), 8);
    return sizeof(put_away) == COPEN_TEST_END - COPEN_TEST && X4P(COPEN_TEST_END) - X4P(COPEN_TEST) == sizeof(put_away) &&
           !memcmp(X4P(COPEN_TEST), put_away, sizeof(put_away)) &&
           !memcmp(X4P(COPEN_TEST_END), "\x80\xba\xee\x04\x00\x00\x00", 7) && /* cmp byte [rdx+0x4ee],0 */
           X4P(COPEN_TEST_REST) == X4P(COPEN_TEST_END) + 13 &&
           !memcmp(X4P(COPEN_TEST_REST), "\x48\x8b\x51\x18", 4) && /* rdx = the shot's camera */
           !memcmp(X4P(COPEN_YES) - 15, "\x66\x41\x0f\x2f\x85\xc8\x00\x00\x00\x0f\x83", 11) && /* its clock's limit */
           !memcmp(X4P(COPEN_YES), "\x4c\x8b\x35", 3) && X4P(COPEN_YES_NEXT) == X4P(COPEN_YES) + 7 &&
           !memcmp(X4P(COPEN_YES_NEXT), "\x65\x48\x8b\x04\x25\x58\x00\x00\x00", 9) &&
           !memcmp(X4P(COPEN_LEAVE) - 8, "\x41\xc6\x87\xee\x04\x00\x00\x01\x48\x8b\x9c\x24\x90\x05\x00\x00", 16) &&
           copen_called(COPEN_CALL_SHOT) == X4P(COPEN_TEST_ENTRY) &&
           copen_called(COPEN_CALL_ANIMATED) == X4P(COPEN_TEST_ENTRY) && listens == X4P(COPEN_HEAR) &&
           !memcmp(listens, hear, sizeof(hear));
}
static void copen_site(unsigned i, uint32_t at, uint8_t length, uint8_t memory) {
    copen_sites[i] = (x4_patch_site){.owner = "call_open", .at = at, .length = length, .write = X4_WRITE_BLOCKS,
                                     .memory = memory};
    memcpy(copen_sites[i].original, X4P(at), length);
    memcpy(copen_sites[i].ours, copen_sites[i].original, length);
    copen_sites[i].aimed = 1;
}
/* jmp [rip+0], and the place. */
static void copen_jump(unsigned char *at, const void *to) {
    memcpy(at, "\xff\x25\x00\x00\x00\x00", 6);
    memcpy(at + 6, &to, 8);
}
/* Two pages in reach of all three places in X4's code: the jumps to us and the test's beginning; the answer's byte. */
static unsigned char *copen_near(void) {
    const uintptr_t at = (uintptr_t)X4P(COPEN_TEST_ENTRY) & ~(uintptr_t)65535;
    for (uintptr_t away = 65536; away < 0x70000000; away += 65536) {
        for (int side = 0; side < 2; side++) {
            unsigned char *page = VirtualAlloc((void *)(side ? at + away : at - away), 8192, MEM_RESERVE | MEM_COMMIT,
                                               PAGE_READWRITE);
            if (!page) {
                continue;
            }
            DWORD old;
            copen_jump(page, (const void *)copen_judge);
            memcpy(page + 64, X4P(COPEN_TEST), COPEN_TEST_END - COPEN_TEST);
            copen_jump(page + 64 + COPEN_TEST_END - COPEN_TEST, X4P(COPEN_TEST_REST));
            if (x4_patch_reaches(&copen_sites[0], page) && x4_patch_reaches(&copen_sites[0], page + 8192) &&
                x4_patch_reaches(&copen_sites[1], page) && x4_patch_reaches(&copen_sites[2], page + 4096) &&
                VirtualProtect(page, 4096, PAGE_EXECUTE_READ, &old)) {
                FlushInstructionCache(GetCurrentProcess(), page, 4096);
                return page;
            }
            VirtualFree(page, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static int copen_configure(double on) {
    if (on != 0.0 && on != 1.0) {
        return 0;
    }
    if (copen.installed) {
        return copen.on == (int)on; /* X4's UI is loaded anew while the gate runs: the same again is right */
    }
    copen.on = (int)on;
    return 1;
}
static int copen_take_back(void) {
    int all = 1;
    for (unsigned i = 0; i < 4; i++) {
        all &= !copen_sites[i].installed || x4_patch_restore(&copen_sites[i]);
    }
    return all;
}
/* Never refuses the start: without it a call opens too early on the screen, and the row says why. */
static void copen_arm(void) {
    if (copen.installed || !copen.on) {
        return;
    }
    if (!cr_armed) {
        copen_why = "x4"; /* X4 itself tells scripts and screen, when this PC is ready */
        return;
    }
    if (!copen_pins()) {
        copen_why = "pins";
        return;
    }
    copen_site(0, COPEN_CALL_SHOT, 5, X4_MEMORY_CODE);
    copen_site(1, COPEN_CALL_ANIMATED, 5, X4_MEMORY_CODE);
    copen_site(2, COPEN_YES, 12, X4_MEMORY_CODE);
    copen_site(3, COPEN_SLOT, 8, X4_MEMORY_DATA);
    if (!copen_page && !(copen_page = copen_near())) {
        copen_why = "page";
        return;
    }
    copen = (copen_state){.on = 1, .yes = copen_page + 4096, .hear = (copen_hear_fn)X4P(COPEN_HEAR)};
    const void *const test = copen_page + 64, *const event = (const void *)copen_event;
    memcpy(&copen.test, &test, 8);
    for (unsigned i = 0; i < 2; i++) {
        const int32_t away = x4_patch_displacement(&copen_sites[i], copen_page);
        memcpy(copen_sites[i].ours + 1, &away, 4);
    }
    const int32_t yes = (int32_t)(copen_page + 4096 - X4P(COPEN_YES_NEXT)); /* mov byte [yes],1; jmp leave */
    const int32_t leave = (int32_t)(X4P(COPEN_LEAVE) - (X4P(COPEN_YES) + 12));
    memcpy(copen_sites[2].ours, "\xc6\x05\x00\x00\x00\x00\x01\xe9", 8);
    memcpy(copen_sites[2].ours + 2, &yes, 4);
    memcpy(copen_sites[2].ours + 8, &leave, 4);
    memcpy(copen_sites[3].ours, &event, 8);
    copen.installed = x4_patch_install(&copen_sites[2]) && x4_patch_install(&copen_sites[0]) &&
                      x4_patch_install(&copen_sites[1]) && x4_patch_install(&copen_sites[3]);
    copen_why = copen.installed ? "on" : "site";
    if (!copen.installed) {
        copen_take_back();
    }
}
/* X4's own bytes again; the pages stay for the next session of this X4 process. An event still kept is for a screen that ends
 * with the session. */
static void copen_restore(void) {
    if (!copen.installed) {
        return;
    }
    copen.installed = 0; /* a place somebody else changed stays: then the judge does nothing and the event goes on */
    copen_why = copen_take_back() ? "ended" : "foreign";
}
static int copen_status(char *out, size_t capacity) {
    unsigned waiting = 0;
    for (unsigned i = 0; i < COPEN_CALLS; i++) {
        waiting += copen.calls[i].kept != 0;
    }
    status_row row = status_begin(out, capacity);
    status_key(&row, "state");
    status_append_text(&row, copen_why);
    status_u64(&row, "opened", copen.opened);
    status_u64(&row, "held", copen.held);
    status_u64(&row, "given", copen.given);
    status_u64(&row, "waiting", waiting);
    status_u64(&row, "by_time", copen.by_time);
    status_u64(&row, "lost", copen.lost);
    status_u64(&row, "strange", copen.strange);
    status_u64(&row, "longest_ms", copen.longest_ms);
    return status_end(&row);
}
#endif
