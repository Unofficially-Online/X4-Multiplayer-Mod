/* Steering factory ABI, thread and object fields, and the clock layouts used by the load hook. */
#define LSTR_ENTRY 0xec54b0u /* U::Path behaviour factory (model, type) */
#define LSTR_HEAD 5u /* push rbp; push rbx; push rsi; push rdi */
#define LSTR_PIN 0x1eu
#define LSTR_STUB 0x00u
#define LSTR_TRAMPOLINE 0x20u
#define LSTR_DOGFIGHT2 0x2c4db70u /* U::Path::DogfightBehaviour2 */
#define LSTR_SIDE 0x80u
static const unsigned lstr_callers[3] = {0xec466du, 0xec6f49u,
                                         0xec7032u}; /* call 0xec54b0: the constructor, vfunc9, vfunc12 */
static const unsigned char lstr_pin[LSTR_PIN] = {0x40, 0x55, 0x53, 0x56, 0x57, 0x41, 0x56, 0x48, 0x8b, 0xec,
                                                 0x48, 0x81, 0xec, 0x80, 0x00, 0x00, 0x00, 0x0f, 0x29, 0x74,
                                                 0x24, 0x70, 0x48, 0x8b, 0xf9, 0xff, 0xca, 0x83, 0xfa, 0x32};
typedef void *(*lstr_fn)(void *model, int type, void *r8,
                         void *r9); /* r8, r9: whatever the caller left (passed on) */
static int lstr_mode, lstr_installed;
static const char *lstr_why = "off";
static unsigned char *lstr_page;
static unsigned char lstr_patched[5];
static lstr_fn lstr_original_test; /* tests: in place of the trampoline */
static uint64_t lstr_own_test;     /* tests: the word a behaviour is made with behind the load; 0: by the owners' rule */
static uint64_t *lstr_word_test; /* tests: in place of the thread's word */
static int view_cas_bytes(unsigned rva, const unsigned char *expected, const unsigned char *value,
                          unsigned n); /* determinism/attention/view_points/view_points.h */
static uint64_t *lstr_word(void) {
    if (lstr_word_test) {
        return lstr_word_test;
    }
    void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    return tls && tls[0] ? (uint64_t *)((unsigned char *)tls[0] + 0x318) : NULL;
}
/* The ship's runtime ID (0: none or unreadable) and, into `ship`, the ship. */
static uint64_t lstr_runtime(const unsigned char *model, unsigned char **ship) {
    unsigned char *agent = NULL;
    uint64_t runtime = 0;
    *ship = NULL;
    if (!model || !read_local(model + 0x10, &agent, 8) || !agent || !read_local(agent + 0xef0, ship, 8) ||
        !*ship || !read_local(*ship + 8, &runtime, 8)) {
        return 0;
    }
    return runtime;
}
/* The ship's saved ID (0: none or unreadable). */
static uint64_t lstr_ship(const unsigned char *model) {
    unsigned char *ship;
    const uint64_t runtime = lstr_runtime(model, &ship);
    return runtime ? world_identity_lookup(runtime) : 0;
}
/* The behaviour's class (vtable RVA, 0 unreadable) and the hash of the fields its constructor
 * writes (join_steer_classes; the class alone when unknown). */
