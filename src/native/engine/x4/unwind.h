/* Unwind: stack walks that cross the gate's stub pages, and the unwind entries that make that possible.
 * Windows' own walk stops at the first stub; each stub that calls out gets a version 2 unwind entry.
 * unwind_capture walks through them with RtlVirtualUnwind, using recipes it keeps per return address.
 * Always on (Windows gate); native_gate_unwind_fast (on) compares every 256th walk with a full one.
 * Limits: X4's exception handlers in a frame a stub was jumped from are not described.
 * History: docs/native/history/unwind.md */

#ifndef X4MP_RUST_UNWIND /* the C module; Rust: src/native/rust/engine */
/* How it works. A stub's entry holds its own pushes and allocations and, when X4 jumped to it from inside a
 * function, the unwind codes X4's unwinder applies at that site, read from the image's .pdata (chains
 * flattened, saves moved by the stub's own stack). From the stub's call a walk goes on to the function's
 * caller as it would from the site. The unwind information lives on arenas within reach of the stubs.
 * A return address's first full unwind is kept as a recipe (frame size, register saves) for later walks.
 * A jumped-to stub needs a nop behind its call when an add rsp, a pop or a jmp follows it: Wine reads those as a
 * function's end whatever the unwind information says (Windows does not, for version 2) and then takes a word of
 * X4's frame for the return address. */

/* Entry points (Windows gate):
 *   unwind_stub_add(name, begin, size, site, ops, n)  at arm, by each of 13 modules whose stubs call out
 *                                                     (fp_redirect_win, npc_deadline, contact_orient, ...)
 *   unwind_stub_add_in(base, ...)                     the same on the image base a module holds
 *                                                     (pilot_present, pilot_stock_view, player_settings,
 *                                                     ui_replay)
 *   unwind_capture(skip, n, frames, hash)             every stack test, any thread (about 26 modules:
 *                                                     view_points, anim_listeners, runtime_ids, ui_lazy, ...)
 *   unwind_compare_note(test, ...)                    the four stack tests that native_gate_unwind_compare
 *                                                     decides twice
 *   unwind_page_free(page, size)                      tests, before they free a stub page
 *   unwind_status, unwind_row(i)                      x4/lua/unwind_lua.h: gate.unwind_status(), _row(i)
 *   unwind_audit_scan, unwind_audit_row(i)            x4/lua/unwind_lua.h: gate.unwind_audit(), _audit_row(i)
 */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua; none in the play or join overlays).
 *   native_gate_unwind_fast     on (the gate's own value): kept recipes, every 256th walk compared;
 *                               false off; 'verify' every walk compared. A difference turns the recipes off.
 *   native_gate_unwind_compare  diagnostic, off: each stack test also decided on Windows' own walk
 *   native_gate_unwind_audit    diagnostic, off: UNWIND_AUDIT rows of the executable regions at tick 300
 */

#include "x4/unwind/c_shared.h"

/* The directory the image's headers must name: a test's synthetic one, else the running build's. */
static int unwind_pdata_own(void) {
    return unwind_pdata_rva == UNWIND_PDATA_RVA && unwind_pdata_size == UNWIND_PDATA_SIZE;
}
static uint32_t unwind_pdata_rva_now(void) {
    return unwind_pdata_own() ? x4_builds[x4_build].pdata_rva : unwind_pdata_rva;
}
static uint32_t unwind_pdata_size_now(void) {
    return unwind_pdata_own() ? x4_builds[x4_build].pdata_size : unwind_pdata_size;
}

/* ---- X4's own unwind information ---- */

/* The image's function table: its exception directory. Headers are checked where the image has them; tests
 * map sections only. */
static const RUNTIME_FUNCTION *unwind_image_table(const unsigned char *base, unsigned *count) {
    if (!base) {
        return NULL;
    }
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    if (read_local(base, &dos, sizeof(dos)) && dos.e_magic == IMAGE_DOS_SIGNATURE) {
        if (!read_local(base + dos.e_lfanew, &nt, sizeof(nt)) || nt.Signature != IMAGE_NT_SIGNATURE ||
            nt.OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR64_MAGIC ||
            nt.OptionalHeader.NumberOfRvaAndSizes <= IMAGE_DIRECTORY_ENTRY_EXCEPTION) {
            return NULL;
        }
        const IMAGE_DATA_DIRECTORY *d = &nt.OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXCEPTION];
        if (d->VirtualAddress != unwind_pdata_rva_now() || d->Size != unwind_pdata_size_now()) {
            return NULL;
        }
    }
    *count = unwind_pdata_size_now() / sizeof(RUNTIME_FUNCTION);
    return (const RUNTIME_FUNCTION *)(base + unwind_pdata_rva_now());
}
/* 1 the image has its function table, 0 its headers name another (refused), -1 none at all: no headers and no
 * table that looks like X4's (the synthetic regions of tests). */
