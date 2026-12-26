/* Hit native, part: a row per blanked hit on a player's ship, and per ray that flew past such a ship within its size
 * (X4MP_HIT_LOG=1; default 0: nothing here runs). Diagnostic, read only: nothing of the simulation reads it.
 * The rows of two clients are the same line by line while their rays meet the same bodies; the first line that
 * differs names what differs: the ray, a body's pose, the parts' places in its shape, or the filter's parents.
 * Rows (UI thread; Lua: gate.hit_claims_status('rows'), every 20 steps):
 *   hit|pass step key bullet gun from=<shooter's slot> slot=<the ship's> comp frac excl=<runtime the ray leaves out>:<flag>
 *   ray=<hash> o= r= (raw words) bank=<index:hash of the ship's bank pose> par=<index:cached parent 0,1 of comp or ship>
 *   b0 b1 = its bodies: <pose hash>/<parts>:<hash of the parts' places> and the pose's raw words
 *   m0= m1= the parts that can move or belong to another component (a gun) in each body's shape:
 *   <index><a: animated, c: not><the component's runtime ID>:<16 bits of its place's hash>, as many as fit
 *   helper=none|miss|hit:<frac>/<hashes of b0, b1 as the helper's cast saw them>
 *   again=<frac>:<slot> (pass rows with a helper's miss): the same ray cast once more on the UI thread, into scratch
 *   memory as the owner's evaluation does (cast.h): a hit here = the helper's cast missed what is there
 *   behind=<frac>:<component> (hit rows, X4MP_HIT_THROUGH=2): what the ray met behind the player's ship, else 0:0
 * X4MP_HIT_LOG=2: also a row per shot of any gun at anything, at its first ray (keyed projectiles: no beam):
 *   shot step key gun ship=<the root it sits on> o= r= aim=<the gun aims: 0/1> now=<game time, bits>
 *   at=<its controller's target> kept=<time>:<interval>:<linear>:<angular>, the target's speed as the aim holds it between
 *   two looks (all bits); sv= tv= the speeds of the gun's ship and of the target: <published>/<of its flight state>
 *   j=<value>:<target>:<rate>:<time, bits> of the gun's first turning joints
 * With either, the status row has rays= and rays_digest= over every ray of every keyed projectile (a sum: the order
 * does not count): two clients whose guns shoot alike have the same.
 * A bullet runs on a helper first (perf/fight_guns); a hit there is cast again on the UI thread: both are in the row. */

#define HITN_LOG_ROWS 1024u
#define HITN_LOG_SEEN 4096u /* helpers' casts kept: more than the rays near players' ships of one step */
#define HITN_LOG_PARTS 512u
#define HITN_LOG_MOVING 360u
#define HITN_LOG_SHOTS 4096u /* shots kept between two prints */
#define HITN_LOG_JOINTS 3u
#define HITN_LOG_MULTIPLE 0x2b7cdf8u /* U::MultipleShootController's vtable */
/* Two controllers whose aim takes the target at +0x10; the ID at +0x18 stays 0 under an attack order. */
#define HITN_LOG_BASIC 0x2b7fcc0u /* U::BasicShootController's vtable */
#define HITN_LOG_LARGE 0x2b7d088u /* U::LargeTargetShootController's vtable */
#define HITN_LOG_SHOT 32u /* hitn_projectile.flags: its first ray was seen by the log */
#define HITN_SHOT_KEPT 128u /* the same for hitn_shot_keep, which needs no log */
#define HITN_SHOTS_KEPT 1024u

