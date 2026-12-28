/* Pilot attack, kept C part (C in both builds: pilot_attack.h includes it at its place, the Rust build's
 * rust.h after the shell): the page near the sites, its stubs, the site bytes, the CAS and whole writes, the
 * unwind entries, arming, the tick check and the restore. It stays C until the core offers near-page stubs
 * with data words, a 10-byte jump site and the mov r9 site kind (RESHAPE CORE-REQUESTS: pilot_attack); it
 * calls the Rust answers by their C names. */

/* ---- The page and its stubs ---- */

/* The redirected calls: X4's call of PostEvent at each site, ours to the page's jump. */
static const struct {
    unsigned rva, stub;
} patk_calls[] = {{PATK_POST_SITE, PATK_POST_STUB}, {PATK_OWNER_SITE, PATK_OWNER_STUB}};
#define PATK_CALLS (sizeof(patk_calls) / sizeof(*patk_calls))
/* sub rsp,0x20; mov rcx,rsi; mov rdx,rdi; mov r8,rbp; call [handler]; add rsp,0x20; test rax,rax; je +9; mov
 * rbp,rax; jmp [player path]; jmp [attacked-by path]; the three addresses at +0x30. At +0x60 and +0x70 the
 * posts' jumps: jmp [rip]; patk_post / patk_owner_post. */
static void patk_write_stub(unsigned char *p) {
    static const unsigned char code[0x2b] = {0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xf1, 0x48, 0x89, 0xfa, 0x49,
                                             0x89, 0xe8, 0xff, 0x15, 0x1d, 0,    0,    0,    0x48, 0x83, 0xc4,
                                             0x20, 0x48, 0x85, 0xc0, 0x74, 0x09, 0x48, 0x89, 0xc5, 0xff, 0x25,
                                             0x13, 0,    0,    0,    0xff, 0x25, 0x15, 0,    0,    0};
    static const unsigned char jump[6] = {0xff, 0x25, 0, 0, 0, 0};
    void *const data[3] = {(void *)patk_attacker, (void *)(X4P(PATK_PLAYER_PATH)),
                           (void *)(X4P(PATK_GROUP_PATH))};
    void *const targets[PATK_CALLS] = {(void *)patk_post, (void *)patk_owner_post};
    memset(p, 0xcc, PATK_STUB_SIZE);
    memcpy(p, code, sizeof(code));
    memcpy(p + PATK_STUB_HANDLER, data, sizeof(data));
    for (unsigned i = 0; i < PATK_CALLS; i++) {
        memcpy(p + patk_calls[i].stub, jump, 6);
        memcpy(p + patk_calls[i].stub + 6, &targets[i], 8);
    }
    /* +0x80, jumped to from 0x520628 (rsp 16-aligned there): sub rsp,0x20; mov rcx,rsi; mov rdx,rbx; call
     * [manual]; add rsp,0x20; test al,al; je +6; jmp [full]; jmp [stray]; the three addresses at +0xa8. */
    static const unsigned char boost[PATK_BOOST_STUB_CODE] = {
            0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xf1, 0x48, 0x89, 0xda, 0xff, 0x15,
            0x18, 0,    0,    0,    0x48, 0x83, 0xc4, 0x20, 0x84, 0xc0, 0x74, 0x06,
            0xff, 0x25, 0x12, 0,    0,    0,    0xff, 0x25, 0x14, 0,    0,    0};
    void *const boost_data[3] = {(void *)patk_manual, (void *)(X4P(PATK_BOOST_FULL)),
                                 (void *)(X4P(PATK_BOOST_STRAY))};
    memcpy(p + PATK_BOOST_STUB, boost, sizeof(boost));
    memcpy(p + PATK_BOOST_STUB + 0x28, boost_data, sizeof(boost_data));
    {
        void *const answer = (void *)patk_owner_answer;
        memcpy(p + PATK_OWNER_ANSWER_STUB, jump, 6);
        memcpy(p + PATK_OWNER_ANSWER_STUB + 6, &answer, 8);
    }
    {
        void *const add = (void *)patk_rel_add, *const set = (void *)patk_rel_set;
        memcpy(p + PATK_REL_ADD_STUB, jump, 6);
        memcpy(p + PATK_REL_ADD_STUB + 6, &add, 8);
        memcpy(p + PATK_REL_SET_STUB, jump, 6);
        memcpy(p + PATK_REL_SET_STUB + 6, &set, 8);
    }
    {
        void *const claim = (void *)patk_claim;
        memcpy(p + PATK_CLAIM_STUB, jump, 6);
        memcpy(p + PATK_CLAIM_STUB + 6, &claim, 8);
    }
}
/* The decision stub's unwind entry (x4/unwind.h): in 0x51ff10's frame (jumped to from 0x520172), sub
 * rsp,0x20. */
