/* FP drones on Windows: the four drone factor sites of the attack strength's drone path, hooked to ours.
 * X4's own instruction still runs at each site; a stub then offers our factor in its place.
 * Use it with the drone factors; the Linux gate has its own sites in linux/gate_fp_drones.h.
 * Turn on: native_gate_fp_redirect_drones = 'redirect', after native_gate_fp_redirect; off by default.
 * It is on in every mixed Windows/Linux play session.
 * Limits: needs the fp redirect's page; fails closed when a site's bytes are not X4's own.
 * History: docs/native/history/fp_drones_win.md */

/* How it works.
 * Each site's first five bytes become a jmp to its stub on the fp redirect page. Each patch lies in one
 * aligned 16-byte block, so one compare-and-swap writes it. The stub runs X4's own instruction, then the common entry fdr_common_w
 * saves every register, calls fdr_seen (fp_redirect.h) and loads them back with the result in place.
 * Included by determinism/float/fp_redirect_win.h after the attack capture's part; fdr_* state and the site
 * table are in fp_redirect.h. */

/* Entry points.
 *   fdr_arm(mode)                     lua_fp_redirect_drones, at the arm after fp_redirect (UI thread)
 *   fdr_write_code(page)              fr_write_code: the stubs, at fp_redirect's arm and at every page check
 *   fdr_overlaps, fdr_unpatch_copy    the original-byte view (fr_len_overlaps, _unpatch_copy), any thread
 *   fdr_owned()                       fr_owned, from fr_check: every site still ours
 *   fdr_restore()                     fr_restore, at the stop: X4's bytes back
 *   fdr_common_w                      jumped to by each stub, on the X4 thread running the drone path */

/* ---- X4 facts: the drone path function ---- */

#define FDR_W_FN 0x4f1eb0u
#define FDR_W_FN_SIZE 0xd5du
#define FDR_W_FN_SHA "cc927ad3b0f2b260dbf012aeaadbfc5e65e6d9938c2ff543f46f091c017d4ec2"

/* ---- State ---- */

static uint32_t fdr_done; /* bit i: site i is ours */
_Static_assert(FR_CODE <= 0x1000u, "the fp redirect page holds every stub");

/* ---- Common entry: registers saved, fdr_seen called through fdr_hook_calls, registers back ---- */

__asm__(".text\n.p2align 4\n.def fdr_common_w; .scl 3; .type 32; .endef\n.seh_proc fdr_common_w\nfdr_common_w:\n"
        " pushq %rbp\n .seh_pushreg %rbp\n movq %rsp,%rbp\n .seh_setframe %rbp,0\n .seh_endprologue\n" FDR_ASM_SAVE
        " movl 0x70(%rsp),%ecx\n movq %rsp,%rdx\n callq *fdr_hook_calls(%rip)\n" FDR_ASM_RESTORE
        ".seh_endproc\n");
extern char fdr_common_w[];

/* ---- Stubs and jumps ---- */

static unsigned char *fdr_stub(unsigned i) {
    return fr_page + FR_DR_STUB + FDR_STUB_SIZE * i;
}
static void fdr_write_code(unsigned char *p) {
    for (unsigned i = 0; i < FDR_SITES; i++) {
        fdr_stub_write(p + FR_DR_STUB + FDR_STUB_SIZE * i, i, (void *)fdr_common_w,
                       (void *)(X4P(fdr_sites[i].back)));
    }
}
static unsigned fdr_len(unsigned i) {
    return fdr_sites[i].back - fdr_sites[i].site;
}
static int fdr_reach(unsigned i) {
    const intptr_t d = (intptr_t)fdr_stub(i) - (intptr_t)(X4P(fdr_sites[i].site) + 5);
    return d > INT32_MIN && d < INT32_MAX;
}
static void fdr_jump(unsigned i, unsigned char out[5]) {
    out[0] = 0xe9;
    const int32_t d = fr_rel(fdr_sites[i].site, fdr_stub(i));
    memcpy(out + 1, &d, 4);
}

/* ---- Site state and pins ---- */