typedef struct {
    uint32_t pose[8]; /* the Jolt body: position, rotation */
    uint64_t pose_hash, parts_hash;
    uint64_t parts;
    const unsigned char *places; /* the shape's list of parts */
    float half; /* half the diagonal of its box */
    int read;
} hitn_log_body;
typedef struct {
    uint64_t step, ray, body[2], parts[2];
    uint32_t fraction;
    int hit;
} hitn_log_cast;
typedef struct {
    uint64_t step, key, bullet, gun, component, excluded, ray, bank, parent[2];
    uint32_t origin[3], direction[3], fraction, bank_index, view_index, again;
    uint32_t behind_fraction;
    uint64_t behind;
    unsigned from, slot, again_slot;
    int hit, flag, seen;
    hitn_log_body body[2];
    char moving[2][HITN_LOG_MOVING];
    hitn_log_cast helper;
} hitn_log_row;
typedef struct {
    uint32_t value, target, rate;
    uint64_t time;
} hitn_log_joint;
typedef struct {
    uint64_t step, key, gun, ship, now, target, kept_time, kept_interval;
    uint32_t origin[3], direction[3], kept[8], speed[2][2][3]; /* speed: ship, target; published, flight state */
    unsigned joints;
    unsigned char aims;
    hitn_log_joint joint[HITN_LOG_JOINTS];
} hitn_log_shot;
static volatile LONG hitn_log_state = -1, hitn_log_next;
static hitn_log_shot hitn_log_shots[HITN_LOG_SHOTS];
static unsigned hitn_log_shot_first, hitn_log_shot_count;
static uint64_t hitn_log_shots_lost, hitn_log_rays, hitn_log_rays_digest;
static hitn_log_cast hitn_log_casts[HITN_LOG_SEEN];
static hitn_log_row hitn_log_rows[HITN_LOG_ROWS];
static unsigned hitn_log_first, hitn_log_count;
static uint64_t hitn_log_lost;

/* 0 off, 1, 2. */
static int hitn_log_on(void) {
    LONG state = hitn_log_state;
    if (state < 0) {
        char value[4];
        const DWORD got = GetEnvironmentVariableA("X4MP_HIT_LOG", value, sizeof(value));
        state = got == 1 && (value[0] == '1' || value[0] == '2') ? value[0] - '0' : 0;
        hitn_log_state = state;
    }
    return (int)state;
}
static uint64_t hitn_log_hash(uint64_t h, const void *bytes, size_t size) {
    const unsigned char *p = bytes;
    for (size_t i = 0; i + 4 <= size; i += 4) {
        uint32_t word;
        memcpy(&word, p + i, 4);
        h = lockstep_mix(h ^ word);
    }
    return h;
}
/* Body `which` of a ship as Jolt's ray test meets it (determinism/physics/body.h has the way there). */
static void hitn_log_read(const unsigned char *ship, unsigned which, hitn_log_body *out) {
    unsigned char *record, *xbody, *scene, *system, *iface, *manager, *bodies, *body, *shape, *parts;
    uint64_t count;
    uint32_t id, actual;
    float box[8];
    unsigned char kind = 0;
    memset(out, 0, sizeof(*out));
    if (!read_local(ship + 0x260 + which * 8, &record, 8) || !record || !read_local(record + 0x10, &xbody, 8) ||
        !xbody || !read_local(xbody + 8, &id, 4) || id == UINT32_MAX || !read_local(record + 0x18, &scene, 8) ||
        !scene || !read_local(scene + 0x20, &system, 8) || !system || !read_local(system + 0x1b8, &iface, 8) ||
        !iface || !read_local(iface + 8, &manager, 8) || !manager || !read_local(manager, &count, 8) ||
        (id & 0x7fffffu) >= count || !read_local(manager + 0x10, &bodies, 8) || !bodies ||
        !read_local(bodies + (id & 0x7fffffu) * 8, &body, 8) || !body || ((uintptr_t)body & 1) ||
        !read_local(body + 0x70, &actual, 4) || actual != id || !read_local(body, out->pose, sizeof(out->pose)) ||
        !read_local(body + 0x20, box, sizeof(box))) {
        return;
    }
    out->read = 1;
    out->pose_hash = hitn_log_hash(1, out->pose, sizeof(out->pose));
    float square = 0;
    for (unsigned i = 0; i < 3; i++) {
        const float d = box[4 + i] - box[i];
        square += d * d;
    }
    out->half = isfinite(square) ? 0.5f * sqrtf(square) : 0;
    /* A decorated shape (type 2) wraps the compound (type 1): its parts' places, 24 bytes each behind the pointer. */
    if (!read_local(body + 0x40, &shape, 8) || !shape || !read_local(shape + 0x18, &kind, 1)) {
        return;
    }
    for (unsigned depth = 0; kind == 2 && depth < 4; depth++) {
        if (!read_local(shape + 0x20, &shape, 8) || !shape || !read_local(shape + 0x18, &kind, 1)) {
            return;
        }
    }
    if (kind != 1 || !read_local(shape + 0x50, &count, 8) || !read_local(shape + 0x60, &parts, 8) || !parts) {
        return;
    }
    out->parts = count;
    out->places = parts;
    out->parts_hash = 1;
    for (uint64_t i = 0; i < count && i < HITN_LOG_PARTS; i++) {
        unsigned char place[24];
        if (!read_local(parts + i * 0x28 + 8, place, sizeof(place))) {
            out->parts_hash = 0;
            return;
        }
        out->parts_hash = hitn_log_hash(out->parts_hash, place, sizeof(place));
    }
}
/* The parts of body b that can move (XPartCompoundChildShape: +0x28 the component's ID, +0x30 its node, whose flags
 * 0x30 at +0xe8 say animated) or are another component's than the ship. */
