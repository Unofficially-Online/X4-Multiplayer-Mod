/* Interrupt origin: which known X4 call started an AI interrupt run, for diagnostics.
 * An address alone proves no caller. Only nine direct calls of the run-range entry, checked byte for byte in
 * pinned functions while our AI and interrupt patches hold, get a portable caller.
 * Prepared by the NPC pilot watch and the registry origin trace; needs native_gate_ai_diag and
 * native_gate_interrupt_diag (both on in every session). Read-only.
 * Limits: one failed check withdraws the portable callers for the rest of the session.
 * History: docs/native/history/interrupt_origin.md */

#ifndef X4MP_RUST_INTERRUPT_ORIGIN /* the C module; Rust: src/native/rust/engine */
/* Entry points (callers named; registry_* in determinism/creation/, creation_trace in diagnostics/traces/).
 *   interrupt_origin_prepare()       npc/npc_pilot.h, registry_origin.h: after the AI and interrupt hooks
 *   interrupt_origin_read(address)   interrupt.h, registry_origin.h, registry_creation.h, creation_trace.h
 *   interrupt_origin_owned()         registry_origin.h, registry_creation.h: our two patches still hold */

/* ---- Known call sites ---- */

#include "determinism/scripts/interrupt_origin/types.h"
static const interrupt_callsite interrupt_callsites[] = {
        {0x10662ef, {0xe8, 0xf1, 0x29, 0xaf, 0xff}}, {0x1066d8d, {0xe8, 0x53, 0x1f, 0xaf, 0xff}},
        {0x1066dc6, {0xe8, 0x1a, 0x1f, 0xaf, 0xff}}, {0x106b082, {0xe8, 0x5e, 0xdc, 0xae, 0xff}},
        {0x106d8db, {0xe8, 0x05, 0xb4, 0xae, 0xff}}, {0x106e2f4, {0xe8, 0xec, 0xa9, 0xae, 0xff}},
        {0x106e34f, {0xe8, 0x91, 0xa9, 0xae, 0xff}}, {0x106fef1, {0xe8, 0xef, 0x8d, 0xae, 0xff}},
        {0x10a7996, {0xe8, 0x4a, 0x13, 0xab, 0xff}},
};
static int interrupt_origin_ready;

/* ---- Ownership and pins ---- */

static int interrupt_origin_owned(void) {
    unsigned __int128 ai_word = 0;
    uint64_t irq_word = 0;
    return ai_installed && interrupt_installed && read_local(X4P(AI_WORD), &ai_word, 16) &&
           ai_word == ai_patched_word && read_local(X4P(INTERRUPT_ENTRY), &irq_word, 8) &&
           irq_word == interrupt_patched_word;
}
static int interrupt_origin_pinned(void) {
    unsigned char director[5134], irq[743];
    if (!interrupt_origin_owned() || !read_local(X4P(X4_RVA_AI_DIRECTOR_MOVE), director, sizeof(director)) ||
        !read_local(X4P(INTERRUPT_ENTRY), irq, sizeof(irq))) {
        return 0;
    }
    /* Only exact patches this gate owns may be undone for hashing. */
    memcpy(director + AI_WORD - X4_RVA_AI_DIRECTOR_MOVE, &ai_original_word, 16);
    memcpy(irq, &interrupt_original_word, 8);
    if (!hash_ok(director, sizeof(director),
                 "360cdc20473b7acde457f95c71540da76295a706b8e7509d9b8466a19e706018") ||
        !hash_ok(irq, sizeof(irq), "4ceef100cc2a6436c60f61363cfd00b94fb43caf4d9285a95bff8b6aa3147cd3") ||
        !hash_ok(X4P(X4_RVA_AI_SCRIPT_CONTEXT_RAISE_ORDER_PARAM_EVENT), 742,
                 "eff3e06f02e6ccad956ee15fef010d3715582fa91cb765850e0fb8dba6fc5f53") ||
        !hash_ok(X4P(0x1066ba0), 613, "ab00b7598d2b6cce00d9d0135844f47bd2c9a94d9a9fcc1cf9508a994a8d9434") ||
        !hash_ok(X4P(X4_RVA_AI_DIRECTOR_APPLY_PATCHES_TO_CONTEXTS), 460,
                 "fd0ae7e962d43c2ef060800ecd6e15dc449bdcc687a7fd2e597c5e02f9ef2091") ||
        !hash_ok(X4P(X4_RVA_AI_DIRECTOR_ABORT_CONTEXT_STACK), 639,
                 "ce77f18afebac5c16a182b5306fcca94255fa7f4a8e2b8c1b43392ebbcb57849") ||
        !hash_ok(X4P(X4_RVA_INCLUDE_INTERRUPT_ACTIONS_ACTION_EXECUTE), 464,
                 "7b310ca736662b45f51e00ec22a67756000f5d64f4f313e432047800fcdb7e06")) {
        return 0;
    }
    for (unsigned i = 0; i < sizeof(interrupt_callsites) / sizeof(*interrupt_callsites); i++) {
        unsigned char bytes[5];
        const interrupt_callsite *site = &interrupt_callsites[i];
        if (!read_local(X4P(site->caller) - 5, bytes, 5) ||
            memcmp(bytes, X4EXPECT(site->caller - 5, site->call, 5), 5)) {
            return 0;
        }
    }
    return interrupt_origin_owned();
}

/* ---- Reading a caller ---- */

/* After the AI and interrupt hooks are installed. A later failed check withdraws every portable caller. */
static __attribute__((unused)) int interrupt_origin_prepare(void) {
    interrupt_origin_ready = interrupt_origin_pinned();
    return interrupt_origin_ready;
}
static __attribute__((unused)) interrupt_origin interrupt_origin_read(uintptr_t address) {
    interrupt_origin result = {0, 0, 3}; /* Outside the image or unverified; never one of our adapters. */
    if (address < (uintptr_t)image || address >= (uintptr_t)X4P(X4_RVA_IMAGE_END)) {
        return result;
    }
    result.raw = X4R(address);
    result.source = 2; /* Unknown image call. */
    for (unsigned i = 0; i < sizeof(interrupt_callsites) / sizeof(*interrupt_callsites); i++) {
        const interrupt_callsite *site = &interrupt_callsites[i];
        if (result.raw != site->caller) {
            continue;
        }
        unsigned char bytes[5];
        result.source = 4; /* A known site whose bytes or ownership did not verify. */
        if (interrupt_origin_ready && interrupt_origin_owned() &&
            read_local(X4P(site->caller) - 5, bytes, 5) && !memcmp(bytes, site->call, 5)) {
            result.caller = site->caller;
            result.source = 1;
        }
        break;
    }
    return result;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "determinism/scripts/interrupt_origin/rust_check.h"
#endif
#else
#include "determinism/scripts/interrupt_origin/rust.h"
#endif
