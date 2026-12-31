/* Region camera, part: each site's, call's and jump's state (original, ours, foreign), the page's slots, the
 * effect distance hold, X4's original bytes under ours and the pin check. */

#ifndef X4MP_RUST_REGION_CAMERA
static int rc_fail(const char *why) {
    rc_stage = why;
    InterlockedIncrement64(&rc_failures);
    return 0;
}
static int32_t rc_disp_to(unsigned site, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(site) + 7));
}
static int32_t rc_rel_to(unsigned call, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(call) + 5));
}
static int rc_reach(intptr_t d) {
    return d >= INT32_MIN && d <= INT32_MAX;
}
static unsigned rc_site_target(unsigned i) {
    return rc_sites[i].slot == RC_SLOT_UNIVERSE   ? RC_UNIVERSE
           : rc_sites[i].slot == RC_SLOT_SETTINGS ? RC_SETTINGS
                                                  : RC_CUTSCENE;
}
static unsigned char *rc_slot(unsigned i) {
    return rc_page + 8u * rc_sites[i].slot;
}
/* The page's slots (the stand-in managers, the shadow universe, the settings stand-in) and the settings
 * stand-in's effect distance; rc_page_slots_ok: all of them as written. */
static void rc_page_slots(void) {
    void *slots[4] = {rc_page + RC_MANAGER, rc_page + RC_SHADOW, rc_page + RC_MANAGER2,
                      rc_page + RC_SETTINGS_SHADOW};
    const float distance = RC_EFFECT_DISTANCE;
    memcpy(rc_page, slots, sizeof(slots));
    memcpy(rc_page + RC_SETTINGS_SHADOW + 0x24, &distance, 4);
}
static int rc_page_slots_ok(void) {
    void *slots[4];
    float distance = 0;
    memcpy(slots, rc_page, sizeof(slots));
    memcpy(&distance, rc_page + RC_SETTINGS_SHADOW + 0x24, 4);
    return slots[0] == rc_page + RC_MANAGER && slots[1] == rc_page + RC_SHADOW &&
           slots[2] == rc_page + RC_MANAGER2 && slots[3] == rc_page + RC_SETTINGS_SHADOW &&
           distance == RC_EFFECT_DISTANCE;
}
/* The player's own effect distance (X4's settings +0x24), for the status; -1 when unreadable. */
static float rc_own_effect_distance(void) {
    void *settings = NULL;
    float own = -1.0f;
    if (!read_local(X4P(RC_SETTINGS), &settings, 8) || !settings ||
        !read_local((unsigned char *)settings + 0x24, &own, 4) || !isfinite(own)) {
        return -1.0f;
    }
    return own;
}
/* The load window: from the effects group's arm until its install X4's own field holds RC_EFFECT_DISTANCE and
 * the player's value waits in rc_effect_own. 0 when the settings cannot be read. */
