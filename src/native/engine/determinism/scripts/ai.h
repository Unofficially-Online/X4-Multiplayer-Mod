/* AI: the hook on X4's AI script runs; it finds the registered actor each run belongs to.
 * AIDirector::Move calls ExecState_Run for every AI script it runs, and that one call comes here first. From
 * the script's context we walk its entity's parents to a registered fixture actor and keep a sample per actor
 * and tick; the script itself runs unchanged. The radar, interrupt, origin and creation modules build on it.
 * Turn on: native_gate_ai_diag (on in every session); native_gate_ai_rng (excluded) keyed the fixture draws.
 * Limits: needs CMPXCHG16B; a failed install is stop 29, a failure while keyed stop 30.
 * History: docs/native/history/ai.md */

#ifndef X4MP_RUST_AI /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers in core/gate.c unless named).
 * The gate.* methods are in determinism/scripts/lua/ai_lua.h.
 *   ai_install(seed), ai_restore()   the boot, before the load; the stop
 *   ai_run(exec)                     called by X4: the patched call in AIDirector::Move (thunk slot 128)
 *   ai_actor(context)                scripts/interrupt.h, the radar: the fixture actor of a script
 *   ai_script(), ai_script_with()    a script's name and hash; md/script_rng.h passes its guarded reader
 *   ai_origin_consume(exec)          npc/npc_provenance.h: the verified caller of one interpreter call
 *   ai_current_rng()                 also event_order.h
 *   lua_ai                           one row per actor */

/* ---- Samples and state ---- */

#include "core/script_cuts.h"
#include "determinism/scripts/ai/types.h"
static ai_sample ai_samples[ACTOR_CAPACITY];
#include "determinism/scripts/ai/c_shared.h"

/* ---- Verified interpreter dispatch (diagnostic provenance) ---- */

/* A marker lives only around our exact call of X4's interpreter and is consumed once, before it runs. */
static int ai_origin_identity(void *exec, uintptr_t *value, uint64_t *id) {
    unsigned tag = 0;
    return exec && x4_exec_state_read_context_type_at((unsigned char *)exec, &tag, 4) &&
           tag == X4_AI_SCRIPT_CONTEXT_REF_TYPE_AI_SCRIPT_CONTEXT &&
           x4_exec_state_read_context_data_at((unsigned char *)exec, value, 8) &&
           *value >= X4_OFF_AI_SCRIPT_CONTEXT_SCRIPT_REF_BASE &&
           read_local(
                   (void *)(*value - X4_OFF_AI_SCRIPT_CONTEXT_SCRIPT_REF_BASE + X4_OFF_AI_SCRIPT_CONTEXT_ID),
                   id, 8) &&
           *id;
}
static int ai_origin_same(const ai_origin_frame *frame, void *exec) {
    uintptr_t value = 0;
    uint64_t id = 0;
    return frame && frame->valid && frame->exec == exec && ai_origin_identity(exec, &value, &id) &&
           value == frame->value && id == frame->id;
}
static int ai_origin_begin(ai_origin_frame *frame, void *exec, uintptr_t caller) {
    if (!(boot_options & 281474976710656ULL) || !stats.active || boot_phase != 3 ||
        GetCurrentThreadId() != ui_thread) {
        return 0;
    }
    memset(frame, 0, sizeof(*frame));
    frame->previous = ai_origin_current;
    frame->exec = exec;
    unsigned __int128 word = 0;
    frame->valid = ai_installed && caller == (uintptr_t)(X4P(X4_AI_DIRECTOR_MOVE_EXEC_STATE_RUN_RETURN)) &&
                   read_local(X4P(AI_WORD), &word, 16) && word == ai_patched_word &&
                   ai_origin_identity(exec, &frame->value, &frame->id);
    ai_origin_current = frame;
    return 1;
}
static void ai_origin_end(ai_origin_frame *frame, int entered) {
    if (!entered) {
        return;
    }
    if (ai_origin_current != frame) {
        ++ai_failures;
    }
    ai_origin_current = frame->previous;
}
static uint64_t ai_origin_consume(void *exec) {
    ai_origin_dispatch *dispatch = ai_origin_dispatch_current;
    if (!(boot_options & 281474976710656ULL) || !stats.active || boot_phase != 3 ||
        GetCurrentThreadId() != ui_thread || !dispatch || dispatch->consumed ||
        dispatch->owner != ai_origin_current || !ai_origin_same(dispatch->owner, exec)) {
        return 0;
    }
    dispatch->consumed = 1;
    return X4_AI_DIRECTOR_MOVE_EXEC_STATE_RUN_RETURN;
}
static void ai_call_original(ai_run_fn original, void *exec) {
    if (!(boot_options & 281474976710656ULL) || !stats.active || boot_phase != 3 ||
        GetCurrentThreadId() != ui_thread || original != (ai_run_fn)(X4P(AI_ORIGINAL)) ||
        !ai_origin_same(ai_origin_current, exec)) {
        original(exec);
        return;
    }
    ai_origin_dispatch dispatch = {ai_origin_dispatch_current, ai_origin_current, 0};
    ai_origin_dispatch_current = &dispatch;
    original(exec);
    if (ai_origin_dispatch_current != &dispatch || !dispatch.consumed) {
        ++ai_failures;
    }
    ai_origin_dispatch_current = dispatch.previous;
}
/* Calls X4's interpreter exactly once; any enclosing read-only observer may be handed it. */
static void ai_dispatch_original(void *exec) {
    ai_call_original((ai_run_fn)(X4P(AI_ORIGINAL)), exec);
}