static int unwind_image_has_table(const unsigned char *base) {
    unsigned count = 0;
    const RUNTIME_FUNCTION *t = unwind_image_table(base, &count);
    RUNTIME_FUNCTION first;
    IMAGE_DOS_HEADER dos;
    if (!t) {
        return 0;
    }
    if (read_local(base, &dos, sizeof(dos)) && dos.e_magic == IMAGE_DOS_SIGNATURE) {
        return 1;
    }
    /* a mapped copy without headers: the table must look like X4's (else a test's region) */
    RUNTIME_FUNCTION last;
    return read_local(t, &first, sizeof(first)) && read_local(t + count - 1, &last, sizeof(last)) &&
                           first.BeginAddress >= 0x1000u && first.BeginAddress < first.EndAddress &&
                           last.BeginAddress < last.EndAddress && last.EndAddress <= 0x6fa9000u &&
                           first.UnwindData >= 0x1000u && first.UnwindData < 0x6fa9000u
                   ? 1
                   : -1;
}
/* The function table entry holding rva (a chained function's fragment is its own entry); NULL if none. */
static const RUNTIME_FUNCTION *unwind_image_function(const unsigned char *base, uint32_t rva) {
    unsigned count = 0;
    const RUNTIME_FUNCTION *t = unwind_image_table(base, &count);
    if (!t) {
        return NULL;
    }
    unsigned lo = 0, hi = count;
    while (lo < hi) {
        const unsigned mid = lo + (hi - lo) / 2;
        RUNTIME_FUNCTION f;
        if (!read_local(&t[mid], &f, sizeof(f))) {
            return NULL;
        }
        if (rva < f.BeginAddress) {
            hi = mid;
        } else if (rva >= f.EndAddress) {
            lo = mid + 1;
        } else {
            return &t[mid];
        }
    }
    return NULL;
}
/* Slots of one unwind code; 0 for one this module does not copy (version 2's epilogue codes, old 6 and 7). */
static unsigned unwind_code_slots(const unsigned char *code) {
    switch (code[1] & 15) {
        case 0:
        case 2:
        case 3:
        case 10:
            return 1;
        case 1:
            return (code[1] >> 4) ? 3u : 2u;
        case 4:
        case 8:
            return 2;
        case 5:
        case 9:
            return 3;
        default:
            return 0;
    }
}
/* The codes X4's unwinder applies in the frame of rva's function at rva (its own prologue up to rva, every
 * chained parent whole), in order, each CodeOffset 0. frame = the frame register byte of the level whose
 * SET_FPREG is among them; root = the function's first fragment. 0 when the function table has no entry or
 * the information is not one to copy. */
