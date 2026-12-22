/* Turret boot on Native Linux ELF64 (611726 & 634655): the Linux twin of determinism/random/turret_boot.h
 * (native_gate_turret_boot). Prevents U::Defensible::Move's inlined weapon-mode update from drawing
 * Random::FloatState and rewriting turret->next_update_time before the first admitted lockstep step.
 *
 * Verified ELF64 611726 disassembly inside U::Defensible::Move (0x17ccf80; delta +256 on 634655):
 *   0x17cd10d: 66 41 0f 2f 85 50 03 00 00   comisd xmm0, QWORD PTR [r13+0x350]
 *   0x17cd116: 0f 82 94 00 00 00            jb     0x17cd1b0   (skip to next turret)
 *   0x17cd11c: 48 85 ed                     test   rbp, rbp    (update weapon mode + FloatState draw)
 *
 * The 6-byte jb at 0x17cd116..0x17cd11c lies completely inside one 16-byte aligned block (0x17cd110..0x17cd120)
 * and all 15 bytes at 0x17cd10d..0x17cd11c are identical on 611726 and 634655. An atomic 16-byte CAS swaps
 * 0x17cd116 to `jmp rel32; nop` targeting a near-page stub that:
 *   1. Executes `jb LX(0x17cd1b0)` first with the exact EFLAGS from `comisd`.
 *   2. Checks `lx_tboot_skip_flag` (1 while stats.active && (boot_phase != 3 || !stats.issued), else 0).
 *   3. Preserves every register (including xmm0) and jumps to LX(0x17cd1b0) if skipping or LX(0x17cd11c) if running.
 * Stop reason 257 on site tampering. Included by gate_linux.c only. */

#define LX_TBOOT_STOP_REASON 257u
#define LX_TBOOT_CMP_VA 0x17cd10du
#define LX_TBOOT_SITE_VA 0x17cd116u
#define LX_TBOOT_BLOCK_VA 0x17cd110u
#define LX_TBOOT_NEXT_VA 0x17cd11cu
#define LX_TBOOT_SKIP_VA 0x17cd1b0u

static const unsigned char lx_tboot_expected[15] = {
        0x66, 0x41, 0x0f, 0x2f, 0x85, 0x50, 0x03, 0x00, 0x00, /* comisd xmm0, [r13+0x350] */
        0x0f, 0x82, 0x94, 0x00, 0x00, 0x00,                   /* jb +0x94 -> 0x17cd1b0 */
};

static int lx_tboot_armed, lx_tboot_installed;
static volatile int32_t lx_tboot_skip_flag;
static volatile uint64_t lx_tboot_run_count, lx_tboot_skipped_count;
static unsigned char *lx_tboot_page;
static unsigned char lx_tboot_patched[6];
static const char *lx_tboot_why = "-", *lx_tboot_check_why = "-";

static void lx_tboot_sync(void) {
    int32_t want = (lx_tboot_installed && stats.active && (boot_phase != 3 || !stats.issued)) ? 1 : 0;
    __atomic_store_n(&lx_tboot_skip_flag, want, __ATOMIC_SEQ_CST);
}

static int lx_tboot_rel(const unsigned char *from_end, const void *to, int32_t *out) {
    intptr_t d = (intptr_t)to - (intptr_t)from_end;
    if (d != (intptr_t)(int32_t)d) {
        return 0;
    }
    *out = (int32_t)d;
    return 1;
}

