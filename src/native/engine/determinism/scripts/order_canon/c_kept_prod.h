/* Order canon, kept C part: deterministic equal-time tie-breaker for U::Container::UpdateProduction
 * (base 9.00 RVA 0x41a910, hotfix 634655 RVA 0x41aa30).
 *
 * Inside UpdateProduction, two binary searches break equal-timestamp ties by comparing raw 64-bit
 * U::ProductionModule* heap pointers:
 *   Site 1 (base 0x41adf9, 634655 0x41af19, 19 bytes -> resume 0x41ae0c / 0x41af2c):
 *     ucomisd xmm0, xmm1; jne +6; cmp [r8 + rcx*8], rbx; jmp +4; comisd xmm0, xmm1; seta cl
 *   Site 2 (base 0x41afe9, 634655 0x41b109, 23 bytes -> resume 0x41b000 / 0x41b120):
 *     ucomisd xmm0, xmm1; jne +0xa; mov rax, [rbx - 0x10]; cmp [r10 + r8*8], rax; jmp +4; comisd xmm0, xmm1; seta al
 *
 * Each stub preserves X4's exact non-equal/NaN fast path with zero calls, and on equal timestamps calls
 * oc_prod_above(mod_a, mod_b) to break ties by portable world identity key (falling back to component ID
 * then pointer order). Both sites are verified byte-for-byte before patching, checked in oc_owned(), and
 * restored in oc_restore(). */

#define OC_PROD1_SITE 0x41adf9u
#define OC_PROD1_BACK 0x41ae0cu
#define OC_PROD1_LEN 19u
#define OC_PROD2_SITE 0x41afe9u
#define OC_PROD2_BACK 0x41b000u
#define OC_PROD2_LEN 23u
#define OC_STUB_PROD1 0x100u
#define OC_STUB_PROD2 0x200u
#define OC_STUB_PROD_SIZE 0x100u

static unsigned oc_prod_done;

/* Total strict weak ordering on U::ProductionModule* by (readable, klass, portable_key, runtime_id, ptr).
 * Returns 1 when mod_a sorts above mod_b (matching X4's descending cmp/seta), 0 otherwise. */
static uint8_t oc_prod_above(const void *mod_a, const void *mod_b) {
    if (mod_a == mod_b) {
        return 0;
    }
    if (oc_mode != OC_CANONICAL) {
        return (uintptr_t)mod_a > (uintptr_t)mod_b ? 1u : 0u;
    }
    uint64_t ra = 0, rb = 0;
    const int ok_a = mod_a && read_local((const unsigned char *)mod_a + 8, &ra, 8) && ra != 0;
    const int ok_b = mod_b && read_local((const unsigned char *)mod_b + 8, &rb, 8) && rb != 0;
    if (ok_a && ok_b) {
        unsigned ca = WORLD_KEY_NONE, cb = WORLD_KEY_NONE;
        const uint64_t ka = world_identity_key(ra, &ca);
        const uint64_t kb = world_identity_key(rb, &cb);
        if (ca != cb) {
            return ca > cb ? 1u : 0u;
        }
        if (ka != kb) {
            return ka > kb ? 1u : 0u;
        }
        if (ra != rb) {
            return ra > rb ? 1u : 0u;
        }
    } else if (ok_a != ok_b) {
        return ok_a > ok_b ? 1u : 0u;
    }
    return (uintptr_t)mod_a > (uintptr_t)mod_b ? 1u : 0u;
}

static void oc_prod_fill_orig5(unsigned char orig[5]) {
    orig[0] = 0x66;
    orig[1] = 0x0f;
    orig[2] = 0x2e;
    orig[3] = 0xc1;
    orig[4] = 0x75;
}

static int oc_prod_tail_ok(const unsigned char *b, int site2) {
    if (!site2) {
        return b[5] == 0x06 && b[6] == 0x49 && b[7] == 0x39 && b[8] == 0x1c && b[9] == 0xc8 && b[10] == 0xeb &&
               b[11] == 0x04 && b[12] == 0x66 && b[13] == 0x0f && b[14] == 0x2f && b[15] == 0xc1 &&
               b[16] == 0x0f && b[17] == 0x97 && b[18] == 0xc1;
    }
    return b[5] == 0x0a && b[6] == 0x48 && b[7] == 0x8b && b[8] == 0x43 && b[9] == 0xf0 && b[10] == 0x4b &&
           b[11] == 0x39 && b[12] == 0x04 && b[13] == 0xc2 && b[14] == 0xeb && b[15] == 0x04 && b[16] == 0x66 &&
           b[17] == 0x0f && b[18] == 0x2f && b[19] == 0xc1 && b[20] == 0x0f && b[21] == 0x97 && b[22] == 0xc0;
}

