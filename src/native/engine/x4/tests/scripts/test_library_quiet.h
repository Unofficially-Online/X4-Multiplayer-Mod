/* Library quiet (x4/scripts/library_quiet.h) on X4's image: X4's own bodies of LearnBlueprint and AddResearch
 * run, with a recorder in place of the two adds behind them. Without the module both adds are told to speak;
 * while the asking thread has it quiet both are silent; before, behind and on another thread they speak. */

typedef struct {
    void *player;
    uint64_t ware;
    int known, silent;
    unsigned calls;
} test_libq_seen;
static test_libq_seen test_libq_got[LIBQ_SITES];
static void test_libq_blueprint(void *player, void *item, char known, char silent) {
    test_libq_seen *got = &test_libq_got[LIBQ_BLUEPRINT];
    got->player = player;
    memcpy(&got->ware, item, 8);
    got->known = known;
    got->silent = silent;
    got->calls++;
}
static void test_libq_research(void *player, void *item, char silent) {
    test_libq_seen *got = &test_libq_got[LIBQ_RESEARCH];
    got->player = player;
    memcpy(&got->ware, item, 8);
    got->silent = silent;
    got->calls++;
}
/* The recorders behind the two bodies, and an empty answer for the ware look-ups; 0: X4's bytes again. */
static void test_libq_plant(int plant) {
    static const unsigned places[5] = {X4_RVA_PLAYER_ADD_BLUEPRINT, X4_RVA_PLAYER_ADD_RESEARCH_BLUEPRINTS,
                                       0x8fa420, 0x720cc0, 0x721ff0};
    static const unsigned char nothing[3] = {0x31, 0xc0, 0xc3};
    static unsigned char was[5][16];
    for (unsigned i = 0; i < 5; i++) {
        unsigned char *at = X4P(places[i]);
        if (!plant) {
            memcpy(at, was[i], 16);
            continue;
        }
        memcpy(was[i], at, 16);
        if (i < 2) {
            pview_abs_jump(at, (const unsigned char *)(i ? (uintptr_t)test_libq_research
                                                         : (uintptr_t)test_libq_blueprint));
        } else {
            memcpy(at, nothing, sizeof(nothing));
        }
    }
}
/* X4's two bodies once each: both adds must have been told `silent`. */
static void test_libq_give(int silent) {
    typedef void (*give)(void *player, uint64_t ware, double a, double b, double c);
    static unsigned char player[8];
    test_libq_plant(1);
    memset(test_libq_got, 0, sizeof(test_libq_got));
    ((give)(void *)X4P(X4_RVA_PLAYER_LEARN_BLUEPRINT))(player, 77, 1, 2, 3);
    ((give)(void *)X4P(X4_RVA_PLAYER_ADD_RESEARCH))(player, 78, 1, 2, 3);
    test_libq_plant(0);
    for (unsigned i = 0; i < LIBQ_SITES; i++) {
        assert(test_libq_got[i].calls == 1 && test_libq_got[i].player == player &&
               test_libq_got[i].ware == 77u + i && test_libq_got[i].silent == silent);
    }
    assert(test_libq_got[LIBQ_BLUEPRINT].known == 1);
}
static void test_libq_refused(void) {
    pnat_base = NULL;
    assert(!libq_open() && !strcmp(libq_self()->why, "no_image"));
    pnat_base = image;
    X4P(X4_RVA_PLAYER_ADD_RESEARCH_ADD_CALL)[1] ^= 1;
    assert(!libq_open() && !strcmp(libq_self()->why, "pins") && !libq_self()->thread && !libq_installed());
    X4P(X4_RVA_PLAYER_ADD_RESEARCH_ADD_CALL)[1] ^= 1;
}
static void test_library_quiet_native_image(const char *path) {
    unsigned char *const prior = image, *const base = pnat_base;
    char row[128];
    DWORD old;
    image = test_pmath_map(path);
    pnat_base = image;
    assert(VirtualProtect(X4P(0x1000), 0x1000000, PAGE_EXECUTE_READWRITE, &old));
    test_libq_give(0);
    test_libq_refused();
    test_libq_give(0);
    assert(libq_open() && libq_installed() == LIBQ_SITES);
    test_libq_give(1);
    libq_self()->thread ^= 1; /* another thread asked for it */
    test_libq_give(0);
    libq_close();
    test_libq_give(0);
    assert(libq_open() && libq_known());
    test_libq_give(1);
    assert(libq_status(row, sizeof(row)) && !strcmp(row, "sites=2/2 blueprints=2 research=2 why=-") &&
           !libq_status(row, 8));
    assert(libq_restore() && !libq_installed() && !libq_self()->thread && libq_known());
    test_libq_give(0);
    assert(VirtualFree(libq_self()->page, 0, MEM_RELEASE) && VirtualFree(image, 0, MEM_RELEASE));
    libq_self()->page = NULL;
    image = prior;
    pnat_base = base;
    puts("library quiet on X4's image: LearnBlueprint and AddResearch speak without it, silent with it");
}