/* ---- Who owns a script ---- */

static unsigned ai_actor(void *context) {
    unsigned char *entity;
    if (!x4_ai_script_context_read_entity_at((unsigned char *)context, &entity, 8)) {
        return 0;
    }
    for (unsigned depth = 0; entity && depth < 16; depth++) {
        uint64_t id;
        if (!x4_component_read_runtime_id_at(entity, &id, 8)) {
            return 0;
        }
        for (unsigned i = 0; i < ACTOR_CAPACITY; i++) {
            if (entity == actor_components[i] && id == actor_ids[i]) {
                return i + 1;
            }
        }
        unsigned char *next;
        if (!x4_component_read_parent_at(entity, &next, 8) || next == entity) {
            return 0;
        }
        entity = next;
    }
    return 0;
}
/* One script-name decoder for any reader like read_local (the script RNG passes its guarded read). */
static uint64_t ai_script_with(ai_script_reader read, void *context, char text[96]) {
    unsigned char *script;
    char str[32];
    uint64_t size, capacity;
    const char *data;
    if (!read((unsigned char *)context + X4_OFF_AI_SCRIPT_CONTEXT_SCRIPT, &script, 8) || !script ||
        !read(script + X4_OFF_AI_SCRIPT_NAME, str, 32)) {
        return 0;
    }
    memcpy(&size, str + X4_OFF_STD_STRING_SIZE, 8);
    memcpy(&capacity, str + X4_OFF_STD_STRING_CAPACITY, 8);
    if (!size || size >= 96 || capacity < size || capacity > 4096) {
        return 0;
    }
    if (capacity < 16) {
        data = (const char *)script + X4_OFF_AI_SCRIPT_NAME;
    } else {
        memcpy(&data, str, 8);
    }
    if (!read(data, text, (size_t)size)) {
        return 0;
    }
    text[size] = 0;
    uint64_t hash = 14695981039346656037ULL;
    for (unsigned i = 0; i < size; i++) {
        unsigned char c = (unsigned char)text[i];
        if (c < 32 || c > 126 || c == '|' || c == ' ') {
            return 0;
        }
        hash = (hash ^ c) * 1099511628211ULL;
    }
    return hash;
}
static uint64_t ai_script(void *context, char text[96]) {
    return ai_script_with(read_local, context, text);
}

/* ---- The run ---- */

static void ai_execute(ai_run_fn original, ai_sample *s, unsigned actor, uint64_t *rng, void *exec) {
    uint64_t saved = rng ? *rng : 0;
    const int restore_rng = ai_seeded && rng;
    __try {
        if (restore_rng) {
            *rng = actor_seed(0x41495f5343524950ULL, stats.issued, actor, s->script_hash, s->calls,
                              s->pc_before);
        }
        s->rng_before = rng ? *rng : 0;
        original(exec);
        s->rng_after = rng ? *rng : 0;
    } __finally {
        DWORD error = GetLastError();
        if (restore_rng) {
            *rng = saved;
        }
        if (AbnormalTermination()) {
            InterlockedIncrement64((volatile LONG64 *)&ai_failures);
        }
        SetLastError(error);
    }
}
/* The thread's RNG word, taken fresh right before ai_execute. noinline keeps MinGW's NtCurrentTeb out of a
 * Clang SEH funclet. */
