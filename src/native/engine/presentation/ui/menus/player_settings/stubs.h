/* Player settings, part: the entry stubs on a near page, written by hand in machine code; the
 * page, the install, the check and the uninstall. */

/* ---- The stubs: a near page; nothing of ours stays on the stack while X4's code runs ---- */

/* Hook h's entry in X4. */
static unsigned pss_hook_rva(unsigned h) {
    return h == PSS_H_PAINT          ? PSS_PAINT_FN
           : h == PSS_H_CLOTHING     ? PSS_CLOTHING_FN
           : h == PSS_H_ILLEGAL      ? PSS_ILLEGAL_FN
           : h == PSS_H_REPAINT      ? PSS_REPAINT_FN
           : h == PSS_H_THEME_MOD    ? PSS_THEME_MOD_FN
           : h == PSS_H_THEME_AVAIL  ? PSS_THEME_AVAIL_FN
           : h == PSS_H_AVAIL_THEMES ? PSS_AVAIL_THEMES_FN
                                     : pss_args[h - PSS_H_ARG0].rva;
}
/* Hook h's first five bytes as X4 has them. */
static const unsigned char *pss_hook_orig(unsigned h) {
    return h == PSS_H_PAINT          ? pss_paint_orig
           : h == PSS_H_THEME_MOD    ? pss_theme_mod_orig
           : h == PSS_H_AVAIL_THEMES ? pss_avail_themes_orig
           : h >= PSS_H_ARG0         ? pss_args[h - PSS_H_ARG0].bytes
                                     : pss_mov_rbx;
}
/* k bytes at p+n; the new length. */
static unsigned pss_put(unsigned char *p, unsigned n, const void *b, unsigned k) {
    memcpy(p + n, b, k);
    return n + k;
}
/* call or jmp [rip+d] to the address at p+slot. */
static unsigned pss_abs(unsigned char *p, unsigned n, unsigned char op, unsigned slot) {
    p[n++] = 0xff;
    p[n++] = op;
    int32_t d = (int32_t)(slot - (n + 4));
    memcpy(p + n, &d, 4);
    return n + 4;
}
/* Hook h's stub: the whole function in C, the clothing choice, or a faction ID argument rewritten. */
static void pss_write_stub(unsigned char *p, unsigned h) {
    static const unsigned char save_xmm[] = {0x0f, 0x11, 0x44, 0x24, 0x20, 0x0f, 0x11, 0x4c, 0x24, 0x30,
                                             0x0f, 0x11, 0x54, 0x24, 0x40, 0x0f, 0x11, 0x5c, 0x24, 0x50};
    static const unsigned char load_xmm[] = {0x0f, 0x10, 0x44, 0x24, 0x20, 0x0f, 0x10, 0x4c, 0x24, 0x30,
                                             0x0f, 0x10, 0x54, 0x24, 0x40, 0x0f, 0x10, 0x5c, 0x24, 0x50};
    unsigned n = 0;
    void *a[3] = {NULL, NULL, NULL};
    memset(p, 0xcc, PSS_STUB);
    if (h == PSS_H_PAINT || h == PSS_H_ILLEGAL || h == PSS_H_REPAINT || h == PSS_H_AVAIL_THEMES) {
        /* The whole function in C: r9..r11 and xmm0..5 kept as the native ones leave them. */
        static const unsigned char head[] = {0x41, 0x51, 0x41, 0x52, 0x41, 0x53, 0x48, 0x81,
                                             0xec, 0x80, 0,    0,    0,    0x0f, 0x11, 0x64,
                                             0x24, 0x60, 0x0f, 0x11, 0x6c, 0x24, 0x70};
        static const unsigned char tail[] = {0x0f, 0x10, 0x64, 0x24, 0x60, 0x0f, 0x10, 0x6c,
                                             0x24, 0x70, 0x48, 0x81, 0xc4, 0x80, 0,    0,
                                             0,    0x41, 0x5b, 0x41, 0x5a, 0x41, 0x59, 0xc3};
        n = pss_put(p, n, head, sizeof(head));
        n = pss_put(p, n, save_xmm, sizeof(save_xmm));
        n = pss_abs(p, n, 0x15, 0x68);
        n = pss_put(p, n, load_xmm, sizeof(load_xmm));
        n = pss_put(p, n, tail, sizeof(tail));
        a[0] = h == PSS_H_PAINT          ? (void *)pss_paint_for
               : h == PSS_H_ILLEGAL      ? (void *)pss_illegal_to
               : h == PSS_H_REPAINT      ? (void *)pss_repaint
                                         : (void *)pss_avail_themes;
        memcpy(p + 0x68, &a[0], 8);
    } else if (h == PSS_H_CLOTHING) {
        /* The choice in C, then X4's own frame and body: the theme path, the default path or X4's own. */
        static const unsigned char call_head[] = {0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x48, 0x83, 0xec, 0x28};
        static const unsigned char call_tail[] = {0x48, 0x83, 0xc4, 0x28, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59,
                                                  0x48, 0x85, 0xc0, 0x74, 0x25, 0x48, 0x89, 0x5c, 0x24, 0x08,
                                                  0x57, 0x48, 0x83, 0xec, 0x20, 0x48, 0x8b, 0xda, 0x48, 0x8b,
                                                  0xf9, 0x48, 0x83, 0xf8, 0x01, 0x74, 0x09, 0x4c, 0x8b, 0xc8};
        n = pss_put(p, n, call_head, sizeof(call_head));
        n = pss_abs(p, n, 0x15, 0x60);
        n = pss_put(p, n, call_tail, sizeof(call_tail));
        n = pss_abs(p, n, 0x25, 0x68); /* theme: 0x6bf5ad */
        n = pss_abs(p, n, 0x25, 0x70); /* default: 0x6bf59d */
        n = pss_put(p, n, pss_mov_rbx, 5);
        n = pss_abs(p, n, 0x25, 0x78); /* X4's own: 0x6bf535 */
        a[0] = (void *)pss_clothing_for;
        memcpy(p + 0x60, &a[0], 8);
        a[0] = X4B(pnat_base, PSS_CLOTHING_GO);
        a[1] = X4B(pnat_base, PSS_CLOTHING_DEFAULT);
        a[2] = X4B(pnat_base, PSS_CLOTHING_STOCK);
        memcpy(p + 0x68, a, 24);
    } else if (h == PSS_H_THEME_AVAIL) {
        /* Theme::IsAvailable(rcx=theme, rdx=bp, r8=faction, r9b=permit): filter hidden tag and alias r8. */
        static const unsigned char head[] = {0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x48, 0x83, 0xec, 0x68};
        static const unsigned char mov_rdx_r8[] = {0x4c, 0x89, 0xc2};
        static const unsigned char tail[] = {0x48, 0x83, 0xc4, 0x68, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59};
        static const unsigned char dispatch[] = {0x48, 0x85, 0xc0, 0x74, 0x09, 0x48, 0x83,
                                                 0xf8, 0x01, 0x74, 0x0e, 0x49, 0x89, 0xc0};
        static const unsigned char ret_false[] = {0x31, 0xc0, 0xc3};
        n = pss_put(p, n, head, sizeof(head));
        n = pss_put(p, n, save_xmm, sizeof(save_xmm));
        n = pss_put(p, n, mov_rdx_r8, sizeof(mov_rdx_r8));
        n = pss_abs(p, n, 0x15, 0x70);
        n = pss_put(p, n, load_xmm, sizeof(load_xmm));
        n = pss_put(p, n, tail, sizeof(tail));
        n = pss_put(p, n, dispatch, sizeof(dispatch));
        n = pss_put(p, n, pss_mov_rbx, 5);
        n = pss_abs(p, n, 0x25, 0x78);
        n = pss_put(p, n, ret_false, sizeof(ret_false));
        a[0] = (void *)pss_theme_avail_faction;
        a[1] = X4B(pnat_base, PSS_THEME_AVAIL_FN) + 5;
        memcpy(p + 0x70, a, 16);
    } else if (h == PSS_H_THEME_MOD) {
        /* Theme::GetPaintMod(rcx=theme, rdx=faction): rewrite rdx through pss_theme_faction. */
        static const unsigned char head[] = {0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x48, 0x83, 0xec, 0x68};
        static const unsigned char tail[] = {0x48, 0x83, 0xc4, 0x68, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59};
        static const unsigned char load[] = {0x48, 0x8b, 0x8c, 0x24, 0x78, 0, 0, 0},
                                   store[] = {0x48, 0x89, 0x84, 0x24, 0x78, 0, 0, 0};
        n = pss_put(p, n, head, sizeof(head));
        n = pss_put(p, n, save_xmm, sizeof(save_xmm));
        n = pss_put(p, n, load, 8);
        n = pss_abs(p, n, 0x15, 0x70);
        n = pss_put(p, n, store, 8);
        n = pss_put(p, n, load_xmm, sizeof(load_xmm));
        n = pss_put(p, n, tail, sizeof(tail));
        n = pss_put(p, n, pss_theme_mod_orig, 7);
        n = pss_abs(p, n, 0x25, 0x78);
        a[0] = (void *)pss_theme_faction;
        a[1] = X4B(pnat_base, PSS_THEME_MOD_FN) + 7;
        memcpy(p + 0x70, a, 16);
    } else {
        /* The faction ID argument rewritten in its saved register, then the entry's first instructions. */
        unsigned i = h - PSS_H_ARG0;
        unsigned char off = (unsigned char)(0x68 + (pss_args[i].arg ? 0x10 : 0x18));
        static const unsigned char head[] = {0x51, 0x52, 0x41, 0x50, 0x41, 0x51, 0x48, 0x83, 0xec, 0x68};
        static const unsigned char tail[] = {0x48, 0x83, 0xc4, 0x68, 0x41, 0x59, 0x41, 0x58, 0x5a, 0x59};
        n = pss_put(p, n, head, sizeof(head));
        n = pss_put(p, n, save_xmm, sizeof(save_xmm));
        unsigned char load[] = {0x48, 0x8b, 0x8c, 0x24, off, 0, 0, 0},
                      store[] = {0x48, 0x89, 0x84, 0x24, off, 0, 0, 0};
        n = pss_put(p, n, load, 8);
        n = pss_abs(p, n, 0x15, 0x70);
        n = pss_put(p, n, store, 8);
        n = pss_put(p, n, load_xmm, sizeof(load_xmm));
        n = pss_put(p, n, tail, sizeof(tail));
        n = pss_put(p, n, pss_args[i].bytes, pss_args[i].prologue);
        n = pss_abs(p, n, 0x25, 0x78);
        a[0] = (void *)pss_faction_arg;
        a[1] = X4B(pnat_base, pss_args[i].rva) + pss_args[i].prologue;
        memcpy(p + 0x70, a, 16);
    }
}
/* The trampoline for GetAvailablePaintThemes: first 10 bytes (no RIP-relative operands) + abs jump to +10. */
static void pss_write_avail_tramp(unsigned char *p) {
    unsigned n = 0;
    memset(p, 0xcc, PSS_AVAIL_TRAMP_LEN);
    n = pss_put(p, n, pss_avail_themes_orig, sizeof(pss_avail_themes_orig));
    n = pss_abs(p, n, 0x25, 0x10);
    void *target = X4B(pnat_base, PSS_AVAIL_THEMES_FN) + sizeof(pss_avail_themes_orig);
    memcpy(p + 0x10, &target, 8);
}
/* The stubs' unwind entries (x4/unwind.h). Each stub is jumped to from its function's first byte, the
 * caller's return address on top, and calls the gate from the page: its pushes and stack allocation are
 * registered. */