static int patk_unwind(void) {
    static const unwind_op_t ops[1] = {UNWIND_ALLOC(4, 0x20)};
    return unwind_stub_add("pilot_attack", patk_page, 0x2b, PATK_SITE, ops, 1) != NULL &&
           unwind_stub_add("pilot_attack_boost", patk_page + PATK_BOOST_STUB, PATK_BOOST_STUB_CODE,
                           PATK_BOOST_SITE, ops, 1) != NULL;
}
static int patk_stub_intact(void) {
    unsigned char want[PATK_STUB_SIZE];
    if (!patk_page) {
        return 0;
    }
    patk_write_stub(want);
    return !memcmp(patk_page, want, sizeof(want));
}

/* ---- The sites ---- */

/* The ten bytes of the decision and the five of each post call, original (0) or ours (1). */
static void patk_site_bytes(int ours, unsigned char out[10]) {
    memcpy(out, patk_site_original, 10);
    if (!ours) {
        return;
    }
    out[0] = 0xe9;
    int32_t rel = (int32_t)((intptr_t)patk_page - (intptr_t)(X4P(PATK_SITE) + 5));
    memcpy(out + 1, &rel, 4);
}
/* An extra site's bytes: original, or its jump/call of the page's stub, nops to its end (opcode 0x49: mov r9,
 * the stub's address - the claim's pilot path calls r9 a few instructions on, with its own arguments). */