static void hitn_log_moving(const unsigned char *ship, const hitn_log_body *b, char out[HITN_LOG_MOVING]) {
    const uint64_t own = hitn_runtime(ship);
    size_t used = 0;
    out[0] = 0;
    for (uint64_t i = 0; b->places && i < b->parts && i < HITN_LOG_PARTS && used + 32 < HITN_LOG_MOVING; i++) {
        unsigned char *child = NULL, *node = NULL, place[24], flags = 0;
        uint64_t id = 0;
        if (!read_local(b->places + i * 0x28, &child, 8) || !child || !read_local(child + 0x28, &id, 8) ||
            !read_local(b->places + i * 0x28 + 8, place, sizeof(place))) {
            continue;
        }
        if (read_local(child + 0x30, &node, 8) && node) {
            (void)read_local(node + 0xe8, &flags, 1);
        }
        if (id == own && !(flags & 0x30)) {
            continue;
        }
        const int n = snprintf(out + used, HITN_LOG_MOVING - used, "%s%u%c%llx:%04x", used ? "," : "", (unsigned)i,
                               flags & 0x30 ? 'a' : 'c', (unsigned long long)id,
                               (unsigned)(hitn_log_hash(1, place, sizeof(place)) & 0xffffu));
        if (n <= 0 || (size_t)n >= HITN_LOG_MOVING - used) {
            out[used] = 0;
            return;
        }
        used += (size_t)n;
    }
}
static uint64_t hitn_log_ray(const float *origin, const float *ray) {
    return hitn_log_hash(hitn_log_hash(1, origin, 12), ray, 12);
}
/* The slot of the player's ship this ray flies past within half its box's diagonal + 5 m, or 0. Frame: the zone's, as
 * the owner's evaluation (cast.h). */
