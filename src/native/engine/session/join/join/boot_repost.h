/* Join part: the kept events posted again, the hooks' install and restore, and the PCF watch.
 * Included by session/join/join.h only. */

/* ---- The session filter and the joiner's holds ---- */

/* native_gate_join_bootev_session: the hold keeps every due event of a held class, the load's own with the
 * session's. With the option a kept event goes back only when the session's EVQT names its source and class
 * due at T, as ATTN set's drop; the others are destroyed unheard. A source without a portable ID is asked for
 * by the session's runtime ID (join_named_saved): without it the kill of a shot that hit in step T was thrown
 * away, and the shot stayed in the joiner's world for good. Status bootev_session=on:dropped, and
 * bootev_named=the session's due events of such sources:sources found by the load:events posted back. */
#ifndef X4MP_RUST_JOIN /* the part's C; Rust: src/native/rust/engine */
static int join_bootev_session_on;
static uint32_t join_bootev_session_dropped;
#endif /* X4MP_RUST_JOIN */
/* native_gate_join_mute_load_npcs: a load raises an NPC created event for every loaded NPC and MD hears them
 * at once, past the boot hold. With the option a joiner's MD cues do not hear event_npc_created from the
 * package's load to the admission (script_rng_cue_event skips the check); the game's own script notes that
 * the event is not meant for NPCs a load creates. At the repost an NPC created event goes back only when the
 * session's EVQT names its NPC (PAYLOAD records); the others are destroyed unheard. A saver without PAYLOAD
 * records leaves the repost as it was. Status npc_mute=on:skipped:dropped. */
#define JOIN_NPC_CREATED_KEYWORD 1455
/* native_gate_join_mute_mod_load: a load tells the scripts that a game was loaded and that the player was
 * made. The guest alone loads, so what a mod does then (its tables made anew, its records moved, steps that
 * wait) would be in their copy alone, and the worlds part. With the option the scripts of the session's mods
 * hear no event from the package's load to the admission but another cue's, and of those not the signal X4's
 * set-up script then gives (its Start, on X4's list of waiting steps, which runs once before the admission:
 * md/script_rng_hooks/c_shared_load.h). Not by the event's name: 'game loaded' waits in the boot hold,
 * 'player made' comes past it. Their copy goes on as the save stands, like the others'. X4's own scripts hear
 * all. Status mod_load=on:cues' events not heard:cues that did not hear the signal. */
#ifndef X4MP_RUST_JOIN /* the part's C; Rust: src/native/rust/engine */
static int join_mute_load_npcs_on;
static uint32_t join_npc_dropped;
/* native_gate_join_hold_fire: a joiner's weapons make no shot between the package's load and the admission
 * (determinism/physics/weapon_fire.h; needs native_gate_weapon_fire_rng). A shot of the loading frames is one
 * the session never made. The held shot's time is still the weapon's last shot time; SHOOT puts the session's
 * there at the admission. Windows only. Status hold_fire=on:held shots. */
static int join_hold_fire_on;
/* native_gate_join_hold_bullets: a joiner's bullets do not move between the package's load and the admission
 * (determinism/physics/bullet.h). Windows only. Status bullet_hold=on:held moves. */
static int join_hold_bullets_on;
static int join_bootev_session_keep(unsigned char *source, unsigned char *event, double now) {
    uintptr_t vt = 0;
    uint64_t runtime = 0;
    unsigned klass = 0;
    if (!event || !join_read(event, &vt, 8) || !vt) {
        return 0;
    }
    const uint64_t portable =
            source && join_read(source + 8, &runtime, 8) && runtime ? join_key(runtime, &klass) : 0;
    if (portable) {
        return join_evqt_session_due(portable, (uint32_t)(X4R(vt)), now);
    }
    /* A shot or an effect: no portable ID; the package names it by the session's runtime ID. Never a class the
     * admission rebuilds from the same records: that event would be there twice. */
    const uint64_t saved = join_named_saved(runtime);
    return saved && !join_evqt_is_rebuilt((uint32_t)(X4R(vt))) &&
           join_evqt_source_due(saved, 1, (uint32_t)(X4R(vt)), now);
}
#endif /* X4MP_RUST_JOIN */