static uint64_t lstr_fields(const unsigned char *behaviour, uint32_t *vtable, int32_t *side,
                            unsigned char *raw, uint32_t *raw_n) {
    uintptr_t v = 0;
    *vtable = 0;
    *side = 0;
    *raw_n = 0;
    if (!behaviour || !read_local(behaviour, &v, 8) || !v || v < (uintptr_t)image ||
        v >= (uintptr_t)X4P(0x6fa9000u)) {
        return 0;
    }
    *vtable = (uint32_t)X4R(v);
    uint64_t h = lockstep_mix(0x4c53544649454c44ULL ^ *vtable);
    const int c = join_steer_class_of(*vtable);
    if (c >= 0) {
        unsigned char bytes[0x100];
        const join_steer_class *k = &join_steer_classes[c];
        const unsigned n = join_steer_bytes(k->r, k->n);
        if (n <= sizeof(bytes) && join_steer_state(behaviour, k, bytes)) {
            for (unsigned i = 0; i < n; i++) {
                h = lockstep_mix(h ^ bytes[i] ^ ((uint64_t)i << 8));
            }
            *raw_n = n < LSTR_RAW ? n : LSTR_RAW;
            memcpy(raw, bytes, *raw_n);
        } else {
            h = lockstep_mix(h ^ 1);
        }
    }
    if (*vtable == LSTR_DOGFIGHT2) {
        read_local(behaviour + LSTR_SIDE, side, 4);
    }
    return h;
}
/* The two clocks a constructor may read: the pathing manager's pass time (+0x200, what the factory
 * stores as a creation time) and the calling thread's game time (TLS slot0 +0x300). 0: unreadable
 * (tests: no image). */
/* the game time every thread copies into TLS +0x300 (lockstep_gravidar.h) */
#define LSTR_GAME_TIME 0x6b60e38u
static void lstr_clocks(uint64_t *pm, uint64_t *tls_time, uint64_t *game_time) {
    *pm = 0;
    *tls_time = 0;
    *game_time = 0;
    unsigned char *manager = NULL;
    if (image && read_local(X4P(PATH_DET_MANAGER), &manager, 8) && manager) {
        read_local(manager + 0x200, pm, 8);
    }
    if (image) {
        read_local(X4P(LSTR_GAME_TIME), game_time, 8);
    }
    if (!lstr_word_test) {
        void **tls = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
        if (tls && tls[0]) {
            read_local((unsigned char *)tls[0] + 0x300, tls_time, 8);
        }
    }
}
/* The constructors that store the pathing pass time (*0x6cf21c8 +0x200) as a creation time, by
 * class (each store pinned in the native test): during the load that is the time of the last pass
 * THIS process ran (the world before, the menu, a session before a resync): per process. The steps
 * read it back (Spiral's weave phase, EvasiveSpiral's and EvasiveLoop's age, Chase's 45 s limit,
 * ...). In the load such a field is set to the game time the load has put in place (LSTR_GAME_TIME:
 * the save's), the same on every PC; only a field that holds exactly what the constructor stored. */
typedef struct {
    uint32_t vtable;
    uint8_t n, plus45;
    uint16_t at[2];
} lstr_clock_class;
static const lstr_clock_class lstr_clock_classes[] = {
        {0x2c4db70u, 1, 0, {0x88, 0}}, /* DogfightBehaviour2 (store 0xec5b74) */
        {0x2c4dcf0u, 1, 0, {0x20, 0}}, /* CrazyIvanBehaviour (0xec617d) */
        {0x2c4e3c0u, 1, 0, {0x20, 0}}, /* SpiralBehaviour (0xec628b) */
        {0x2c4e840u, 1, 1, {0x90, 0}}, /* ChaseBehaviour: time + 45 (0xec656a, 0xec6572) */
        {0x2c4d348u, 1, 0, {0x18, 0}}, /* EvasiveLoopBehaviour (0xec692d) */
        {0x2c4d288u, 1, 0, {0x60, 0}}, /* EvasiveSimpleSteeringBehaviour (0xec69c4) */
        {0x2c4d1c8u, 1, 0, {0x60, 0}}, /* EvasiveRandomSteeringBehaviour (0xec6a89) */
        {0x2c4f240u, 2, 0, {0xb8, 0xc0}}, /* DevelopmentSteeringBehaviour (0xec6d5a, 0xec6d68) */
        {0x2c4d048u,
         1,
         0,
         {0x18, 0}}, /* EvasiveSpiralSteeringBehaviour (its base constructor 0xed8550: 0xed8596) */
        {0x2c4d108u, 1, 0, {0x18, 0}}, /* EvasiveRollSteeringBehaviour (that base constructor itself) */
        {0x2c4dab0u, 1, 0, {0x20, 0}}}; /* GainDistanceBehaviour (0xed22e0: 0xed23ef) */