static unsigned hitn_log_near(const float *origin, const float *ray, uint64_t tick) {
    for (unsigned i = 0; i < pilot_slot_count; i++) {
        float bank[24], a = 0, b = 0, d = 0;
        hitn_log_body body;
        if (!pilot_slots[i].resolved || !pilot_slot_present(i + 1, tick) || !hitn_bank(pilot_slots[i].object, bank)) {
            continue;
        }
        for (unsigned k = 0; k < 3; k++) {
            a += ray[k] * ray[k];
            b += (bank[k] - origin[k]) * ray[k];
        }
        float t = a > 0 ? b / a : 0;
        t = t < 0 ? 0 : t > 1 ? 1 : t;
        for (unsigned k = 0; k < 3; k++) {
            const float x = origin[k] + t * ray[k] - bank[k];
            d += x * x;
        }
        if (!(d < 1.0e6f)) { /* no ship is larger: its body is not read */
            continue;
        }
        hitn_log_read(pilot_slots[i].object, 0, &body);
        if (body.read && d < (body.half + 5.0f) * (body.half + 5.0f)) {
            return i + 1;
        }
    }
    return 0;
}
/* A helper's cast (any thread; the UI thread reads after the helpers are done). */
static void hitn_log_helper(const float *origin, const float *ray, const unsigned char *result, int hit) {
    const uint64_t tick = stats.issued;
    unsigned slot = hit ? hitn_slot_of(*(unsigned char *const *)(result + 0x28)) : 0;
    if (!slot && !(slot = hitn_log_near(origin, ray, tick))) {
        return;
    }
    hitn_log_cast *c = &hitn_log_casts[(unsigned)(InterlockedIncrement(&hitn_log_next) - 1) % HITN_LOG_SEEN];
    c->ray = hitn_log_ray(origin, ray);
    memcpy(&c->fraction, result + 0x20, 4);
    c->hit = hit;
    for (unsigned i = 0; i < 2; i++) {
        hitn_log_body body;
        hitn_log_read(pilot_slots[slot - 1].object, i, &body);
        c->body[i] = body.pose_hash;
        c->parts[i] = body.parts_hash;
    }
    c->step = tick;
}
/* The UI thread's cast (or a helper's miss, handed over), before its hit is blanked. */
static void hitn_log_cast_done(hitn_cast_fn original, void *system, const hitn_projectile *e, unsigned char *bullet,
                               const float *origin, const float *ray, const hitn_cast_tail *tail, float fraction,
                               unsigned char *component, uint64_t tick) {
    unsigned slot = fraction >= 0.0f && component ? hitn_slot_of(component) : 0;
    const int hit = slot != 0;
    if (!slot && !(slot = hitn_log_near(origin, ray, tick))) {
        return;
    }
    if (hitn_log_count == HITN_LOG_ROWS) {
        ++hitn_log_lost;
        return;
    }
    hitn_log_row *r = &hitn_log_rows[(hitn_log_first + hitn_log_count++) % HITN_LOG_ROWS];
    unsigned char *ship = pilot_slots[slot - 1].object, *gun = NULL, *parent = NULL;
    const unsigned char *looked = component ? component : ship;
    float bank[24];
    memset(r, 0, sizeof(*r));
    r->step = tick;
    r->key = e->key;
    r->bullet = e->runtime;
    r->gun = x4_bullet_read_source_weapon_at(bullet, &gun, 8) ? hitn_runtime(gun) : 0;
    r->from = e->shooter_slot;
    r->slot = slot;
    r->hit = hit;
    r->component = hitn_runtime(component);
    r->excluded = hitn_runtime((const unsigned char *)tail->a[5]);
    r->flag = (int)(tail->a[6] & 0xff);
    r->ray = hitn_log_ray(origin, ray);
    memcpy(r->origin, origin, 12);
    memcpy(r->direction, ray, 12);
    memcpy(&r->fraction, &fraction, 4);
    (void)read_local(X4P(0x38f4ee4), &r->bank_index, 4);
    r->bank = hitn_bank(ship, bank) ? hitn_log_hash(1, bank, sizeof(bank)) : 0;
    (void)read_local(X4P(X4_RVA_COMPONENT_VIEW_CACHE_INDEX), &r->view_index, 4);
    for (unsigned i = 0; i < 2; i++) {
        r->parent[i] = read_local(looked + 0xe0 + i * 0x80, &parent, 8) ? hitn_runtime(parent) : 0;
        hitn_log_read(ship, i, &r->body[i]);
        hitn_log_moving(ship, &r->body[i], r->moving[i]);
    }
    const unsigned next = (unsigned)hitn_log_next;
    for (unsigned n = 1; n <= HITN_LOG_SEEN && n <= next; n++) {
        const hitn_log_cast *c = &hitn_log_casts[(next - n) % HITN_LOG_SEEN];
        if (c->step != tick) {
            break;
        }
        if (c->ray == r->ray) {
            r->helper = *c;
            r->seen = 1;
            break;
        }
    }
    if (r->seen && !r->helper.hit) {
        unsigned char scratch[0x40] = {0};
        unsigned char *met = NULL;
        *(float *)(scratch + 0x20) = -1.0f;
        original(system, scratch, origin, ray, HITN_TAIL(tail));
        memcpy(&r->again, scratch + 0x20, 4);
        memcpy(&met, scratch + 0x28, 8);
        r->again_slot = *(float *)(scratch + 0x20) >= 0.0f && met ? hitn_slot_of(met) : 0;
    }
}
/* The turning joints of a gun: its animation data (+0x208), the skeleton there (+0x48), whose groups (+0x10: a vector
 * of vectors) hold joints of 0x680 bytes: value +0x08, time +0x10, rate +0x18, target +0x1c. */