static int unwind_frame_codes(const unsigned char *base, uint32_t rva, unsigned char *codes,
                              unsigned capacity, unsigned *slots, unsigned *frame, uint32_t *root) {
    const RUNTIME_FUNCTION *at = unwind_image_function(base, rva);
    RUNTIME_FUNCTION f;
    if (!at || !read_local(at, &f, sizeof(f))) {
        return 0;
    }
    const uint32_t offset = rva - f.BeginAddress;
    unsigned n = 0, frame_info = 0;
    for (unsigned level = 0;; level++) {
        unsigned char head[4], code[2 * 256 + 16];
        if (level > 32 || !read_local(base + f.UnwindData, head, 4)) {
            return 0;
        }
        const unsigned version = head[0] & 7, flags = head[0] >> 3, prolog = head[1], count = head[2];
        if (version != 1 ||
            !read_local(base + f.UnwindData + 4, code,
                        2u * count + (flags & UNW_FLAG_CHAININFO ? 2u * (count & 1u) + sizeof(f) : 0u))) {
            return 0;
        }
        for (unsigned i = 0; i < count;) {
            const unsigned s = unwind_code_slots(code + 2 * i);
            if (!s || i + s > count) {
                return 0;
            }
            if (level || offset >= prolog || code[2 * i] <= offset) {
                if (n + s > capacity) {
                    return 0;
                }
                memcpy(codes + 2 * n, code + 2 * i, 2 * s);
                codes[2 * n] = 0;
                if ((code[2 * i + 1] & 15) == 3) {
                    if (frame_info && frame_info != head[3]) {
                        return 0;
                    }
                    frame_info = head[3];
                }
                n += s;
            }
            i += s;
        }
        if (!(flags & UNW_FLAG_CHAININFO)) {
            break;
        }
        memcpy(&f, code + 2u * (count + (count & 1u)), sizeof(f));
    }
    *slots = n;
    *frame = frame_info;
    *root = f.BeginAddress;
    return 1;
}

/* ---- The stub's own frame ---- */

/* ops in the stub's order, encoded innermost first; prolog = the last op's end. */
static int unwind_own_codes(const unwind_op_t *ops, unsigned count, unsigned char *codes, unsigned capacity,
                            unsigned *slots, unsigned *prolog, unsigned *frame) {
    unsigned n = 0;
    *prolog = 0;
    *frame = 0;
    for (unsigned j = count; j-- > 0;) {
        const unwind_op_t *o = &ops[j];
        if (j + 1 < count && ops[j + 1].at < o->at) {
            return 0;
        }
        if (o->at > *prolog) {
            *prolog = o->at;
        }
        if (o->op == UNWIND_OP_PUSH) {
            if (o->value > 15 || n + 1 > capacity) {
                return 0;
            }
            codes[2 * n] = o->at;
            codes[2 * n + 1] = (unsigned char)(0 | (o->value << 4));
            n += 1;
        } else if (o->op == UNWIND_OP_ALLOC) {
            const unsigned bytes = o->value;
            if (!bytes || bytes % 8) {
                return 0;
            }
            if (bytes <= 128) {
                if (n + 1 > capacity) {
                    return 0;
                }
                codes[2 * n] = o->at;
                codes[2 * n + 1] = (unsigned char)(2 | (((bytes - 8) / 8) << 4));
                n += 1;
            } else {
                if (n + 2 > capacity) {
                    return 0;
                }
                codes[2 * n] = o->at;
                codes[2 * n + 1] = 1;
                codes[2 * n + 2] = (unsigned char)(bytes / 8);
                codes[2 * n + 3] = (unsigned char)((bytes / 8) >> 8);
                n += 2;
            }
        } else if (o->op == UNWIND_OP_FRAME) {
            if (*frame || (o->value & 15) == UW_RSP || !(o->value & 15) || (o->value >> 4) > 15 ||
                n + 1 > capacity) {
                return 0;
            }
            codes[2 * n] = o->at;
            codes[2 * n + 1] = 3;
            n += 1;
            *frame = o->value & 0xffu;
        } else {
            return 0;
        }
    }
    *slots = n;
    return 1;
}
/* X4's saves (SAVE_NONVOL, SAVE_XMM128) are read at the frame base, which the unwinder takes from the rsp it
 * starts from (no frame register): in a stub, `below` bytes under X4's own. They are rewritten to their far
 * forms with the offset moved by it; the rest stays. 0 when the codes do not fit. */
