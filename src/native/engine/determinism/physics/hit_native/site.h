/* Hit native, part: the patched call. Pins, the stub page, install, the per-tick check, restore, arming; with
 * X4MP_HIT_THROUGH also the collector's slot (through.h). */

/* ---- Pins and the stub ---- */

static int hitn_pins(void) {
    if (!hitn_pins_checked) {
        hitn_pins_checked = 1;
        for (unsigned i = 0; i < sizeof(hitn_pins_list) / sizeof(*hitn_pins_list); i++) {
            if (!hash_ok(X4P(hitn_pins_list[i].rva), hitn_pins_list[i].size, hitn_pins_list[i].sha)) {
                hitn_pins_checked = -1;
            }
        }
        uintptr_t kill = 0;
        if (!read_local(X4P(HITN_BULLET_VTABLE) + HITN_KILL_SLOT, &kill, 8) ||
            kill != (uintptr_t)(X4P(HITN_KILL))) {
            hitn_pins_checked = -1;
        }
    }
    return hitn_pins_checked == 1;
}
/* The stub's code: store the bullet in the data page, then jump through the handler slot. */
static int hitn_stub(unsigned char *code, unsigned char *data, unsigned char out[13]) {
    intptr_t store = (intptr_t)data - (intptr_t)(code + 7),
             jump = (intptr_t)(data + 8) - (intptr_t)(code + 13);
    if (store < INT32_MIN || store > INT32_MAX || jump < INT32_MIN || jump > INT32_MAX) {
        return 0;
    }
    int32_t s = (int32_t)store, j = (int32_t)jump;
    out[0] = 0x4c;
    out[1] = 0x89;
    out[2] = 0x35;
    memcpy(out + 3, &s, 4);
    out[7] = 0xff;
    out[8] = 0x25;
    memcpy(out + 9, &j, 4);
    return 1;
}
/* One 16-byte compare-and-swap of the call block: a block someone else changed is never overwritten. */
static int hitn_swap(const unsigned char expected[16], const unsigned char value[16]) {
    unsigned char *p = X4P(HITN_BLOCK);
    DWORD old, ignored;
    if (!VirtualProtect(p, 16, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    unsigned __int128 e, v;
    memcpy(&e, expected, 16);
    memcpy(&v, value, 16);
    int ok = __sync_val_compare_and_swap((unsigned __int128 *)p, e, v) == e;
    VirtualProtect(p, 16, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), p, 16);
    return ok;
}
static int hitn_stub_intact(void) {
    unsigned char want[13], now[13];
    void *handler = NULL;
    return hitn_page && hitn_stub(hitn_page, hitn_page + 0x1000, want) && read_local(hitn_page, now, 13) &&
           !memcmp(want, now, 13) && read_local(hitn_page + 0x1008, &handler, 8) &&
           handler == (void *)hitn_cast;
}

/* ---- Install, check, restore, arm ---- */

#include "determinism/physics/hit_native/c_kept.h"
static int hitn_owned(void) {
    unsigned char now[16];
    return !hitn_installed || (read_local(X4P(HITN_BLOCK), now, 16) && !memcmp(now, hitn_block_patched, 16) &&
                               hitn_stub_intact());
}
static int hitn_check(void) {
    if (!hitn_armed) {
        return 1;
    }
    if (InterlockedCompareExchange64(&hitn_failures, 0, 0)) {
        return 0;
    }
    if (!hitn_owned() || !hitn_through_owned()) {
        hitn_stage = "site_changed";
        InterlockedIncrement64(&hitn_failures);
        return 0;
    }
    return 1;
}
/* Stop: the site goes back by CAS; a foreign value is left in place. The
 * stub page stays allocated (a call already past the redirect may still be
 * returning through the handler, which then passes through). */
static void hitn_restore(void) {
    InterlockedExchange(&hitn_live, 0);
    if (!hitn_through_restore()) {
        hitn_stage = "restore_foreign";
    }
    if (!hitn_installed) {
        return;
    }
    if (hitn_swap(hitn_block_patched, hitn_block_original)) {
        hitn_installed = 0;
        hitn_restored = 1;
    } else {
        hitn_stage = "restore_foreign";
    }
}
static int hitn_arm(int policy) {
    if (hitn_armed) {
        return policy == hitn_policy && stats.active;
    }
    if (policy < HIT_POLICY_SHOOTER || policy > HIT_POLICY_FIRST || !pilot_armed || !stats.active ||
        stats.issued || GetCurrentThreadId() != ui_thread || !world_identity_installed || !pilot_delay ||
        GetModuleHandleW(L"x4mp_combat.dll") || !hitn_pins()) {
        hitn_stage = "refused";
        return 0;
    }
    hit_reset();
    hitn_table_clear();
    hitn_queue_count = 0;
    hitn_ordinal_tick = UINT64_MAX;
    memset(&hitn_owner, 0, sizeof(hitn_owner));
    hitn_owner.tick = UINT64_MAX;
    hitn_kept_read();
    hitn_border_read();
    hitn_names_begin();
    if (!hitn_through_install()) {
        hitn_stage = "through";
        return 0;
    }
    if (!hitn_install()) {
        (void)hitn_through_restore();
        return 0;
    }
    hitn_policy = policy;
    hitn_armed = 1;
    hitn_stage = "armed";
    InterlockedExchange(&hitn_live, 1);
    return 1;
}