/* ---- The kept events posted again ---- */

/* A kept event's first reference on its source. PostEvent stores the source's handle in the event and takes a
 * reference; the event's destructor gives one back. A kept event was posted once by the load, so posting it
 * again would leave the load's reference for good and a killed source would never be deleted. The handle to
 * give back after the repost; NULL when there is none, or when the source is being destroyed (PostEvent then
 * deletes the event and the destructor gives the reference back). The offsets are the Windows build's: a
 * platform with its own join sites (JOIN_OWN_PLATFORM) releases nothing until its layout is read. */
#define JOIN_EVENT_CONTEXT 0x10u
#ifndef X4MP_RUST_JOIN /* the part's C; Rust: src/native/rust/engine */
static uint32_t join_bootev_released;
static unsigned char *join_bootev_first_reference(unsigned char *event) {
#ifdef JOIN_OWN_PLATFORM
    (void)event;
    return NULL;
#else
    unsigned char *held = NULL;
    uint32_t state = 0;
    if (!event || !join_read(event + JOIN_EVENT_CONTEXT, &held, 8) || !held ||
        !join_read(held + 0xc, &state, 4) || state == 3u) {
        return NULL;
    }
    return held;
#endif
}
/* RCNT's question (session/join/join_world.h join_admit_rcnt): how many kept boot events hold a first
 * reference on this object that the session's count does not contain, those whose class the session had not
 * due for it at T. */
static uint32_t join_rcnt_kept_refs(unsigned char *object, double now) {
    uint32_t n = 0;
    for (uint32_t i = 0; i < join_bootev_n; i++) {
        if (join_bootev_items[i].source != object) {
            continue;
        }
        const unsigned char *held = join_bootev_first_reference(join_bootev_items[i].event);
        if (held && held + 8 == object + 0x40 &&
            !join_bootev_session_keep(object, join_bootev_items[i].event, now)) {
            ++n;
        }
    }
    return n;
}
/* After the admission: the kept events back to their sources at their times; the pass of T+1 delivers
 * them. */
static void join_bootev_repost(void) {
    double now;
    memcpy(&now, &join_rx.t.gate.game, 8);
    join_bootev_session_dropped = 0;
    join_bootev_released = 0;
    join_npc_dropped = 0;
    join_rx.named_due = join_evqt_runtime_dues(now);
    join_rx.named_back = 0;
    const uint32_t npc_payloads = join_mute_load_npcs_on ? join_npc_payloads(now) : 0u;
    for (uint32_t i = 0; i < join_bootev_n; i++) {
        if (npc_payloads && join_npc_event_is(join_bootev_items[i].event) &&
            !join_npc_event_session(join_bootev_items[i].event, now)) {
            join_event_destroy(join_bootev_items[i].event);
            ++join_npc_dropped;
            continue; /* a load's own NPC created event */
        }
        if (join_bootev_session_on &&
            !join_bootev_session_keep(join_bootev_items[i].source, join_bootev_items[i].event, now)) {
            join_event_destroy(join_bootev_items[i].event);
            ++join_bootev_session_dropped;
            continue;
        }
        uint64_t runtime = 0;
        if (join_bootev_session_on && join_read(join_bootev_items[i].source + 8, &runtime, 8) &&
            join_named_saved(runtime)) {
            ++join_rx.named_back;
        }
        unsigned char *held = join_bootev_first_reference(join_bootev_items[i].event);
        join_evqt_post(join_bootev_items[i].source, join_bootev_items[i].event, join_bootev_items[i].time, 0);
        ++join_bootev_reposted;
        if (held) {
            InterlockedDecrement((volatile LONG *)(held + 8));
            ++join_bootev_released;
        } /* the repost holds its own now */
    }
    free(join_bootev_items);
    join_bootev_items = NULL;
    join_bootev_n = join_bootev_cap = 0;
}
#endif /* X4MP_RUST_JOIN */
#ifndef JOIN_OWN_PLATFORM

