/* Keep a local animation camera out of the walking controller's seat decision.
 * The slot's replayed external view decides whether to pause its walk and look on every client.
 * In observe mode keep X4's answer and record how it differs from the shared answer.
 * Turn on with native_gate_fpc_seat, a session default. Stop 264 on a changed site. */
#include "x4/ui/walk_sites.h"
typedef struct {
    unsigned char patched[2][5];
    unsigned char *page;
    int installed, mode;
    const char *why;
    fpcs_fn x4;
    unsigned char *const volatile *universe;
    const int *none;
    uintptr_t back_update;
    volatile LONG64 calls, seated, camera, held, first, last, at_update, at_start;
} fpcs_state;
static fpcs_state *fpcs_current(void) {
    static fpcs_state state = {.why = "-"};
    return &state;
}
#define fpcs (*fpcs_current())

typedef struct {
    unsigned char patched[2][5];
    fpcs_fn x4;
    uintptr_t back_walk;
    unsigned char *const volatile *cutscene;
    volatile LONG64 calls, yes, local, apart, look, walk, scope, last, cut;
    unsigned slot, cut_mask;
    uint64_t cut_tick;
} fpcx_state;
static fpcx_state *fpcx_current(void) {
    static fpcx_state state = {.cut_tick = UINT64_MAX};
    return &state;
}
#define fpcx (*fpcx_current())
/* The slot whose controller this is: 2..N by pfslots[k].fpc, else slot 1 (X4's own player's). */
static unsigned fpcx_slot_of(const unsigned char *fpc) {
    for (unsigned k = 2; fpc && k <= PILOT_SLOTS; k++) {
        if (pfslots[k].fpc == fpc) {
            return k;
        }
    }
    return 1;
}
/* Both calls (stub: rcx = the controller in rsi; `back` = the call's return address). */
static __attribute__((noinline)) unsigned char fpcx_answer_from(const unsigned char *fpc, uintptr_t back) {
    const unsigned char x4 = fpcx.x4 ? (fpcx.x4() != 0) : 0;
    const unsigned slot = fpcx_slot_of(fpc);
    const unsigned char replayed = vpl_external_view(slot) != 0;
    InterlockedIncrement64(&fpcx.calls);
    InterlockedIncrement64(back == fpcx.back_walk ? &fpcx.walk : &fpcx.look);
    fpcx.slot = slot;
    if (pstk_scope_slot && GetCurrentThreadId() == ui_thread && pstk_scope_slot != slot) {
        InterlockedIncrement64(&fpcx.scope);
    }
    if (replayed) {
        InterlockedIncrement64(&fpcx.yes);
        InterlockedExchange64(&fpcx.last, (LONG64)stats.issued);
    }
    if (x4) {
        InterlockedIncrement64(&fpcx.local);
    }
    if (x4 != replayed) {
        InterlockedIncrement64(&fpcx.apart);
    }
    return fpcs.mode == FPCS_ON ? replayed : x4;
}
/* What the stub goes to (rcx: the controller, [rsp]: the call's return address). X4's own function writes rax and rcx
 * alone, and X4 uses that: xmm2 has a number of its own across the call in the look. So does this one, whatever the
 * compiler makes of the answer. */
static void *const fpcx_keep[1] __attribute__((used)) = {(void *)fpcx_answer_from};
__asm__(".text\n.p2align 4\n.def fpcx_entry; .scl 3; .type 32; .endef\n.seh_proc fpcx_entry\nfpcx_entry:\n"
        " subq $0xa8,%rsp\n .seh_stackalloc 0xa8\n .seh_endprologue\n"
        " movaps %xmm0,0x20(%rsp)\n movaps %xmm1,0x30(%rsp)\n movaps %xmm2,0x40(%rsp)\n"
        " movaps %xmm3,0x50(%rsp)\n movaps %xmm4,0x60(%rsp)\n movaps %xmm5,0x70(%rsp)\n"
        " movq %rdx,0x80(%rsp)\n movq %r8,0x88(%rsp)\n movq %r9,0x90(%rsp)\n"
        " movq %r10,0x98(%rsp)\n movq %r11,0xa0(%rsp)\n"
        " movq 0xa8(%rsp),%rdx\n call *fpcx_keep(%rip)\n"
        " movaps 0x20(%rsp),%xmm0\n movaps 0x30(%rsp),%xmm1\n movaps 0x40(%rsp),%xmm2\n"
        " movaps 0x50(%rsp),%xmm3\n movaps 0x60(%rsp),%xmm4\n movaps 0x70(%rsp),%xmm5\n"
        " movq 0x80(%rsp),%rdx\n movq 0x88(%rsp),%r8\n movq 0x90(%rsp),%r9\n"
        " movq 0x98(%rsp),%r10\n movq 0xa0(%rsp),%r11\n"
        " addq $0xa8,%rsp\n ret\n.seh_endproc\n");
