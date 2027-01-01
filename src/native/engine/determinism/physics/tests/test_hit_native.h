/* Hit claims, native side, on fake engine memory: the real call-site patch and
 * stub executed with R14 = bullet through a hand-assembled caller, first-sight
 * keys, suppression, owner evaluation (incoming against the displayed pose,
 * outgoing shifted d ticks), proposal -> admission -> resolution with the
 * injected OnHit/cancel/kill, the keyed RNG word, an unwinding injection, the
 * stop check and restoration. Native image: pins, Kill slot, call site. */
typedef struct {
    unsigned char *component;
    float position[3];
    float fraction; /* 0: 0.5 */
} test_hitn_body;
static test_hitn_body test_hitn_bodies[8];
static unsigned test_hitn_body_count, test_hitn_casts, test_hitn_onhits, test_hitn_cancels, test_hitn_kills,
        test_hitn_throw;
static float test_hitn_last_origin[4];
static float test_hitn_info[16], test_hitn_normal[4];
static void *test_hitn_hit_bullet, *test_hitn_hit_target, *test_hitn_kill_killer;
static unsigned test_hitn_cancel_code, test_hitn_kill_reason;
static double test_hitn_onhit_time, test_hitn_kill_time;
static uint64_t test_hitn_word_seen;
static volatile uint64_t test_hitn_word;
static unsigned char test_hitn_defaults[0x500];
static struct {
    uint64_t runtime;
    void *object;
} test_hitn_objects[HITN_PROBES + 16];
static unsigned test_hitn_object_count;
/* The stack slots a5..a15 the caller passes (UpdateFlight's shape: an object,
 * 0, 0, byte 0, an unset slot, a qword, byte 1, dword, 7, dword, byte 1). Every
 * call - the original and the owner's extra casts - must see all of them. */
static uintptr_t test_hitn_tail[11];
static unsigned test_hitn_tail_checked;
/* X4's nearest-hit collector as the cast uses it: a hit replaces the result only when it is nearer. */
typedef struct {
    void *table;
    unsigned char unused[0x28];
    unsigned char *result;
} test_hitn_collector;
_Static_assert(offsetof(test_hitn_collector, result) == 0x30, "where X4's collector keeps its result");
static void test_hitn_nearest(unsigned char *collector, const void *hit) {
    const test_hitn_body *b = hit;
    unsigned char *result = ((test_hitn_collector *)(void *)collector)->result;
    const float point[4] = {b->position[0], b->position[1], b->position[2] - 5.0f, 0}, normal[4] = {0, 0, -1, 0},
                fraction = b->fraction > 0 ? b->fraction : 0.5f, held = *(float *)(result + 0x20);
    if (held < 0 || fraction < held) {
        memcpy(result, point, 16);
        memcpy(result + 0x10, normal, 16);
        memcpy(result + 0x20, &fraction, 4);
        memcpy(result + 0x28, &b->component, 8);
    }
}
/* The fake ray cast: every body within 30 m of the origin is a hit, 5 m short of it, handed to the collector through its
 * table's slot; the nearest stays, of equal ones the first. */
static uintptr_t test_hitn_cast(void *system, unsigned char *result, const float *origin, const float *ray,
                                uintptr_t a5, uintptr_t a6, uintptr_t a7, uintptr_t a8, uintptr_t a9,
                                uintptr_t a10, uintptr_t a11, uintptr_t a12, uintptr_t a13, uintptr_t a14,
                                uintptr_t a15) {
    const uintptr_t tail[11] = {a5, a6, a7, a8, a9, a10, a11, a12, a13, a14, a15};
    assert(system == (void *)0x5157 && ray && !memcmp(tail, test_hitn_tail, sizeof(tail)));
    ++test_hitn_tail_checked;
    ++test_hitn_casts;
    memcpy(test_hitn_last_origin, origin, 16);
    test_hitn_collector collector = {.result = result};
    for (unsigned i = 0; i < test_hitn_body_count; i++) {
        const test_hitn_body *b = &test_hitn_bodies[i];
        float d2 = 0;
        for (unsigned k = 0; k < 3; k++) {
            float d = origin[k] - b->position[k];
            d2 += d * d;
        }
        if (d2 < 30.0f * 30.0f) {
            hitn_nearest_fn take;
            memcpy(&take, X4P(HITN_THROUGH_SLOT), 8);
            take((unsigned char *)&collector, b);
        }
    }
    return *(float *)(result + 0x20) >= 0.0f;
}
static unsigned test_hitn_apply_seen, test_hitn_local_seen;
static void test_hitn_onhit(void *bullet, void *target, const float *info, const float *normal, double time) {
    ++test_hitn_onhits;
    test_hitn_hit_bullet = bullet;
    test_hitn_hit_target = target;
    memcpy(test_hitn_info, info, 64);
    memcpy(test_hitn_normal, normal, 16);
    test_hitn_onhit_time = time;
    test_hitn_word_seen = test_hitn_word;
    test_hitn_apply_seen = (unsigned)hitn_apply_depth;
    test_hitn_local_seen = (unsigned)uirep_local_phase();
    if (test_hitn_throw) {
        RaiseException(0xe0525233, 0, 0, NULL);
    }
}
static void *test_hitn_spent; /* the shot whose ends were taken back last, and the ends given by kept.h */
static unsigned test_hitn_spents;
static double test_hitn_spent_time;
static void test_hitn_cancel(void *bullet, unsigned code) {
    if (bullet != test_hitn_hit_bullet) { /* kept.h: its new end follows */
        assert(code == 0xeb);
        test_hitn_spent = bullet;
        return;
    }
    assert(bullet == test_hitn_hit_bullet);
    ++test_hitn_cancels;
    test_hitn_cancel_code = code;
}
static void test_hitn_kill(void *bullet, unsigned reason, void *killer, double time) {
    if (reason == HITN_KEPT_REASON) {
        assert(bullet == test_hitn_spent && !killer);
        ++test_hitn_spents;
        test_hitn_spent_time = time;
        return;
    }
    assert(bullet == test_hitn_hit_bullet);
    ++test_hitn_kills;
    test_hitn_kill_reason = reason;
    test_hitn_kill_killer = killer;
    test_hitn_kill_time = time;
}
/* X4's list was emptied: how often, and behind how many hits' ends. */
static struct {
    unsigned times, kills;
} test_hitn_flushed;
static void test_hitn_flush(void) {
    ++test_hitn_flushed.times;
    test_hitn_flushed.kills = test_hitn_kills;
}
static unsigned char *test_hitn_defaults_of(uintptr_t macro) {
    assert(macro == 0x1234);
    return test_hitn_defaults;
}
static void *test_hitn_find(void *map, uint64_t runtime, unsigned flags) {
    assert(!map && flags == 4);
    for (unsigned i = 0; i < test_hitn_object_count; i++) {
        if (test_hitn_objects[i].runtime == runtime) {
            return test_hitn_objects[i].object;
        }
    }
    return NULL;
}
static void test_hitn_fly(uint64_t runtime, unsigned char *object) { /* the registry knows it */
    assert(test_hitn_object_count < sizeof(test_hitn_objects) / sizeof(*test_hitn_objects));
    test_hitn_objects[test_hitn_object_count].runtime = runtime;
    test_hitn_objects[test_hitn_object_count++].object = object;
}
static void test_hitn_leave(uint64_t runtime) { /* the registry no longer knows it */
    unsigned i = 0;
    while (i < test_hitn_object_count && test_hitn_objects[i].runtime != runtime) {
        i++;
    }
    assert(i < test_hitn_object_count);
    test_hitn_objects[i].runtime = 0;
}
typedef struct {
    unsigned char object[0x300], controller[0x100], slots[2 * 0x1a0];
} test_hitn_ship;
static void test_hitn_ship_make(test_hitn_ship *s, uint64_t runtime, void *zone, float x, float z) {
    memset(s, 0, sizeof(*s));
    unsigned char *controller = s->controller, *slots = s->slots;
    memcpy(s->object + 8, &runtime, 8);
    memcpy(s->object + 0x70, &zone, 8);
    memcpy(s->object + 0x200, &controller, 8);
    uintptr_t vtable = (uintptr_t)(X4P(HITN_NAV_VTABLE));
    memcpy(controller, &vtable, 8);
    memcpy(controller + 0x30, &slots, 8);
    float bank[24] = {x, 0, z, 1, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 50, 0, 0, 0, 0, 0};
    memcpy(slots, bank, sizeof(bank));
    test_hitn_objects[test_hitn_object_count].runtime = runtime;
    test_hitn_objects[test_hitn_object_count++].object = s->object;
}
typedef struct {
    unsigned char object[0x300], controller[0x100];
} test_hitn_bullet;
static void test_hitn_bullet_make(test_hitn_bullet *b, uint64_t runtime, void *zone, void *weapon,
                                  const float position[3], float speed, double now) {
    memset(b, 0, sizeof(*b));
    unsigned char *controller = b->controller;
    uintptr_t vtable = (uintptr_t)(X4P(HITN_BULLET_VTABLE)), linear = (uintptr_t)(X4P(HITN_LINEAR_VTABLE));
    uintptr_t macro = 0x1234;
    memcpy(b->object, &vtable, 8);
    memcpy(b->object + 8, &runtime, 8);
    memcpy(b->object + 0x60, &macro, 8);
    memcpy(b->object + 0x70, &zone, 8);
    memcpy(b->object + 0x200, &controller, 8);
    memcpy(b->object + 0x2a0, &weapon, 8);
    memcpy(controller, &linear, 8);
    memcpy(controller + 0x20, position, 12);
    memcpy(controller + 0x60, &now, 8);
    float velocity[3] = {0, 0, speed};
    memcpy(controller + 0x80, velocity, 12);
    test_hitn_objects[test_hitn_object_count].runtime = runtime;
    test_hitn_objects[test_hitn_object_count++].object = b->object;
}
/* push r14; mov r14,imm64; sub rsp,0x80; eleven times mov rax,imm64; mov [rsp+0x20+8i],rax (the stack
 * slots a5..a15 as UpdateFlight stores them); call rel32; add rsp,0x80; pop r14; ret. rcx/rdx/r8/r9 pass
 * through from the C caller. */