static float rc_effect_own = -1.0f;
static int rc_effect_held;
static int rc_effect_hold(void) {
    if (rc_effect_held) {
        return 1;
    }
    unsigned char *settings = NULL;
    float own = -1.0f;
    if (!read_local(X4P(RC_SETTINGS), &settings, 8) || !settings || ((uintptr_t)settings & 3u) ||
        !read_local(settings + 0x24, &own, 4) || !isfinite(own)) {
        return 0;
    }
    const float fixed = RC_EFFECT_DISTANCE;
    LONG bits;
    memcpy(&bits, &fixed, 4);
    rc_effect_own = own;
    InterlockedExchange((volatile LONG *)(settings + 0x24), bits);
    rc_effect_held = 1;
    return 1;
}
/* The player's value back into X4's field, unless the menu wrote another one while it was held. */
static void rc_effect_give_back(void) {
    if (!rc_effect_held) {
        return;
    }
    unsigned char *settings = NULL;
    if (read_local(X4P(RC_SETTINGS), &settings, 8) && settings && !((uintptr_t)settings & 3u)) {
        const float fixed = RC_EFFECT_DISTANCE;
        LONG held, own;
        memcpy(&held, &fixed, 4);
        memcpy(&own, &rc_effect_own, 4);
        InterlockedCompareExchange((volatile LONG *)(settings + 0x24), own, held);
    }
    rc_effect_held = 0;
}
static unsigned char *rc_stub(unsigned i) {
    return rc_stubs + 0x20u * i;
}
/* The thunk of policy site i (sites with an object, in table order); NULL for others. */
static unsigned char *rc_thunk(unsigned i) {
    if (!rc_stubs || i >= RC_SITES || !rc_sites[i].object) {
        return NULL;
    }
    unsigned k = 0;
    for (unsigned j = 0; j < i; j++) {
        k += rc_sites[j].object != RC_OBJ_NONE;
    }
    return rc_stubs + RC_THUNKS + RC_THUNK_SIZE * k;
}
/* The original seven bytes of site i and its thunk form (call rel32 to the thunk, 66 90). */
static void rc_site_original(unsigned i, unsigned char out[7]) {
    memcpy(out, rc_sites[i].prefix, 3);
    int32_t d = rc_disp_to(rc_sites[i].rva, X4P(rc_site_target(i)));
    memcpy(out + 3, &d, 4);
}
static int rc_site_thunk_form(unsigned i, unsigned char out[7]) {
    unsigned char *code = rc_thunk(i);
    if (!code) {
        return 0;
    }
    int32_t d = (int32_t)((intptr_t)code - (intptr_t)(X4P(rc_sites[i].rva) + 5));
    out[0] = 0xe8;
    memcpy(out + 1, &d, 4);
    out[5] = 0x66;
    out[6] = 0x90;
    return 1;
}
/* 0 original, 1 ours (the page slot), 2 ours (the policy thunk), -1 anything else. */
static int rc_site_state(unsigned i) {
    unsigned char now[7], code[7];
    if (!read_local(X4P(rc_sites[i].rva), now, 7)) {
        return -1;
    }
    if (rc_site_thunk_form(i, code) && !memcmp(now, code, 7)) {
        return 2;
    }
    if (memcmp(now, rc_sites[i].prefix, 3)) {
        return -1;
    }
    int32_t d;
    memcpy(&d, now + 3, 4);
    if (d == rc_disp_to(rc_sites[i].rva, X4P(rc_site_target(i)))) {
        return 0;
    }
    if (rc_page && d == rc_disp_to(rc_sites[i].rva, rc_slot(i))) {
        return 1;
    }
    return -1;
}
/* 0 original (the native callee), 1 ours (its stub), -1 anything else. */
static int rc_call_state(unsigned i) {
    unsigned char now[5];
    if (!read_local(X4P(rc_calls[i].rva), now, 5) || now[0] != 0xe8) {
        return -1;
    }
    int32_t d;
    memcpy(&d, now + 1, 4);
    if (d == rc_rel_to(rc_calls[i].rva, X4P(rc_calls[i].target))) {
        return 0;
    }
    if (rc_stubs && d == rc_rel_to(rc_calls[i].rva, rc_stub(i))) {
        return 1;
    }
    return -1;
}
/* Jump i: its thunk on the stub page; the patched form jmp rel32 + 66 90. */
static unsigned char *rc_jump_stub(unsigned i) {
    return rc_stubs ? rc_stubs + RC_JUMP_STUBS + 0x80u * i : NULL;
}
static int rc_jump_form(unsigned i, unsigned char out[7]) {
    unsigned char *stub = rc_jump_stub(i);
    if (!stub) {
        return 0;
    }
    int32_t d = (int32_t)((intptr_t)stub - (intptr_t)(X4P(rc_jumps[i].rva) + 5));
    out[0] = 0xe9;
    memcpy(out + 1, &d, 4);
    out[5] = 0x66;
    out[6] = 0x90;
    return 1;
}
/* 0 original, 1 ours (the jump), -1 anything else. */
static int rc_jump_state(unsigned i) {
    unsigned char now[7], code[7];
    if (!read_local(X4P(rc_jumps[i].rva), now, 7)) {
        return -1;
    }
    if (!memcmp(now, RC_JUMP_ORIGINAL(i), 7)) {
        return 0;
    }
    return rc_jump_form(i, code) && !memcmp(now, code, 7) ? 1 : -1;
}
static int rc_lt_original(unsigned rva, unsigned char *copy, unsigned size);
/* A copy of image bytes [rva, rva+size) with every site, call and jump of ours read as the original (0 when
 * one of them holds a foreign value). Also used by the mass traffic pins over Zone::Move. */