static int unwind_move_saves(const unsigned char *in, unsigned in_slots, unsigned below, unsigned char *out,
                             unsigned capacity, unsigned *out_slots) {
    unsigned n = 0;
    for (unsigned i = 0; i < in_slots;) {
        const unsigned char *c = in + 2 * i;
        const unsigned op = c[1] & 15, slots = unwind_code_slots(c);
        if (!slots || i + slots > in_slots) {
            return 0;
        }
        if (op == 4 || op == 5 || op == 8 || op == 9) {
            uint32_t offset;
            if (op == 4) {
                offset = (uint32_t)(c[2] | (c[3] << 8)) * 8u;
            } else if (op == 8) {
                offset = (uint32_t)(c[2] | (c[3] << 8)) * 16u;
            } else {
                offset = (uint32_t)c[2] | ((uint32_t)c[3] << 8) | ((uint32_t)c[4] << 16) |
                         ((uint32_t)c[5] << 24);
            }
            offset += below;
            if (n + 3 > capacity) {
                return 0;
            }
            out[2 * n] = c[0];
            out[2 * n + 1] = (unsigned char)((op == 4 || op == 5 ? 5u : 9u) | (c[1] & 0xf0u));
            out[2 * n + 2] = (unsigned char)offset;
            out[2 * n + 3] = (unsigned char)(offset >> 8);
            out[2 * n + 4] = (unsigned char)(offset >> 16);
            out[2 * n + 5] = (unsigned char)(offset >> 24);
            n += 3;
        } else {
            if (n + slots > capacity) {
                return 0;
            }
            memcpy(out + 2 * n, c, 2 * slots);
            n += slots;
        }
        i += slots;
    }
    *out_slots = n;
    return 1;
}
/* How far below X4's rsp the unwinder's frame base lies at a stub's call: its pushes and allocations, or up
 * to its frame register (then that register's offset). */
static unsigned unwind_own_below(const unwind_op_t *ops, unsigned count) {
    unsigned below = 0;
    for (unsigned j = 0; j < count; j++) {
        if (ops[j].op == UNWIND_OP_PUSH) {
            below += 8;
        } else if (ops[j].op == UNWIND_OP_ALLOC) {
            below += ops[j].value;
        } else if (ops[j].op == UNWIND_OP_FRAME) {
            return below - 16u * (ops[j].value >> 4);
        }
    }
    return below;
}

/* ---- Arenas: the unwind information near the stubs ---- */

static int unwind_reach(const unsigned char *a, const unsigned char *b) {
    const uintptr_t x = (uintptr_t)a, y = (uintptr_t)b;
    return (x > y ? x - y : y - x) < 0x70000000u;
}
#include "x4/unwind/c_kept_arena.h"

/* ---- Entries ---- */

static unwind_entry_t *unwind_entry_of(const void *fn) {
    const unsigned char *p = fn, *lo = (const unsigned char *)unwind_entries;
    if (p < lo || p >= lo + sizeof(unwind_entries) || (size_t)(p - lo) % sizeof(unwind_entry_t)) {
        return NULL;
    }
    return (unwind_entry_t *)(uintptr_t)p;
}
static void unwind_fast_new_epoch(void) {
    InterlockedIncrement(&unwind_fast_epoch);
}
#include "x4/unwind/c_kept_drop.h"
/* An entry for the stub at [begin, begin+size), a stub page's code already written. site = the image RVA it
 * is jumped to from (it runs in that function's frame; X4's codes at the site), or 0 when it is called; ops =
 * its own frame in order. Registered once: the same stub again (a rearm) is the same entry; an entry over the
 * same bytes with anything else, or a stale one of a freed page, is replaced. NULL (unwind_why) when it
 * cannot be described; nothing is registered then. */
