/* Thunk emit: writes every stub of the shared thunk page from one table of recipes.
 * Each hooked X4 function gets a slot: a jump to our code, or its copied prologue with jumps back and to us.
 * Runs once at the gate's start, before any X4 entry can reach the page; installers then check their slot.
 * Limits: emitting enables nothing; a feature pins its X4 bytes and registers its unwind data itself.
 * History: docs/native/history/thunk_emit.md */

#ifndef X4MP_RUST_THUNK_EMIT /* the C module; Rust: src/native/rust/engine */
/* Entry points:
 *   thunk_prepare_page(page)         core/gate.c make_thunk_using: once at the gate's start, before RX
 *   thunk_slot_ready(offset)         every hook's installer, at arm: the slot holds its recipe's bytes
 *   thunk_emit_slot, thunk_recipe_at tests (x4/tests/test_thunk_page.h and the modules' own tests)
 * No switches. Slots 2752..2815 are written by the world wait; 2560..2751, 2816..2975, 3648..3711 and
 * 3776..3967 belonged to removed modules. */

#include "x4/thunk_emit/types.h"
#include "x4/thunk_emit/c_shared.h"

#include "x4/thunk_emit/c_kept_jumps.h"

/* ---- Emitting a slot ---- */

static int thunk_recipe_valid(const thunk_recipe *r) {
    if (!r || !r->size || r->size > THUNK_MAX_SLOT_SIZE) {
        return 0;
    }
    switch (r->kind) {
        case THUNK_JUMP:
            return r->size >= 14;
        case THUNK_POINTER:
            return r->size >= 8;
        case THUNK_TRAMPOLINE:
        case THUNK_PAIR:
            return r->prefix_size && r->prefix_size <= sizeof(r->prefix) && r->prefix_size + 14 <= r->size &&
                   (r->kind != THUNK_PAIR ||
                    (r->dispatch >= r->prefix_size + 14 && r->dispatch <= r->size - 14));
        case THUNK_UNWIND_TRAMPOLINE:
        case THUNK_UNWIND_PAIR: {
            const thunk_unwind_recipe *u = thunk_unwind_at(r->offset);
            return u && r->prefix_size == u->prefix_size && r->prefix_size <= sizeof(r->prefix) &&
                   u->info_offset >= r->prefix_size + 13 && u->info_offset <= r->size &&
                   u->info_size <= r->size - u->info_offset &&
                   (r->kind != THUNK_UNWIND_PAIR ||
                    (r->dispatch >= r->prefix_size + 13 && r->dispatch <= r->size - 14 &&
                     (r->dispatch + 14 <= u->info_offset || r->dispatch >= u->info_offset + u->info_size)));
        }
        case THUNK_NESTED:
            return r->size >= 17;
        case THUNK_DEADLINE:
        case THUNK_READY:
            return r->size == 320;
        default:
            return 0;
    }
}
#include "x4/thunk_emit/c_kept_emit.h"

/* ---- Page preparation ---- */

/* Every slot from the table, then the slots other modules own; the page is still ours alone. */
static int thunk_prepare_page(unsigned char *page) {
    if (!page) {
        return 0;
    }
    memset(page, 0, THUNK_PAGE_SIZE);
    unsigned end = 0;
    for (unsigned i = 0; i < sizeof(thunk_recipes) / sizeof(*thunk_recipes); i++) {
        const thunk_recipe *r = &thunk_recipes[i];
        if (r->offset < end || r->offset > THUNK_PAGE_SIZE || r->size > THUNK_PAGE_SIZE - r->offset ||
            !thunk_emit_slot(page + r->offset, r)) {
            return 0;
        }
        end = r->offset + r->size;
    }
#ifdef WORLD_WAIT_ENTRY
    world_wait_prepare_thunk(page); /* Separately owned 2752..2815. */
#endif
    return 1;
}

/* ---- Slot checks ---- */

static const thunk_recipe *thunk_recipe_at(unsigned offset) {
    for (unsigned i = 0; i < sizeof(thunk_recipes) / sizeof(*thunk_recipes); i++) {
        const thunk_recipe *r = &thunk_recipes[i];
        if (r->offset == offset) {
            return r;
        }
    }
    return NULL;
}
/* The slot holds what its recipe emits; installers check this before they aim X4 at it. */
static int thunk_slot_ready(unsigned offset) {
    unsigned char expected[THUNK_MAX_SLOT_SIZE];
    const thunk_recipe *r = thunk_recipe_at(offset);
    return r && thunk_emit_slot(expected, r) && thunk_bytes_match(offset, expected, r->size);
}

#ifdef X4_RUST_BRIDGE
#include "x4/thunk_emit/c_kept_page.h"
#endif
#ifdef X4MP_RUST_SHELL_CHECK
#include "x4/thunk_emit/rust_check.h"
#endif
#else
#include "x4/thunk_emit/rust.h"
#endif