static int32_t oc_prod_rel(int site2) {
    const uint32_t site = site2 ? OC_PROD2_SITE : OC_PROD1_SITE;
    const unsigned stub = site2 ? OC_STUB_PROD2 : OC_STUB_PROD1;
    return (int32_t)((intptr_t)(oc_page + stub) - (intptr_t)(X4P(site) + 5));
}

/* 0 original, 1 ours (jmp rel32 to stub + intact tail), -1 anything else. */
static int oc_prod_site_state(int site2) {
    const uint32_t site = site2 ? OC_PROD2_SITE : OC_PROD1_SITE;
    const size_t len = site2 ? OC_PROD2_LEN : OC_PROD1_LEN;
    unsigned char now[OC_PROD2_LEN], orig5[5];
    if (!read_local(X4P(site), now, len) || !oc_prod_tail_ok(now, site2)) {
        return -1;
    }
    oc_prod_fill_orig5(orig5);
    if (!memcmp(now, orig5, 5)) {
        return 0;
    }
    if (oc_page && now[0] == 0xe9) {
        int32_t d = 0;
        memcpy(&d, now + 1, 4);
        if (d == oc_prod_rel(site2)) {
            return 1;
        }
    }
    return -1;
}

/* Emit stub for Site 1 (site2 == 0, output in cl) or Site 2 (site2 != 0, output in al). */
static void oc_prod_write_stub(unsigned char *p, const void *back, int site2) {
    const unsigned slot_helper = 0xe0u, slot_back = 0xe8u;
    void *helper = (void *)oc_prod_above;
    unsigned n = 0;
    int32_t d;
    memset(p, 0xcc, OC_STUB_PROD_SIZE);
    /* Fast path: non-equal or NaN executes comisd; seta; jmp back with zero call overhead. */
    p[n++] = 0x66;
    p[n++] = 0x0f;
    p[n++] = 0x2e;
    p[n++] = 0xc1; /* ucomisd xmm0, xmm1 */
    p[n++] = 0x7a;
    p[n++] = 0x02; /* jp .non_eq */
    p[n++] = 0x74;
    p[n++] = 0x0d; /* je .tie (over 4 + 3 + 6 = 13 bytes) */
    p[n++] = 0x66;
    p[n++] = 0x0f;
    p[n++] = 0x2f;
    p[n++] = 0xc1; /* comisd xmm0, xmm1 */
    p[n++] = 0x0f;
    p[n++] = 0x97;
    p[n++] = site2 ? 0xc0 : 0xc1; /* seta al / seta cl */
    p[n++] = 0xff;
    p[n++] = 0x25;
    d = (int32_t)(slot_back - (n + 4u));
    memcpy(p + n, &d, 4);
    n += 4; /* jmp [rip + slot_back] */
    /* Equal-time tie path: save all volatile registers needed by UpdateProduction's loop. */
    p[n++] = site2 ? 0x51 : 0x50; /* push rcx (site2) / push rax (site1) */
    p[n++] = 0x52; /* push rdx */
    p[n++] = 0x41;
    p[n++] = 0x50; /* push r8 */
    p[n++] = 0x41;
    p[n++] = 0x51; /* push r9 */
    p[n++] = 0x41;
    p[n++] = 0x52; /* push r10 */
    p[n++] = 0x41;
    p[n++] = 0x53; /* push r11 (6 pushes = 48 bytes -> 16-byte stack alignment preserved) */
    p[n++] = 0x48;
    p[n++] = 0x81;
    p[n++] = 0xec;
    p[n++] = 0x80;
    p[n++] = 0x00;
    p[n++] = 0x00;
    p[n++] = 0x00; /* sub rsp, 0x80 (0x20 shadow + 0x50 xmm1..xmm5 + 0x10 pad) */
    /* movups [rsp + 0x20..0x60], xmm1..xmm5 */
    for (unsigned r = 1; r <= 5; r++) {
        p[n++] = 0x0f;
        p[n++] = 0x11;
        p[n++] = (unsigned char)(0x44u + (r << 3));
        p[n++] = 0x24;
        p[n++] = (unsigned char)(0x10u + r * 0x10u);
    }
    if (!site2) {
        /* mov rcx, [r8 + rcx*8]; mov rdx, rbx */
        p[n++] = 0x49;
        p[n++] = 0x8b;
        p[n++] = 0x0c;
        p[n++] = 0xc8;
        p[n++] = 0x48;
        p[n++] = 0x89;
        p[n++] = 0xda;
    } else {
        /* mov rcx, [r10 + r8*8]; mov rdx, [rbx - 0x10] */
        p[n++] = 0x4b;
        p[n++] = 0x8b;
        p[n++] = 0x0c;
        p[n++] = 0xc2;
        p[n++] = 0x48;
        p[n++] = 0x8b;
        p[n++] = 0x53;
        p[n++] = 0xf0;
    }
    p[n++] = 0xff;
    p[n++] = 0x15;
    d = (int32_t)(slot_helper - (n + 4u));
    memcpy(p + n, &d, 4);
    n += 4; /* call [rip + slot_helper] -> al */
    if (!site2) {
        p[n++] = 0x88;
        p[n++] = 0xc1; /* mov cl, al */
    }
    /* movups xmm1..xmm5, [rsp + 0x20..0x60] */
    for (unsigned r = 1; r <= 5; r++) {
        p[n++] = 0x0f;
        p[n++] = 0x10;
        p[n++] = (unsigned char)(0x44u + (r << 3));
        p[n++] = 0x24;
        p[n++] = (unsigned char)(0x10u + r * 0x10u);
    }
    p[n++] = 0x48;
    p[n++] = 0x81;
    p[n++] = 0xc4;
    p[n++] = 0x80;
    p[n++] = 0x00;
    p[n++] = 0x00;
    p[n++] = 0x00; /* add rsp, 0x80 */
    p[n++] = 0x41;
    p[n++] = 0x5b; /* pop r11 */
    p[n++] = 0x41;
    p[n++] = 0x5a; /* pop r10 */
    p[n++] = 0x41;
    p[n++] = 0x59; /* pop r9 */
    p[n++] = 0x41;
    p[n++] = 0x58; /* pop r8 */
    p[n++] = 0x5a; /* pop rdx */
    p[n++] = site2 ? 0x59 : 0x58; /* pop rcx (site2) / pop rax (site1) */
    p[n++] = 0xff;
    p[n++] = 0x25;
    d = (int32_t)(slot_back - (n + 4u));
    memcpy(p + n, &d, 4);
    n += 4; /* jmp [rip + slot_back] */
    memcpy(p + slot_helper, &helper, 8);
    memcpy(p + slot_back, &back, 8);
}

