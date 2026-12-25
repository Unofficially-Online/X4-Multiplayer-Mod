/* Pilot foot doors, part kept in C in both builds: a door that X4 finds nobody at is asked once more, for the
 * walking slots.
 * X4's trigger pass (0x73a0f0) gives its presence test only the entities in the lists of the room's navigation
 * context, the ship or the module. A slot's walking player is in none of them, so the wrapper of that test
 * (pfdoor_present) was reached only while someone else was in the list: on a dock without people the door
 * stayed shut for players 2..N, and one they had opened was shut again as the last other entity left (a player
 * in a transporter booth was asked about in 149 of 4,100 steps and could not get out). X4 comes to one place
 * when none of its lists held anybody: there the test is run once more with no entity. A yes goes on where
 * X4's own yes goes on; a no runs the moved instruction and goes on as before. A locked trigger never comes to
 * that place. Every PC runs the pass alike, so all ask alike.
 * No stop reason: when the place or the page is not as studied, the doors stay as they were.
 * Status: door_nobody=installed/asks/doors held for a walker, in the why row (c_kept_why.h). */

#define PFNOBODY_SITE 0x73a8eau /* nobody in X4's lists: mov rax,[rbp+0x90] (seven bytes) */
#define PFNOBODY_BACK 0x73a8f1u /* the instruction behind it: an open door is told to close */
#define PFNOBODY_YES 0x73a51eu  /* X4's own yes: a door at rest is told to open, an open one stays */
#define PFNOBODY_CODE 0x25u     /* the stub's code; its three addresses stand from +0x28 on */
#define PFNOBODY_DATA 0x28u
#define PFNOBODY_BYTES 0x40u
static const unsigned char pfnobody_head[7] = {0x48, 0x8b, 0x85, 0x90, 0, 0, 0};
static unsigned char *pfnobody_page; /* made once, at the first install (UI thread) */
static unsigned char pfnobody_patched[5];

/* Called by the stub in X4's pass (main thread): the wrapper's answer with no entity of X4's. */
static uint64_t pfnobody_ask(void *unused, void *nobody, void *component, void *trigger) {
    InterlockedIncrement64(&pfnobody_asks);
    const uint64_t yes = pfdoor_present(unused, nobody, component, trigger) & 0xffu;
    if (yes) {
        InterlockedIncrement64(&pfnobody_held);
    }
    return yes;
}
/* xor edx,edx; mov r8,rdi (the component); mov r9,rbx (its trigger); call [ask]; test al,al; jne yes;
 * mov rax,[rbp+0x90]; jmp [back]; yes: jmp [yes]. No stack of its own: X4 calls its test from the same frame,
 * 16-aligned and with the callee's 32 bytes below. No volatile register of X4's is live there. */
static void pfnobody_stub(unsigned char *p, void *ask, void *back, void *yes) {
    static const unsigned char code[PFNOBODY_CODE] = {
            0x31, 0xd2, 0x49, 0x89, 0xf8, 0x49, 0x89, 0xd9, 0xff, 0x15, 0x1a, 0,    0,
            0,    0x84, 0xc0, 0x75, 0x0d, 0x48, 0x8b, 0x85, 0x90, 0,    0,    0,    0xff,
            0x25, 0x11, 0,    0,    0,    0xff, 0x25, 0x13, 0,    0,    0};
    void *const data[3] = {ask, back, yes};
    memset(p, 0xcc, PFNOBODY_BYTES);
    memcpy(p, code, sizeof(code));
    memcpy(p + PFNOBODY_DATA, data, sizeof(data));
}
static int pfnobody_make(void) {
    DWORD old;
    if (pfnobody_page) {
        return 1;
    }
    unsigned char *const page = pslot_alloc_page();
    if (!page) {
        return 0;
    }
    pfnobody_stub(page, (void *)pfnobody_ask, X4P(PFNOBODY_BACK), X4P(PFNOBODY_YES));
    if (!VirtualProtect(page, PVIEW_PAGE, PAGE_EXECUTE_READ, &old) ||
        !unwind_stub_add("pilot_foot_doors nobody", page, PFNOBODY_CODE, PFNOBODY_SITE, NULL, 0)) {
        VirtualFree(page, 0, MEM_RELEASE);
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), page, PFNOBODY_BYTES);
    pfnobody_page = page;
    return 1;
}
/* on: behind the wrapper's own install, which has checked the pass's fingerprint; off: before its restore. */
static void pfnobody_install(int on) {
    if (on && pfdoor_installed && !pfnobody_installed) {
        pfnobody_asks = pfnobody_held = 0;
        if (memcmp(X4P(PFNOBODY_SITE), pfnobody_head, sizeof(pfnobody_head)) || !pfnobody_make()) {
            return;
        }
        const int32_t rel = (int32_t)((intptr_t)pfnobody_page - (intptr_t)(X4P(PFNOBODY_SITE) + 5));
        pfnobody_patched[0] = 0xe9;
        memcpy(pfnobody_patched + 1, &rel, 4);
        pfnobody_installed = pview_cas(PFNOBODY_SITE, pfnobody_head, pfnobody_patched, 5);
    } else if (!on && pfnobody_installed && pview_cas(PFNOBODY_SITE, pfnobody_patched, pfnobody_head, 5)) {
        pfnobody_installed = 0;
    }
}