/* 0 original, 1 our jmp (the rest of the site as it was), -1 anything else (raw bytes). */
static int fdr_state(unsigned i) {
    unsigned char now[24], ours[5];
    const unsigned n = fdr_len(i);
    memcpy(now, (const void *)(X4P(fdr_sites[i].site)), n);
    if (!memcmp(now, FDR_ORIG(&fdr_sites[i]), n)) {
        return 0;
    }
    if (fr_page && fdr_reach(i) && !memcmp(now + 5, FDR_ORIG(&fdr_sites[i]) + 5, n - 5)) {
        fdr_jump(i, ours);
        if (!memcmp(now, ours, 5)) {
            return 1;
        }
    }
    return -1;
}
/* No other module's patch over the site: the raw bytes are what the view shows. */
static int fdr_clear(unsigned i) {
    unsigned char viewed[24];
    const unsigned n = fdr_len(i);
    return read_local(X4P(fdr_sites[i].site), viewed, n) &&
           !memcmp((const void *)(X4P(fdr_sites[i].site)), viewed, n);
}
static int fdr_pins_ok(void) {
    static unsigned char body[FDR_W_FN_SIZE];
    if (!read_local(X4P(FDR_W_FN), body, FDR_W_FN_SIZE) || !hash_ok(body, FDR_W_FN_SIZE, FDR_W_FN_SHA)) {
        return 0;
    }
    for (unsigned i = 0; i < FDR_SITES; i++) {
        const fdr_site *s = &fdr_sites[i];
        if (s->site < FDR_W_FN || s->back > FDR_W_FN + FDR_W_FN_SIZE ||
            memcmp(body + (s->site - FDR_W_FN), FDR_ORIG(s), fdr_len(i))) {
            return 0;
        }
        for (unsigned k = 0; k < 2; k++) {
            if (!s->rip[k]) {
                continue;
            }
            int32_t d;
            uint32_t v;
            memcpy(&d, FDR_ORIG(s) + s->rip[k], 4); /* the running build's displacement */
            if (X4REL(s->site + s->rip[k] + 4u, d) != s->konst_at[k] ||
                !read_local(X4P(s->konst_at[k]), &v, 4) || v != s->konst[k]) {
                return 0;
            }
        }
    }
    return 1;
}

/* ---- Original-byte view: X4's bytes shown over our jmps ---- */

static int fdr_overlaps(const uintptr_t a, const uintptr_t b) {
    if (!fdr_done) {
        return 0;
    }
    for (unsigned i = 0; i < FDR_SITES; i++) {
        const uintptr_t s = (uintptr_t)(X4P(fdr_sites[i].site));
        if ((fdr_done >> i) & 1u && s < b && s + 5 > a) {
            return 1;
        }
    }
    return 0;
}
static void fdr_unpatch_copy(const uintptr_t a, unsigned char *copy, size_t bytes) {
    if (!fdr_done) {
        return;
    }
    for (unsigned i = 0; i < FDR_SITES; i++) {
        if (!((fdr_done >> i) & 1u)) {
            continue;
        }
        const uintptr_t s = (uintptr_t)(X4P(fdr_sites[i].site));
        for (unsigned k = 0; k < 5; k++) {
            if (s + k >= a && s + k < a + bytes) {
                copy[s + k - a] = FDR_ORIG(&fdr_sites[i])[k];
            }
        }
    }
}

/* ---- Arm, ownership, restore ---- */

static void fdr_restore(void) {
    if (!fdr_installed) {
        return;
    }
    for (unsigned i = 0; i < FDR_SITES; i++) {
        if ((fdr_done >> i) & 1u && fdr_state(i) == 1) {
            unsigned char jump[5];
            fdr_jump(i, jump);
            if (view_cas_bytes(fdr_sites[i].site, jump, FDR_ORIG(&fdr_sites[i]), 5)) {
                fdr_done &= ~(1u << i);
            }
        }
    }
    if (!fdr_done) {
        fdr_installed = 0;
        fdr_mode = FDR_OFF;
        fdr_stage = "restored";
    }
}
static int fdr_owned(void) {
    for (unsigned i = 0; i < FDR_SITES; i++) {
        if ((fdr_done >> i) & 1u && fdr_state(i) != 1) {
            return 0;
        }
    }
    return 1;
}
/* Before the first admitted frame; a rerun with the same mode is accepted. */
static int fdr_arm(int mode) {
    if (fdr_installed) {
        return fdr_mode == mode;
    }
    if (!fdr_arm_ready(mode)) {
        return 0;
    }
    if (!fr_page) {
        fdr_stage = "page";
        return 0;
    }
    if (!fdr_pins_ok()) {
        fdr_stage = "pins";
        return 0;
    }
    for (unsigned i = 0; i < FDR_SITES; i++) {
        if (fdr_state(i) != 0 || !fdr_clear(i) ||
            ((fdr_sites[i].site + 4u) & ~15u) != (fdr_sites[i].site & ~15u)) {
            fdr_stage = "pins";
            return 0;
        }
        if (!fdr_reach(i)) {
            fdr_stage = "page";
            return 0;
        }
    }
    fdr_mode = mode;
    fdr_installed = 1;
    fdr_done = 0;
    for (unsigned i = 0; i < FDR_SITES; i++) {
        unsigned char jump[5];
        fdr_jump(i, jump);
        if (!view_cas_bytes(fdr_sites[i].site, FDR_ORIG(&fdr_sites[i]), jump, 5)) {
            fdr_restore();
            if (!fdr_done) {
                fdr_installed = 0;
                fdr_mode = FDR_OFF;
            }
            fdr_stage = "cas";
            return 0;
        }
        fdr_done |= 1u << i;
    }
    fdr_stage = "armed";
    return 1;
}
