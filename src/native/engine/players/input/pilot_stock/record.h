/* Pilot stock, part: the record's codec, and the capture's list of events. */

/* ---- Encode and decode ---- */

/* The record (PSTK_VERSION), little endian:
 *   0        version
 *   1        flags (PSTK_FLAG_*)
 *   2..3     the capture tick's low 16 bits
 *   4..15    cursor outputs, three float32 (zero bits without PSTK_FLAG_CURSOR)
 *   16..27   aim point in the ship's frame, three float32 (zero without PSTK_FLAG_AIM)
 *   28       steering byte: bit 0 mouse steering, bits 1 and 2 pilot_aim's manual aim and aim assist (zero
 *            without PSTK_FLAG_AIM); bits 3..7 the player's own flight options (PSTK_FLY_*), in every record
 *   29       view bits: 1 cockpit, 2 floating (zero without PSTK_FLAG_VIEW, as 30..41)
 *   30..33   FOV factor, float32
 *   34..41   soft target, u64 portable ID (1 unportable, 0 none)
 *   42       event count n (0..31); the top bit with pilot_early: a 4-byte ledger ends the record
 *   43..     n events of 6 bytes: u16 kind << 14 | id (id < 512), u32 value
 *   then     the pick (PSTK_FLAG_PICK, PSTK_PICK bytes: ID, point, vector, distance), then the ledger
 * Event values: state and SPACE 0|1, range float32 bits (finite), action 0. GET_UP may carry
 * PFOOT_SEAT_CLICK (a slot 2..N's click on its own seat) with the seat's control position + 1 above the low
 * byte, or PFOOT_SEAT_TOLD + 1..3, the pilot's seat as this PC has it (ui_compslot). The SETA key may carry
 * X4's reason (1..PSTK_SETA_REASONS) or the vote: no key, the player's own PC says that X4 ends its SETA, or that
 * its vote is on or off (sector loading on; session/seta/own_tell.h). */