static void patk_extra_bytes(unsigned i, int ours, unsigned char out[10]) {
    memcpy(out, X4EXPECT(patk_extra[i].rva, patk_extra[i].original, patk_extra[i].size), patk_extra[i].size);
    if (!ours) {
        return;
    }
    if (patk_extra[i].opcode == 0x49) {
        unsigned char *const at = patk_page + patk_extra[i].stub;
        out[0] = 0x49;
        out[1] = 0xb9;
        memcpy(out + 2, &at, 8);
        return;
    }
    out[0] = patk_extra[i].opcode;
    int32_t rel =
            (int32_t)((intptr_t)(patk_page + patk_extra[i].stub) - (intptr_t)(X4P(patk_extra[i].rva) + 5));
    memcpy(out + 1, &rel, 4);
    memset(out + 5, 0x90, patk_extra[i].size - 5);
}
static void patk_call_bytes(unsigned i, int ours, unsigned char out[5]) {
    out[0] = 0xe8;
    int32_t rel = (int32_t)((intptr_t)(ours ? patk_page + patk_calls[i].stub : X4P(PATK_POST)) -
                            (intptr_t)(X4P(patk_calls[i].rva) + 5));
    memcpy(out + 1, &rel, 4);
}
/* 0 every site original, 1 every site ours, -1 anything else. */
static int patk_state(void) {
    unsigned char now[10], want[10], call[5], want_call[5], extra[PATK_EXTRA][10], want_extra[10];
    if (!read_local(X4P(PATK_SITE), now, 10)) {
        return -1;
    }
    for (unsigned i = 0; i < PATK_EXTRA; i++) {
        if (!read_local(X4P(patk_extra[i].rva), extra[i], patk_extra[i].size)) {
            return -1;
        }
    }
    for (int ours = 0; ours <= 1; ours++) {
        if (ours && !patk_page) {
            break;
        }
        patk_site_bytes(ours, want);
        int same = !memcmp(now, want, 10);
        for (unsigned i = 0; same && i < PATK_EXTRA; i++) {
            patk_extra_bytes(i, ours, want_extra);
            same = !memcmp(extra[i], want_extra, patk_extra[i].size);
        }
        for (unsigned i = 0; same && i < PATK_CALLS; i++) {
            if (!read_local(X4P(patk_calls[i].rva), call, 5)) {
                return -1;
            }
            patk_call_bytes(i, ours, want_call);
            same = !memcmp(call, want_call, 5);
        }
        if (same) {
            return ours;
        }
    }
    return -1;
}
static int patk_pins(void) {
    if (!patk_pins_checked) {
        patk_pins_checked = 1;
        for (unsigned i = 0; i < sizeof(patk_pins_list) / sizeof(*patk_pins_list); i++) {
            if (!hash_ok(X4P(patk_pins_list[i].rva), patk_pins_list[i].size, patk_pins_list[i].sha)) {
                patk_pins_checked = -1;
            }
        }
    }
    return patk_pins_checked == 1;
}
static unsigned char *patk_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4P(PATK_SITE)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance), 0x1000,
                                            MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int reach = 1;
            for (unsigned i = 0; i < PATK_CALLS + 1 + PATK_EXTRA; i++) {
                intptr_t d = (intptr_t)p -
                             (intptr_t)(X4P((i < PATK_CALLS    ? patk_calls[i].rva
                                             : i == PATK_CALLS ? PATK_SITE
                                                               : patk_extra[i - PATK_CALLS - 1].rva)) +
                                        5);
                if (!(d > INT32_MIN + 0x1000 && d < INT32_MAX - 0x1000)) {
                    reach = 0;
                }
            }
            if (reach) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
/* A site that crosses a 16-byte block: one write while nothing runs there (before the first tick, after the
 * last). */