static int rc_read_original(unsigned rva, unsigned char *copy, unsigned size) {
    for (unsigned i = 0; i < RC_SITES; i++) {
        unsigned at = rc_sites[i].rva;
        if (at < rva || at + 7 > rva + size) {
            continue;
        }
        if (rc_site_state(i) < 0) {
            return 0;
        }
        rc_site_original(i, copy + (at - rva));
    }
    for (unsigned i = 0; i < RC_CALLS; i++) {
        unsigned at = rc_calls[i].rva;
        if (at < rva || at + 5 > rva + size) {
            continue;
        }
        if (rc_call_state(i) < 0) {
            return 0;
        }
        int32_t d = rc_rel_to(at, X4P(rc_calls[i].target));
        memcpy(copy + (at - rva) + 1, &d, 4);
    }
    for (unsigned i = 0; i < RC_JUMPS; i++) {
        unsigned at = rc_jumps[i].rva;
        if (at < rva || at + 7 > rva + size) {
            continue;
        }
        if (rc_jump_state(i) < 0) {
            return 0;
        }
        memcpy(copy + (at - rva), RC_JUMP_ORIGINAL(i), 7);
    }
    return rc_lt_original(rva, copy, size); /* X4MP_LOAD_TRAFFIC_ONCE's word (below) */
}
/* First pin-check failure diagnostic (kind: 0=none, 1=oversize, 2=read, 3=original, 4=hash). */
static volatile LONG rc_pin_fail_kind;
static unsigned rc_pin_fail_idx, rc_pin_fail_rva, rc_pin_fail_group, rc_pin_fail_size;
static uint64_t rc_pin_fail_head;
static void rc_note_pin_fail(unsigned idx, unsigned rva, unsigned group, unsigned size, LONG kind,
                             const unsigned char *bytes, size_t avail) {
    uint64_t head = 0;
    if (bytes && avail) {
        memcpy(&head, bytes, avail < 8u ? avail : 8u);
    }
    rc_pin_fail_idx = idx;
    rc_pin_fail_rva = rva;
    rc_pin_fail_group = group;
    rc_pin_fail_size = size;
    rc_pin_fail_head = head;
    InterlockedExchange(&rc_pin_fail_kind, kind);
}
/* The pins of the given groups; sites, calls and jumps inside a pin read as the originals. */
static int rc_pins_ok(unsigned groups) {
    static unsigned char copy[0x700];
    for (unsigned p = 0; p < RC_PINS; p++) {
        if (!(groups & (1u << rc_pins[p].group))) {
            continue;
        }
        unsigned rva = rc_pins[p].rva, size = rc_pins[p].size;
        if (size > sizeof(copy)) {
            rc_note_pin_fail(p, rva, rc_pins[p].group, size, 1, NULL, 0);
            return 0;
        }
        if (!read_local(X4P(rva), copy, size)) {
            rc_note_pin_fail(p, rva, rc_pins[p].group, size, 2, NULL, 0);
            return 0;
        }
        if (!rc_read_original(rva, copy, size)) {
            rc_note_pin_fail(p, rva, rc_pins[p].group, size, 3, copy, size);
            return 0;
        }
        /* determinism/navigation/highway_players.h: its sites inside the flight model's pins read as X4's */
        hwp_original_view(rva, copy, size);
        /* perf/traffic_early: its two calls inside 0x831440 read as X4's */
        x4te_original_view(rva, copy, size);
        if (!hash_ok(copy, size, rc_pins[p].sha)) {
            rc_note_pin_fail(p, rva, rc_pins[p].group, size, 4, copy, size);
            return 0;
        }
    }
    return 1;
}
/* 4 bytes by CAS of each aligned 16-byte block they touch (several straddle two;
 * written only while no pass can run). */