static unsigned pstk_encode(const pstk_record *r, unsigned char *out) {
    out[0] = PSTK_VERSION;
    out[1] = r->flags;
    out[2] = (unsigned char)r->capture16;
    out[3] = (unsigned char)(r->capture16 >> 8);
    for (unsigned i = 0; i < 3; i++) {
        uint32_t v;
        memcpy(&v, &r->cursor[i], 4);
        for (unsigned b = 0; b < 4; b++) {
            out[4 + 4 * i + b] = (unsigned char)(v >> (8 * b));
        }
    }
    for (unsigned i = 0; i < 3; i++) {
        uint32_t v;
        memcpy(&v, &r->aim[i], 4);
        for (unsigned b = 0; b < 4; b++) {
            out[16 + 4 * i + b] = (unsigned char)(v >> (8 * b));
        }
    }
    out[28] = (unsigned char)(r->steer | r->fly << PSTK_FLY_SHIFT);
    out[29] = r->view;
    {
        uint32_t v;
        memcpy(&v, &r->fov, 4);
        for (unsigned b = 0; b < 4; b++) {
            out[30 + b] = (unsigned char)(v >> (8 * b));
        }
    }
    for (unsigned b = 0; b < 8; b++) {
        out[34 + b] = (unsigned char)(r->target >> (8 * b));
    }
    out[42] = (unsigned char)r->count;
    for (unsigned i = 0; i < r->count; i++) {
        unsigned char *e = out + PSTK_HEAD + PSTK_EVENT * i;
        uint16_t head = (uint16_t)(r->events[i].kind << 14 | r->events[i].id);
        e[0] = (unsigned char)head;
        e[1] = (unsigned char)(head >> 8);
        for (unsigned b = 0; b < 4; b++) {
            e[2 + b] = (unsigned char)(r->events[i].value >> (8 * b));
        }
    }
    unsigned n = PSTK_HEAD + PSTK_EVENT * r->count;
    if (r->flags & PSTK_FLAG_PICK) { /* after the events: ID, point, vector, distance (little endian) */
        for (unsigned b = 0; b < 8; b++) {
            out[n + b] = (unsigned char)(r->pick >> (8 * b));
        }
        for (unsigned i = 0; i < 9; i++) {
            uint32_t v;
            const float *f = i < 4 ? &r->pick_point[i] : i < 8 ? &r->pick_vector[i - 4] : &r->pick_distance;
            memcpy(&v, f, 4);
            for (unsigned b = 0; b < 4; b++) {
                out[n + 8 + 4 * i + b] = (unsigned char)(v >> (8 * b));
            }
        }
        n += PSTK_PICK;
    }
    /* players/input/pilot_early.h: what the sender had replayed at the capture tick */
    if (r->has_ledger && n + 4u <= PSTK_BYTES_MAX) {
        out[42] |= 0x80u;
        for (unsigned b = 0; b < 4; b++) {
            out[n + b] = (unsigned char)(r->ledger >> (8 * b));
        }
        n += 4u;
    }
    return n;
}
static int pstk_decode(const unsigned char *in, unsigned length, pstk_record *r) {
    if (length < PSTK_HEAD || in[0] != PSTK_VERSION || (in[1] & ~PSTK_FLAGS_KNOWN)) {
        return 0;
    }
    const unsigned ledger = pilot_early && (in[42] & 0x80u) ? 4u : 0u,
                   events = ledger ? in[42] & 0x7fu : in[42]; /* the top bit only with pilot_early */
    if (events > PSTK_EVENTS_MAX) {
        return 0;
    }
    if (length != PSTK_HEAD + PSTK_EVENT * events + ((in[1] & PSTK_FLAG_PICK) ? PSTK_PICK : 0u) + ledger ||
        ((in[1] & PSTK_FLAG_PICK) && events > PSTK_PICK_EVENTS_MAX)) {
        return 0;
    }
    memset(r, 0, sizeof(*r));
    r->flags = in[1];
    r->capture16 = (uint16_t)(in[2] | in[3] << 8);
    r->count = events;
    r->steer = in[28] & ((1u << PSTK_FLY_SHIFT) - 1u);
    r->fly = in[28] >> PSTK_FLY_SHIFT;
    r->view = in[29];
    if (ledger) {
        r->has_ledger = 1;
        for (unsigned b = 0; b < 4; b++) {
            r->ledger |= (uint32_t)in[length - 4u + b] << (8 * b);
        }
    }
    {
        uint32_t v = 0;
        for (unsigned b = 0; b < 4; b++) {
            v |= (uint32_t)in[30 + b] << (8 * b);
        }
        memcpy(&r->fov, &v, 4);
    }
    for (unsigned b = 0; b < 8; b++) {
        r->target |= (uint64_t)in[34 + b] << (8 * b);
    }
    if (r->flags & PSTK_FLAG_VIEW) {
        if (r->view > 3 || !isfinite(r->fov)) {
            return 0;
        }
    } else if (r->view || r->target) {
        return 0;
    } else {
        uint32_t v;
        memcpy(&v, &r->fov, 4);
        if (v) {
            return 0;
        }
    }
    for (unsigned i = 0; i < 3; i++) {
        uint32_t v = 0;
        for (unsigned b = 0; b < 4; b++) {
            v |= (uint32_t)in[4 + 4 * i + b] << (8 * b);
        }
        memcpy(&r->cursor[i], &v, 4);
        if (!isfinite(r->cursor[i]) || (!(r->flags & PSTK_FLAG_CURSOR) && v)) {
            return 0;
        }
        v = 0;
        for (unsigned b = 0; b < 4; b++) {
            v |= (uint32_t)in[16 + 4 * i + b] << (8 * b);
        }
        memcpy(&r->aim[i], &v, 4);
        if (!isfinite(r->aim[i]) || (!(r->flags & PSTK_FLAG_AIM) && v)) {
            return 0;
        }
    }
    if (r->steer > (1u | PAIM_STEER_MANUAL | PAIM_STEER_ASSIST) || (r->fly & ~PSTK_FLY_KNOWN) ||
        (!(r->flags & PSTK_FLAG_AIM) && r->steer)) {
        return 0;
    }
    for (unsigned i = 0; i < r->count; i++) {
        const unsigned char *e = in + PSTK_HEAD + PSTK_EVENT * i;
        uint16_t head = (uint16_t)(e[0] | e[1] << 8);
        uint32_t v = 0;
        for (unsigned b = 0; b < 4; b++) {
            v |= (uint32_t)e[2 + b] << (8 * b);
        }
        pstk_event *x = &r->events[i];
        x->kind = (unsigned char)(head >> 14);
        x->id = (uint16_t)(head & 0x3fff);
        x->value = v;
        if (x->id >= 512) {
            return 0;
        }
        if (x->kind == PSTK_ACTION && v && (x->id != PFOOT_GET_UP || (v & 0xffu) != PFOOT_SEAT_CLICK) &&
            (x->id != PSTK_ACTION_SETA || v > PSTK_SETA_REASONS)) {
            return 0;
        }
        if ((x->kind == PSTK_STATE || x->kind == PSTK_SPACE) &&
            v > (x->kind == PSTK_SPACE && x->id == 8 ? 1u | PSTK_SPACE_HELD : 1u)) {
            return 0;
        }
        if (x->kind == PSTK_SPACE && x->id != 8 && !(pfoot_armed && x->id == PFOOT_CONTEXT)) {
            return 0;
        }
        if (x->kind == PSTK_RANGE) {
            float f;
            memcpy(&f, &v, 4);
            if (!isfinite(f)) {
                return 0;
            }
        }
        if (x->kind != PSTK_SPACE && pstk_verdict(x->kind, x->id) != PSTK_REPLAY) {
            return 0;
        }
    }
    /* only with the primary trigger; a component, finite numbers, a distance X4 calls a pick (>= 0) */
    if (r->flags & PSTK_FLAG_PICK) {
        const unsigned char *at = in + PSTK_HEAD + PSTK_EVENT * r->count;
        if (!(r->flags & PSTK_FLAG_FIRE)) {
            return 0;
        }
        for (unsigned b = 0; b < 8; b++) {
            r->pick |= (uint64_t)at[b] << (8 * b);
        }
        for (unsigned i = 0; i < 9; i++) {
            uint32_t v = 0;
            for (unsigned b = 0; b < 4; b++) {
                v |= (uint32_t)at[8 + 4 * i + b] << (8 * b);
            }
            float *f = i < 4 ? &r->pick_point[i] : i < 8 ? &r->pick_vector[i - 4] : &r->pick_distance;
            memcpy(f, &v, 4);
            if (!isfinite(*f)) {
                return 0;
            }
        }
        if (!r->pick || !(r->pick_distance >= 0.0f)) {
            return 0;
        }
    }
    return 1;
}
/* FNV-1a 64 of n bytes, starting from h. */
static uint64_t pstk_fnv(const unsigned char *b, size_t n, uint64_t h) {
    for (size_t i = 0; i < n; i++) {
        h ^= b[i];
        h *= 0x100000001b3ULL;
    }
    return h;
}