static unwind_entry_t *unwind_stub_add_in(const unsigned char *base, const char *name,
                                          const unsigned char *begin, unsigned size, uint32_t site,
                                          const unwind_op_t *ops, unsigned count) {
    unsigned char own[2 * UNWIND_SLOTS], theirs[2 * UNWIND_SLOTS];
    unsigned own_n = 0, their_n = 0, prolog = 0, own_frame = 0, their_frame = 0;
    uint32_t root = 0;
    if (!begin || !size || size > 0x10000u) {
        unwind_why = "range";
        return NULL;
    }
    if (!unwind_own_codes(ops, count, own, UNWIND_SLOTS, &own_n, &prolog, &own_frame) || prolog > 255) {
        unwind_why = "own_codes";
        return NULL;
    }
    const int table = site ? unwind_image_has_table(base) : 1;
    if (table < 0) {
        InterlockedIncrement64(&unwind_frameless); /* a test's synthetic region: the stub's own frame only */
    }
    /* site is a 9.00 RVA; the function table and the frame are the running build's (base has its layout) */
    else if (site && !unwind_frame_codes(base, (uint32_t)x4_rva(site), theirs, UNWIND_SLOTS, &their_n,
                                         &their_frame, &root)) {
        unwind_why = "frame_codes";
        return NULL;
    }
    if (own_frame && their_frame) {
        unwind_why = "two_frame_registers";
        return NULL;
    }
    /* the frame base is the stub's rsp (or its frame register): X4's saves sit that much higher */
    if (site && table > 0 && !their_frame) {
        unsigned char moved[2 * UNWIND_SLOTS];
        unsigned moved_n = 0;
        if (!unwind_move_saves(theirs, their_n, unwind_own_below(ops, count), moved, UNWIND_SLOTS,
                               &moved_n)) {
            unwind_why = "frame_codes";
            return NULL;
        }
        memcpy(theirs, moved, 2 * moved_n);
        their_n = moved_n;
    }
    const unsigned slots = own_n + their_n, info_size = 4u + 2u * (slots + (slots & 1u));
    if (slots > 255) {
        unwind_why = "codes";
        return NULL;
    }
    unsigned char info[4 + 2 * (2 * UNWIND_SLOTS + 1)];
    info[0] = 2;
    info[1] = (unsigned char)prolog;
    info[2] = (unsigned char)slots;
    info[3] = (unsigned char)(own_frame ? own_frame : their_frame);
    memcpy(info + 4, own, 2 * own_n);
    memcpy(info + 4 + 2 * own_n, theirs, 2 * their_n);
    if (slots & 1u) {
        info[4 + 2 * slots] = 0;
        info[5 + 2 * slots] = 0;
    }
#include "x4/unwind/c_kept_publish.h"
}
#include "x4/unwind/c_kept_page.h"
/* The frame a walk reached above a crossed stub: a call's return address. A called stub: X4's call of the
 * stub's first byte; a jumped-to stub: a call of its function. Either an e8 call or an indirect one. */
static int unwind_return_plausible(const unwind_entry_t *e, DWORD64 rip) {
    unsigned char before[7];
    if (!read_local((const void *)(uintptr_t)(rip - 7), before, 7)) {
        return 0;
    }
    if (before[2] == 0xe8) {
        int32_t rel;
        memcpy(&rel, before + 3, 4);
        const uintptr_t target = (uintptr_t)rip + (intptr_t)rel;
        return e->site ? target == (uintptr_t)(e->image + e->function) : target == (uintptr_t)e->begin;
    }
    if (before[1] == 0xff && before[2] == 0x15) {
        return 1; /* call [rip+d32] */
    }
    if (before[5] == 0xff && (before[6] & 0xf8) == 0xd0) {
        return 1; /* call reg */
    }
    if (before[4] == 0x41 && before[5] == 0xff && (before[6] & 0xf8) == 0xd0) {
        return 1; /* call r8..r15 */
    }
    if (before[4] == 0xff && (before[5] & 0xf8) == 0x50) {
        return 1; /* call [reg+d8] */
    }
    if (before[1] == 0xff && (before[2] & 0xf8) == 0x90) {
        return 1; /* call [reg+d32] */
    }
    if (before[3] == 0xff && before[4] == 0x54) {
        return 1; /* call [base+index+d8] (sib) */
    }
    if (before[0] == 0xff && before[1] == 0x94) {
        return 1; /* call [base+index+d32] (sib) */
    }
    return 0;
}

/* ---- X4's frames without ntdll's module lookup ---- */

/* Most frames of a walk are X4's: its function table is searched here by RtlLookupFunctionEntry's rule,
 * without ntdll's module search and lock. Only for the image whose headers name the running build's table;
 * any other pc goes to RtlLookupFunctionEntry. */