static __attribute__((noinline)) uint64_t *ai_current_rng(void) {
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return tls && tls[0] ? (uint64_t *)((unsigned char *)tls[0] + X4_OFF_THREAD_STATE_RNG_STATE) : NULL;
}
/* Fast 30-pointer check (4 cache lines, branchless): 0 when no fixture actor is registered. */
static int ai_has_any_actor(void) {
    uintptr_t any = 0;
    for (unsigned i = 0; i < ACTOR_CAPACITY; i++) {
        any |= (uintptr_t)actor_components[i];
    }
    return any != 0;
}
static __attribute__((noinline)) void ai_run(void *exec) {
    if (!(boot_options & 281474976710656ULL) && !ai_has_any_actor() && x4_script_cut(SCRIPT_CUT_RUN)) {
        ((ai_run_fn)(X4P(AI_ORIGINAL)))(exec);
        return;
    }
    uintptr_t caller = (uintptr_t)__builtin_return_address(0);
    ai_origin_frame frame;
    int entered = ai_origin_begin(&frame, exec, caller);
    ai_run_fn original = ai_dispatch_original;
    __try {
        unsigned char *es = exec;
        uint32_t tag;
        uintptr_t value;
        if (!stats.active || boot_phase != 3 || GetCurrentThreadId() != ui_thread ||
            !x4_exec_state_read_context_type_at(es, &tag, 4) ||
            tag != X4_AI_SCRIPT_CONTEXT_REF_TYPE_AI_SCRIPT_CONTEXT ||
            !x4_exec_state_read_context_data_at(es, &value, 8) ||
            value < X4_OFF_AI_SCRIPT_CONTEXT_SCRIPT_REF_BASE) {
            original(exec);
            goto done;
        }
        void *context = (void *)(value - X4_OFF_AI_SCRIPT_CONTEXT_SCRIPT_REF_BASE);
        unsigned actor = ai_actor(context);
        if (!actor) {
            original(exec);
            goto done;
        }
        ai_sample *s = &ai_samples[actor - 1];
        char script[96] = {0};
        uint64_t hash = ai_script(context, script);
        if (!hash) {
            ++ai_failures;
            original(exec);
            goto done;
        }
        if (s->tick != stats.issued) {
            s->tick = stats.issued;
            s->calls = 0;
        }
        ++s->calls;
        ++ai_calls;
        s->script_hash = hash;
        strcpy(s->script, script);
        memcpy(&s->pc_before, es + X4_OFF_EXEC_STATE_PROGRAM_COUNTER, 8);
        uint64_t *rng = ai_current_rng();
        if (!rng) {
            ++ai_failures;
        }
        ai_execute(original, s, actor, rng, exec);
        memcpy(&s->pc_after, es + X4_OFF_EXEC_STATE_PROGRAM_COUNTER, 8);
    done:;
    } __finally {
        if (AbnormalTermination()) {
            ++ai_failures;
        }
        ai_origin_end(&frame, entered);
    }
}

/* ---- Patch ---- */

#include "determinism/scripts/ai/c_kept_swap.h"

static int ai_install(int seed) {
    if (!boot_mode || !IsProcessorFeaturePresent(PF_COMPARE_EXCHANGE128) ||
        !hash_ok(X4P(X4_RVA_AI_DIRECTOR_MOVE_EXEC_STATE_RUN_CALL_REGION), 48,
                 "fad322a196c7bfa17c02d56cf2e0c1ff711a3e81dc61573d16314c19f8cfe20a") ||
        !hash_ok(X4P(AI_ORIGINAL), 303, "7509510d2582f326fb87c58a23b715d1f7499577bf681c67377347314e3aa759")) {
        return 0;
    }
    unsigned char *stub = thunk + 128;
    if (!thunk_slot_ready(128)) {
        return 0;
    }
    intptr_t distance = (intptr_t)stub - (intptr_t)(X4P(X4_AI_DIRECTOR_MOVE_EXEC_STATE_RUN_RETURN));
    if (distance < INT32_MIN || distance > INT32_MAX) {
        return 0;
    }
    memcpy(&ai_original_word, X4P(AI_WORD), 16);
    ai_patched_word = ai_original_word;
    int32_t relative = (int32_t)distance;
    memcpy((unsigned char *)&ai_patched_word + 7, &relative, 4);
    if (!ai_swap(ai_original_word, ai_patched_word)) {
        return 0;
    }
    ai_seeded = seed;
    ai_installed = 1;
    ai_full_layout_verified = 1;
    return 1;
}
static void ai_restore(void) {
    if (!ai_installed) {
        return;
    }
    ai_restored = ai_swap(ai_patched_word, ai_original_word);
    if (ai_restored) {
        ai_installed = 0;
    }
}
#else
#include "determinism/scripts/ai/rust.h"
#endif