#define LSTR_CLOCK_CLASSES ((unsigned)(sizeof(lstr_clock_classes) / sizeof(*lstr_clock_classes)))
static const lstr_clock_class *lstr_clock_class_of(uint32_t vtable) {
    for (unsigned c = 0; c < LSTR_CLOCK_CLASSES; c++) {
        if (lstr_clock_classes[c].vtable == vtable) {
            return &lstr_clock_classes[c];
        }
    }
    return NULL;
}
/* 1 when a time field was set; pm: the pass time read before the call; game: the time to put in. */
static int lstr_retime(unsigned char *behaviour, uint64_t pm, uint64_t game) {
    uintptr_t v = 0;
    if (!behaviour || !read_local(behaviour, &v, 8) || !v || v < (uintptr_t)image ||
        v >= (uintptr_t)X4P(0x6fa9000u)) {
        return 0;
    }
    const lstr_clock_class *k = lstr_clock_class_of((uint32_t)X4R(v));
    if (!k) {
        return 0;
    }
    double stored, now, want;
    memcpy(&stored, &pm, 8);
    memcpy(&now, &game, 8);
    if (k->plus45) {
        stored += 45.0;
        now += 45.0;
    }
    int done = 0;
    for (unsigned i = 0; i < k->n; i++) {
        double field;
        if (!read_local(behaviour + k->at[i], &field, 8) || memcmp(&field, &stored, 8) || !game ||
            !isfinite(now)) {
            InterlockedIncrement64(&lstr_counts.untimed);
            continue;
        }
        want = now;
        memcpy(behaviour + k->at[i], &want, 8);
        InterlockedIncrement64(&lstr_counts.timed);
        done = 1;
    }
    return done;
}
/* CrazyIvanBehaviour makes two more times of its creation time: +0x28 = +0x20 + 3 + a draw below 3,
 * +0x30 = that + 5 + a draw below 3 (the constructor's second and third draw; its first is the side).
 * The steps ask whether the game's time is past them (vfunc17 0xed5aa0). */
#define LSTR_CRAZY_IVAN 0x2c4dcf0u
#define LSTR_CRAZY_TIMES 0x28u
static float lstr_draw(uint64_t *word, float range) { /* Random::FloatState (0x14ddc90) */
    const uint64_t x = *word * 0x5851f42d4c957f2dULL + 0x14057b7ef767814fULL;
    const uint64_t hi = x >> 30;
    *word = hi | (x << 34);
    return (float)(uint32_t)hi * 0x1p-32f * range;
}
static void lstr_crazy_times(double times[2], uint64_t created, uint64_t word) {
    double from;
    memcpy(&from, &created, 8);
    (void)lstr_draw(&word, 1.0f);
    times[0] = from + 3.0 + (double)lstr_draw(&word, 3.0f);
    times[1] = times[0] + 5.0 + (double)lstr_draw(&word, 3.0f);
}
/* 1 when the two were set; start: the word the constructor began with. As lstr_retime: only when
 * they hold exactly what it made of pm. */
static int lstr_retime_crazy(unsigned char *behaviour, uint64_t pm, uint64_t game, uint64_t start) {
    uintptr_t v = 0;
    if (!behaviour || !read_local(behaviour, &v, 8) || !v || v < (uintptr_t)image ||
        v >= (uintptr_t)X4P(0x6fa9000u) || (uint32_t)X4R(v) != LSTR_CRAZY_IVAN) {
        return 0;
    }
    double held[2], made[2], want[2];
    lstr_crazy_times(made, pm, start);
    lstr_crazy_times(want, game, start);
    if (!read_local(behaviour + LSTR_CRAZY_TIMES, held, 16) || memcmp(held, made, 16) || !game ||
        !isfinite(want[1])) {
        InterlockedIncrement64(&lstr_counts.untimed);
        return 0;
    }
    memcpy(behaviour + LSTR_CRAZY_TIMES, want, 16);
    InterlockedIncrement64(&lstr_counts.timed);
    return 1;
}
