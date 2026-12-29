/* Script RNG hooks: where the script RNG's scopes open, and its arming, restore and status row.
 * Scopes ride on hooks the gate owns already (the interpreter entry, the interrupt run range, the AI event
 * handler) plus two vtable entries swapped here: the MD cue and AI call-stack event handlers.
 * Armed once before load by native_gate_script_rng ('key' in every session). Also mutes one event keyword for
 * a hot joiner (native_gate_join_mute_load_npcs, a join default), and a load's word to the mods' scripts
 * (native_gate_join_mute_mod_load, a join default).
 * Limits: key mode refuses the older AI, interrupt and NPC RNGs; the boot scope refuses the boot RNG anchor.
 * History: docs/native/history/script_rng_hooks.md */

#ifndef X4MP_RUST_SCRIPT_RNG_HOOKS /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers in core/gate.c unless named).
 *   script_rng_arm(mode, mask, rows, options)   gate.script_rng: before the load, on the UI thread
 *   script_rng_owned()                          every gate tick (also determinism/creation/guidance_local.h)
 *   script_rng_restore()                        at the stop: the two vtable entries back
 *   script_rng_status(out, capacity)            the SCRIPT_RNG status row
 *   script_rng_cue_event, script_rng_stack_event   called by X4 through the swapped vtable entries
 *   script_rng_event_run(...)                   also md/script_rng_md.h
 *   script_rng_mute_keyword, script_rng_muted   set and read by session/join/join.h
 *   script_rng_load                             likewise (c_shared_load.h) */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua; md/script_rng.h lists the script RNG's).
 *   native_gate_join_mute_load_npcs   hot join default: the joiner's MD does not hear its load's NPC events
 *   native_gate_join_mute_mod_load    hot join default: a mod's scripts do not hear a joiner's load
 *   Stop 82 (core/gate.c): script_rng_failures. */

/* ---- Hook places ---- */

#include "determinism/scripts/md/script_rng_hooks/types.h"
#include "determinism/scripts/md/script_rng_hooks/c_shared_load.h"

/* ---- Event handler scopes ---- */

/* The handlers take only the handler object; extra argument registers are
 * passed through untouched and the result is returned unchanged. */
static uintptr_t script_rng_event_run(unsigned source, script_rng_event_fn original, uint64_t *rng,
                                      void *self, void *a, void *b, void *c) {
    script_rng_frame scope;
    int scoped = script_rng_enter(&scope, source, self, NULL, 0, 0, 0, rng);
    uintptr_t result = 0;
    __try {
        result = original(self, a, b, c);
    } __finally {
        script_rng_leave(&scope, scoped, rng, AbnormalTermination());
    }
    return result;
}
/* native_gate_join_mute_load_npcs (session/join/join.h): while a hot joiner is between its load and its
 * admission, an MD cue does not hear the event keyword set here. Its check is skipped; the cue stays waiting.
 * native_gate_join_mute_mod_load: and a mod's cue hears nothing the load raises (c_shared_load.h).
 * No cue hears 'player made' for a body our build puts into a room (script_rng_player_made). */