typedef uintptr_t (*test_hitn_caller_fn)(void *, void *, const float *, const float *);
static test_hitn_caller_fn test_hitn_caller(unsigned char *code, void *bullet, void *zone,
                                            unsigned char *target) {
    unsigned n = 0;
    const uintptr_t tail[11] = {(uintptr_t)zone,
                                0,
                                0,
                                0x1100,
                                0xa9a9a9a9a9a9a9a9ULL,
                                (uintptr_t)0x7ffd12345678ULL,
                                0x2201,
                                0xffffffff00000c11ULL,
                                7,
                                0x00000000ffffffffULL,
                                0x3301};
    memcpy(test_hitn_tail, tail, sizeof(tail));
    code[n++] = 0x41;
    code[n++] = 0x56;
    code[n++] = 0x49;
    code[n++] = 0xbe;
    memcpy(code + n, &bullet, 8);
    n += 8;
    code[n++] = 0x48;
    code[n++] = 0x81;
    code[n++] = 0xec;
    code[n++] = 0x80;
    code[n++] = 0;
    code[n++] = 0;
    code[n++] = 0;
    for (unsigned i = 0; i < 11; i++) {
        code[n++] = 0x48;
        code[n++] = 0xb8;
        memcpy(code + n, &tail[i], 8);
        n += 8;
        code[n++] = 0x48;
        code[n++] = 0x89;
        code[n++] = 0x44;
        code[n++] = 0x24;
        code[n++] = (unsigned char)(0x20 + 8 * i);
    }
    code[n++] = 0xe8;
    int32_t rel = (int32_t)((intptr_t)target - (intptr_t)(code + n + 4));
    memcpy(code + n, &rel, 4);
    n += 4;
    code[n++] = 0x48;
    code[n++] = 0x81;
    code[n++] = 0xc4;
    code[n++] = 0x80;
    code[n++] = 0;
    code[n++] = 0;
    code[n++] = 0;
    code[n++] = 0x41;
    code[n++] = 0x5e;
    code[n++] = 0xc3;
    FlushInstructionCache(GetCurrentProcess(), code, n);
    return (test_hitn_caller_fn)code;
}
static void test_hitn_native_image(const char *path) {
    FILE *f = fopen(path, "rb");
    assert(f);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    IMAGE_SECTION_HEADER sections[32];
    assert(fread(&dos, 1, sizeof(dos), f) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           !fseek(f, dos.e_lfanew, SEEK_SET));
    assert(fread(&nt, 1, sizeof(nt), f) == sizeof(nt) && x4_select_timestamp(nt.FileHeader.TimeDateStamp) &&
           nt.FileHeader.NumberOfSections <= 32);
    assert(fread(sections, sizeof(*sections), nt.FileHeader.NumberOfSections, f) ==
           nt.FileHeader.NumberOfSections);
    static unsigned char bytes[0x200];
#define TEST_HITN_READ(rva, size)                                                                      \
    do {                                                                                               \
        unsigned offset_ = 0;                                                                          \
        for (unsigned j_ = 0; j_ < nt.FileHeader.NumberOfSections; j_++)                               \
            if (x4_rva((rva)) >= sections[j_].VirtualAddress &&                                        \
                x4_rva((rva)) + (size) <= sections[j_].VirtualAddress + sections[j_].SizeOfRawData)    \
                offset_ = sections[j_].PointerToRawData + x4_rva((rva)) - sections[j_].VirtualAddress; \
        assert(offset_ && !fseek(f, (long)offset_, SEEK_SET) && fread(bytes, 1, (size), f) == (size)); \
    } while (0)
    for (unsigned i = 0; i < sizeof(hitn_pins_list) / sizeof(*hitn_pins_list); i++) {
        assert(hitn_pins_list[i].size <= sizeof(bytes));
        TEST_HITN_READ(hitn_pins_list[i].rva, hitn_pins_list[i].size);
        assert(hash_ok(bytes, hitn_pins_list[i].size, hitn_pins_list[i].sha));
        bytes[0] ^= 1;
        assert(!hash_ok(bytes, hitn_pins_list[i].size, hitn_pins_list[i].sha));
    }
    TEST_HITN_READ(HITN_BLOCK, 16);
    assert(!memcmp(bytes, hitn_block_original, 16) && bytes[1] == 0xe8);
    int32_t rel;
    memcpy(&rel, bytes + 2, 4);
    assert(X4REL(HITN_SITE + 5, rel) == HITN_CAST);
    TEST_HITN_READ(0xd4f292, 3);
    assert(bytes[0] == 0x4c && bytes[1] == 0x8b && bytes[2] == 0xf1); /* mov r14, rcx */
    TEST_HITN_READ(HITN_BULLET_VTABLE + HITN_KILL_SLOT, 8);
    uint64_t kill;
    memcpy(&kill, bytes, 8);
    assert(kill == nt.OptionalHeader.ImageBase + x4_rva(HITN_KILL));
    uint64_t nearest;
    TEST_HITN_READ(HITN_THROUGH_SLOT, 8);
    memcpy(&nearest, bytes, 8);
    assert(nearest == nt.OptionalHeader.ImageBase + x4_rva(HITN_NEAREST));
#undef TEST_HITN_READ
    fclose(f);
    puts("pinned native image hit claims: cast/OnHit/cancel/Kill/defaults/Find pins, call block, R14 setup and Kill slot verified");
}
/* X4MP_HIT_LOG on a ship with a body of two parts: a pass is a row with the helper's view of the same ray in it, and
 * another pose or another place of a part is another hash. */
static void test_hitn_log_body(unsigned char *ship, const hitn_projectile *e, const float *origin, const float *ray) {
    static unsigned char record[0x30], xbody[0x10], scene[0x28], system[0x1c0], iface[0x10], manager[0x18],
            body[0x80], shape[0x70], parts[2 * 0x28], miss[0x40];
    static unsigned char *bodies[1];
    static char text[8192];
    const struct {
        unsigned char *at;
        const void *value;
    } links[] = {{record + 0x10, xbody}, {record + 0x18, scene},  {scene + 0x20, system}, {system + 0x1b8, iface},
                 {iface + 8, manager},   {manager + 0x10, bodies}, {body + 0x40, shape},   {shape + 0x60, parts}};
    for (unsigned i = 0; i < sizeof(links) / sizeof(links[0]); i++) {
        memcpy(links[i].at, &links[i].value, 8);
    }
    const uint64_t one = 1, two = 2, none = 0;
    const float pose[8] = {1, 2, 3, 0, 0, 0, 0, 1}, box[8] = {-4, -4, -4, 0, 4, 4, 4, 0}, moved = 1.5f;
    unsigned char *const own_record = record;
    hitn_cast_tail tail;
    memcpy(tail.a, test_hitn_tail, sizeof(tail.a));
    hitn_log_body first, second;
    bodies[0] = body;
    memcpy(manager, &one, 8);
    memcpy(body, pose, sizeof(pose));
    memcpy(body + 0x20, box, sizeof(box));
    shape[0x18] = 1;
    memcpy(shape + 0x50, &two, 8);
    hitn_log_read(ship, 0, &first);
    assert(!first.read);
    memcpy(ship + 0x260, &own_record, 8);
    hitn_log_read(ship, 0, &first);
    assert(first.read && first.parts == 2 && first.pose[0] == 0x3f800000u && first.half > 6.9f && first.half < 7.0f);
    const float miss_fraction = -1.0f;
    memcpy(miss + 0x20, &miss_fraction, 4);
    hitn_log_helper(origin, ray, miss, 0);
    assert(hitn_log_next == 1 && hitn_log_casts[0].body[0] == first.pose_hash && !hitn_log_casts[0].hit);
    static unsigned char child[0x38], node[0xf0];
    const unsigned char *const child_at = child, *const node_at = node;
    const uint64_t gun = 0x77;
    memcpy(parts + 0x28, &child_at, 8);
    memcpy(child + 0x28, &gun, 8);
    memcpy(child + 0x30, &node_at, 8);
    node[0xe8] = 0x10;
    memcpy(parts + 0x28 + 8, &moved, 4);
    hitn_log_read(ship, 0, &second);
    assert(second.pose_hash == first.pose_hash && second.parts_hash != first.parts_hash);
    memcpy(body, &moved, 4);
    hitn_log_read(ship, 0, &second);
    assert(second.pose_hash != first.pose_hash);
    hitn_log_cast_done((hitn_cast_fn)(void *)test_hitn_cast, (void *)0x5157, e, e->object, origin, ray, &tail, -1.0f, NULL, stats.issued);
    assert(hitn_log_text(text, sizeof(text)) && !strncmp(text, "pass step=10 key=", 17) &&
           strstr(text, " slot=1 comp=0 frac=bf800000 ") && strstr(text, " helper=miss:bf800000/") &&
           strstr(text, " again=3f000000:1 behind=00000000:0\n") && /* cast once more: the ship is there */
           strstr(text, " m0=1a77:") && strstr(text, " m1=- ")); /* the second part: a gun's, animated */
    const float aside[4] = {0, 300, 20, 1};
    hitn_log_cast_done((hitn_cast_fn)(void *)test_hitn_cast, (void *)0x5157, e, e->object, aside, ray, &tail, -1.0f, NULL, stats.issued);
    assert(!hitn_log_count); /* far from every player's ship: no row */
    memcpy(ship + 0x260, &none, 8);
    hitn_log_next = 0;
}
/* X4MP_HIT_THROUGH: a bullet meets the own ship with an NPC ship close behind it. Off: a miss. Verify: still a miss, and
 * a hit on the NPC ship alone is the same hit without the players' ships. On: the hit is the NPC ship's, bit for bit what
 * a client gets whose ray does not meet the player's ship; the owner's claim is made as before. */
static void test_hitn_through(void *zone, void *weapon, unsigned char *own, unsigned char *npc, unsigned char *stub) {
    static test_hitn_bullet bullets[6];
    static unsigned char results[6][0x40] __attribute__((aligned(16)));
    static const char *const modes[6] = {NULL, "1", "1", "2", "2", "2"};
    const float at[3] = {0, 0, 20};
    float origin[4] = {0, 0, 20, 1}, ray[4] = {0, 0, -25, 0};
    const uintptr_t x4 = (uintptr_t)(X4P(HITN_NEAREST));
    uintptr_t slot;
    const uint64_t blanked = hitn_suppressed_in;
    test_hitn_bodies[test_hitn_body_count++] = (test_hitn_body){npc, {0, 0, -5}, 0.75f};
    stats.issued = 40;
    for (unsigned i = 0; i < 6; i++) {
        /* 2 and 4: the client whose ray misses the player's ship; 5: nothing stands behind it. */
        test_hitn_bodies[0].component = i == 2 || i == 4 ? NULL : own;
        test_hitn_bodies[0].position[0] = i == 2 || i == 4 ? 9000.0f : 0.0f;
        test_hitn_bodies[test_hitn_body_count - 1].position[0] = i == 5 ? 9000.0f : 0.0f;
        SetEnvironmentVariableA("X4MP_HIT_THROUGH", modes[i]);
        assert(hitn_through_install() && hitn_through_owned() && hitn_check());
        memcpy(&slot, X4P(HITN_THROUGH_SLOT), 8);
        assert(slot == (i ? (uintptr_t)hitn_through_hit : x4));
        test_hitn_bullet_make(&bullets[i], 0xb100 + i, zone, weapon, at, -1200.0f, hitn_now_override);
        *(float *)(results[i] + 0x20) = -1.0f;
        const uint64_t claims = hitn_claims_in;
        test_hitn_caller(X4P(0x1000), bullets[i].object, zone, stub)((void *)0x5157, results[i], origin, ray);
        assert(!hitn_through_open && hitn_claims_in - claims <= 1);
        assert(i == 2 || i == 4 || hitn_by_key(hit_projectile_key(40, 0x7001, 0, i))->flags & HITN_CLAIMED);
    }
    for (unsigned i = 0; i < 6; i++) {
        const int hit = i == 2 || i == 3 || i == 4;
        assert(*(float *)(results[i] + 0x20) == (hit ? 0.75f : -1.0f) &&
               *(void **)(results[i] + 0x28) == (hit ? npc : NULL));
    }
    assert(!memcmp(results[3], results[4], HITN_RESULT)); /* both clients hit the same */
    assert(hitn_suppressed_in == blanked + 4 && hitn_through_looked == 3 && hitn_through_behind == 2 &&
           hitn_through_left_out == 3 && hitn_through_same == 1 && !hitn_through_differ);
    /* Only the UI thread's own second cast leaves anything out. */
    test_hitn_collector collector = {.result = results[0]};
    const test_hitn_body ship = {own, {0, 0, 0}, 0.25f};
    const DWORD ui = ui_thread;
    ui_thread = ui + 1;
    hitn_through_open = 1;
    hitn_through_hit((unsigned char *)&collector, &ship);
    hitn_through_open = 0;
    ui_thread = ui;
    assert(*(void **)(results[0] + 0x28) == own && hitn_through_left_out == 3);
    /* A value someone else wrote stops the gate and is left alone; ours goes back to X4's. */
    const uintptr_t foreign = 0x1234;
    const uintptr_t ours = (uintptr_t)hitn_through_hit;
    char status[2048];
    assert(hitn_status(status, sizeof(status)) && strstr(status, " through=2 through_looked=3 through_behind=2 "));
    memcpy(X4P(HITN_THROUGH_SLOT), &foreign, 8);
    assert(!hitn_check() && !hitn_through_restore());
    memcpy(X4P(HITN_THROUGH_SLOT), &ours, 8);
    hitn_failures = 0;
    assert(hitn_check() && hitn_through_restore());
    memcpy(&slot, X4P(HITN_THROUGH_SLOT), 8);
    assert(slot == x4 && hitn_through_owned());
    SetEnvironmentVariableA("X4MP_HIT_THROUGH", NULL);
    hitn_through_mode = 0;
    hitn_through_looked = hitn_through_behind = hitn_through_left_out = hitn_through_same = 0;
    test_hitn_bodies[0] = (test_hitn_body){own, {0, 0, 0}, 0};
    --test_hitn_body_count;
}
#ifndef X4MP_RUST_HIT_NATIVE /* the C module's; the Rust twin asks its crate */
/* The room a record of this PC's sectors wants at step 20. */
static size_t test_hitn_room(uint64_t tick) {
    return tick == 20 ? 9 : 0;
}
#endif
/* X4MP_HIT_KEPT: a bullet meets the own ship, which then flies out of its way, and an NPC ship stands behind it.
 * On: one new end, once, and the NPC's hit is left out. Off, with X4MP_HIT_THROUGH=2, the own ship's bullet on the own
 * ship, and a bullet of the load: X4's end stays and the NPC is hit. */