static unsigned hitn_log_gun_joints(const unsigned char *gun, hitn_log_joint out[HITN_LOG_JOINTS]) {
    const unsigned char *data = NULL, *skeleton = NULL, *group[2] = {NULL, NULL};
    unsigned count = 0;
    if (!gun || !read_local(gun + 0x208, &data, 8) || !data || !read_local(data + 0x48, &skeleton, 8) || !skeleton ||
        !read_local(skeleton + 0x10, group, 16)) {
        return 0;
    }
    for (const unsigned char *at = group[0]; at && at < group[1] && count < HITN_LOG_JOINTS; at += 0x18) {
        const unsigned char *joint[2] = {NULL, NULL};
        if (!read_local(at, joint, 16)) {
            break;
        }
        for (const unsigned char *j = joint[0]; j && j < joint[1] && count < HITN_LOG_JOINTS; j += 0x680) {
            hitn_log_joint *o = &out[count];
            if (!read_local(j + 0x08, &o->value, 4) || !read_local(j + 0x10, &o->time, 8) ||
                !read_local(j + 0x18, &o->rate, 4) || !read_local(j + 0x1c, &o->target, 4)) {
                return count;
            }
            ++count;
        }
    }
    return count;
}
/* A ship's speed: as published for the readers of this step, and as its flight state has it. */
static void hitn_log_speed(unsigned char *ship, uint32_t out[2][3]) {
    const unsigned char *block = NULL;
    unsigned index = 2;
    float bank[24];
    if (ship && read_local(X4P(X4_RVA_COMPONENT_VIEW_CACHE_INDEX), &index, 4) && index < 2 &&
        read_local(ship + X4_OFF_COMPONENT_VIEW_CACHE + index * X4_OFF_COMPONENT_VIEW_CACHE_STRIDE +
                           X4_OFF_COMPONENT_VIEW_CACHE_POSE_BLOCK,
                   &block, 8) &&
        block) {
        (void)read_local(block + 0x50, out[0], 12); /* the pose, the scale, then the speed */
    }
    if (hitn_bank(ship, bank)) {
        memcpy(out[1], bank + 16, 12); /* +0x40 */
    }
}
/* What the gun's shoot controller aims with (0x7e72b0, 0x7e9cd0): it looks at its target's speed at an interval. */
static void hitn_log_aim(const unsigned char *gun, hitn_log_shot *s) {
    const unsigned char *controller = NULL;
    unsigned char *target = NULL;
    if (!read_local(gun + 0x318, &controller, 8) || !controller) {
        return;
    }
    (void)read_local(controller + 0x48, &s->kept_interval, 8);
    (void)read_local(controller + 0x50, &s->kept_time, 8);
    (void)read_local(controller + 0x60, s->kept, sizeof(s->kept));
    if (hitn_vtable_is(controller, HITN_LOG_MULTIPLE)) {
        (void)read_local(controller + 0xc0, &target, 8); /* the target it aimed at last (counted) */
        s->target = hitn_runtime(target);
    } else if (hitn_vtable_is(controller, HITN_LOG_BASIC) || hitn_vtable_is(controller, HITN_LOG_LARGE)) {
        (void)read_local(controller + 0x10, &target, 8); /* the target its aim takes (counted) */
        s->target = hitn_runtime(target);
    } else if (read_local(controller + 0x18, &s->target, 8) && s->target) {
        target = hitn_find(s->target);
    }
    hitn_log_speed(hitn_ship_of(target), s->speed[1]);
}
/* The last shots of any gun at anything, log or not, for a desync's report (diagnostics/damage_ring.h): two PCs' rows side
 * by side name the first gun that shot otherwise, whom it aimed at, and the target's speed as published, which is what a gun
 * aims with, beside the one its flight state has. */
