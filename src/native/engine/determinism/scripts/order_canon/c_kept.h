/* Order canon, kept C part (included by order_canon.h in the C build and by rust.h in the Rust build): the
 * pick entry (its site is the return address), the two stubs written as machine code on a near page, the
 * site states, pins, the page search, the rel32 and 5-byte swaps and the restore. They call the Rust oc_pick
 * and oc_less by their C names. RESHAPE CORE-REQUESTS: order_canon. */

static uint64_t oc_pick_entry(void *a, void *b, void *c, void *d, void *e, void *f, void *g, void *h) {
    uintptr_t back = (uintptr_t)__builtin_return_address(0);
    uint32_t site = back >= (uintptr_t)X4P(5) && back < (uintptr_t)X4P(X4_RVA_IMAGE_END)
                            ? (uint32_t)(X4R(back) - 5)
                            : 0;
    return oc_pick(site, a, b, c, d, e, f, g, h);
}

/* ---- Stubs and install ---- */

static void oc_write_pick_stub(unsigned char *p) {
    static const unsigned char code[6] = {0xff, 0x25, 0, 0, 0, 0};
    void *t = (void *)oc_pick_entry;
    memcpy(p, code, 6);
    memcpy(p + 6, &t, 8);
}
/* Reached by jmp at 0xcca8bf: values rbx and rdi; 0xcca8ca reads al only. The stack is aligned as there. */
static void oc_write_less_stub(unsigned char *p, const void *back) {
    static const unsigned char head[6] = {0x48, 0x89, 0xd9, 0x48, 0x89, 0xfa}; /* mov rcx,rbx; mov rdx,rdi */
    unsigned n = 0;
    int32_t d;
    void *entry = (void *)oc_less;
    memset(p, 0xcc, 0x40);
    memcpy(p, head, sizeof(head));
    n = sizeof(head);
    p[n++] = 0x48;
    p[n++] = 0x83;
    p[n++] = 0xec;
    p[n++] = 0x20; /* sub rsp,0x20 */
    p[n++] = 0xff;
    p[n++] = 0x15;
    d = (int32_t)(0x30 - (n + 4));
    memcpy(p + n, &d, 4);
    n += 4; /* call [rip] -> +0x30 */
    p[n++] = 0x90; /* nop: x4/unwind.h, Wine */
    p[n++] = 0x48;
    p[n++] = 0x83;
    p[n++] = 0xc4;
    p[n++] = 0x20; /* add rsp,0x20 */
    p[n++] = 0xff;
    p[n++] = 0x25;
    d = (int32_t)(0x38 - (n + 4));
    memcpy(p + n, &d, 4);
    n += 4; /* jmp [rip] -> +0x38 */
    memcpy(p + 0x30, &entry, 8);
    memcpy(p + 0x38, &back, 8);
}
static int32_t oc_pick_rel(unsigned i, const void *target) {
    return (int32_t)((intptr_t)target - (intptr_t)(X4P(oc_picks[i].site) + 5));
}
static int32_t oc_less_rel(void) {
    return (int32_t)((intptr_t)(oc_page + OC_STUB_LESS) - (intptr_t)(X4P(OC_LESS_SITE) + 5));
}
static int oc_pick_state(unsigned i) {
    unsigned char now[5];
    if (!read_local(X4P(oc_picks[i].site), now, 5) || now[0] != 0xe8) {
        return -1;
    }
    int32_t d;
    memcpy(&d, now + 1, 4);
    if (d == oc_pick_rel(i, X4P(OC_TARGET))) {
        return 0;
    }
    if (oc_page && d == oc_pick_rel(i, oc_page + OC_STUB_PICK)) {
        return 1;
    }
    return -1;
}
static int oc_less_state(void) {
    unsigned char now[OC_LESS_SIZE];
    if (!read_local(X4P(OC_LESS_SITE), now, sizeof(now))) {
        return -1;
    }
    if (!memcmp(now, oc_less_orig, sizeof(now))) {
        return 0;
    }
    if (oc_page && now[0] == 0xe9 && !memcmp(now + 5, oc_less_orig + 5, OC_LESS_SIZE - 5)) {
        int32_t d;
        memcpy(&d, now + 1, 4);
        if (d == oc_less_rel()) {
            return 1;
        }
    }
    return -1;
}
static int oc_pins(void) {
    for (unsigned i = 0; i < OC_PICKS; i++) {
        unsigned char copy[0x20];
        if (oc_pick_state(i) < 0 || !read_local(X4P(oc_picks[i].site) - 0x10, copy, sizeof(copy))) {
            return 0;
        }
        int32_t d = oc_pick_rel(i, X4P(OC_TARGET));
        memcpy(copy + 0x11, &d, 4);
        if (!hash_ok(copy, sizeof(copy), oc_picks[i].sha)) {
            return 0;
        }
    }
    return oc_less_state() >= 0 && hash_ok(oc_less_orig, OC_LESS_SIZE, OC_LESS_SHA);
}
#include "determinism/scripts/order_canon/c_kept_prod.h"
#include "determinism/scripts/order_canon/c_kept_patch.h"
#include "determinism/scripts/order_canon/c_kept_orgsub.h"
/* A page within rel32 reach of every site, searched outward from a point between them. */
static unsigned char *oc_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4P(0x800000u)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, 0x1000, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int ok = 1;
            for (unsigned i = 0; i < OC_PICKS && ok; i++) {
                intptr_t d = (intptr_t)p - (intptr_t)(X4P(oc_picks[i].site) + 5);
                ok = d > INT32_MIN + 0x1000 && d < INT32_MAX - 0x1000;
            }
            {
                intptr_t d = (intptr_t)p - (intptr_t)(X4P(OC_LESS_SITE) + 5);
                ok = ok && d > INT32_MIN + 0x1000 && d < INT32_MAX - 0x1000;
            }
            {
                intptr_t d1 = (intptr_t)p - (intptr_t)(X4P(OC_PROD1_SITE) + 5);
                intptr_t d2 = (intptr_t)p - (intptr_t)(X4P(OC_PROD2_SITE) + 5);
                intptr_t d3 = (intptr_t)p - (intptr_t)(X4P(OC_PATCH_SITE) + 5);
                intptr_t d4 = (intptr_t)p - (intptr_t)(X4P(OC_ORGSUB_SITE) + 5);
                ok = ok && d1 > INT32_MIN + 0x1000 && d1 < INT32_MAX - 0x1000 &&
                     d2 > INT32_MIN + 0x1000 && d2 < INT32_MAX - 0x1000 &&
                     d3 > INT32_MIN + 0x1000 && d3 < INT32_MAX - 0x1000 &&
                     d4 > INT32_MIN + 0x1000 && d4 < INT32_MAX - 0x1000;
            }
            if (ok) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static int oc_pick_cas(unsigned i, int32_t expected, int32_t value) {
    unsigned char e[4], v[4];
    memcpy(e, &expected, 4);
    memcpy(v, &value, 4);
    return view_cas_bytes(oc_picks[i].site + 1, e, v, 4);
}
static void oc_restore(void) {
    if (!oc_installed) {
        return;
    }
    for (unsigned i = 0; i < OC_PICKS; i++) {
        if ((oc_done >> i) & 1u && oc_pick_state(i) == 1 &&
            oc_pick_cas(i, oc_pick_rel(i, oc_page + OC_STUB_PICK), oc_pick_rel(i, X4P(OC_TARGET)))) {
            oc_done &= ~(1u << i);
        }
    }
    if ((oc_done >> OC_PICKS) & 1u && oc_less_state() == 1) {
        unsigned char now[5];
        memcpy(now, X4P(OC_LESS_SITE), 5);
        if (view_cas_bytes(OC_LESS_SITE, now, oc_less_orig, 5)) {
            oc_done &= ~(1u << OC_PICKS);
        }
    }
    oc_prod_restore();
    oc_patch_restore();
    oc_orgsub_restore();
    if (!oc_done && !oc_prod_done && !oc_patch_done && !oc_orgsub_done) {
        oc_installed = 0;
        oc_restored = 1;
        oc_mode = OC_OFF;
    }
}