/* Build near-page stub at page+0x00 and pointer slots at page+0x60..0x78. */
static int lx_tboot_write_stub(unsigned char *page) {
    unsigned char buf[0x80];
    memset(buf, 0xcc, sizeof(buf));
    void *p_flag = (void *)&lx_tboot_skip_flag;
    void *p_skip = (void *)&lx_tboot_skipped_count;
    void *p_run = (void *)&lx_tboot_run_count;
    memcpy(buf + 0x60, &p_flag, 8);
    memcpy(buf + 0x68, &p_skip, 8);
    memcpy(buf + 0x70, &p_run, 8);

    unsigned pos = 0;
    int32_t r = 0;
    /* jb LX(LX_TBOOT_SKIP_VA) */
    buf[pos++] = 0x0f;
    buf[pos++] = 0x82;
    if (!lx_tboot_rel(page + pos + 4, LX(LX_TBOOT_SKIP_VA), &r)) {
        return 0;
    }
    memcpy(buf + pos, &r, 4);
    pos += 4;
    /* push rax */
    buf[pos++] = 0x50;
    /* mov rax, [rip + slot_flag] */
    buf[pos++] = 0x48;
    buf[pos++] = 0x8b;
    buf[pos++] = 0x05;
    if (!lx_tboot_rel(page + pos + 4, page + 0x60, &r)) {
        return 0;
    }
    memcpy(buf + pos, &r, 4);
    pos += 4;
    /* cmp dword ptr [rax], 0 */
    buf[pos++] = 0x83;
    buf[pos++] = 0x38;
    buf[pos++] = 0x00;
    /* je .run (skip branch is 7 + 4 + 1 + 5 = 17 bytes) */
    buf[pos++] = 0x74;
    unsigned je_off = pos++;
    /* Skip branch: mov rax, [rip + slot_skip]; lock inc qword ptr [rax]; pop rax; jmp LX_TBOOT_SKIP_VA */
    buf[pos++] = 0x48;
    buf[pos++] = 0x8b;
    buf[pos++] = 0x05;
    if (!lx_tboot_rel(page + pos + 4, page + 0x68, &r)) {
        return 0;
    }
    memcpy(buf + pos, &r, 4);
    pos += 4;
    buf[pos++] = 0xf0;
    buf[pos++] = 0x48;
    buf[pos++] = 0xff;
    buf[pos++] = 0x00;
    buf[pos++] = 0x58;
    buf[pos++] = 0xe9;
    if (!lx_tboot_rel(page + pos + 4, LX(LX_TBOOT_SKIP_VA), &r)) {
        return 0;
    }
    memcpy(buf + pos, &r, 4);
    pos += 4;
    /* Patch je disp8 -> .run */
    buf[je_off] = (unsigned char)(pos - (je_off + 1u));
    /* .run: mov rax, [rip + slot_run]; lock inc qword ptr [rax]; pop rax; jmp LX_TBOOT_NEXT_VA */
    buf[pos++] = 0x48;
    buf[pos++] = 0x8b;
    buf[pos++] = 0x05;
    if (!lx_tboot_rel(page + pos + 4, page + 0x70, &r)) {
        return 0;
    }
    memcpy(buf + pos, &r, 4);
    pos += 4;
    buf[pos++] = 0xf0;
    buf[pos++] = 0x48;
    buf[pos++] = 0xff;
    buf[pos++] = 0x00;
    buf[pos++] = 0x58;
    buf[pos++] = 0xe9;
    if (!lx_tboot_rel(page + pos + 4, LX(LX_TBOOT_NEXT_VA), &r)) {
        return 0;
    }
    memcpy(buf + pos, &r, 4);
    pos += 4;
    if (pos > 0x60u) {
        return 0;
    }
    memcpy(page, buf, sizeof(buf));
    return 1;
}

static int lx_tboot_pins(void) {
    unsigned char got[15];
    if (!gate_read_local(LX(LX_TBOOT_CMP_VA), got, sizeof(got))) {
        return 0;
    }
    return !memcmp(got, lx_tboot_expected, sizeof(got));
}

static int lx_tboot_swap_site(const unsigned char expected6[6], const unsigned char value6[6]) {
    unsigned char cur[16], want[16];
    const unsigned at = LX_TBOOT_SITE_VA - LX_TBOOT_BLOCK_VA; /* 6 */
    if (!gate_read_local(LX(LX_TBOOT_BLOCK_VA), cur, 16) || memcmp(cur + at, expected6, 6)) {
        return 0;
    }
    memcpy(want, cur, 16);
    memcpy(want + at, value6, 6);
    unsigned __int128 e, v;
    memcpy(&e, cur, 16);
    memcpy(&v, want, 16);
    return gate_code_swap128(LX(LX_TBOOT_BLOCK_VA), e, v);
}

