/* X4's window procedure sets its suspend flag in two places a player can reach by leaving the game: WM_SIZE of a minimized
 * window, and WM_ACTIVATEAPP when a window in full screen loses the focus. While the flag stands X4 starts no frame, and so
 * no step. Check the ways there and every store before changing either. */
#define MINIMIZE_SITE 0x12aed88u
/* The flags X4 sets beside it, each by its own number: GOG's build lays small variables in another order. */
#define MINIMIZE_SUSPEND 0x38f52eeu
#define MINIMIZE_PAUSED 0x38f52ebu
#define MINIMIZE_HIDDEN 0x38f52ecu
#define MINIMIZE_SHOWN 0x38f52efu
static const unsigned char minimize_original[5] = {0xe9, 0x19, 6, 0, 0};
static const unsigned char minimize_joined[5] = {0xe9, 0x27, 6, 0, 0};
/* WM_ACTIVATEAPP without the focus, full screen: the value X4 writes into the suspend flag there, one byte. */
#define LEAVE_BRANCH 0x12aefe0u
#define LEAVE_SITE 0x12af001u
#define LEAVE_SCREEN_MODE 0x6adfba4u /* 2: full screen */
static const unsigned char leave_original[1] = {1};
static const unsigned char leave_joined[1] = {0};
static int leave_store(const unsigned char *at, const unsigned char *flag) {
    int32_t to;
    memcpy(&to, at + 2, 4);
    return !memcmp(at, "\xc6\x05", 2) && at[6] == 1 && (!flag || to == flag - (at + 7));
}
static int leave_pins(void) {
    const unsigned char *branch = X4P(LEAVE_BRANCH), *suspended = X4P(MINIMIZE_SUSPEND);
    uint32_t handler;
    int32_t mode;
    memcpy(&handler, X4P(0x12af414u), 4);
    memcpy(&mode, branch + 2, 4);
    return X4P(0x12af424u)[WM_ACTIVATEAPP - 2] == 3 && handler == x4_rva(0x12aeef8u) &&
           !memcmp(branch, "\x83\x3d", 2) && mode == X4P(LEAVE_SCREEN_MODE) - (branch + 7) &&
           !memcmp(branch + 6, "\x02\x0f\x85\xc7\x03\x00\x00\x33\xd2\x48\x8b\x0d", 12) &&
           branch[22] == 0xe8 && leave_store(branch + 27, suspended) && branch + 33 == X4P(LEAVE_SITE) &&
           leave_store(branch + 34, X4P(MINIMIZE_PAUSED)) && leave_store(branch + 41, 0);
}
static int minimize_pins(void) {
    const unsigned char *size = X4P(0x12aed74u), *pause = X4P(0x12af3a6u), *epilogue = X4P(0x12af3b4u);
    const unsigned char *suspended = X4P(MINIMIZE_SUSPEND);
    int32_t a, b, c, d;
    uint32_t handler;
    /* Both builds have the same instructions. Their data moved relative
     * to the code, so check each RIP-relative operand against its flag. */
    memcpy(&handler, X4P(0x12af40cu), 4);
    memcpy(&a, size + 9, 4);
    memcpy(&b, size + 15, 4);
    memcpy(&c, pause + 2, 4);
    memcpy(&d, pause + 9, 4);
    return X4P(0x12af424u)[WM_SIZE - 2] == 1 && handler == x4_rva(0x12aed74u) &&
           !memcmp(size, "\x48\x83\xff\x01\x75\x13\x40\x88\x3d", 9) &&
           a == X4P(MINIMIZE_HIDDEN) - (size + 13) && !memcmp(size + 13, "\xc6\x05", 2) && size[19] == 0 &&
           b == X4P(MINIMIZE_SHOWN) - (size + 20) &&
           size + 20 == X4P(MINIMIZE_SITE) && !memcmp(size + 20, minimize_original, 5) &&
           size + 25 + 0x619 == pause && size + 25 + 0x627 == epilogue && !memcmp(pause, "\xc6\x05", 2) &&
           pause[6] == 1 && c == X4P(MINIMIZE_PAUSED) - (pause + 7) && !memcmp(pause + 7, "\xc6\x05", 2) &&
           pause[13] == 1 && d == suspended - (pause + 14) &&
           !memcmp(epilogue, "\x4c\x8b\xcd\x4c\x8b\xc7\x8b\xd6\x49\x8b\xce", 11);
}

static unsigned char *minimize_site(void) {
    return X4P(MINIMIZE_SITE);
}
static unsigned char *leave_site(void) {
    return X4P(LEAVE_SITE);
}