/* ---- The hooks' install and restore ---- */

#ifndef X4MP_RUST_JOIN /* in Rust: patches_install.rs */
/* A call's rel32 at site+1 inside one 64-byte line: one locked CAS. */
static int join_rel_swap(uint32_t site, int32_t expected, int32_t value) {
    unsigned char *rel = X4P(site) + 1;
    DWORD old, ignored;
    if (((uintptr_t)rel & 63) > 60 || !VirtualProtect(rel, 4, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    int32_t actual = (int32_t)InterlockedCompareExchange((volatile LONG *)rel, (LONG)value, (LONG)expected);
    VirtualProtect(rel, 4, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), X4P(site), 5);
    return actual == expected;
}
static void join_bootev_restore(void) {
    for (unsigned i = 0; i < JOIN_BOOTEV_SITES; i++) {
        if (join_bootev_installed[i] &&
            join_rel_swap(join_bootev_site[i], join_bootev_patched[i], join_bootev_original[i])) {
            join_bootev_installed[i] = 0;
        }
    }
}
static int join_bootev_install(void) {
    if (!thunk || !thunk_slot_ready(JOIN_BOOTEV_THUNK)) {
        return 0;
    }
    for (unsigned i = 0; i < JOIN_BOOTEV_SITES; i++) {
        unsigned char call[5];
        int32_t rel;
        const uint32_t site = join_bootev_site[i];
        if (join_bootev_installed[i]) {
            continue;
        }
        if (!read_local(X4P(site), call, 5) || call[0] != 0xe8) {
            join_bootev_restore();
            return 0;
        }
        memcpy(&rel, call + 1, 4);
        intptr_t distance = (intptr_t)(thunk + JOIN_BOOTEV_THUNK) - (intptr_t)(X4P(site) + 5);
        if ((uintptr_t)(X4P(site) + 5) + (intptr_t)rel != (uintptr_t)(X4P(JOIN_BOOTEV_FN)) ||
            distance < INT32_MIN || distance > INT32_MAX) {
            join_bootev_restore();
            return 0;
        }
        join_bootev_original[i] = rel;
        join_bootev_patched[i] = (int32_t)distance;
        if (!join_rel_swap(site, join_bootev_original[i], join_bootev_patched[i])) {
            join_bootev_restore();
            return 0;
        }
        join_bootev_installed[i] = 1;
    }
    return 1;
}
/* JOIN_WATCHPCF (diagnostic, with native_gate_join_watch): five call sites of PropagateCacheFlags, in
 * FlushOrphanCacheData, BuildCache (children, attachments), Connect and UniverseFrameUpdate. */
#define JOIN_PCF_THUNK 96u
#define JOIN_PCF_SITES 5u
static const uint32_t join_pcf_site[JOIN_PCF_SITES] = {0x8e7dd9u, 0x3d4d0au, 0x3d4ea6u, 0x3d76aau, 0x9fe53cu};
static int32_t join_pcf_original[JOIN_PCF_SITES], join_pcf_patched[JOIN_PCF_SITES];
static int join_pcf_installed[JOIN_PCF_SITES];
static void join_pcf_restore(void) {
    for (unsigned i = 0; i < JOIN_PCF_SITES; i++) {
        if (join_pcf_installed[i] &&
            join_rel_swap(join_pcf_site[i], join_pcf_patched[i], join_pcf_original[i])) {
            join_pcf_installed[i] = 0;
        }
    }
}
/* Each site on its own: a site whose rel32 crosses a 64-byte line cannot be swapped by one CAS and stays
 * native. The mask of the sites taken goes into join_pcf_mask. */
static unsigned join_pcf_mask;
static int join_pcf_install(void) {
    if (!thunk || !thunk_slot_ready(JOIN_PCF_THUNK)) {
        return 0;
    }
    for (unsigned i = 0; i < JOIN_PCF_SITES; i++) {
        unsigned char call[5];
        int32_t rel;
        const uint32_t site = join_pcf_site[i];
        if (join_pcf_installed[i]) {
            continue;
        }
        if (!read_local(X4P(site), call, 5) || call[0] != 0xe8) {
            continue;
        }
        memcpy(&rel, call + 1, 4);
        intptr_t distance = (intptr_t)(thunk + JOIN_PCF_THUNK) - (intptr_t)(X4P(site) + 5);
        if ((uintptr_t)(X4P(site) + 5) + (intptr_t)rel != (uintptr_t)(X4P(JOIN_PCF_FN)) ||
            distance < INT32_MIN || distance > INT32_MAX) {
            continue;
        }
        join_pcf_original[i] = rel;
        join_pcf_patched[i] = (int32_t)distance;
        if (!join_rel_swap(site, join_pcf_original[i], join_pcf_patched[i])) {
            continue;
        }
        join_pcf_installed[i] = 1;
        join_pcf_mask |= 1u << i;
    }
    return join_pcf_mask != 0;
}
/* ATTN set: SetAttention's two PostEvent calls to the boot event hold's slot (join_boot_events) and back. */
#define JOIN_POST_EVENT 0x99a3f0u
#define JOIN_ATTN_POST_SITES 2u
static const uint32_t join_attn_post_site[JOIN_ATTN_POST_SITES] = {0x3d57d5u, 0x3d584bu};
static int join_attn_post_swap_native(int on) {
    if (!thunk || !thunk_slot_ready(JOIN_BOOTEV_THUNK)) {
        return 0;
    }
    int32_t native[JOIN_ATTN_POST_SITES], patched[JOIN_ATTN_POST_SITES];
    for (unsigned i = 0; i < JOIN_ATTN_POST_SITES; i++) {
        const uint32_t site = join_attn_post_site[i];
        const intptr_t to_thunk = (intptr_t)(thunk + JOIN_BOOTEV_THUNK) - (intptr_t)(X4P(site) + 5);
        if (to_thunk < INT32_MIN || to_thunk > INT32_MAX) {
            return 0;
        }
        native[i] = (int32_t)((intptr_t)(X4P(JOIN_POST_EVENT)) - (intptr_t)(X4P(site) + 5));
        patched[i] = (int32_t)to_thunk;
    }
    if (!on) {
        int ok = 1;
        for (unsigned i = 0; i < JOIN_ATTN_POST_SITES; i++) {
            ok &= join_rel_swap(join_attn_post_site[i], patched[i], native[i]);
        }
        return ok;
    }
    for (unsigned i = 0; i < JOIN_ATTN_POST_SITES; i++) {
        unsigned char call[5];
        int32_t rel;
        if (!read_local(X4P(join_attn_post_site[i]), call, 5) || call[0] != 0xe8 ||
            (memcpy(&rel, call + 1, 4), rel != native[i]) ||
            !join_rel_swap(join_attn_post_site[i], native[i], patched[i])) {
            for (unsigned k = 0; k < i; k++) {
                (void)join_rel_swap(join_attn_post_site[k], patched[k], native[k]);
            }
            return 0;
        }
    }
    return 1;
}
#endif /* X4MP_RUST_JOIN */
#else
static int join_attn_post_swap_native(int on) {
    (void)on;
    return 0;
} /* the Linux gate: no ATTN set yet */
static int join_bootev_install(void) {
    return 1;
} /* the Linux gate: its own sites, not yet */
static void join_bootev_restore(void) {
}
static unsigned join_pcf_mask;
static int join_pcf_install(void) {
    return 1;
}
static void join_pcf_restore(void) {
}
#endif