typedef struct {
    uint64_t step, gun, ship, target;
    uint32_t direction[3], speed[2][3]; /* the target's: published, flight state */
} hitn_shot_kept;
static hitn_shot_kept hitn_shots_kept[HITN_SHOTS_KEPT];
static uint64_t hitn_shots_seen;
/* A keyed projectile's first ray (UI thread). */
static void hitn_shot_keep(hitn_projectile *e, unsigned char *bullet, const float *ray, uint64_t tick) {
    if (e->flags & HITN_SHOT_KEPT) {
        return;
    }
    e->flags |= HITN_SHOT_KEPT;
    hitn_shot_kept *k = &hitn_shots_kept[hitn_shots_seen++ % HITN_SHOTS_KEPT];
    unsigned char *gun = NULL;
    hitn_log_shot aimed;
    memset(k, 0, sizeof(*k));
    memset(&aimed, 0, sizeof(aimed));
    k->step = tick;
    memcpy(k->direction, ray, 12);
    if (x4_bullet_read_source_weapon_at(bullet, &gun, 8) && gun) {
        hitn_log_aim(gun, &aimed);
        k->gun = hitn_runtime(gun);
        k->ship = hitn_runtime(hitn_ship_of(gun));
        k->target = aimed.target;
        memcpy(k->speed, aimed.speed[1], sizeof(k->speed));
    }
}
/* A keyed projectile's ray, once a step (UI thread): into the digest, and its first one into a row. */
static void hitn_log_flight(hitn_projectile *e, unsigned char *bullet, const float *origin, const float *ray,
                            uint64_t tick) {
    ++hitn_log_rays;
    hitn_log_rays_digest += hitn_log_hash(lockstep_mix(e->key ^ lockstep_mix(tick)), &(const uint64_t){hitn_log_ray(origin, ray)}, 8);
    if (hitn_log_on() < 2 || (e->flags & HITN_LOG_SHOT)) {
        return;
    }
    e->flags |= HITN_LOG_SHOT;
    if (hitn_log_shot_count == HITN_LOG_SHOTS) {
        ++hitn_log_shots_lost;
        return;
    }
    hitn_log_shot *s = &hitn_log_shots[(hitn_log_shot_first + hitn_log_shot_count++) % HITN_LOG_SHOTS];
    unsigned char *gun = NULL;
    const double now = hitn_now();
    memset(s, 0, sizeof(*s));
    s->step = tick;
    s->key = e->key;
    memcpy(&s->now, &now, 8);
    memcpy(s->origin, origin, 12);
    memcpy(s->direction, ray, 12);
    if (x4_bullet_read_source_weapon_at(bullet, &gun, 8) && gun) {
        s->gun = hitn_runtime(gun);
        unsigned char *const ship = hitn_ship_of(gun);
        s->ship = hitn_runtime(ship);
        hitn_log_speed(ship, s->speed[0]);
        hitn_log_aim(gun, s);
        (void)read_local(gun + 0x354, &s->aims, 1); /* U::Weapon: it aims (AimAt sets, StopAiming clears it) */
        s->joints = hitn_log_gun_joints(gun, s->joint);
    }
}
/* The row of the hit just blanked: what stands in the result now. */
static void hitn_log_behind(const hitn_projectile *e, const unsigned char *result, uint64_t tick) {
    hitn_log_row *r = &hitn_log_rows[(hitn_log_first + hitn_log_count - 1) % HITN_LOG_ROWS];
    if (hitn_log_count && r->key == e->key && r->step == tick && hitn_through_met(result)) {
        memcpy(&r->behind_fraction, result + 0x20, 4);
        r->behind = hitn_runtime(*(unsigned char *const *)(result + 0x28));
    }
}
/* The oldest shots as lines, taken out. */
static size_t hitn_log_shot_text(char *out, size_t capacity) {
    size_t used = 0;
    while (hitn_log_shot_count && capacity - used > 1024) {
        const hitn_log_shot *s = &hitn_log_shots[hitn_log_shot_first];
        int n = snprintf(out + used, capacity - used,
                         "shot step=%llu key=%016llx gun=%llx ship=%llx o=%08x,%08x,%08x r=%08x,%08x,%08x aim=%u "
                         "now=%016llx lost=%llu at=%llx kept=%016llx:%016llx:%08x,%08x,%08x:%08x,%08x,%08x",
                         (unsigned long long)s->step, (unsigned long long)s->key, (unsigned long long)s->gun,
                         (unsigned long long)s->ship, s->origin[0], s->origin[1], s->origin[2], s->direction[0],
                         s->direction[1], s->direction[2], (unsigned)s->aims, (unsigned long long)s->now,
                         (unsigned long long)hitn_log_shots_lost, (unsigned long long)s->target,
                         (unsigned long long)s->kept_time, (unsigned long long)s->kept_interval, s->kept[0], s->kept[1],
                         s->kept[2], s->kept[4], s->kept[5], s->kept[6]);
        for (unsigned i = 0; i < 2 && n > 0 && (size_t)n < capacity - used; i++) {
            const uint32_t *p = s->speed[i][0], *f = s->speed[i][1];
            n += snprintf(out + used + n, capacity - used - (size_t)n, " %cv=%08x,%08x,%08x/%08x,%08x,%08x%s", "st"[i], p[0],
                          p[1], p[2], f[0], f[1], f[2], i ? " j=" : "");
        }
        for (unsigned i = 0; i < s->joints && n > 0 && (size_t)n < capacity - used; i++) {
            const hitn_log_joint *j = &s->joint[i];
            n += snprintf(out + used + n, capacity - used - (size_t)n, "%s%08x:%08x:%08x:%016llx", i ? "," : "", j->value,
                          j->target, j->rate, (unsigned long long)j->time);
        }
        if (n > 0 && (size_t)n < capacity - used) {
            n += snprintf(out + used + n, capacity - used - (size_t)n, "\n");
        }
        if (n <= 0 || (size_t)n >= capacity - used) {
            break;
        }
        used += (size_t)n;
        hitn_log_shot_first = (hitn_log_shot_first + 1) % HITN_LOG_SHOTS;
        --hitn_log_shot_count;
    }
    return used;
}
/* The oldest rows as lines, taken out; 0 when there is none (or the log is off). */
static int hitn_log_text(char *out, size_t capacity) {
    size_t used = hitn_log_shot_text(out, capacity);
    while (hitn_log_count && capacity - used > 2048) {
        const hitn_log_row *r = &hitn_log_rows[hitn_log_first];
        char helper[128] = "none";
        if (r->seen) {
            snprintf(helper, sizeof(helper), "%s:%08x/%016llx:%016llx,%016llx:%016llx", r->helper.hit ? "hit" : "miss",
                     r->helper.fraction, (unsigned long long)r->helper.body[0], (unsigned long long)r->helper.parts[0],
                     (unsigned long long)r->helper.body[1], (unsigned long long)r->helper.parts[1]);
        }
        int n = snprintf(out + used, capacity - used,
                         "%s step=%llu key=%016llx bullet=%llx gun=%llx from=%u slot=%u comp=%llx frac=%08x "
                         "excl=%llx:%x ray=%016llx o=%08x,%08x,%08x r=%08x,%08x,%08x bank=%u:%016llx "
                         "par=%u:%llx,%llx lost=%llu",
                         r->hit ? "hit" : "pass", (unsigned long long)r->step, (unsigned long long)r->key,
                         (unsigned long long)r->bullet, (unsigned long long)r->gun, r->from, r->slot,
                         (unsigned long long)r->component, r->fraction, (unsigned long long)r->excluded,
                         (unsigned)r->flag, (unsigned long long)r->ray, r->origin[0], r->origin[1], r->origin[2],
                         r->direction[0], r->direction[1], r->direction[2], r->bank_index, (unsigned long long)r->bank,
                         r->view_index, (unsigned long long)r->parent[0], (unsigned long long)r->parent[1],
                         (unsigned long long)hitn_log_lost);
        for (unsigned i = 0; i < 2 && n > 0 && (size_t)n < capacity - used; i++) {
            const hitn_log_body *b = &r->body[i];
            n += snprintf(out + used + n, capacity - used - (size_t)n,
                          " b%u=%016llx/%llu:%016llx/%08x,%08x,%08x,%08x,%08x,%08x,%08x m%u=%s", i,
                          (unsigned long long)b->pose_hash, (unsigned long long)b->parts,
                          (unsigned long long)b->parts_hash, b->pose[0], b->pose[1], b->pose[2], b->pose[4],
                          b->pose[5], b->pose[6], b->pose[7], i, r->moving[i][0] ? r->moving[i] : "-");
        }
        if (n > 0 && (size_t)n < capacity - used) {
            n += snprintf(out + used + n, capacity - used - (size_t)n, " helper=%s again=%08x:%u behind=%08x:%llx\n", helper,
                          r->again, r->again_slot, r->behind_fraction, (unsigned long long)r->behind);
        }
        if (n <= 0 || (size_t)n >= capacity - used) {
            break;
        }
        used += (size_t)n;
        hitn_log_first = (hitn_log_first + 1) % HITN_LOG_ROWS;
        --hitn_log_count;
    }
    return (int)used;
}