extern char fpcx_entry[];
/* Once per tick from the gate's frame: a cutscene camera on this PC while a slot walks
 * (counted only). */
static void fpcx_cut_guard(void) {
    unsigned mask = 0;
    if (!fpcs.installed || !fpcx.cutscene || stats.issued == fpcx.cut_tick) {
        return;
    }
    fpcx.cut_tick = stats.issued;
    if (!fpcx_has_camera(*fpcx.cutscene)) {
        return;
    }
    if (pfoot_on) {
        mask |= 1u;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (pfslots[k].walking) {
            mask |= 1u << (k - 1);
        }
    }
    if (mask) {
        InterlockedIncrement64(&fpcx.cut);
        fpcx.cut_mask = mask;
    }
}
/* X4's answer, less the camera's part when on. `back`: the caller's return address (which of
 * the two sites). */
static __attribute__((noinline)) unsigned char fpcs_answer_from(uintptr_t back) {
    const unsigned char x4 = fpcs.x4();
    int position = 0;
    InterlockedIncrement64(&fpcs.calls);
    if (!x4 || !fpcs.universe || !fpcs.none) {
        return x4;
    }
    if (!fpcs_position(*fpcs.universe, &position)) {
        return x4;
    }
    if (position != *fpcs.none) {
        InterlockedIncrement64(&fpcs.seated);
        return x4;
    }
    /* the camera alone: this client's own */
    const LONG64 tick = (LONG64)stats.issued;
    if (InterlockedIncrement64(&fpcs.camera) == 1) {
        InterlockedExchange64(&fpcs.first, tick);
    }
    InterlockedExchange64(&fpcs.last, tick);
    InterlockedIncrement64(back == fpcs.back_update ? &fpcs.at_update : &fpcs.at_start);
    if (fpcs.mode != FPCS_ON) {
        return x4;
    }
    InterlockedIncrement64(&fpcs.held);
    return 0;
}
static unsigned char fpcs_answer(void) {
    return fpcs_answer_from((uintptr_t)__builtin_return_address(0));
}

#include "x4/ui/walk_install.h"

static int fpcs_status(char *out, size_t capacity) {
    const int n = snprintf(out, capacity,
                           "installed=%d on=%d mode=%s calls=%lld seated=%lld camera=%lld held=%lld "
                           "first=%lld last=%lld "
                           "update=%lld start=%lld ext=%lld/%lld/%lld/%lld look=%lld walk=%lld slot=%u "
                           "scope=%lld extlast=%lld cut=%lld/%x intact=%d why=%s",
                           fpcs.installed, fpcs.mode != FPCS_OFF,
                           fpcs.mode == FPCS_ON        ? "on"
                           : fpcs.mode == FPCS_OBSERVE ? "observe"
                                                       : "off",
                           (long long)fpcs.calls, (long long)fpcs.seated, (long long)fpcs.camera,
                           (long long)fpcs.held, (long long)fpcs.first, (long long)fpcs.last,
                           (long long)fpcs.at_update, (long long)fpcs.at_start, (long long)fpcx.calls,
                           (long long)fpcx.yes, (long long)fpcx.local, (long long)fpcx.apart,
                           (long long)fpcx.look, (long long)fpcx.walk, fpcx.slot, (long long)fpcx.scope,
                           (long long)fpcx.last, (long long)fpcx.cut, fpcx.cut_mask, fpcs_intact(), fpcs.why);
    return n > 0 && (size_t)n < capacity ? n : 0;
}