static int lx_tboot_arm(void) {
    if (lx_tboot_installed) {
        lx_tboot_sync();
        return stats.active != 0;
    }
    if (!stats.active || (boot_mode && boot_phase) || stats.issued || GetCurrentThreadId() != ui_thread) {
        lx_tboot_why = "late";
        return 0;
    }
    if (!lx_tboot_pins()) {
        lx_tboot_why = "pins";
        return 0;
    }
    if (!lx_tboot_page) {
        lx_tboot_page = gate_near_page(LX(LX_TBOOT_SITE_VA));
    }
    if (!lx_tboot_page) {
        lx_tboot_why = "page";
        return 0;
    }
    if (mprotect(lx_tboot_page, GATE_PAGE, PROT_READ | PROT_WRITE) ||
        !lx_tboot_write_stub(lx_tboot_page) ||
        mprotect(lx_tboot_page, GATE_PAGE, PROT_READ | PROT_EXEC)) {
        lx_tboot_why = "page";
        return 0;
    }
    int32_t rel = 0;
    if (!lx_tboot_rel(LX(LX_TBOOT_SITE_VA) + 5, lx_tboot_page, &rel)) {
        lx_tboot_why = "page";
        return 0;
    }
    lx_tboot_patched[0] = 0xe9;
    memcpy(lx_tboot_patched + 1, &rel, 4);
    lx_tboot_patched[5] = 0x90;
    __atomic_store_n(&lx_tboot_run_count, 0, __ATOMIC_SEQ_CST);
    __atomic_store_n(&lx_tboot_skipped_count, 0, __ATOMIC_SEQ_CST);
    lx_tboot_installed = 1;
    lx_tboot_sync();
    if (!lx_tboot_swap_site(lx_tboot_expected + 9, lx_tboot_patched)) {
        lx_tboot_installed = 0;
        __atomic_store_n(&lx_tboot_skip_flag, 0, __ATOMIC_SEQ_CST);
        lx_tboot_why = "site";
        return 0;
    }
    lx_tboot_armed = 1;
    lx_tboot_why = "-";
    lx_tboot_check_why = "-";
    return 1;
}

static int lx_tboot_check(void) {
    if (!lx_tboot_installed) {
        return 1;
    }
    lx_tboot_sync();
    unsigned char now[6];
    if (gate_read_local(LX(LX_TBOOT_SITE_VA), now, 6) && !memcmp(now, lx_tboot_patched, 6)) {
        return 1;
    }
    if (!strcmp(lx_tboot_check_why, "-")) {
        lx_tboot_check_why = "site_lost";
    }
    return 0;
}

static void lx_tboot_restore(void) {
    __atomic_store_n(&lx_tboot_skip_flag, 0, __ATOMIC_SEQ_CST);
    if (!lx_tboot_installed) {
        return;
    }
    if (lx_tboot_swap_site(lx_tboot_patched, lx_tboot_expected + 9)) {
        lx_tboot_installed = 0;
    } else {
        lx_tboot_why = "restore";
    }
}

static int lx_tboot_status(char *out, size_t size) {
    uint64_t run = __atomic_load_n(&lx_tboot_run_count, __ATOMIC_SEQ_CST);
    uint64_t skip = __atomic_load_n(&lx_tboot_skipped_count, __ATOMIC_SEQ_CST);
    int n = snprintf(out, size,
                     "installed=%d calls=%llu run=%llu skipped=%llu foreign=0 why=%s check=%s",
                     lx_tboot_installed, (unsigned long long)(run + skip), (unsigned long long)run,
                     (unsigned long long)skip, lx_tboot_why, lx_tboot_check_why);
    return n > 0 && (size_t)n < size ? n : 0;
}

static int lua_turret_boot(lua_State *L) {
    p_lua_pushnumber(L, accept_ui() && lx_tboot_arm() ? 1 : 0);
    return 1;
}

static int lua_turret_boot_status(lua_State *L) {
    char out[256];
    int n = accept_ui() ? lx_tboot_status(out, sizeof(out)) : 0;
    if (n) {
        p_lua_pushlstring(L, out, (size_t)n);
    } else {
        p_lua_pushnil(L);
    }
    return 1;
}