static void oc_prod_write_code(void) {
    oc_prod_write_stub(oc_page + OC_STUB_PROD1, X4P(OC_PROD1_BACK), 0);
    oc_prod_write_stub(oc_page + OC_STUB_PROD2, X4P(OC_PROD2_BACK), 1);
}

/* Arm both UpdateProduction tie-break sites when the exact expected X4 bytes are present. */
static void oc_prod_arm(void) {
    if (!oc_page || oc_prod_site_state(0) != 0 || oc_prod_site_state(1) != 0) {
        return;
    }
    unsigned char orig5[5], patch[5];
    oc_prod_fill_orig5(orig5);
    for (int s = 0; s < 2; s++) {
        const uint32_t site = s ? OC_PROD2_SITE : OC_PROD1_SITE;
        const int32_t rel = oc_prod_rel(s);
        patch[0] = 0xe9;
        memcpy(patch + 1, &rel, 4);
        if (!view_cas_bytes(site, orig5, patch, 5)) {
            if (oc_prod_done & 1u) {
                unsigned char now[5];
                memcpy(now, X4P(OC_PROD1_SITE), 5);
                if (view_cas_bytes(OC_PROD1_SITE, now, orig5, 5)) {
                    oc_prod_done &= ~1u;
                }
            }
            return;
        }
        oc_prod_done |= 1u << s;
    }
}

static int oc_prod_owned(void) {
    if (!oc_prod_done) {
        return 1;
    }
    for (int s = 0; s < 2; s++) {
        if ((oc_prod_done >> s) & 1u && oc_prod_site_state(s) != 1) {
            return 0;
        }
    }
    unsigned char expected[OC_STUB_PROD_SIZE];
    oc_prod_write_stub(expected, X4P(OC_PROD1_BACK), 0);
    if (memcmp(oc_page + OC_STUB_PROD1, expected, OC_STUB_PROD_SIZE)) {
        return 0;
    }
    oc_prod_write_stub(expected, X4P(OC_PROD2_BACK), 1);
    if (memcmp(oc_page + OC_STUB_PROD2, expected, OC_STUB_PROD_SIZE)) {
        return 0;
    }
    return 1;
}

static void oc_prod_restore(void) {
    if (!oc_prod_done) {
        return;
    }
    unsigned char orig5[5];
    oc_prod_fill_orig5(orig5);
    for (int s = 0; s < 2; s++) {
        const uint32_t site = s ? OC_PROD2_SITE : OC_PROD1_SITE;
        if ((oc_prod_done >> s) & 1u && oc_prod_site_state(s) == 1) {
            unsigned char now[5];
            memcpy(now, X4P(site), 5);
            if (view_cas_bytes(site, now, orig5, 5)) {
                oc_prod_done &= ~(1u << s);
            }
        }
    }
}