static int patk_write_whole(unsigned rva, const unsigned char *expected, const unsigned char *value,
                            unsigned n) {
    unsigned char *at = X4P(rva);
    DWORD old, ignored;
    if (memcmp(at, expected, n) || !VirtualProtect(at, n, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    memcpy(at, value, n);
    VirtualProtect(at, n, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), at, n);
    return 1;
}
static int patk_extra_swap(unsigned i, const unsigned char *from, const unsigned char *to) {
    return patk_extra[i].crossing ? patk_write_whole(patk_extra[i].rva, from, to, patk_extra[i].size)
                                  : view_cas_bytes(patk_extra[i].rva, from, to, patk_extra[i].size);
}
/* Every site by CAS (the two relation calls written whole), the posts first (reached only through code ours
 * or X4's own path); one fails: none. */
static int patk_swap(int ours) {
    unsigned char a[10], b[10], c[5], d[5], e[10], g[10];
    patk_site_bytes(!ours, a);
    patk_site_bytes(ours, b);
    if (ours) {
        unsigned done = 0, extra = 0;
        for (; done < PATK_CALLS; done++) {
            patk_call_bytes(done, 0, c);
            patk_call_bytes(done, 1, d);
            if (!view_cas_bytes(patk_calls[done].rva, c, d, 5)) {
                break;
            }
        }
        if (done == PATK_CALLS) {
            for (; extra < PATK_EXTRA; extra++) {
                patk_extra_bytes(extra, 0, e);
                patk_extra_bytes(extra, 1, g);
                if (!patk_extra_swap(extra, e, g)) {
                    break;
                }
            }
        }
        if (extra == PATK_EXTRA && view_cas_bytes(PATK_SITE, a, b, 10)) {
            return 1;
        }
        while (extra--) {
            patk_extra_bytes(extra, 1, e);
            patk_extra_bytes(extra, 0, g);
            (void)patk_extra_swap(extra, e, g);
        }
        while (done--) {
            patk_call_bytes(done, 1, c);
            patk_call_bytes(done, 0, d);
            (void)view_cas_bytes(patk_calls[done].rva, c, d, 5);
        }
        return 0;
    }
    if (!view_cas_bytes(PATK_SITE, a, b, 10)) {
        return 0;
    }
    int ok = 1;
    for (unsigned i = 0; i < PATK_EXTRA; i++) {
        patk_extra_bytes(i, 1, e);
        patk_extra_bytes(i, 0, g);
        if (!patk_extra_swap(i, e, g)) {
            ok = 0;
        }
    }
    for (unsigned i = 0; i < PATK_CALLS; i++) {
        patk_call_bytes(i, 1, c);
        patk_call_bytes(i, 0, d);
        if (!view_cas_bytes(patk_calls[i].rva, c, d, 5)) {
            ok = 0;
        }
    }
    return ok;
}

/* ---- Arm, check, restore ---- */

/* With the fire lease's arm (ui thread, before the first tick). Refused: the fire lease refuses too (fail
 * closed). */
static int patk_arm(void) {
    if (patk_installed) {
        return 1;
    }
    if (!patk_pins() || patk_state() != 0) {
        patk_stage = "pins";
        return 0;
    }
    if (!patk_page) {
        patk_page = patk_alloc_page();
    }
    DWORD old, ignored;
    if (!patk_page || !VirtualProtect(patk_page, 0x1000, PAGE_READWRITE, &old)) {
        patk_stage = "page";
        return 0;
    }
    patk_write_stub(patk_page);
    if (!VirtualProtect(patk_page, 0x1000, PAGE_EXECUTE_READ, &ignored)) {
        patk_stage = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), patk_page, 0x1000);
    if (!patk_unwind()) {
        patk_stage = "unwind";
        return 0;
    }
    patk_own = patk_group = patk_told = patk_unscoped = patk_owner_posts = patk_failures = 0;
    memset((void *)patk_slot, 0, sizeof(patk_slot));
    patk_stray = patk_owner_calls = patk_owner_last = patk_fleet_posts = patk_faction = 0;
    memset((void *)patk_boost, 0, sizeof(patk_boost));
    memset((void *)patk_company, 0, sizeof(patk_company));
    memset((void *)patk_relations, 0, sizeof(patk_relations));
    memset((void *)patk_claims, 0, sizeof(patk_claims));
    patk_restored = 0;
    if (!patk_swap(1)) {
        patk_stage = "cas";
        return 0;
    }
    patk_done = 1;
    patk_installed = 1;
    patk_stage = "armed";
    return 1;
}
static int patk_owned(void) {
    return !patk_done || (patk_state() == 1 && patk_stub_intact());
}
/* Every gate tick; a failure stops the gate with reason 240. */
static int patk_check(void) {
    if (!patk_installed) {
        return 1;
    }
    if (InterlockedCompareExchange64(&patk_failures, 0, 0)) {
        return 0;
    }
    const char *why = patk_owned() ? NULL : patk_state() != 1 ? "site_changed" : "page_changed";
    if (why) {
        patk_stage = why;
        InterlockedIncrement64(&patk_failures);
        return 0;
    }
    return 1;
}
/* At stop: the sites back by CAS (a foreign value is left); the page stays, so a call already past the jump
 * returns. */
static void patk_restore(void) {
    if (!patk_installed) {
        return;
    }
    if (patk_done && patk_state() == 1 && patk_swap(0)) {
        patk_done = 0;
    }
    if (!patk_done) {
        patk_installed = 0;
        patk_restored = 1;
    }
}