static struct {
    volatile LONG keyword;
    volatile LONG64 count;
} script_rng_mute;
#define script_rng_mute_keyword script_rng_mute.keyword
#define script_rng_muted script_rng_mute.count
static int script_rng_cue_muted(void *self) {
    const LONG keyword = InterlockedCompareExchange(&script_rng_mute_keyword, 0, 0);
    int (*const deaf)(const unsigned char *) = script_rng_load.deaf;
    const unsigned char *const cue = self;
    uint32_t own = 0, about = 0;
    const int made = script_rng_made_now();
    if ((!keyword && !deaf && !made) || !cue || !x4_script_event_handler_read_event_id_at(cue, &own, 4)) {
        return 0;
    }
    if (made && own == X4_MD_KEYWORD_EVENT_PLAYER_CREATED) {
        InterlockedIncrement64(&script_rng_load.made_unheard);
        return 1;
    }
    if (keyword && own == (uint32_t)keyword) {
        InterlockedIncrement64(&script_rng_muted);
        return 1;
    }
    /* another cue's event (signalled, completed) may be one the session had waiting; those of X4's set-up
     * script are asked for before the check (md_timed_silent) */
    if (!deaf || !own ||
        (x4_cue_read_event_object_kind_at(cue, &about, 4) && about == X4_VALUE_SCRIPT_VALUE_TYPE_CUE) ||
        !deaf(cue)) {
        return 0;
    }
    InterlockedIncrement64(&script_rng_load.unheard);
    return 1;
}
/* noinline keeps the TEB read out of the SEH funclet of the scope. */
static __attribute__((noinline)) uintptr_t script_rng_cue_event(void *self, void *a, void *b, void *c) {
    if (script_rng_cue_muted(self)) {
        return 0;
    }
    return script_rng_event_run(SR_CUE, (script_rng_event_fn)(X4P(SCRIPT_RNG_CUE_HANDLER)), interrupt_rng(),
                                self, a, b, c);
}
static __attribute__((noinline)) uintptr_t script_rng_stack_event(void *self, void *a, void *b, void *c) {
    return script_rng_event_run(SR_STACK, (script_rng_event_fn)(X4P(SCRIPT_RNG_STACK_HANDLER)),
                                interrupt_rng(), self, a, b, c);
}

/* ---- Vtable entries and pins ---- */