static const RUNTIME_FUNCTION *unwind_table_find(const RUNTIME_FUNCTION *t, unsigned count, uint32_t rva) {
    unsigned lo = 0, hi = count;
    while (lo < hi) {
        const unsigned mid = lo + (hi - lo) / 2;
        if (t[mid].EndAddress <= rva) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    return lo < count && t[lo].BeginAddress <= rva ? &t[lo] : NULL;
}
#include "x4/unwind/c_kept_image.h"
static PRUNTIME_FUNCTION unwind_lookup(DWORD64 pc, DWORD64 *base) {
    LONG state = *(volatile LONG *)&unwind_x4_state;
    if (!state) {
        unwind_x4_prepare();
        state = *(volatile LONG *)&unwind_x4_state;
    }
    if (state == 1 && pc - unwind_x4_base < unwind_x4_span &&
        unwind_x4_base == (DWORD64)(uintptr_t)image) { /* tests swap image */
        const RUNTIME_FUNCTION *f =
                unwind_table_find(unwind_x4_table, unwind_x4_count, (uint32_t)(pc - unwind_x4_base));
        if (f) {
            *base = unwind_x4_base;
            return (PRUNTIME_FUNCTION)(uintptr_t)f;
        }
    }
    return RtlLookupFunctionEntry(pc, base, NULL);
}
#include "x4/unwind/c_kept_context.h"
static int unwind_fast_index(unsigned reg) {
    for (unsigned i = 0; i < UNWIND_FAST_REGS; i++) {
        if (unwind_fast_reg[i] == reg) {
            return (int)i;
        }
    }
    return -1;
}
/* The frame register the function's unwind information names (its chained parents' too): 0 none, 1..15 the
 * register, -1 not readable, two different ones, or a form this module does not keep. */
static int unwind_fast_frame_register(DWORD64 base, const RUNTIME_FUNCTION *f) {
    RUNTIME_FUNCTION at = *f;
    int reg = 0;
    for (unsigned level = 0; level < 32; level++) {
        unsigned char head[4];
        if ((at.UnwindData & 1u) || !read_local((const void *)(uintptr_t)(base + at.UnwindData), head, 4)) {
            return -1;
        }
        const unsigned version = head[0] & 7, flags = head[0] >> 3, count = head[2];
        if (version != 1 && version != 2) {
            return -1;
        }
        if (head[3] & 15) {
            if (reg && reg != (head[3] & 15)) {
                return -1;
            }
            reg = head[3] & 15;
        }
        if (!(flags & UNW_FLAG_CHAININFO)) {
            return reg;
        }
        if (!read_local((const void *)(uintptr_t)(base + at.UnwindData + 4u + 2u * ((count + 1u) & ~1u)), &at,
                        sizeof(at))) {
            return -1;
        }
    }
    return -1;
}
static unwind_fast_t *unwind_fast_slot(DWORD64 rip, unsigned probe) {
    return &unwind_fast[(unsigned)(((rip * 0x9e3779b97f4a7c15ull) >> 40) + probe) & (UNWIND_FAST_SLOTS - 1u)];
}
/* The recipe of rip into *out: 1 found (this generation's), 0 none. */
static int unwind_fast_find(DWORD64 rip, LONG epoch, unwind_fast_t *out, unwind_fast_t **where) {
    for (unsigned probe = 0; probe < UNWIND_FAST_PROBES; probe++) {
        unwind_fast_t *r = unwind_fast_slot(rip, probe);
        const LONG s = r->seq;
        if (s & 1) {
            continue;
        }
        if (r->rip != rip) {
            if (!r->rip) {
                return 0;
            }
            continue;
        }
        memcpy(out, r, sizeof(*out));
        if (r->seq != s || out->rip != rip) {
            continue;
        }
        if (out->epoch != epoch) {
            continue;
        }
        *where = r;
        return 1;
    }
    return 0;
}
#include "x4/unwind/c_kept_walk.h"
static uint64_t unwind_walk_us(void) {
    if (unwind_clock_state != 2) {
        return 0;
    }
    LARGE_INTEGER now, f;
    QueryPerformanceCounter(&now);
    QueryPerformanceFrequency(&f);
    const uint64_t ticks = (uint64_t)__builtin_ia32_rdtsc() - unwind_clock_tsc0;
    const double us = f.QuadPart > 0 ? (double)(now.QuadPart - unwind_clock_qpc0.QuadPart) * 1000000.0 /
                                               (double)f.QuadPart
                                     : 0;
    if (us < 1000.0 || !ticks) {
        return 0;
    }
    return (uint64_t)((double)(uint64_t)unwind_walk_tsc * us / (double)ticks);
}
#ifdef X4MP_RUST_SHELL_CHECK
static inline ULONG unwind_frame_hash(void **frames, USHORT n) {
    ULONG h = 0;
    for (USHORT i = 0; i < n; i++) {
        h += (ULONG)(uintptr_t)frames[i];
    }
    return h;
}
#endif
#include "x4/unwind/c_kept_capture.h"
/* One stack test decided both ways (old: on RtlCaptureStackBackTrace's frames, now: on unwind_capture's). */
static void unwind_compare_note(unsigned test, int longer, uint32_t old_answer, uint32_t new_answer,
                                uint64_t tick) {
    if (test >= UNWIND_TESTS) {
        return;
    }
    InterlockedIncrement64(&unwind_compared[test]);
    if (longer) {
        InterlockedIncrement64(&unwind_longer[test]);
    }
    if (old_answer == new_answer) {
        return;
    }
    InterlockedIncrement64(&unwind_differ[test]);
    if (!InterlockedCompareExchange(&unwind_first_tick_set[test], 1, 0)) {
        unwind_first_tick[test] = tick;
        unwind_first_old[test] = old_answer;
        unwind_first_new[test] = new_answer;
    }
}

/* ---- Status, rows, audit ---- */

static int unwind_status(char *out, size_t capacity) {
    LONG64 crossed = 0, odd = 0;
    unsigned added = 0;
    for (LONG i = 0; i < unwind_entry_count; i++) {
        crossed += unwind_entries[i].crossed;
        odd += unwind_entries[i].odd;
        added += unwind_entries[i].added != 0;
    }
    int n = snprintf(
            out, capacity,
            "entries=%u captures=%lld crossed=%lld odd=%lld faults=%lld frameless=%lld why=%s fast=%ld hits=%lld misses=%lld "
            "learned=%lld verified=%lld fast_failures=%lld walk_us=%llu",
            added, (long long)unwind_captures, (long long)crossed, (long long)odd, (long long)unwind_faults,
            (long long)unwind_frameless, unwind_why, (long)unwind_fast_mode, (long long)unwind_fast_hits,
            (long long)unwind_fast_misses, (long long)unwind_fast_learned, (long long)unwind_fast_verified,
            (long long)unwind_fast_failures, (unsigned long long)unwind_walk_us());
    if (n > 0 && InterlockedCompareExchange(&unwind_compare_on, 0, 0)) {
        for (unsigned t = 0; t < UNWIND_TESTS && n > 0 && (size_t)n < capacity; t++) {
            n += snprintf(out + n, capacity - (size_t)n, " %s=%lld/%lld/%lld", unwind_test_names[t],
                          (long long)unwind_compared[t], (long long)unwind_longer[t],
                          (long long)unwind_differ[t]);
        }
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
/* Entry i (from 0): name, where, the frame it describes, how often walks crossed it. */
static int unwind_row(unsigned i, char *out, size_t capacity) {
    if ((LONG)i >= unwind_entry_count) {
        return 0;
    }
    const unwind_entry_t *e = &unwind_entries[i];
    const long long offset = e->image && e->begin ? (long long)((intptr_t)e->begin - (intptr_t)e->image) : 0;
    int n = snprintf(
            out, capacity,
            "index=%u name=%s added=%d at=image%s%llx size=%#x site=%#x function=%#x crossed=%lld odd=%lld info=",
            i, e->name ? e->name : "-", e->added, offset < 0 ? "-" : "+",
            (unsigned long long)(offset < 0 ? -offset : offset), e->size, e->site, e->function,
            (long long)e->crossed, (long long)e->odd);
    for (unsigned k = 0; e->info && k < e->info_size && n > 0 && (size_t)n + 3 < capacity; k++) {
        n += snprintf(out + n, capacity - (size_t)n, "%02x", e->info[k]);
    }
    if (n > 0 && InterlockedCompareExchange(&unwind_compare_on, 0, 0) && i < UNWIND_TESTS &&
        unwind_first_tick_set[i]) {
        n += snprintf(out + n, capacity - (size_t)n, " first_differ_%s=%llu:%x>%x", unwind_test_names[i],
                      (unsigned long long)unwind_first_tick[i], unwind_first_old[i], unwind_first_new[i]);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
static int unwind_audit_scan(void) {
    unwind_audit_count = 0;
    for (const unsigned char *p = (const unsigned char *)(uintptr_t)0x10000u;
         p < (const unsigned char *)(uintptr_t)0x7ffffffe0000ull;) {
        MEMORY_BASIC_INFORMATION m;
        if (!VirtualQuery(p, &m, sizeof(m))) {
            break;
        }
        const DWORD x = m.Protect & 0xff;
        if (m.State == MEM_COMMIT && m.Type == MEM_PRIVATE &&
            (x == PAGE_EXECUTE || x == PAGE_EXECUTE_READ || x == PAGE_EXECUTE_READWRITE ||
             x == PAGE_EXECUTE_WRITECOPY) &&
            m.RegionSize <= UNWIND_AUDIT_LARGEST && unwind_audit_count < UNWIND_AUDIT_REGIONS) {
            unwind_audit_regions[unwind_audit_count].base = m.BaseAddress;
            unwind_audit_regions[unwind_audit_count].size = m.RegionSize;
            unwind_audit_regions[unwind_audit_count].protect = m.Protect;
            unwind_audit_count++;
        }
        const unsigned char *next = (const unsigned char *)m.BaseAddress + m.RegionSize;
        if (next <= p) {
            break;
        }
        p = next;
    }
    return (int)unwind_audit_count;
}
/* Row `index` of the audit (from 0), 0 past the last. */
static int unwind_audit_row(unsigned index, char *out, size_t capacity) {
    unsigned r = 0;
    size_t at = (size_t)index * 256u;
    while (r < unwind_audit_count && at >= unwind_audit_regions[r].size) {
        at -= unwind_audit_regions[r].size;
        r++;
    }
    if (r >= unwind_audit_count) {
        return 0;
    }
    const unsigned char *base = unwind_audit_regions[r].base;
    const size_t size = unwind_audit_regions[r].size, count = size - at < 256u ? size - at : 256u;
    unsigned char bytes[256];
    char cover[257];
    if (!read_local(base + at, bytes, count)) {
        memset(bytes, 0, sizeof(bytes));
    }
    for (size_t k = 0; k < count; k++) {
        DWORD64 b = 0;
        PRUNTIME_FUNCTION f = RtlLookupFunctionEntry((DWORD64)(uintptr_t)(base + at + k), &b, NULL);
        unwind_entry_t *e = f ? unwind_entry_of(f) : NULL;
        cover[k] = !f ? '.' : e ? "0123456789abcdefghijklmnopqrstuvwxyz"[(e - unwind_entries) % 36] : '+';
    }
    cover[count] = 0;
    const long long rel = image ? (long long)((intptr_t)base - (intptr_t)image) : 0;
    int n = snprintf(out, capacity, "region=%u base=image%s%llx size=%#llx protect=%#lx at=%#llx bytes=", r,
                     rel < 0 ? "-" : "+", (unsigned long long)(rel < 0 ? -rel : rel),
                     (unsigned long long)size, (unsigned long)unwind_audit_regions[r].protect,
                     (unsigned long long)at);
    for (size_t k = 0; k < count && n > 0 && (size_t)n + 3 < capacity; k++) {
        n += snprintf(out + n, capacity - (size_t)n, "%02x", bytes[k]);
    }
    if (n > 0 && (size_t)n < capacity) {
        n += snprintf(out + n, capacity - (size_t)n, " cover=%s", cover);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}

#ifdef X4_RUST_BRIDGE
#include "x4/unwind/c_kept_access.h"
#endif
#else
#include "x4/unwind/rust.h"
#endif