static int pss_unwind(void) {
    static const unwind_op_t whole[4] = {UNWIND_PUSH(2, UW_R9), UNWIND_PUSH(4, UW_R10),
                                         UNWIND_PUSH(6, UW_R11), UNWIND_ALLOC(13, 0x80)},
                             choice[5] = {UNWIND_PUSH(1, UW_RCX), UNWIND_PUSH(2, UW_RDX),
                                          UNWIND_PUSH(4, UW_R8), UNWIND_PUSH(6, UW_R9),
                                          UNWIND_ALLOC(10, 0x28)},
                             argument[5] = {UNWIND_PUSH(1, UW_RCX), UNWIND_PUSH(2, UW_RDX),
                                            UNWIND_PUSH(4, UW_R8), UNWIND_PUSH(6, UW_R9),
                                            UNWIND_ALLOC(10, 0x68)};
    for (unsigned h = 0; h < PSS_HOOKS; h++) {
        const unwind_op_t *ops =
                (h == PSS_H_PAINT || h == PSS_H_ILLEGAL || h == PSS_H_REPAINT || h == PSS_H_AVAIL_THEMES)
                        ? whole
                : h == PSS_H_CLOTHING ? choice
                                      : argument;
        if (!unwind_stub_add_in(pnat_base, "player_settings", pss_page + PSS_STUB * h, PSS_STUB,
                                pss_hook_rva(h), ops, ops == whole ? 4u : 5u)) {
            return 0;
        }
    }
    return 1;
}
/* The rel32 of hook h's jump to its stub. */
static int32_t pss_rel(unsigned h) {
    return (int32_t)((intptr_t)(pss_page + PSS_STUB * h) - (intptr_t)(X4B(pnat_base, pss_hook_rva(h)) + 5));
}
/* 0 X4's bytes, 1 ours, -1 anything else. */
static int pss_state_of(unsigned h) {
    unsigned char now[5];
    if (!read_local(X4B(pnat_base, pss_hook_rva(h)), now, 5)) {
        return -1;
    }
    if (!memcmp(now, pss_hook_orig(h), 5)) {
        return 0;
    }
    if (pss_page && !memcmp(now, pss_patched[h], 5)) {
        return 1;
    }
    return -1;
}
#include "presentation/ui/menus/player_settings/c_kept.h"
/* The entries back that still hold our jump; restored says whether all of them are X4's again. */
static void pss_uninstall(void) {
    for (unsigned h = 0; h < PSS_HOOKS; h++) {
        if (!((pss_done >> h) & 1u)) {
            continue;
        }
        if (pss_state_of(h) == 1 && pview_cas(pss_hook_rva(h), pss_patched[h], pss_hook_orig(h), 5)) {
            pss_done &= ~(1u << h);
        }
    }
    pss_restored = !pss_done;
    if (!pss_done) {
        pss_installed = 0;
    }
}
/* The stubs, their unwind entries, then the entries' jumps; all of them or none. */
static int pss_install(void) {
    if (!pss_page) {
        pss_page = pss_alloc_page();
    }
    if (!pss_page) {
        return 0;
    }
    for (unsigned h = 0; h < PSS_HOOKS; h++) {
        if (pss_state_of(h) != 0) {
            return 0;
        }
    }
    DWORD old, ignored;
    if (!VirtualProtect(pss_page, PSS_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    for (unsigned h = 0; h < PSS_HOOKS; h++) {
        pss_write_stub(pss_page + PSS_STUB * h, h);
        int32_t d = pss_rel(h);
        pss_patched[h][0] = 0xe9;
        memcpy(pss_patched[h] + 1, &d, 4);
    }
    pss_write_avail_tramp(pss_page + PSS_AVAIL_TRAMP_AT);
    if (!VirtualProtect(pss_page, PSS_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), pss_page, PSS_PAGE);
    if (!pss_unwind()) {
        return 0;
    }
    pss_restored = 0;
    pss_installed = 1;
    for (unsigned h = 0; h < PSS_HOOKS; h++) {
        if (!pview_cas(pss_hook_rva(h), pss_hook_orig(h), pss_patched[h], 5)) {
            pss_uninstall();
            return 0;
        }
        pss_done |= 1u << h;
    }
    return 1;
}
/* 1 while every entry holds our jump and every stub is as written. */
static int pss_intact(void) {
    for (unsigned h = 0; h < PSS_HOOKS; h++) {
        unsigned char want[PSS_STUB];
        pss_write_stub(want, h);
        if (pss_state_of(h) != 1 || memcmp(pss_page + PSS_STUB * h, want, PSS_STUB)) {
            return 0;
        }
    }
    unsigned char want_tramp[PSS_AVAIL_TRAMP_LEN];
    pss_write_avail_tramp(want_tramp);
    if (memcmp(pss_page + PSS_AVAIL_TRAMP_AT, want_tramp, PSS_AVAIL_TRAMP_LEN)) {
        return 0;
    }
    return 1;
}
