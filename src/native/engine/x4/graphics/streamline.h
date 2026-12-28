/* Streamline setup and device loss checks on the pinned executables. */
#define SL_SETUP_SITE 0xfb1d97u
#define SL_SETUP_FN 0xfb1c10u
#define SL_SETUP_FN_SIZE 0x270u
static const unsigned char sl_setup_original[8] = {0x48, 0x8b, 0xcb, 0xe8, 0xf1, 0xde, 0xff, 0xff};
static const unsigned char sl_setup_failure[8] = {0x48, 0x8b, 0x43, 0x30, 0x44, 0x89, 0x38, 0x90};
/* The pins hash a copy of the function with the site's original bytes. A guard left by an earlier
 * DLL copy is the only other content accepted there, and the hash proves the rest. */
static int sl_setup_pins(void) {
    const char *setup, *shutdown;
    switch (x4_builds[x4_build].number) {
        case 611726:
            setup = "609c9ef1687699f31ebc86a4ebf4b118d19eb86f0898b5d18b7d0097737e1602";
            shutdown = "373e273e0a211b49a1ff38fe29b8caf647bc9f7e5fa567d428302ccf2586ae44";
            break;
        case 634655: /* one build of X4, linked for each shop */
            setup = x4_builds[x4_build].steam
                            ? "6878c8b839a8d273b545afb162802c36d147fd3abaeb29fc6f8d9e54ec26ee56"
                            : "6881828db5b0856e118b7f22e2df584862e30c05f3e8acd7eef2cbd82c0a4cf2";
            shutdown = x4_builds[x4_build].steam
                               ? "ee1bbea319362c711a41a2591ac2249a72895ad99da28b55a15abaa7b86f63f1"
                               : "f92d6e9a6524bf95910b0482f6e169e943e5190bcc3c9d803d21896d26d404f1";
            break;
        default:
            return 0;
    }
    unsigned char code[SL_SETUP_FN_SIZE], *site = code + (SL_SETUP_SITE - SL_SETUP_FN);
    memcpy(code, X4P(SL_SETUP_FN), sizeof(code));
    const int guarded = !memcmp(site, sl_setup_failure, sizeof(sl_setup_failure));
    if (guarded) {
        memcpy(site, sl_setup_original, sizeof(sl_setup_original));
    }
    /* one 16-byte block (view_cas_bytes swaps the 8 bytes at once); r15 is zeroed at 0xfb1c64 */
    return (x4_rva(SL_SETUP_SITE) & 15u) <= 8u && hash_ok(code, sizeof(code), setup) &&
           hash_ok(X4P(0xfafc90u), 0x48u, shutdown) &&
           (guarded || x4_rel_target(0xfb1d9fu, 0xfb1d9bu) == 0xfafc90u) &&
           !memcmp(X4P(0xfb1c64u), "\x45\x33\xff", 3);
}
#define SL_GFX_FLAGS 0x6adfbc0u
#define SL_GFX_DEVICE_LOST 0x40000u
#define SL_PRESENT_LOST_OR 0x100df07u   /* or dword [rip+d], 0x40000 (10 bytes) */
#define SL_STREAMLINE_HELPER 0x6cf1908u
static int sl_rebuild_pins(void) {
    const unsigned char *p = X4P(SL_PRESENT_LOST_OR);
    int32_t d;
    uint32_t imm;
    memcpy(&d, p + 2, 4);
    memcpy(&imm, p + 6, 4);
    return p[0] == 0x81 && p[1] == 0x0d && imm == SL_GFX_DEVICE_LOST && p + 10 + d == X4P(SL_GFX_FLAGS);
}
static unsigned sl_active_byte(void) {
    unsigned char *helper = NULL, *inner = NULL, on = 0;
    if (!read_local(X4P(SL_STREAMLINE_HELPER), &helper, 8) || !helper ||
        !read_local(helper + 0x30, &inner, 8) || !inner || !read_local(inner, &on, 1)) {
        return 9u;
    }
    return on != 0;
}

static int sl_setup_guarded(void) {
    return !memcmp(X4P(SL_SETUP_SITE), sl_setup_failure, sizeof(sl_setup_failure));
}
static void sl_test_mark_device_lost(void) {
    InterlockedOr((volatile LONG *)X4P(SL_GFX_FLAGS), (LONG)SL_GFX_DEVICE_LOST);
}