#ifndef SCRIPT_RNG_OWN_PLATFORM
static int script_rng_slot_swap(unsigned rva, void *expected, void *value) {
    DWORD old, ignored;
    if (!VirtualProtect(X4P(rva), 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual = InterlockedCompareExchangePointer((PVOID volatile *)(X4P(rva)), value, expected);
    VirtualProtect(X4P(rva), 8, old, &ignored);
    return actual == expected;
}
#endif
static int script_rng_owned(void) {
    return !((script_rng_cue_installed &&
              *(void **)(X4P(SCRIPT_RNG_CUE_SLOT)) != (void *)script_rng_cue_event) ||
             (script_rng_stack_installed &&
              *(void **)(X4P(SCRIPT_RNG_STACK_SLOT)) != (void *)script_rng_stack_event));
}
#ifndef SCRIPT_RNG_OWN_PLATFORM
/* Layout pins: the cue-name layout (npc_layout_pinned: the static cue path), Cue_CreateInstance (MD::Cue vtable, +0x160),
 * AIScriptContext ctor (vtable, +0xd8 script, +0x120 entity), the call-stack
 * context setup 0x1066ba0 (vtable, +0xc8 owner) and both swapped handlers. */
static int script_rng_pinned(unsigned mask) {
    return npc_layout_pinned() &&
           hash_ok(X4P(X4_RVA_CUE_CREATE_INSTANCE), 905,
                   "bde488a4463be31fa0a9d096c61c1b5922d2b1e3191a939bf11302905e688ee4") &&
           hash_ok(X4P(X4_RVA_AI_SCRIPT_CONTEXT_CONSTRUCT), 472,
                   "b5468455eb7534da2330706d124b3e70c1aedf137869208687e6686adfb2917d") &&
           hash_ok(X4P(0x1066ba0), 613, "ab00b7598d2b6cce00d9d0135844f47bd2c9a94d9a9fcc1cf9508a994a8d9434") &&
           (!(mask & SCRIPT_RNG_MD) ||
            (hash_ok(X4P(SCRIPT_RNG_CUE_HANDLER), 5,
                     "997fb200eb855b39f1b0e8c3bbce1ef473dccfddc2972fb1083ac3e37e82a7b8") &&
             hash_ok(X4P(X4_RVA_CUE_CHECK_CONDITIONS), 712,
                     "5f9346c838fde113044bdca972ea8c18f13dadf33fb48dde50e69664ac5688d1") &&
             *(void **)(X4P(SCRIPT_RNG_CUE_SLOT)) == (void *)(X4P(SCRIPT_RNG_CUE_HANDLER)))) &&
           (!(mask & SCRIPT_RNG_AI) ||
            (hash_ok(X4P(SCRIPT_RNG_STACK_HANDLER), 566,
                     "964abbd0a451bd506703052d97535b5b097a959c6fae5fbb2559e1430862cbac") &&
             *(void **)(X4P(SCRIPT_RNG_STACK_SLOT)) == (void *)(X4P(SCRIPT_RNG_STACK_HANDLER))));
}
#endif
static int script_rng_unswap(void) {
    int a = !script_rng_cue_installed ||
            script_rng_slot_swap(SCRIPT_RNG_CUE_SLOT, (void *)script_rng_cue_event,
                                 X4P(SCRIPT_RNG_CUE_HANDLER));
    if (a) {
        script_rng_cue_installed = 0;
    }
    int b = !script_rng_stack_installed ||
            script_rng_slot_swap(SCRIPT_RNG_STACK_SLOT, (void *)script_rng_stack_event,
                                 X4P(SCRIPT_RNG_STACK_HANDLER));
    if (b) {
        script_rng_stack_installed = 0;
    }
    return a && b;
}

/* ---- Arm and restore ---- */

#ifndef SCRIPT_RNG_OWN_PLATFORM
/* Armed once at boot, before the load; a loading-UI reload with the same values is accepted. Key mode
 * refuses the other script RNG writers (AI, interrupt, NPC RNG). The boot bit refuses the boot RNG anchor:
 * a keyed scope's restore would undo an anchor written inside it. */
static int script_rng_arm(int mode, unsigned mask, int rows, unsigned options) {
    mode = mode == SCRIPT_RNG_KEY ? SCRIPT_RNG_KEY : SCRIPT_RNG_OBSERVE;
    rows = rows != 0;
    if (script_rng_armed) {
        return stats.active && script_rng_mode == mode && script_rng_mask == mask &&
               script_rng_rows == rows && script_rng_options == options;
    }
    if (!stats.active || !boot_mode || boot_phase || stats.issued || GetCurrentThreadId() != ui_thread ||
        !mask || mask > 7 || !(mask & (SCRIPT_RNG_AI | SCRIPT_RNG_MD)) || options > SCRIPT_RNG_OPTIONS ||
        ((options & (SCRIPT_RNG_OPT_NATURAL | SCRIPT_RNG_OPT_TRACE)) && !rows) ||
        ((options & SCRIPT_RNG_OPT_UNMAPPED) && !(mask & SCRIPT_RNG_AI))) {
        return 0;
    }
    if (!interrupt_installed || !interrupt_event_installed || !nested_action_installed ||
        !world_identity_installed) {
        return 0;
    }
    if (mode == SCRIPT_RNG_KEY && (ai_seeded || interrupt_seeded || (boot_options & 140737488355328ULL))) {
        return 0;
    }
    if (!script_rng_pinned(mask)) {
        return 0;
    }
    int exec_owned = 0;
    if (!npc_exec_installed) {
        if (!npc_exec_install()) {
            return 0;
        }
        exec_owned = 1;
    }
    if ((mask & SCRIPT_RNG_MD) &&
        !(script_rng_cue_installed = script_rng_slot_swap(SCRIPT_RNG_CUE_SLOT, X4P(SCRIPT_RNG_CUE_HANDLER),
                                                          (void *)script_rng_cue_event))) {
        goto refuse;
    }
    if ((mask & SCRIPT_RNG_AI) &&
        !(script_rng_stack_installed = script_rng_slot_swap(
                  SCRIPT_RNG_STACK_SLOT, X4P(SCRIPT_RNG_STACK_HANDLER), (void *)script_rng_stack_event))) {
        goto refuse;
    }
    script_rng_mode = mode;
    script_rng_mask = mask;
    script_rng_rows = rows;
    script_rng_options = options;
    script_rng_exec_owned = exec_owned;
    script_rng_armed = 1;
    script_rng_cache_flush();
    script_rng_clock_start();
    InterlockedExchange(&script_rng_active, 1);
    return 1;
refuse:
    script_rng_unswap();
    if (exec_owned) {
        npc_exec_restore();
    }
    return 0;
}
#endif
/* Open scopes still restore their own words; the ExecState_Run entry is
 * restored with the interrupt hooks (npc_exec_restore). */
static void script_rng_restore(void) {
    script_rng_load.deaf = NULL; /* a stop between a joiner's load and its admission */
    script_rng_load.made = 0;    /* the next load's 'player made' is heard */
    if (!script_rng_armed) {
        return;
    }
    InterlockedExchange(&script_rng_active, 0);
    script_rng_restored = script_rng_unswap();
}

/* ---- Status row ---- */

/* The row's entry counts: by source, then the reasons entries went unkeyed. */
static void script_rng_status_sources(status_row *row) {
    status_i64(row, "entries",
               script_rng_sources[SR_EXEC] + script_rng_sources[SR_RANGE] + script_rng_sources[SR_EVENT] +
                       script_rng_sources[SR_STACK] + script_rng_sources[SR_CUE] +
                       script_rng_sources[SR_TIMED] + script_rng_sources[SR_WAIT] +
                       script_rng_sources[SR_RAISE]);
    status_i64(row, "exec", script_rng_sources[SR_EXEC]);
    status_i64(row, "range", script_rng_sources[SR_RANGE]);
    status_i64(row, "event", script_rng_sources[SR_EVENT]);
    status_i64(row, "stack", script_rng_sources[SR_STACK]);
    status_i64(row, "cue", script_rng_sources[SR_CUE]);
    status_i64(row, "timed", script_rng_sources[SR_TIMED]);
    status_i64(row, "wait", script_rng_sources[SR_WAIT]);
    status_i64(row, "raise", script_rng_sources[SR_RAISE]);
    status_i64(row, "outer", script_rng_outer);
    status_i64(row, "child", script_rng_child);
    status_i64(row, "same", script_rng_same);
    status_i64(row, "nested_unkeyed", script_rng_nested_unkeyed);
    status_i64(row, "unkeyed", script_rng_unkeyed);
    status_i64(row, "unreadable", script_rng_why[SR_UNREADABLE]);
    status_i64(row, "unmapped", script_rng_why[SR_UNMAPPED]);
    status_i64(row, "unnamed", script_rng_why[SR_UNNAMED]);
    status_i64(row, "foreign", script_rng_why[SR_FOREIGN]);
    status_i64(row, "masked", script_rng_why[SR_MASKED]);
}
/* The current and the last tick's tallies. */
static void script_rng_status_tallies(status_row *row, const script_rng_tally *t, const script_rng_tally *l) {
    status_u64(row, "cur_tick", t->tick);
    status_uint(row, "cur_entries", t->entries);
    status_uint(row, "cur_outer", t->outer);
    status_uint(row, "cur_child", t->child);
    status_uint(row, "cur_unkeyed", t->unkeyed);
    status_u64(row, "cur_draws", t->draws);
    status_uint(row, "cur_unknown", t->unknown);
    status_hex64(row, "cur_keyset", t->keyset);
    status_hex64(row, "cur_drawset", t->drawset);
    status_u64(row, "last_tick", l->tick);
    status_uint(row, "last_entries", l->entries);
    status_uint(row, "last_outer", l->outer);
    status_uint(row, "last_child", l->child);
    status_uint(row, "last_unkeyed", l->unkeyed);
    status_u64(row, "last_draws", l->draws);
    status_uint(row, "last_unknown", l->unknown);
    status_hex64(row, "last_keyset", l->keyset);
    status_hex64(row, "last_drawset", l->drawset);
}
static int script_rng_status(char *out, size_t cap) {
    LONG64 cursor = InterlockedCompareExchange64(&script_rng_cursor, 0, 0);
    LONG64 dropped = cursor > (LONG64)SCRIPT_RNG_RING ? cursor - (LONG64)SCRIPT_RNG_RING : 0;
    const script_rng_tally *t = &script_rng_now, *l = &script_rng_last;
    status_row row = status_begin(out, cap);
    status_int(&row, "installed", script_rng_armed);
    status_int(&row, "active", script_rng_active);
    status_int(&row, "mode", script_rng_mode);
    status_uint(&row, "mask", script_rng_mask);
    status_int(&row, "restored", script_rng_restored);
    status_int(&row, "exec_hook", npc_exec_installed);
    status_int(&row, "exec_owned", script_rng_exec_owned);
    status_int(&row, "cue_slot", script_rng_cue_installed);
    status_int(&row, "stack_slot", script_rng_stack_installed);
    script_rng_status_sources(&row);
    status_i64(&row, "table_full", script_rng_table_full);
    status_i64(&row, "threads", script_rng_threads);
    status_uint(&row, "depth_max", script_rng_depth_max);
    status_uint(&row, "names", script_rng_name_count);
    status_i64(&row, "restores", script_rng_restores);
    status_i64(&row, "failures", script_rng_failures);
    status_i64(&row, "records", cursor);
    status_i64(&row, "dropped", dropped);
    status_uint(&row, "ring", SCRIPT_RNG_RING);
    status_u64(&row, "draws", script_rng_draws);
    status_i64(&row, "draws_unknown", script_rng_draws_unknown);
    script_rng_status_tallies(&row, t, l);
    status_int(&row, "rows", script_rng_rows);
    status_u64(&row, "self_us", script_rng_us(script_rng_self));
    status_u64(&row, "cur_self_us", script_rng_us(t->self));
    status_u64(&row, "last_self_us", script_rng_us(l->self));
    status_i64(&row, "ai_hits", script_rng_ai_hits);
    status_i64(&row, "ai_misses", script_rng_ai_misses);
    status_int(&row, "identity_sealed", world_identity_sealed);
    status_i64(&row, "created", script_rng_created);
    status_uint(&row, "options", script_rng_options);
    status_i64(&row, "unmapped_keyed", script_rng_unmapped_keyed);
    status_i64(&row, "unkeyed_rows", script_rng_unkeyed_rows);
    status_i64(&row, "cue_refused", InterlockedCompareExchange64(&cue_path_refusals, 0, 0));
    status_text(&row, "cue_refusal", cue_path_refusal);
    status_hex64(&row, "wakes", script_rng_wake_digest);
    status_append_text(&row, ":");
    status_append_u64(&row, script_rng_wake_steps);
    status_hex64(&row, "ai_wakes", script_rng_ai_digest);
    status_append_text(&row, ":");
    status_append_u64(&row, script_rng_ai_steps);
    status_u64(&row, "wake_last", script_rng_wake_last.tick);
    for (unsigned i = SR_EXEC; i < SR_SOURCES; ++i) {
        status_append_text(&row, i == SR_EXEC ? ":" : "/");
        status_append_uint(&row, script_rng_wake_last.src[i]);
    }
    status_u64(&row, "ai_last", script_rng_ai_last.tick);
    status_append_text(&row, ":");
    status_append_uint(&row, script_rng_ai_last.exec_outer);
    status_append_text(&row, ":");
    status_append_hex64(&row, script_rng_ai_last.exec_keyset);
    return status_end(&row);
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/scripts/md/script_rng_hooks/rust_check.h"
#endif
#else
#include "determinism/scripts/md/script_rng_hooks/rust.h"
#endif