static int rc_cas4(unsigned at, int32_t expected, int32_t value) {
    unsigned char e[4], v[4];
    memcpy(e, &expected, 4);
    memcpy(v, &value, 4);
    return view_cas_bytes(at, e, v, 4);
}
/* X4MP_LOAD_TRAFFIC_ONCE (default ON, =0 off; perf branch b51062d79; Rust twin load_traffic.rs):
 * during a snapshot load X4's mass-traffic
 * switch-on pass (0x82ed50, a policy pin) retries the same network until its 30 s budget while the navigation builder
 * waits for our first-join snapshot signal; the JE at +0x31a becomes a JMP to the same exit from the load request to
 * the first join (or a stop), so each network gets one attempt and the rest switch on in play. Both pinned builds hold
 * the same bytes there. Pins read the patched word as X4's. */
#define RC_LT_SITE (0x82ed50u + 0x31au)
static int rc_lt_prepared, rc_lt_patched;
static uint64_t rc_lt_patches, rc_lt_restores, rc_lt_failures, rc_lt_calls;
/* the last load request's outcome: 0 none, 1 off, 2 not at a boot load, 3 no armed policy group, 4 patched, 5 the
 * word not X4's */
static int rc_lt_why;
static const unsigned char rc_lt_cond[2] = {0x74u, 0x50u}, rc_lt_once[2] = {0xebu, 0x50u};

/* Inside a pin copy [rva, rva+size): our exact replacement reads as X4's JE; 0 for any other word while we own it. */
static int rc_lt_original(unsigned rva, unsigned char *copy, unsigned size) {
    if (!rc_lt_patched || RC_LT_SITE < rva || RC_LT_SITE + 2u > rva + size) {
        return 1;
    }
    unsigned char *word = copy + (RC_LT_SITE - rva);
    if (word[0] != 0xebu || word[1] != 0x50u) {
        return 0; /* only our exact replacement */
    }
    word[0] = 0x74u;
    return 1;
}
/* Latched when the policy group arms (before the load); rc_lt_begin acts once at the load request
 * (gate.load_requested, ui thread, boot phase 1) with the policy group armed, else the load runs as X4's. */
static void rc_lt_prepare(void) {
    char value[4];
    rc_lt_prepared = /* default ON (15 Dec); X4MP_LOAD_TRAFFIC_ONCE=0 turns it off */
            !(GetEnvironmentVariableA("X4MP_LOAD_TRAFFIC_ONCE", value, sizeof(value)) == 1 && value[0] == '0');
}
static void rc_lt_begin(void) {
    ++rc_lt_calls;
    if (!rc_lt_prepared) {
        rc_lt_why = 1;
        return;
    }
    rc_lt_prepared = 0;
    if (!stats.active || !boot_mode || boot_phase != 1 || GetCurrentThreadId() != ui_thread ||
        rc_lt_patched) {
        rc_lt_why = 2;
        return;
    }
    /* The policy group's pins (this pass among them) were checked when it armed; other modules' patches inside the
     * pass since then (the traffic signal's) would fail a whole-pin check here, so only the exact word is compared. */
    if (!rc_installed || !(rc_armed_groups & (1u << RC_POLICY))) {
        rc_lt_why = 3;
        return;
    }
    if (!view_cas_bytes(RC_LT_SITE, rc_lt_cond, rc_lt_once, 2)) {
        ++rc_lt_failures;
        rc_lt_why = 5;
        return;
    }
    rc_lt_patched = 1;
    ++rc_lt_patches;
    rc_lt_why = 4;
}
/* The first join (rc_join_point / rc_join_install) or a stop (rc_remove_patches): X4's retry condition back. */
static int rc_lt_finish(void) {
    if (!rc_lt_patched) {
        return 1;
    }
    if (!view_cas_bytes(RC_LT_SITE, rc_lt_once, rc_lt_cond, 2)) {
        ++rc_lt_failures;
        return rc_fail("traffic_load_restore");
    }
    rc_lt_patched = 0;
    ++rc_lt_restores;
    return 1;
}
/* The REGION_CAMERA row's load_traffic tail (snprintf's answer). */
static int rc_lt_text(char *out, size_t capacity) {
    return snprintf(out, capacity, " load_traffic=%d/%d/%llu/%llu/%llu why=%d/%llu", rc_lt_prepared,
                    rc_lt_patched, (unsigned long long)rc_lt_patches, (unsigned long long)rc_lt_restores,
                    (unsigned long long)rc_lt_failures, rc_lt_why, (unsigned long long)rc_lt_calls);
}
#endif