_Static_assert(HITN_KEPT_LAG == ADAPT_KMAX_MAX, "a kept shot lives through the longest way a session takes");
static void test_hitn_kept(void *zone, void *weapon, void *weapon_own, unsigned char *own, unsigned char *npc,
                           unsigned char *stub) {
    static test_hitn_bullet bullets[5];
    static unsigned char result[0x40] __attribute__((aligned(16)));
    const float at[3] = {0, 0, 20};
    float origin[4] = {0, 0, 20, 1}, ray[4] = {0, 0, -25, 0};
    const uint64_t was = hitn_kept, out = hitn_kept_left_out;
    const unsigned spent = test_hitn_spents;
    const int saved_on = hitn_kept_on;
    test_hitn_bodies[test_hitn_body_count++] = (test_hitn_body){npc, {0, 0, -5}, 0.75f};
    for (unsigned i = 0; i < 5; i++) { /* on, off, through, the own ship's bullet, before the first step */
        const int kept = i == 0;
        hitn_kept_on = i != 1;
        SetEnvironmentVariableA("X4MP_HIT_THROUGH", i == 2 ? "2" : NULL);
        assert(hitn_through_restore() && hitn_through_install());
        stats.issued = i == 4 ? 0 : 50 + i;
        test_hitn_bullet_make(&bullets[i], 0xb200 + i, zone, i == 3 ? weapon_own : weapon, at, -1200.0f,
                              hitn_now_override);
        const uint64_t before = hitn_kept;
        for (unsigned cast = 0; cast < 3; cast++) {
            /* it touches the ship, touches it once more, and then only the NPC ship is in its way */
            test_hitn_bodies[0].position[0] = cast == 2 ? 9000.0f : 0.0f;
            test_hitn_bodies[test_hitn_body_count - 1].position[0] = cast == 2 ? 0.0f : 9000.0f;
            memset(result, 0, sizeof(result));
            *(float *)(result + 0x20) = -1.0f;
            test_hitn_caller(X4P(0x1000), bullets[i].object, zone, stub)((void *)0x5157, result, origin, ray);
            const int hit = cast == 2 && i != 0;
            assert(*(float *)(result + 0x20) == (hit ? 0.75f : -1.0f) &&
                   *(void **)(result + 0x28) == (hit ? npc : NULL));
            assert(hitn_kept == before + (kept ? 1u : 0u));
        }
        if (kept) {
            assert(test_hitn_spent == bullets[i].object &&
                   test_hitn_spent_time == hitn_now_override + HITN_KEPT_TICKS * gate_step_dt());
        }
    }
    assert(hitn_kept == was + 1 && test_hitn_spents == spent + 1 && hitn_kept_left_out == out + 1);
    char status[2048];
    hitn_kept_on = 1;
    assert(hitn_status(status, sizeof(status)) && strstr(status, " kept=") && strstr(status, " kept_left_out="));
    SetEnvironmentVariableA("X4MP_HIT_KEPT", "0");
    hitn_kept_read();
    assert(!hitn_kept_on);
    SetEnvironmentVariableA("X4MP_HIT_KEPT", NULL);
    hitn_kept_read();
    assert(hitn_kept_on);
    hitn_kept_on = saved_on;
    assert(!hitn_through_mode && !hitn_through_installed);
    hitn_through_looked = hitn_through_behind = hitn_through_left_out = 0;
    test_hitn_bodies[0] = (test_hitn_body){own, {0, 0, 0}, 0};
    --test_hitn_body_count;
}
/* X4MP_HIT_NAMES: 60 shots touch the own ship in two steps, and a message has 187 bytes for hits, as in the game that lost
 * 2,522 of 13,000 (uni-a4, 30 Dec). In the old form ten leave in a message; now 32 by their touches, and six more of the old
 * form in the room that is left. */
static uint64_t test_hitn_name(unsigned i) {
    return 0xd001 + 6 * (uint64_t)(i * 37 % 60);
}
static void test_hitn_names_touch(unsigned from, unsigned to, unsigned slot, uint64_t first) {
    for (unsigned n = 0, count = from < to ? to - from : from - to; n < count; n++) {
        const unsigned i = from < to ? from + n : from - 1 - n;
        const float at[16] = {(float)(i % 10), 0, 5};
        hitn_names_touch(test_hitn_name(i), slot, (const unsigned char *)at, first + i / 30);
    }
}
static unsigned test_hitn_staged(uint64_t tick) {
    return hit_stage_tick[tick % HIT_RING] == tick ? hit_stage_count[tick % HIT_RING] : 0;
}
static void test_hitn_names(void) {
    static hitn_touches mine[HIT_SLOTS][HITN_NAMES_STEPS];
    const int16_t q[3] = {0, 0, 40};
    unsigned char sent[2][187], again[187];
    size_t length[2] = {0, 0}, more = 0;
    const int saved_on = hitn_names_on;
    const uint64_t issued = stats.issued, refused = hitn_admit_refused;
    char receipt[HITN_RECEIPT_BYTES];
    hitn_names_on = 1;
    hitn_names_clear();
    hitn_names_kept = hitn_names_told = hitn_names_read = hitn_names_lost = hitn_names_full = hitn_names_late = 0;
    hitn_queue_count = 0;
    stats.issued = 41;
    for (unsigned i = 0; i < 60; i++) {
        hitn_candidate_add(HIT_INCOMING, NULL, test_hitn_name(i), 0x5001, q, 40 + i / 30);
    }
    /* The old form: the red. */
    hitn_names_on = 0;
    assert(hitn_proposal(41, again, sizeof(again), &more) && again[0] == 10 && more == HIT_LOT_BYTES(1, 10) &&
           hitn_queue_count == 50);
    hitn_queue_count = 0;
    hitn_names_on = 1;
    hitn_names_clear();
    test_hitn_names_touch(0, 60, 1, 40);
    assert(hitn_names_kept == 60 && !hitn_names_late && hitn_touch_lists[0][40].count == 30 &&
           hitn_touch_lists[0][41].count == 30 && hitn_touch_lists[0][40].target == 0x5001);
    for (unsigned i = 1; i < 30; i++) {
        assert(hitn_touch_lists[0][40].at[i - 1].key < hitn_touch_lists[0][40].at[i].key);
    }
    for (unsigned i = 0; i < 60; i++) {
        hitn_candidate_add(HIT_INCOMING, NULL, test_hitn_name(i), 0x5001, q, 40 + i / 30);
    }
    assert(hitn_proposal(41, sent[0], sizeof(sent[0]), &length[0]) &&
           length[0] == HITN_NAMES_HEAD + 2 * 32 + HIT_LOT_BYTES(1, 6) && sent[0][0] == 32 && sent[0][1] == 0x31 &&
           hitn_queue_count == 22);
    assert(hitn_proposal(42, sent[1], sizeof(sent[1]), &length[1]) && length[1] == HITN_NAMES_HEAD + 2 * 22 &&
           sent[1][1] == 0x30 && !hitn_queue_count && hitn_names_told == 54);
    /* Another client saw the same touches in another order: the same lists, so the same hits. */
    memcpy(mine, hitn_touch_lists, sizeof(mine));
    hitn_names_clear();
    test_hitn_names_touch(60, 0, 1, 40);
    assert(!memcmp(mine[0][40].at, hitn_touch_lists[0][40].at, 30 * sizeof(hitn_touched)) &&
           !memcmp(mine[0][41].at, hitn_touch_lists[0][41].at, 30 * sizeof(hitn_touched)));
    for (unsigned m = 0; m < 2; m++) {
        const uint64_t r = 42 + m + wire_lookahead;
        stats.issued = r;
        assert(hitn_admit(1, sent[m], (unsigned)length[m], r) && test_hitn_staged(r) == (m ? 22 : 38));
    }
    assert(hitn_names_read == 54 && !hitn_names_lost && hitn_admit_refused == refused);
    for (unsigned i = 0, found; i < 60; i++) { /* each of the 60 once, with its ship, its step and its place */
        found = 0;
        for (unsigned m = 0; m < 2; m++) {
            for (unsigned k = 0; k < (m ? 22u : 38u); k++) {
                const hit_staged *s = &hit_stage_ring[(42 + m + wire_lookahead) % HIT_RING][k];
                if (s->claim.projectile == test_hitn_name(i)) {
                    ++found;
                    assert(s->claim.kind == HIT_INCOMING && s->claim.target == 0x5001 && s->slot == 1 &&
                           s->observe == 40 + i / 30 &&
                           s->claim.point[0] == (i >= 32 && i < 38 ? 0 : (int)(i % 10) * 8) && /* the owner's point */
                           s->claim.point[2] == 40);
                }
            }
        }
        assert(found == 1);
    }
    assert(hitn_resolve(42 + wire_lookahead, receipt, sizeof(receipt)) &&
           hitn_resolve(43 + wire_lookahead, receipt, sizeof(receipt)) && strstr(receipt, "/projectile"));
    /* A client without these touches: as many hits, of shots nobody has. */
    hitn_names_clear();
    const uint64_t unknown = hit_counts[HIT_REFUSED_PROJECTILE];
    assert(hitn_admit(1, sent[0], (unsigned)length[0], 42 + wire_lookahead) && hitn_names_lost == 32);
    assert(hitn_resolve(42 + wire_lookahead, receipt, sizeof(receipt)) &&
           hit_counts[HIT_REFUSED_PROJECTILE] == unknown + 38);
    /* One with a touch and one without go together; a section of another shape is refused. */
    stats.issued = 45;
    hitn_names_clear();
    test_hitn_names_touch(0, 1, 1, 45);
    hitn_candidate_add(HIT_INCOMING, NULL, 0xeeee, 0x5001, q, 45);
    hitn_candidate_add(HIT_INCOMING, NULL, test_hitn_name(0), 0x5001, q, 45);
    assert(hitn_proposal(45, again, sizeof(again), &more) && !hitn_queue_count && again[0] == 1 &&
           again[1] == 0x31 && more == HITN_NAMES_HEAD + 2 + HIT_LOT_BYTES(1, 1));
    const uint64_t r = 46 + wire_lookahead;
    stats.issued = r;
    assert(hitn_admit(1, again, (unsigned)more, r) && test_hitn_staged(r) == 2 &&
           hit_stage_ring[r % HIT_RING][0].claim.projectile == test_hitn_name(0) &&
           hit_stage_ring[r % HIT_RING][1].claim.projectile == 0xeeee);
    assert(hitn_resolve(r, receipt, sizeof(receipt)));
    const uint64_t wrong = hitn_admit_refused;
    assert(!hitn_admit(1, again, (unsigned)more - 1, r) && !hitn_admit(1, again, HITN_NAMES_HEAD + 2, r) &&
           !hitn_admit(1, sent[0], (unsigned)length[0] - 1, r) && !hitn_admit(1, sent[0], 4, r));
    unsigned char bad[187];
    memcpy(bad, sent[0], sizeof(bad));
    bad[0] = HIT_NAMED_MAX + 1;
    assert(!hitn_admit(1, bad, HITN_NAMES_HEAD + 2 * (HIT_NAMED_MAX + 1), r));
    memcpy(bad, sent[0], sizeof(bad));
    memcpy(bad + 6, bad + 4, 2); /* the same one twice */
    assert(!hitn_admit(1, bad, (unsigned)length[0], r));
    memcpy(bad, sent[0], sizeof(bad));
    bad[5] |= 0x80;
    assert(!hitn_admit(1, bad, (unsigned)length[0], r) && hitn_admit_refused == wrong + 7);
    /* More touches in a step than a list holds: whatever their order, the same ones are left out. */
    for (unsigned pass = 0; pass < 2; pass++) {
        const float at[16] = {0};
        hitn_names_clear();
        for (unsigned i = 0; i < HITN_NAMES_STEP + 5; i++) {
            const unsigned n = pass ? HITN_NAMES_STEP + 4 - i : i;
            hitn_names_touch(0xf001 + n, 1, (const unsigned char *)at, 50);
        }
        assert(hitn_touch_lists[0][50].count == HITN_NAMES_STEP && hitn_touch_lists[0][50].at[0].key == 0xf001 &&
               hitn_touch_lists[0][50].at[HITN_NAMES_STEP - 1].key == 0xf000 + HITN_NAMES_STEP);
    }
    assert(hitn_names_full == 10);
    /* A list whose step is over does not change any more. */
    hitn_names_close(50);
    test_hitn_names_touch(0, 1, 1, 50);
    assert(hitn_names_late == 1 && hitn_touch_lists[0][50].at[0].key == 0xf001);
    char status[2048];
    assert(hitn_status(status, sizeof(status)) && strstr(status, " names=1 names_kept=") &&
           strstr(status, " names_lost=32 "));
    SetEnvironmentVariableA("X4MP_HIT_NAMES", "0");
    hitn_names_begin();
    assert(!hitn_names_on);
    SetEnvironmentVariableA("X4MP_HIT_NAMES", NULL);
    hitn_names_begin();
    assert(hitn_names_on && !hitn_touch_lists[0][50].count && !hitn_names_closed);
    hitn_names_kept = hitn_names_told = hitn_names_read = hitn_names_lost = hitn_names_full = hitn_names_late = 0;
    hitn_names_on = saved_on;
    stats.issued = issued;
    hitn_admit_refused = refused;
}
/* The section byte by byte as it leaves. tests/test_native_gate_inputs.py reads these same strings and gives them to the
 * check that stands before the wire (tools/dev/native_gate_inputs_core.lua): what it does not know ends its player's
 * session (hitn-burst-0298q5, 30 Dec). A new form of the section: a string here first. */
static const struct {
    const char *what, *hex;
} test_hitn_sections[] = {
    {"one hit",
     "01301500000c"},
    {"70 hits, the first message",
     "20311200000b010b020b030b040b050b060b070b080b090b0a0b0b0b0c0b0d0b0e0b0f0b100b110b120b130b"
     "140b150b160b170b180b190b1a0b1b0b1c0b1d0b8b0b990b062129000150000000000000000081c100000000"
     "00000000000028000000bbc0000000000000000000002800000099c10000000000000000000028000000d3c0"
     "00000000000000000000280000000dc00000000000000000000028000000ebc0000000000000000000002800"},
    {"70 hits, the second",
     "20301300000b020b030b040b050b060b070b080b090b0a0b0c0b0e0b100b120b130b140b150b160b170b180b"
     "1a0b1c0b800b810b820b830b840b850b860b870b880b890b"},
    {"the largest a message can carry",
     "20311200000b010b020b030b040b050b060b070b080b090b0a0b0b0b0c0b0d0b0e0b0f0b100b110b120b130b"
     "140b150b160b170b180b190b1a0b1b0b1c0b1d0b8b0b990b092129000150000000000000000081c100000000"
     "00000000000028000000bbc0000000000000000000002800000099c10000000000000000000028000000d3c0"
     "00000000000000000000280000000dc00000000000000000000028000000ebc0000000000000000000002800"
     "000025c0000000000000000000002800000003c100000000000000000000280000003dc00000000000000000"
     "00002800"},
    {"one with a touch, one without",
     "01311500000c01212d0001500000000000000000eeee000000000000000000002800"},
    {"one without",
     "01212d0001500000000000000000eeee000000000000000000002800"},
};
static void test_hitn_section(unsigned which, uint64_t tick, size_t capacity) {
    unsigned char out[240];
    char hex[481];
    size_t length = 0;
    assert(capacity <= sizeof(out) && hitn_proposal(tick, out, capacity, &length) && length <= capacity);
    for (size_t i = 0; i < length; i++) {
        snprintf(hex + 2 * i, 3, "%02x", out[i]);
    }
    hex[2 * length] = 0;
    if (strcmp(hex, test_hitn_sections[which].hex)) {
        printf("hits section '%s' is %s\n", test_hitn_sections[which].what, hex);
    }
    assert(!strcmp(hex, test_hitn_sections[which].hex));
}
/* count hits with a touch each, 30 a step from step first on; other: one more without. */
static void test_hitn_section_queue(unsigned count, uint64_t first, int other) {
    const float at[16] = {1, 0, 5};
    const int16_t q[3] = {0, 0, 40};
    hitn_names_clear();
    hitn_queue_count = 0;
    for (unsigned i = 0; i < count; i++) {
        const uint64_t name = 0xc001 + 6 * (uint64_t)(i * 37 % 70);
        hitn_names_touch(name, 1, (const unsigned char *)at, first + i / 30);
        hitn_candidate_add(HIT_INCOMING, NULL, name, 0x5001, q, first + i / 30);
    }
    if (other) {
        hitn_candidate_add(HIT_INCOMING, NULL, 0xeeee, 0x5001, q, first);
    }
}
static void test_hitn_names_sections(void) {
    const int saved_on = hitn_names_on;
    const uint64_t issued = stats.issued;
    hitn_names_on = 1;
    stats.issued = 45;
    test_hitn_section_queue(1, 45, 0);
    test_hitn_section(0, 45, 187);
    test_hitn_section_queue(70, 40, 0);
    test_hitn_section(1, 42, 187);
    test_hitn_section(2, 43, 187);
    assert(!hitn_queue_count);
    test_hitn_section_queue(70, 40, 0);
    test_hitn_section(3, 42, 236); /* a whole message but for its head and the section's */
    test_hitn_section_queue(1, 45, 1);
    test_hitn_section(4, 45, 187);
    test_hitn_section_queue(0, 45, 1);
    test_hitn_section(5, 45, 187);
    hitn_names_clear();
    hitn_queue_count = 0;
    hitn_names_kept = hitn_names_told = 0;
    hitn_names_on = saved_on;
    stats.issued = issued;
}
static void test_hit_native(void) {
    /* Fake engine entry points (absolute jumps on executable fake-image bytes). */
    const struct {
        unsigned rva;
        void *target;
    } entries[] = {{HITN_CAST, (void *)test_hitn_cast},
                   {HITN_NEAREST, (void *)test_hitn_nearest},
                   {HITN_ONHIT, (void *)test_hitn_onhit},
                   {HITN_CANCEL, (void *)test_hitn_cancel},
                   {HITN_KILL, (void *)test_hitn_kill},
                   {HITN_FLUSH, test_hitn_flush},
                   {HITN_DEFAULTS, (void *)test_hitn_defaults_of}};
    DWORD protection;
    for (unsigned i = 0; i < sizeof(entries) / sizeof(*entries); i++) {
        assert(VirtualProtect(X4P(entries[i].rva), 16, PAGE_EXECUTE_READWRITE, &protection));
        thunk_absolute_jump(X4P(entries[i].rva), entries[i].target);
    }
    assert(VirtualProtect(X4P(0x1000), 0x200, PAGE_EXECUTE_READWRITE, &protection));
    memcpy(X4P(HITN_BLOCK), hitn_block_original, 16);
    uintptr_t kill = (uintptr_t)(X4P(HITN_KILL));
    memcpy(X4P(HITN_BULLET_VTABLE) + HITN_KILL_SLOT, &kill, 8);
    const uintptr_t nearest = (uintptr_t)(X4P(HITN_NEAREST));
    memcpy(X4P(HITN_THROUGH_SLOT), &nearest, 8);
    SetEnvironmentVariableA("X4MP_HIT_THROUGH", NULL);
    memset(test_hitn_defaults, 0, sizeof(test_hitn_defaults));
    unsigned limit = 1;
    memcpy(test_hitn_defaults + 0x354, &limit, 4);
    hitn_find_override = test_hitn_find;
    hitn_now_override = 100.0;
    hitn_word_override = &test_hitn_word;
    unsigned saved_index = *(unsigned *)(X4P(0x38f4ee4)), saved_slot = stats.slot;
    uint64_t saved_issued = stats.issued;
    int saved_active = stats.active;
    DWORD saved_ui = ui_thread;
    int saved_identity = world_identity_installed;
    *(unsigned *)(X4P(0x38f4ee4)) = 0;
    ui_thread = GetCurrentThreadId();
    stats.active = 1;
    stats.issued = 0;
    stats.slot = 1;
    world_identity_installed = 1;
    int owned_identities = !world_identities;
    if (owned_identities) {
        world_identities = VirtualAlloc(NULL, sizeof(*world_identities) * WORLD_IDENTITY_CAPACITY,
                                        MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    }
    /* Zone, three ships (own = slot 1, slot 2, an NPC), two weapons, a station part. */
    static unsigned char zone[0x100], weapon_npc[0x400], weapon_own[0x100], station[0x300];
    static test_hitn_ship own, other, npc;
    test_hitn_object_count = 0;
    test_hitn_ship_make(&own, 0xa001, zone, 0, 0);
    test_hitn_ship_make(&other, 0xa002, zone, 500, 0);
    test_hitn_ship_make(&npc, 0xa003, zone, 0, 1000);
    unsigned char *npc_object = npc.object, *own_object = own.object, *zone_ = zone;
    memcpy(weapon_npc + 8, &(uint64_t){0xc001}, 8);
    memcpy(weapon_npc + 0x70, &npc_object, 8);
    memcpy(weapon_own + 8, &(uint64_t){0xc002}, 8);
    memcpy(weapon_own + 0x70, &own_object, 8);
    test_hitn_fly(0xc001, weapon_npc);
    test_hitn_fly(0xc002, weapon_own);
    memcpy(station + 8, &(uint64_t){0xd001}, 8);
    memcpy(station + 0x70, &zone_, 8);
    assert(world_identity_record(0xa001, 0x5001) && world_identity_record(0xa002, 0x5002) &&
           world_identity_record(0xa003, 0x5003) && world_identity_record(0xc001, 0x7001) &&
           world_identity_record(0xc002, 0x7002));
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slot_count = 2;
    pilot_source = PILOT_SOURCE_WIRE;
    pilot_delay = 3;
    pilot_armed = 1;
    pilot_slots[0] = (pilot_slot){.saved = 0x5001, .runtime = 0xa001, .object = own.object, .resolved = 1};
    pilot_slots[1] = (pilot_slot){.saved = 0x5002, .runtime = 0xa002, .object = other.object, .resolved = 1};
    test_hitn_body_count = 0;
    test_hitn_bodies[test_hitn_body_count++] = (test_hitn_body){own.object, {0, 0, 0}, 0};
    test_hitn_bodies[test_hitn_body_count++] = (test_hitn_body){npc.object, {0, 0, 1000}, 0};
    test_hitn_bodies[test_hitn_body_count++] = (test_hitn_body){station, {2000, 0, 0}, 0};
    test_hitn_bodies[test_hitn_body_count++] = (test_hitn_body){other.object, {500, 0, 0}, 0};
    /* Arming: refused without the pins (fake image), then armed with the seam. */
    hitn_pins_checked = 0;
    assert(!hitn_arm(HIT_POLICY_SHOOTER) && hitn_pins_checked == -1 && !hitn_installed);
    hitn_pins_checked = 1;
    assert(!hitn_arm(0) && hitn_arm(HIT_POLICY_SHOOTER) && hitn_installed && hitn_live && hitn_owned() &&
           hitn_check());
    assert(hitn_arm(HIT_POLICY_SHOOTER) && !hitn_arm(HIT_POLICY_VICTIM)); /* identical rerun only */
    assert(hitn_names_on);
    hitn_names_on = 0; /* the old form first; names.h: test_hitn_names */
    unsigned char now[16];
    memcpy(now, X4P(HITN_BLOCK), 16);
    int32_t rel;
    memcpy(&rel, now + 2, 4);
    assert(now[1] == 0xe8 && X4P(HITN_SITE) + 5 + rel == hitn_page &&
           !memcmp(now + 6, hitn_block_original + 6, 10) && now[0] == 0xc8);
    assert(hitn_page[0] == 0x4c && hitn_page[1] == 0x89 && hitn_page[2] == 0x35 && hitn_page[7] == 0xff &&
           hitn_page[8] == 0x25 && hitn_stub_intact());
    unsigned char *stub_target = X4P(HITN_SITE) + 5 + rel;
    /* Tick 10: an NPC bullet 20 m from the own ship hits it natively: suppressed on
     * every client; the owner (no prediction armed) claims it. */
    stats.issued = 10;
    static test_hitn_bullet b1, b2, b3, b4;
    test_hitn_bullet_make(&b1, 0xb001, zone, weapon_npc, (const float[3]){0, 0, 20}, -1200.0f, 100.0);
    float origin[4] = {0, 0, 20, 1}, ray[4] = {0, 0, -25, 0};
    unsigned char result[0x40];
    memset(result, 0, sizeof(result));
    *(float *)(result + 0x20) = -1.0f;
    test_hitn_caller_fn call = test_hitn_caller(X4P(0x1000), b1.object, zone, stub_target);
    /* A ray before the first step (the end of the load) is counted apart: its number is this PC's own. */
    stats.issued = 0;
    call = test_hitn_caller(X4P(0x1000), NULL, zone, stub_target);
    call((void *)0x5157, result, origin, ray);
    assert(!hitn_casts && hitn_casts_early == 1);
    stats.issued = 10;
    memset(result, 0, sizeof(result));
    *(float *)(result + 0x20) = -1.0f;
    call = test_hitn_caller(X4P(0x1000), b1.object, zone, stub_target);
    unsigned casts = test_hitn_casts, tails = test_hitn_tail_checked;
    static char log_text[16384];
    hitn_log_state = 2; /* X4MP_HIT_LOG=2 for this call; the gun aims at the own ship, whose speed it saw at 7.5 s */
    static unsigned char aim[0x100];
    unsigned char *const aim_at = aim;
    memcpy(aim + 0x18, &(uint64_t){0xa001}, 8);
    memcpy(aim + 0x50, &(double){7.5}, 8);
    memcpy(aim + 0x60, (const float[3]){1, 2, 3}, 12);
    memcpy(weapon_npc + 0x318, &aim_at, 8);
    const uint64_t rays = hitn_log_rays, rays_digest = hitn_log_rays_digest;
    call((void *)0x5157, result, origin, ray);
#ifndef X4MP_RUST_HIT_NATIVE
    { /* the shot's row for a desync's report, with the log or without: once a projectile */
        hitn_projectile fresh;
        memset(&fresh, 0, sizeof(fresh));
        const uint64_t seen = hitn_shots_seen;
        hitn_shot_keep(&fresh, b1.object, ray, 10);
        hitn_shot_keep(&fresh, b1.object, ray, 11);
        const hitn_shot_kept *k = &hitn_shots_kept[seen % HITN_SHOTS_KEPT];
        assert(hitn_shots_seen == seen + 1 && k->step == 10 && k->gun == 0xc001 && k->target == 0xa001 &&
               !memcmp(k->direction, ray, 12));
    }
#endif
    /* One row for the blanked hit; the ship here has no body, so its poses read 0; no helper cast it. */
    int log_bytes = hitn_log_text(log_text, sizeof(log_text));
    /* Before it, the shot's own row; every ray counts in the digest. */
    memset(weapon_npc + 0x318, 0, 8);
    assert(log_bytes > 0 && !strncmp(log_text, "shot step=10 key=", 17) && strstr(log_text, " gun=c001 ") &&
           strstr(log_text, " at=a001 kept=401e000000000000:0000000000000000:3f800000,40000000,40400000:") &&
           strstr(log_text, " sv=") && strstr(log_text, " tv=") &&
           hitn_log_rays == rays + 1 && hitn_log_rays_digest != rays_digest && !hitn_log_shot_count);
    assert(strstr(log_text, "\nhit step=10 key=") && strstr(log_text, " bullet=b001 ") &&
           strstr(log_text, " from=0 slot=1 comp=a001 ") && strstr(log_text, " helper=none again=00000000:0 behind=00000000:0\n") &&
           log_text[log_bytes - 1] == '\n' && !hitn_log_text(log_text, sizeof(log_text)) && !hitn_log_lost);
    /* A gun under an attack order: its controller holds the target itself and no ID. */
    {
        void *const basic = X4P(0x2b7fcc0u), *const at = own.object;
        hitn_log_shot aimed;
        memset(&aimed, 0, sizeof(aimed));
        memcpy(aim, &basic, 8);
        memcpy(aim + 0x10, &at, 8);
        memset(aim + 0x18, 0, 8);
        memcpy(weapon_npc + 0x318, &aim_at, 8);
        hitn_log_aim(weapon_npc, &aimed);
        assert(aimed.target == 0xa001);
        memset(weapon_npc + 0x318, 0, 8);
    }
    hitn_log_state = 0;
    assert(test_hitn_casts == casts + 2 && *(float *)(result + 0x20) == -1.0f &&
           !*(void **)(result + 0x28)); /* native + owner evaluation */
    /* Both saw all fifteen arguments unchanged (the H1 crash: only eight were forwarded). */
    assert(test_hitn_tail_checked == tails + 2);
    assert(hitn_casts == 1 && hitn_keyed == 1 && hitn_suppressed_in == 1 && hitn_claims_in == 1 &&
           hitn_queue_count == 1);
    hitn_projectile *p1 = hitn_by_key(hitn_queue[0].claim.projectile);
    assert(p1 && p1->object == b1.object && p1->shooter == 0x7001 && !p1->shooter_slot &&
           p1->key == hit_projectile_key(10, 0x7001, 0, 0));
    assert(hitn_queue[0].claim.kind == HIT_INCOMING && hitn_queue[0].claim.target == 0x5001 &&
           hitn_queue[0].claim.point[2] == -40 && !hitn_queue[0].claim.point[0]); /* 5 m in front, 1/8 m */
    test_hitn_log_body(own.object, p1, origin, ray);
    /* A second bullet of the same weapon in the same tick: ordinal 1. An NPC bullet hitting the NPC ship is not touched. */
    test_hitn_bullet_make(&b2, 0xb002, zone, weapon_npc, (const float[3]){0, 0, 1010}, -1200.0f, 100.0);
    float origin2[4] = {0, 0, 1010, 1};
    memset(result, 0, sizeof(result));
    *(float *)(result + 0x20) = -1.0f;
    call = test_hitn_caller(X4P(0x1000), b2.object, zone, stub_target);
    call((void *)0x5157, result, origin2, ray);
    assert(*(float *)(result + 0x20) == 0.5f && *(void **)(result + 0x28) == npc.object &&
           hitn_suppressed_in == 1);
    assert(hitn_by_key(hit_projectile_key(10, 0x7001, 0, 1))->object == b2.object);
#ifndef X4MP_RUST_HIT_NATIVE /* the Rust half exports no identify */
    /* A shot whose gun has left the game gets no name. */
    {
        static test_hitn_bullet orphan;
        static unsigned char weapon_gone[0x100];
        const uint64_t unkeyed = hitn_unkeyed;
        memcpy(weapon_gone + 8, &(uint64_t){0xc001}, 8);
        memcpy(weapon_gone + 0x70, &npc_object, 8);
        test_hitn_bullet_make(&orphan, 0xb0ff, zone, weapon_gone, (const float[3]){0, 0, 1010}, -1200.0f, 100.0);
        const hitn_projectile *e = hitn_identify(orphan.object, stats.issued);
        assert(e && !e->key && !e->shooter && !e->shooter_slot && (e->flags & HITN_UNMAPPED));
        hitn_unkeyed = unkeyed;
    }
#endif
#ifndef X4_RUST_BRIDGE /* there perf/sector_owner answers itself */
    /* In a sector one PC works out (own_place.h): X4's hit on the own ship stands and nobody claims it, but the shot has
     * its name; and a claim for a shot that lies in such a sector finds none. */
    {
        static test_hitn_bullet mine;
        const uint64_t blanked = hitn_suppressed_in, claims = hitn_claims_in;
        test_hitn_bullet_make(&mine, 0xb0fe, zone, weapon_npc, (const float[3]){0, 0, 20}, -1200.0f, 100.0);
        memset(result, 0, sizeof(result));
        *(float *)(result + 0x20) = -1.0f;
        casts = test_hitn_casts;
        call = test_hitn_caller(X4P(0x1000), mine.object, zone, stub_target);
        test_hitn_moves_now = 1;
        call((void *)0x5157, result, origin, ray);
        test_hitn_moves_now = 0;
        assert(*(float *)(result + 0x20) >= 0.0f && *(void **)(result + 0x28) == own.object &&
               test_hitn_casts == casts + 1 && hitn_suppressed_in == blanked && hitn_claims_in == claims &&
               hitn_place_hits == 1);
        const hitn_projectile *e = hitn_by_key(hit_projectile_key(10, 0x7001, 0, 2));
        hitn_world_context world = {.tick = 10, .now = 100.0};
        hit_projectile seen;
        assert(e && e->object == mine.object && !(e->flags & HITN_CLAIMED));
        assert(hitn_world_projectile(&world, e->key, &seen) && !hitn_place_claims);
        test_hitn_object_owned = 1;
        assert(!hitn_world_projectile(&world, e->key, &seen) && !world.bullet && hitn_place_claims == 1);
        test_hitn_object_owned = 0;
        /* A ship that has just left such a sector is every PC's work, and the shot behind it is not: the ray meets nothing, and
         * nobody claims it. With the switch it counts, as it does while the ship is there still. One that has been on the other
         * side of the border for long is not met either, and is counted apart: here by a gun of the player's own ship. */
        const hitn_border_count *away = &hitn_border[0], *across = &hitn_border[1];
        for (unsigned i = 0; i < 4; i++) {
            const unsigned last = i == 3, counts = i == 1 || i == 2;
            unsigned char *const gun = last ? weapon_own : weapon_npc;
            memcpy(mine.object + 0x2a0, &gun, 8);
            memset(result, 0, sizeof(result));
            *(float *)(result + 0x20) = -1.0f;
            test_hitn_moves_now = 1;
            test_hitn_owned_alone = (uintptr_t)mine.object;
            hitn_border_off = i == 1;
            test_hitn_object_owned = i == 2;
            test_hitn_fled = !last;
            call((void *)0x5157, result, origin, ray);
            assert((*(float *)(result + 0x20) >= 0.0f) == counts &&
                   *(void **)(result + 0x28) == (counts ? own.object : NULL) &&
                   hitn_place_hits == 1 + i - last && hitn_suppressed_in == blanked && hitn_claims_in == claims);
            assert(away->all == 1 && !away->by_player && away->at_player == 1);
            assert(across->all == last && across->by_player == last && across->at_player == last);
        }
        test_hitn_moves_now = test_hitn_object_owned = test_hitn_fled = hitn_border_off = 0;
        test_hitn_owned_alone = 0;
    }
#endif
    /* The claimed bullet is cast again later in the tick: suppressed again, never claimed twice. */
    memset(result, 0, sizeof(result));
    *(float *)(result + 0x20) = -1.0f;
    casts = test_hitn_casts;
    call = test_hitn_caller(X4P(0x1000), b1.object, zone, stub_target);
    call((void *)0x5157, result, origin, ray);
    assert(test_hitn_casts == casts + 1 && hitn_suppressed_in == 2 && hitn_claims_in == 1 &&
           hitn_queue_count == 1);
    /* The own ship's bullet 80 m short of the NPC ship: no native hit; the owner's cast shifted by 3 ticks of flight
     * (60 m) hits it, but an NPC ship takes X4's own hit (friendly fire, 24 Nov): no claim. */
    static test_hitn_bullet b3n, b3m;
    test_hitn_bullet_make(&b3n, 0xb013, zone, weapon_own, (const float[3]){0, 0, 920}, 1200.0f, 100.0);
    float origin3[4] = {0, 0, 920, 1}, ray3[4] = {0, 0, 25, 0};
    memset(result, 0, sizeof(result));
    *(float *)(result + 0x20) = -1.0f;
    call = test_hitn_caller(X4P(0x1000), b3n.object, zone, stub_target);
    call((void *)0x5157, result, origin3, ray3);
    assert(*(float *)(result + 0x20) == -1.0f && fabsf(test_hitn_last_origin[2] - 980.0f) < 1e-3f &&
           !hitn_claims_out && hitn_queue_count == 1);
    /* The own ship's bullet on the NPC ship (a friendly in the report): X4's hit, not blanked, on every client. */
    test_hitn_bullet_make(&b3m, 0xb014, zone, weapon_own, (const float[3]){0, 0, 990}, 1200.0f, 100.0);
    float origin3m[4] = {0, 0, 990, 1};
    memset(result, 0, sizeof(result));
    *(float *)(result + 0x20) = -1.0f;
    call = test_hitn_caller(X4P(0x1000), b3m.object, zone, stub_target);
    call((void *)0x5157, result, origin3m, ray3);
    assert(*(float *)(result + 0x20) == 0.5f && *(void **)(result + 0x28) == npc.object &&
           hitn_native_out == 1);
    assert(!hitn_claims_out && hitn_queue_count == 1);
    /* The own ship's bullet 80 m short of slot 2's ship: the shifted cast hits a slot ship: an outgoing claim (player
     * versus player, the policy decides). */
    test_hitn_bullet_make(&b3, 0xb003, zone, weapon_own, (const float[3]){500, 0, -80}, 1200.0f, 100.0);
    float origin3p[4] = {500, 0, -80, 1};
    memset(result, 0, sizeof(result));
    *(float *)(result + 0x20) = -1.0f;
    call = test_hitn_caller(X4P(0x1000), b3.object, zone, stub_target);
    call((void *)0x5157, result, origin3p, ray3);
    assert(*(float *)(result + 0x20) == -1.0f && fabsf(test_hitn_last_origin[2] + 20.0f) < 1e-3f &&
           hitn_claims_out == 1 && hitn_queue_count == 2);
    assert(hitn_queue[1].claim.kind == HIT_OUTGOING && hitn_queue[1].claim.target == 0x5002 &&
           hitn_queue[1].claim.point[2] == -40);
    /* The own ship's bullet hitting a station part natively: not claimable, stays native. */
    test_hitn_bullet_make(&b4, 0xb004, zone, weapon_own, (const float[3]){2000, 0, 10}, 1200.0f, 100.0);
    float origin4[4] = {2000, 0, 10, 1};
    memset(result, 0, sizeof(result));
    *(float *)(result + 0x20) = -1.0f;
    call = test_hitn_caller(X4P(0x1000), b4.object, zone, stub_target);
    call((void *)0x5157, result, origin4, ray3);
    assert(*(void **)(result + 0x28) == station && hitn_native_out == 1);
    /* Proposal, then admission on the next tick: incoming applies at 11, outgoing at 13. */
    unsigned char payload[INPUT_MUX_MAX];
    size_t length = 0;
    assert(hitn_proposal(10, payload, sizeof(payload), &length) && length == HIT_LOT_BYTES(2, 2) &&
           payload[0] == 2 && !hitn_queue_count);
    assert(hitn_proposal(10, payload + 100, sizeof(payload) - 100, &length) && !length); /* drained */
    /* A budget for one claim proposes the oldest; the other waits; an old claim expires. */
    int16_t q[3] = {0, 0, 8};
    hitn_candidate_add(HIT_INCOMING, b1.object, 0x9001, 0x5001, q, 10);
    hitn_candidate_add(HIT_INCOMING, b2.object, 0x9002, 0x5001, q, 10);
    hitn_candidate_add(HIT_INCOMING, b2.object, 0x9002, 0x5001, q, 10); /* the same projectile once */
    unsigned char small[HIT_LOT_BYTES(1, 1)];
    assert(hitn_queue_count == 2);
    assert(hitn_proposal(10, small, sizeof(small) - 1, &length) && !length &&
           hitn_queue_count == 2); /* no room */
    assert(hitn_proposal(10, small, sizeof(small), &length) && length == sizeof(small) && small[0] == 1 &&
           hitn_queue_count == 1);
    hit_claim first[HIT_CLAIMS_MAX];
    unsigned firsts = 0;
    assert(hit_payload_decode(small, sizeof(small), first, &firsts) && firsts == 1 && first[0].projectile == 0x9001);
    assert(hitn_proposal(11 + HIT_WINDOW, small, sizeof(small), &length) && !length && !hitn_queue_count &&
           hitn_queue_expired == 1); /* seen at 10, one tick too long ago */
    assert(hitn_claims_in == 3);
#ifndef X4MP_RUST_HIT_NATIVE
    /* What this PC tells about its sectors has waited too long: one hit fewer goes, and it goes in the next message. */
    unsigned char both[HIT_LOT_BYTES(1, 2)];
    hitn_room_override = test_hitn_room;
    hitn_candidate_add(HIT_INCOMING, b1.object, 0x9003, 0x5001, q, 20);
    hitn_candidate_add(HIT_INCOMING, b1.object, 0x9004, 0x5001, q, 20);
    assert(hitn_proposal(20, both, sizeof(both), &length) && length == HIT_LOT_BYTES(1, 1) &&
           hitn_queue_count == 1);
    assert(hitn_proposal(20, both, 9, &length) && !length && hitn_queue_count == 1); /* no room at all */
    assert(hitn_proposal(21, both, sizeof(both), &length) && length == HIT_LOT_BYTES(1, 1) && !hitn_queue_count);
    hitn_room_override = NULL;
#endif
    /* A burst of 150 hits in one tick, 6 a tick as beside a long order: nothing is dropped, and all leave
     * within the window, the oldest first. */
    for (unsigned i = 0; i < 150; i++) {
        hitn_candidate_add(HIT_INCOMING, b1.object, 0xa001 + i, 0x5001, q, 20);
    }
    assert(hitn_queue_count == 150 && hitn_queue_max == 150 && !hitn_candidates_dropped);
    for (unsigned t = 20, sent = 0; t <= 20 + HIT_WINDOW; t++) {
        unsigned char burst[HIT_LOT_BYTES(1, 6)];
        const unsigned due = 150 - sent < 6 ? 150 - sent : 6;
        assert(hitn_proposal(t, burst, sizeof(burst), &length) && length == (due ? HIT_LOT_BYTES(1, due) : 0));
        if (due) {
            assert(hit_payload_decode(burst, (unsigned)length, first, &firsts) && firsts == due &&
                   first[0].projectile == 0xa001 + sent);
        }
        sent += due;
    }
    assert(!hitn_queue_count && hitn_queue_expired == 1);
    /* X4MP_HIT_HOLD=3: two wait, the third lets all go one after the other; a lone one goes after half the window. */
    unsigned char one[HIT_LOT_BYTES(1, 1)];
    hitn_hold = 3;
    for (unsigned i = 0; i < 3; i++) {
        assert(hitn_proposal(60, one, sizeof(one), &length) && !length && hitn_queue_count == i);
        hitn_candidate_add(HIT_INCOMING, b1.object, 0xc001 + i, 0x5001, q, 60);
    }
    for (unsigned i = 0; i < 3; i++) {
        assert(hitn_proposal(60 + i, one, sizeof(one), &length) && length && hitn_queue_count == 2 - i);
    }
    assert(hitn_proposal(63, one, sizeof(one), &length) && !length);
    hitn_candidate_add(HIT_INCOMING, b1.object, 0xc004, 0x5001, q, 64);
    assert(hitn_proposal(63 + HIT_WINDOW / 2, one, sizeof(one), &length) && !length && hitn_queue_count == 1);
    assert(hitn_proposal(64 + HIT_WINDOW / 2, one, sizeof(one), &length) && length && !hitn_queue_count);
    hitn_hold = 0;
    assert(hitn_queue_expired == 1);
    /* More than the list holds is counted, never written past its end. */
    for (unsigned i = 0; i < HITN_QUEUE + 3; i++) {
        hitn_candidate_add(HIT_INCOMING, b1.object, 0xb001 + i, 0x5001, q, 30);
    }
    assert(hitn_queue_count == HITN_QUEUE && hitn_queue_max == HITN_QUEUE && hitn_candidates_dropped == 3);
    hitn_queue_count = hitn_queue_max = 0;
    hitn_candidates_dropped = 0;
    hitn_claims_in = 1; /* the two queued by hand */
    hitn_proposal(10, payload, sizeof(payload), &length);
    length = HIT_LOT_BYTES(2, 2);
    hit_claim decoded[HIT_CLAIMS_MAX];
    unsigned count = 0;
    assert(hit_payload_decode(payload, (unsigned)length, decoded, &count) && count == 2 &&
           decoded[0].observe16 == 10);
    stats.issued = 11;
    hitn_now_override = 100.0 + 1.0 / 60.0;
    assert(hitn_admit(1, payload, (unsigned)length, 11) && hitn_admitted == 2 &&
           !hitn_admit(3, payload, (unsigned)length, 11) && hitn_admit_refused == 1);
    unsigned char broken[8] = {3, 1, 2, 3};
    assert(!hitn_admit(1, broken, sizeof(broken), 11) && hitn_admit_refused == 2);
    char receipt[4096];
    test_hitn_word = 0x1234;
    unsigned onhits = test_hitn_onhits;
    /* Resolved in a local phase of the UI thread (the probe's Lua): the claims' damage is the simulation's, the UI replay's
     * local phase closed while it runs (apxtalk 20261203-144919: player 1's hits stopped player 2's travel on client 2). */
    const DWORD ui_saved = ui_thread;
    ui_thread = GetCurrentThreadId();
    InterlockedExchange(&render_rng_in_slot, 1);
    const uint64_t stock_before = hitn_apply_stock;
    const unsigned flushes = test_hitn_flushed.times;
    assert(uirep_local_phase() && hitn_apply_stock == stock_before);
    assert(hitn_resolve(11, receipt, sizeof(receipt)) && !strncmp(receipt, "HITS_1:11:1:", 12) &&
           strstr(receipt, "/applied"));
    assert(test_hitn_apply_seen == 1 && !test_hitn_local_seen && !hitn_apply_depth &&
           hitn_apply_stock == stock_before + 1 && uirep_local_phase());
    InterlockedExchange(&render_rng_in_slot, 0);
    ui_thread = ui_saved;
    assert(test_hitn_onhits == onhits + 1 && test_hitn_hit_bullet == b1.object &&
           test_hitn_hit_target == own.object && test_hitn_word == 0x1234 &&
           test_hitn_word_seen == lockstep_seed(HIT_DOMAIN, 11, decoded[0].projectile, 0x5001, 1, 0x494e4a));
    assert(test_hitn_info[0] == 0 && test_hitn_info[2] == -5.0f && test_hitn_info[4] == 1.0f &&
           test_hitn_info[9] == 1.0f && test_hitn_info[14] == 1.0f);
    assert(test_hitn_normal[2] == 1.0f &&
           test_hitn_onhit_time == 100.0 + 1.0 / 60.0); /* against the bullet's flight (-z) */
    int hits = 0;
    memcpy(&hits, b1.object + 0x280, 4);
    assert(hits == 1 && test_hitn_cancels == 1 && test_hitn_cancel_code == 0xeb && test_hitn_kills == 1 &&
           test_hitn_kill_reason == 2 && test_hitn_kill_killer == own.object &&
           test_hitn_kill_time == test_hitn_onhit_time && hitn_applied == 1);
    /* the hit's end is with its shot */
    assert(test_hitn_flushed.times == flushes + 1 && test_hitn_flushed.kills == 1);
    assert(hitn_resolve(12, receipt, sizeof(receipt)) &&
           !strncmp(receipt, "HITS_1:12:0:0000000000000000", 28));
    assert(test_hitn_flushed.times == flushes + 1); /* no hit: X4's list is left alone */
    /* Tick 13: the outgoing claim; the bullet has flown 3 ticks (60 m) to the claimed point. */
    stats.issued = 13;
    hitn_now_override = 100.0 + 3.0 / 60.0;
    assert(hitn_resolve(13, receipt, sizeof(receipt)) && strstr(receipt, "HITS_1:13:1:") &&
           strstr(receipt, "/applied"));
    assert(test_hitn_hit_bullet == b3.object && test_hitn_hit_target == other.object && hitn_applied == 2);
    /* A claim for a projectile the engine no longer finds is refused; nothing is applied. */
    hit_claim stale = decoded[0];
    stale.observe16 = 14;
    stale.projectile = hit_projectile_key(10, 0x7001, 0, 1);
    test_hitn_leave(0xb002); /* b2 */
    unsigned char single[HIT_LOT_BYTES(1, 1)];
    assert(hit_payload_encode(&stale, 1, single, sizeof(single)));
    stats.issued = 15;
    assert(hitn_admit(1, single, sizeof(single), 15) && hitn_resolve(15, receipt, sizeof(receipt)) &&
           strstr(receipt, "/projectile"));
    assert(hitn_applied == 2 && test_hitn_onhits == onhits + 2);
    /* With the prediction armed, the owner tests against the displayed pose: a bullet
     * 45 m from the body (no native hit) hits the ship shown 45 m further on. */
    predict_armed = 1;
    memset(predict_slots, 0, sizeof(predict_slots));
    predict_slots[0].enabled = 1;
    predict_slots[0].display_tick = 19;
    predict_slots[0].display = (predict_pose){{45, 0, 0}, {1, 0, 0, 0, 1, 0, 0, 0, 1}};
    stats.issued = 20;
    hitn_now_override = 101.0;
    static test_hitn_bullet b5;
    test_hitn_bullet_make(&b5, 0xb005, zone, weapon_npc, (const float[3]){45, 0, 20}, -1200.0f, 101.0);
    float origin5[4] = {45, 0, 20, 1};
    memset(result, 0, sizeof(result));
    *(float *)(result + 0x20) = -1.0f;
    call = test_hitn_caller(X4P(0x1000), b5.object, zone, stub_target);
    call((void *)0x5157, result, origin5, ray);
    assert(*(float *)(result + 0x20) == -1.0f && fabsf(test_hitn_last_origin[0]) < 1e-3f &&
           hitn_claims_in == 2 && hitn_queue_count == 1);
    predict_armed = 0;
    memset(predict_slots, 0, sizeof(predict_slots));
    hitn_queue_count = 0;
    /* Slots 3 and 8 (every slot, not only 2): a slot's bullet on an NPC ship keeps X4's hit; on another slot's ship it is
     * blanked for the claims. */
    {
        static test_hitn_ship s3, s8;
        static unsigned char weapon3[0x100], weapon8[0x100];
        static test_hitn_bullet b7, b8, b9, b10;
        test_hitn_ship_make(&s3, 0xa013, zone, -500, 0);
        test_hitn_ship_make(&s8, 0xa018, zone, -900, 0);
        assert(world_identity_record(0xa013, 0x5013) && world_identity_record(0xa018, 0x5018) &&
               world_identity_record(0xc013, 0x7013) && world_identity_record(0xc018, 0x7018));
        unsigned char *o3 = s3.object, *o8 = s8.object;
        memcpy(weapon3 + 8, &(uint64_t){0xc013}, 8);
        memcpy(weapon3 + 0x70, &o3, 8);
        memcpy(weapon8 + 8, &(uint64_t){0xc018}, 8);
        memcpy(weapon8 + 0x70, &o8, 8);
        test_hitn_fly(0xc013, weapon3);
        test_hitn_fly(0xc018, weapon8);
        pilot_slot_count = 8;
        pilot_slots[2] = (pilot_slot){.saved = 0x5013, .runtime = 0xa013, .object = s3.object, .resolved = 1};
        pilot_slots[7] = (pilot_slot){.saved = 0x5018, .runtime = 0xa018, .object = s8.object, .resolved = 1};
        stats.issued = 25;
        hitn_now_override = 101.5;
        unsigned char *weapons[2] = {weapon3, weapon8};
        test_hitn_bullet *npc_shots[2] = {&b7, &b8}, *p1_shots[2] = {&b9, &b10};
        for (unsigned i = 0; i < 2; i++) {
            const uint64_t native = hitn_native_out, blanked = hitn_suppressed_in;
            test_hitn_bullet_make(npc_shots[i], 0xb017 + i, zone, weapons[i], (const float[3]){0, 0, 990},
                                  1200.0f, 101.5);
            float o[4] = {0, 0, 990, 1};
            memset(result, 0, sizeof(result));
            *(float *)(result + 0x20) = -1.0f;
            call = test_hitn_caller(X4P(0x1000), npc_shots[i]->object, zone, stub_target);
            call((void *)0x5157, result, o, ray3);
            assert(*(float *)(result + 0x20) == 0.5f && *(void **)(result + 0x28) == npc.object &&
                   hitn_native_out == native + 1);
            assert(hitn_by_key(hit_projectile_key(25, i ? 0x7018 : 0x7013, 0, 0))->shooter_slot ==
                   (i ? 8u : 3u));
            test_hitn_bullet_make(p1_shots[i], 0xb019 + i, zone, weapons[i], (const float[3]){0, 0, 20},
                                  -1200.0f, 101.5);
            float o1[4] = {0, 0, 20, 1};
            memset(result, 0, sizeof(result));
            *(float *)(result + 0x20) = -1.0f;
            call = test_hitn_caller(X4P(0x1000), p1_shots[i]->object, zone, stub_target);
            call((void *)0x5157, result, o1, ray);
            assert(*(float *)(result + 0x20) == -1.0f && !*(void **)(result + 0x28) &&
                   hitn_suppressed_in == blanked + 1);
        }
        pilot_slot_count = 2;
        memset(&pilot_slots[2], 0, sizeof(pilot_slots[2]) * 6);
        hitn_queue_count = 0;
    }
    /* An injection that unwinds restores the word and stops the gate (reason 111). */
    static test_hitn_bullet b6;
    stats.issued = 30;
    hitn_now_override = 102.0;
    hitn_names_clear();
    hitn_names_on = 1; /* the whole way: its touch in this step names it */
    test_hitn_bullet_make(&b6, 0xb006, zone, weapon_npc, (const float[3]){0, 0, 20}, -1200.0f, 102.0);
    memset(result, 0, sizeof(result));
    *(float *)(result + 0x20) = -1.0f;
    call = test_hitn_caller(X4P(0x1000), b6.object, zone, stub_target);
    call((void *)0x5157, result, origin, ray);
    assert(hitn_proposal(30, payload, sizeof(payload), &length) && length == HITN_NAMES_HEAD + 2 && !hitn_queue_count);
    stats.issued = 31;
    assert(hitn_admit(1, payload, (unsigned)length, 31));
    test_hitn_throw = 1;
    test_hitn_word = 0x77;
    int caught = 0;
    __try {
        hitn_resolve(31, receipt, sizeof(receipt));
    } __except (EXCEPTION_EXECUTE_HANDLER) {
        caught = 1;
    }
    test_hitn_throw = 0;
    assert(caught && test_hitn_word == 0x77 && hitn_failures == 1 && !hitn_check() && !hitn_apply_depth);
    hitn_failures = 0;
    assert(hitn_check());
    test_hitn_names();
    test_hitn_names_sections();
    test_hitn_through(zone, weapon_npc, own.object, npc.object, stub_target);
    test_hitn_kept(zone, weapon_npc, weapon_own, own.object, npc.object, stub_target);
    { /* a touched shot's new end is brought to it in the same step, once */
        const unsigned settled = test_hitn_flushed.times;
        assert(hitn_resolve(60, receipt, sizeof(receipt)) && test_hitn_flushed.times == settled + 1);
        assert(hitn_resolve(61, receipt, sizeof(receipt)) && test_hitn_flushed.times == settled + 1);
    }
    /* A changed call block or handler stops the gate; restore puts the bytes back. */
    char status[2048];
    assert(hitn_status(status, sizeof(status)) && strstr(status, "armed=1 installed=1") &&
           strstr(status, " applied=2") && strstr(status, " apply_stock=") &&
           strstr(status, "policy=shooter"));
    X4P(HITN_BLOCK + 12)[0] ^= 1;
    assert(!hitn_check() && !strcmp(hitn_stage, "site_changed"));
    X4P(HITN_BLOCK + 12)[0] ^= 1;
    hitn_failures = 0;
    hitn_restore();
    assert(!hitn_installed && hitn_restored && !memcmp(X4P(HITN_BLOCK), hitn_block_original, 16) &&
           !hitn_live);
    call = test_hitn_caller(X4P(0x1000), b1.object, zone, stub_target);
    casts = hitn_casts;
    call((void *)0x5157, result, origin, ray);
    assert(hitn_casts == casts && hitn_foreign > 0); /* a late call through the stub passes through */
    /* Reset to default off. */
    hitn_armed = 0;
    hitn_policy = 0;
    hitn_pins_checked = 0;
    hitn_stage = "off";
    hit_reset();
    memset(hitn_table, 0, sizeof(hitn_table));
    hitn_casts = hitn_foreign = hitn_keyed = hitn_unkeyed = hitn_full = hitn_suppressed_in = hitn_native_out =
            hitn_eval_in = hitn_eval_out = hitn_casts_early = hitn_unkeyed_early = 0;
    hitn_claims_in = hitn_claims_out = hitn_candidates_dropped = hitn_proposals = hitn_admitted =
            hitn_admit_refused = hitn_resolved = hitn_applied = 0;
    hitn_frames = hitn_receipt = hitn_last_tick = hitn_queue_expired = 0;
    hitn_queue_count = 0;
    hitn_kept_on = hitn_names_on = 0;
    hitn_kept = hitn_kept_left_out = hitn_names_kept = hitn_names_told = hitn_names_read = 0;
    hitn_names_clear();
    hitn_find_override = NULL;
    hitn_now_override = 0;
    hitn_word_override = NULL;
    memset(pilot_slots, 0, sizeof(pilot_slots));
    pilot_slot_count = pilot_source = pilot_delay = 0;
    pilot_armed = 0;
    memset(X4P(HITN_BLOCK), 0, 16);
    memset(X4P(HITN_THROUGH_SLOT), 0, 8);
    for (unsigned i = 0; i < sizeof(entries) / sizeof(*entries); i++) {
        memset(X4P(entries[i].rva), 0, 16);
    }
    *(unsigned *)(X4P(0x38f4ee4)) = saved_index;
    stats.slot = saved_slot;
    stats.issued = saved_issued;
    stats.active = saved_active;
    ui_thread = saved_ui;
    world_identity_installed = saved_identity;
    if (owned_identities) {
        VirtualFree(world_identities, 0, MEM_RELEASE);
        world_identities = NULL;
        world_identity_count = 0;
    }
    printf("hit claims native: call-site stub with R14, keys, suppression, owner evaluation (incoming/predicted/outgoing), "
           "proposal/admission/resolution, keyed injection, unwind, stop check and restore tests PASS\n");
}
#ifndef X4MP_RUST_HIT_NATIVE /* the C module's index; the Rust twin walks the table */
/* hitn_by_key through its index gives what the walk of the whole table gives: known keys, unknown ones, replaced
 * entries, and keys pushed out of a full bucket. */
static hitn_projectile *test_hitn_walk(uint64_t key) {
    for (unsigned i = 0; key && i < HITN_TABLE; i++) {
        if (hitn_table[i].object && hitn_table[i].key == key) {
            return &hitn_table[i];
        }
    }
    return NULL;
}
static uint64_t test_hitn_key_put(unsigned char *object, uint64_t runtime, uint64_t key, uint64_t tick) {
    hitn_projectile *e = hitn_lookup(object, runtime, 1, tick);
    assert(e);
    e->key = key;
    hitn_key_note(e);
    return key;
}
static void test_hit_native_key_index(void) {
    enum {
        N = 6000 /* the busy save keyed 5,866 in 2,420 steps */
    };
    static unsigned char objects[N][8];
    static uint64_t keys[N];
    hitn_table_clear();
    for (unsigned i = 0; i < N; i++) {
        keys[i] = test_hitn_key_put(objects[i], 0x1000 + i, hit_projectile_key(10 + i / 8, 0x7001, 0, i % 8), 10);
    }
    for (unsigned i = 0; i < N; i++) {
        hitn_projectile *e = hitn_by_key(keys[i]);
        assert(e && e->runtime == 0x1000 + i && e == test_hitn_walk(keys[i]));
        assert(!hitn_by_key(keys[i] ^ 1) && !test_hitn_walk(keys[i] ^ 1));
    }
    assert(!hitn_by_key(0));
    /* An entry reused for another projectile: its old key is gone from both. */
    hitn_projectile *reused = hitn_by_key(keys[7]);
    memset(reused, 0, sizeof(*reused));
    assert(!hitn_by_key(keys[7]) && !test_hitn_walk(keys[7]));
    /* Six live keys of one bucket: two are pushed out, and the walk finds them. */
    hitn_table_clear();
    for (unsigned i = 0; i < HITN_KEY_WAYS + 2; i++) {
        keys[i] = test_hitn_key_put(objects[i], 0x2000 + i, (UINT64_C(5) << 50) + 1 + i, 10);
        assert((hitn_key_lost != 0) == (i >= HITN_KEY_WAYS));
    }
    for (unsigned i = 0; i < HITN_KEY_WAYS + 2; i++) {
        assert(hitn_by_key(keys[i]) && hitn_by_key(keys[i]) == test_hitn_walk(keys[i]));
    }
    hitn_table_clear();
    assert(!hitn_key_lost && !hitn_by_key(keys[0]));
    printf("hit claims native: a projectile by key (index and walk agree, reuse, full bucket) PASS\n");
}
#endif
static uint64_t test_hitn_gone_from, test_hitn_gone_to; /* these runtime IDs have left the game */
static void *test_hitn_flying(void *map, uint64_t runtime, unsigned flags) { /* test_hit_native_places' shots */
    assert(!map && flags == 4);
    return runtime >= test_hitn_gone_from && runtime < test_hitn_gone_to ? NULL : (void *)(uintptr_t)(16u * runtime);
}
/* The projectile table's layout follows the runtime IDs, never the addresses (each client's heap): two clients with
 * the same projectiles at other addresses give them the same entries, also beyond a full window, and
 * replace the same one once it has left the game, however old the others; an address that comes back with another runtime ID replaces nothing (26 Nov: the
 * showcase's 22-against-22 battle keyed other projectiles on each client once the table filled, and split). */
static void test_hit_native_layout(void) {
    enum {
        N = HITN_PROBES + 6
    };
    static unsigned char objects[2][N][32];
    static uint64_t runtimes[N + 3];
    unsigned home = UINT32_MAX, found = 0;
    for (uint64_t r = 1; found < N + 3; r++) { /* runtime IDs that share one home */
        const unsigned h = (unsigned)lockstep_mix(r) & (HITN_TABLE - 1);
        if (home == UINT32_MAX) {
            home = h;
        }
        if (h == home) {
            runtimes[found++] = r;
        }
    }
    long where[2][N];
    for (unsigned c = 0; c < 2; c++) {
        memset(hitn_table, 0, sizeof(hitn_table));
        hitn_far = 0;
        test_hitn_object_count = 0;
        hitn_find_override = test_hitn_find;
        for (unsigned i = 0; i < N; i++) {
            unsigned char *object =
                    objects[c][c ? N - 1 - i : i]; /* the other client: other addresses, in another order */
            hitn_projectile *e = hitn_lookup(object, runtimes[i], 1, 100);
            test_hitn_fly(runtimes[i], object);
            where[c][i] = e ? (long)(e - hitn_table) : -1;
            assert(e && where[c][i] == (long)((home + i) & (HITN_TABLE - 1)));
            assert(hitn_far == (i < HITN_PROBES ? 0 : i + 1 - HITN_PROBES)); /* a full window: further on */
            assert(hitn_lookup(object, runtimes[i], 0, 100) == e);
        }
        /* the first entry's address back with another runtime ID: no entry is replaced for it */
        {
            test_hitn_fly(runtimes[N], objects[c][c ? N - 1 : 0]);
            hitn_projectile *e = hitn_lookup(objects[c][c ? N - 1 : 0], runtimes[N], 1, 101);
            assert(e && e - hitn_table == (long)((home + N) & (HITN_TABLE - 1)) &&
                   hitn_table[home].runtime == runtimes[0]);
        }
        /* all in flight: none makes room, however old; then the one that has left the game does */
        {
            unsigned char *object = objects[c][c ? 0 : N - 1];
            test_hitn_fly(runtimes[N + 1], object);
            hitn_projectile *e = hitn_lookup(object, runtimes[N + 1], 1, 100 + HITN_EVICT_TICKS + 1);
            assert(e && e - hitn_table == (long)((home + N + 1) & (HITN_TABLE - 1)));
            test_hitn_objects[2].runtime = 0;
            e = hitn_lookup(object, runtimes[N + 2], 1, 101);
            assert(e && e - hitn_table == (long)((home + 2) & (HITN_TABLE - 1)) && e->runtime == runtimes[N + 2]);
        }
    }
    test_hitn_object_count = 0;
    hitn_find_override = NULL;
    assert(!memcmp(where[0], where[1], sizeof(where[0])));
    memset(hitn_table, 0, sizeof(hitn_table));
    hitn_far = 0;
    printf("hit claims native: the projectile table by runtime ID (same entries and replacements at any address) PASS\n");
}
/* Whether a shot gets an entry depends on how many shots are in flight, never on their runtime IDs, which are each
 * client's own: two clients with other IDs keep all of 40,000 shots in 30 s (the battle of 24 Dec had 24,046, and some
 * of them went without an entry in the old table, other ones on each PC), then a table full of shots in flight, refuse
 * the same next one however old the others are, and take it as soon as one has left the game, however young. */
static void test_hit_native_places(void) {
    enum {
        SHOTS = 40000
    };
    for (unsigned c = 0; c < 2; c++) {
        memset(hitn_table, 0, sizeof(hitn_table));
        hitn_far = 0;
#define TEST_ID(i) (uint64_t)(c ? 6600u + 3u * (i) : 1u + (i))
#define TEST_SHOT(i) (unsigned char *)(uintptr_t)(16u * TEST_ID(i)), TEST_ID(i)
        hitn_find_override = test_hitn_flying;
        test_hitn_gone_from = test_hitn_gone_to = 0;
        for (unsigned i = 0; i < HITN_TABLE; i++) {
            const uint64_t tick = i < SHOTS ? 100 + (uint64_t)i * HITN_EVICT_TICKS / SHOTS : 100 + HITN_EVICT_TICKS;
            assert(hitn_lookup(TEST_SHOT(i), 1, tick));
        }
        for (unsigned i = 0; i < SHOTS; i++) {
            hitn_projectile *e = hitn_lookup(TEST_SHOT(i), 0, 100 + HITN_EVICT_TICKS);
            assert(e && e->object == (unsigned char *)(uintptr_t)(16u * TEST_ID(i)));
        }
        const uint64_t late = 100 + 3 * HITN_EVICT_TICKS;
        assert(!hitn_lookup(TEST_SHOT(HITN_TABLE), 1, 101) && !hitn_lookup(TEST_SHOT(HITN_TABLE), 1, late));
        test_hitn_gone_from = TEST_ID(HITN_TABLE - 1); /* the youngest */
        test_hitn_gone_to = test_hitn_gone_from + 1;
        hitn_projectile *e = hitn_lookup(TEST_SHOT(HITN_TABLE), 1, 101);
        assert(e && hitn_lookup(TEST_SHOT(HITN_TABLE), 0, 101) == e);
        assert(!hitn_lookup(TEST_SHOT(HITN_TABLE - 1), 0, 101) && !hitn_lookup(TEST_SHOT(HITN_TABLE + 1), 1, late));
#undef TEST_SHOT
#undef TEST_ID
    }
    hitn_find_override = NULL;
    memset(hitn_table, 0, sizeof(hitn_table));
    hitn_far = 0;
    printf("hit claims native: a place for a shot by the number of shots in flight, at any runtime IDs PASS\n");
}
