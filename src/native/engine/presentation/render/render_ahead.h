/* Render ahead: the ships around the own ship are drawn as far ahead as the own ship is drawn.
 * Own-ship prediction draws the own ship some steps ahead of the simulation, but the world stays behind.
 * In a fight a target was then drawn away from where the shots would meet it, so shots aimed at it missed.
 * Each moving ship of the camera's zone is drawn where its last step's motion takes it, by the same lead.
 * Turn on: native_gate_render_ahead (on in every session, then '/ahead on' in the chat; 'on' from the start).
 * Limits: not missiles, beams, hit effects or other zones' ships; display only, per client.
 * History: docs/native/history/render_ahead.md */

#ifndef X4MP_RUST_RENDER_AHEAD /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * Once a step per ship, after stage 3's sample: the pose now, moved on by h steps of the last step's body
 * rates in closed form; the jump between two steps' guesses is taken over about RAHEAD_TAU. Stage 3 draws its
 * frames from that pose. Shots are bent to the drawn ships (render_shots.h), and the HUD's boxes use the
 * drawn poses. */

/* Entry points (the Lua surface is presentation/render/lua/render_display_lua.h).
 *   rahead_arm(on)                gate.render_ahead: before tick 1
 *   rahead_on                     the same binding: the chat's '/ahead on|off', any time (UI thread)
 *   rahead_step()                 presentation/render/render_display.h: once a step, after stage 3's sample
 *   rahead_shown(place, s, out)   render_display.h: every drawn frame (stage 3's apply)
 *   rahead_at, rahead_lead_of, rahead_left, rahead_ships, rahead_count
 *                                 presentation/render/render_shots.h: shots bent to the drawn ships
 *   rahead_steps_of(object)       players/input/pilot_aim.h: the manual aim's correction
 *   rahead_hud_enter / _leave     through ophud_more_enter / _leave (presentation/ui/own_predict_hud.h)
 *   rahead_restore()              core/gate.c, at the stop
 *   rahead_status(out, capacity)  the ahead part of the RENDER_SHOTS row */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_render_ahead   true (default): off at the start, '/ahead on' in the chat | 'on': on from the
 *                              start. Needs native_gate_render_motion and own_predict = 'present'. */

#include "presentation/render/render_ahead/types.h"
#include "presentation/render/render_ahead/c_shared.h"

/* ---- Motion: an arc in closed form ---- */

static double rahead_dt(void) {
    return PREDICT_DT;
}
static void rahead_cross(const double a[3], const double b[3], double out[3]) {
    const double x = a[1] * b[2] - a[2] * b[1], y = a[2] * b[0] - a[0] * b[2], z = a[0] * b[1] - a[1] * b[0];
    out[0] = x;
    out[1] = y;
    out[2] = z;
}
/* From x, with dp a step (x's parent's axes) and w a step (its own turn), n steps on (n may be a fraction):
 * predict_advance's steps in one. end: its motion a step there. */
static void rahead_arc(const rdisp_xf *x, const double dp[3], const double w[3], double n, rdisp_xf *out,
                       double end[3]) {
    const double angle = rdisp_norm3(w);
    double m[3], k[3] = {0}, km[3] = {0}, A = n, B = 0, c = 1, s = 0, kk = 0;
    for (unsigned i = 0; i < 3; i++) {
        m[i] = predict_dot3(dp, x->r + 3 * i); /* the motion in its own axes */
    }
    if (angle > 1e-6) {
        const double half = 0.5 * angle, d = 2.0 * sin(half);
        for (unsigned i = 0; i < 3; i++) {
            k[i] = w[i] / angle;
        }
        kk = predict_dot3(k, m);
        rahead_cross(k, m, km);
        A = (sin((n + 0.5) * angle) - sin(half)) / d;
        B = (cos(half) - cos((n + 0.5) * angle)) / d;
        c = cos(n * angle);
        s = sin(n * angle);
    }
    double move[3], last[3];
    for (unsigned i = 0; i < 3; i++) {
        move[i] = k[i] * kk * n + (m[i] - k[i] * kk) * A + km[i] * B;
        last[i] = k[i] * kk + (m[i] - k[i] * kk) * c + km[i] * s;
    }
    double turn[3] = {n * w[0], n * w[1], n * w[2]}, e[9];
    predict_exp(turn, e);
    rdisp_xf o;
    predict_mul(e, x->r, o.r);
    for (unsigned i = 0; i < 3; i++) {
        o.t[i] = x->t[i] + move[0] * x->r[i] + move[1] * x->r[3 + i] + move[2] * x->r[6 + i];
        end[i] = last[0] * x->r[i] + last[1] * x->r[3 + i] + last[2] * x->r[6 + i];
    }
    *out = o;
}

/* ---- Which ships ---- */

/* The own ship's lead in steps, as it's drawn (0: not drawn ahead). */
static double rahead_h(void) {
    if (rahead_test_h) {
        return rahead_test_h();
    }
    if (!opred_armed || opred_mode != OPRED_PRESENT || stats.slot < 1 || stats.slot > PILOT_SLOTS) {
        return 0.0;
    }
    const opred_slot *p = &opred_slots[stats.slot - 1];
    return p->enabled && p->ready && isfinite(p->h_eff) && p->h_eff > 0 && p->h_eff <= OPRED_HORIZON_MAX
                   ? p->h_eff
                   : 0.0;
}
static int rahead_is_ship(unsigned char *object) {
    static const uint32_t ships[] = {0x2b84a98u, 0x2b7d738u, 0x2b7feb8u,
                                     0x2b82440u, 0x2b9bff8u, 0x2b99a88u}; /* a ship; XS S M L XL */
    const uint32_t vt = rradar_vt(object);
    for (unsigned i = 0; i < sizeof(ships) / sizeof(*ships); i++) {
        if (vt == ships[i]) {
            return 1;
        }
    }
    return 0;
}
static int rahead_left_alone(const unsigned char *object) {
    for (unsigned j = 0; j < pilot_slot_count && j < PILOT_SLOTS; j++) {
        if (pilot_slots[j].object == object) {
            return 1;
        }
    }
    for (unsigned j = 1; rdisp_cam.valid && j < rdisp_cam.count; j++) {
        if (rdisp_entry_key(rdisp_cam.bytes, j) == object) {
            return 1;
        }
    }
    return 0;
}

/* ---- Drawn poses ---- */

static void rahead_reset(void) {
    memset(rahead_ships, 0, sizeof(rahead_ships));
    rahead_count = 0;
}
/* The drawn pose at s steps from this one (stage 3's offset). */
static void rahead_pose(const rahead_ship *a, double s, rdisp_xf *out) {
    const double left = exp(-s * rahead_dt() / RAHEAD_TAU);
    double c[3], e[9];
    rdisp_xf d;
    rdisp_advance(&a->g, a->dp, a->w, s, &d);
    for (unsigned i = 0; i < 3; i++) {
        d.t[i] += left * a->cp[i];
        c[i] = left * a->cr[i];
    }
    predict_exp(c, e);
    predict_mul(e, d.r, d.r);
    *out = d;
}
static int rahead_shown(unsigned place, double s, rdisp_xf *out) {
    if (place < 1 || place > RAHEAD_SHIPS || !rahead_ships[place - 1].id ||
        rahead_ships[place - 1].tick != stats.issued) {
        return 0;
    }
    rahead_pose(&rahead_ships[place - 1], s, out);
    return 1;
}
/* How far that is from the simulated ship's place at s. */
static double rahead_left(double s) {
    return exp(-s * rahead_dt() / RAHEAD_TAU);
} /* of the surprise, at s */
static void rahead_lead_of(const rahead_ship *a, double s, double left, double lead[3]) {
    for (unsigned i = 0; i < 3; i++) {
        lead[i] = a->g.t[i] + s * a->dp[i] + left * a->cp[i] - (a->at[i] + s * a->step[i]);
    }
}
/* The ship at this place in the table, if it's still that one and of this step. */
static const rahead_ship *rahead_at(unsigned place, uint64_t id) {
    return place && place <= RAHEAD_SHIPS && rahead_ships[place - 1].id == id && id &&
                           rahead_ships[place - 1].tick == stats.issued && rahead_ships[place - 1].h > 0
                   ? &rahead_ships[place - 1]
                   : NULL;
}

/* ---- One ship, once a step ---- */

static void rahead_one(rahead_ship *a, const rdisp_item *it, double want) {
    rdisp_xf now, cont;
    double dp[3], w[3] = {0}, end[3];
    const int same = a->id == it->id && a->tick + 1 == stats.issued && a->parent == it->parent,
              had = a->id == it->id && a->tick + 1 == stats.issued;
    rdisp_xf_from(it->pose, &now);
    memset(dp, 0, sizeof(dp));
    if (it->moved) {
        memcpy(dp, it->dp, sizeof(dp));
        memcpy(w, it->w, sizeof(w));
    } else if (had && !same) { /* another zone: other axes, the same ship in the same motion */
        for (unsigned i = 0; i < 3; i++) {
            dp[i] = a->body[0] * now.r[i] + a->body[1] * now.r[3 + i] + a->body[2] * now.r[6 + i];
        }
        memcpy(w, a->w, sizeof(w));
        ++rahead_carried;
    }
    const double speed = rdisp_norm3(dp);
    if (want * speed > RAHEAD_LEAD) {
        want = RAHEAD_LEAD / speed;
    }
    rdisp_xf g;
    rahead_arc(&now, dp, w, want, &g, end);
    if (same) {
        double ignored[3], e[9], turn[3], keep = exp(-rahead_dt() / RAHEAD_TAU);
        rahead_arc(&a->g, a->dp, a->w, 1.0 + want - a->h, &cont, ignored);
        predict_mul_transposed(cont.r, g.r, e);
        predict_log(e, turn);
        for (unsigned i = 0; i < 3; i++) {
            a->cp[i] = keep * (a->cp[i] + cont.t[i] - g.t[i]);
            a->cr[i] = keep * (a->cr[i] + turn[i]);
        }
        const double p = rdisp_norm3(a->cp);
        if (p > rahead_jump_max) {
            rahead_jump_max = p;
        }
        if (!(p < RAHEAD_SNAP) || !(rdisp_norm3(a->cr) < RAHEAD_SNAP_ANGLE)) {
            memset(a->cp, 0, sizeof(a->cp));
            memset(a->cr, 0, sizeof(a->cr));
            ++rahead_snaps;
        }
    } else {
        memset(a->cp, 0, sizeof(a->cp));
        memset(a->cr, 0, sizeof(a->cr));
    }
    a->id = it->id;
    a->tick = stats.issued;
    a->object = it->object;
    a->parent = it->parent;
    a->h = want;
    a->g = g;
    memcpy(a->dp, end, sizeof(end));
    memcpy(a->w, w, sizeof(w));
    memcpy(a->at, now.t, sizeof(a->at));
    memcpy(a->step, dp, sizeof(dp));
    for (unsigned i = 0; i < 3; i++) {
        a->body[i] = predict_dot3(dp, now.r + 3 * i);
    }
    double lead[3];
    rahead_lead_of(a, 0, 1.0, lead);
    const double l = rdisp_norm3(lead);
    if (l > rahead_lead_max) {
        rahead_lead_max = l;
    }
}

/* ---- A measurement: what appears where a ship drawn ahead died ---- */

/* An explosion or a wreck is drawn where it is simulated, a lead behind where the ship was drawn. */
typedef struct {
    uint64_t tick;
    unsigned char *parent;
    double at[3];
} rahead_grave;
static rahead_grave rahead_graves[RAHEAD_GRAVES];
static struct {
    uint32_t vt;
    unsigned count;
    double away;
} rahead_kinds[RAHEAD_KINDS];
static uint64_t rahead_died;
static void rahead_mourn(const rdisp_item *it) {
    for (unsigned r = 0; r < RAHEAD_GRAVES; r++) {
        const rahead_grave *v = &rahead_graves[r];
        if (!v->tick || stats.issued > v->tick + 4u || v->parent != it->parent) {
            continue;
        }
        double d[3];
        for (unsigned k = 0; k < 3; k++) {
            d[k] = (double)it->pose[k] - v->at[k];
        }
        const double away = rdisp_norm3(d);
        if (!(away < 300.0)) {
            continue;
        }
        const uint32_t vt = rradar_vt(it->object);
        for (unsigned k = 0; k < RAHEAD_KINDS; k++) {
            if (!rahead_kinds[k].count || rahead_kinds[k].vt == vt) {
                rahead_kinds[k].vt = vt;
                ++rahead_kinds[k].count;
                rahead_kinds[k].away = away;
                break;
            }
        }
        return;
    }
}

/* ---- The table, once a step ---- */

/* Once a step, after stage 3's sample of it. items[].ahead: the place in the table (+1), carried from the
 * step before. */
static void rahead_step(void) {
    if (!rahead_armed) {
        return;
    }
    const double h = rahead_h();
    rahead_ramp += (rahead_on && h > 0 ? 1.0 : -1.0) / RAHEAD_RAMP;
    if (rahead_ramp > 1) {
        rahead_ramp = 1;
    }
    if (rahead_ramp <= 0) {
        rahead_ramp = 0;
        if (rahead_count) {
            rahead_reset();
            for (unsigned i = 0; i < rdisp_item_count[rdisp_gen]; i++) {
                rdisp_items[rdisp_gen][i].ahead = 0;
            }
        }
        return;
    }
    LARGE_INTEGER t0, t1;
    QueryPerformanceCounter(&t0);
    rdisp_item *items = rdisp_items[rdisp_gen];
    const unsigned n = rdisp_item_count[rdisp_gen];
    unsigned next = 0, count = 0;
    const unsigned char *ship =
            stats.slot >= 1 && stats.slot <= PILOT_SLOTS ? pilot_slots[stats.slot - 1].object : NULL;
    const int me = ship ? rdisp_lookup(rdisp_gen, ship) : -1;
    /* those of the step before that are not here any more free their places first */
    static unsigned char seen[RAHEAD_SHIPS];
    memset(seen, 0, sizeof(seen));
    for (unsigned i = 0; i < n; i++) {
        rdisp_item *it = &items[i];
        if (it->ahead && rahead_ships[it->ahead - 1].id != it->id) {
            it->ahead = 0;
        }
        if (it->ahead) {
            seen[it->ahead - 1] = 1;
        }
    }
    for (unsigned i = 0; i < RAHEAD_SHIPS; i++) {
        if (!seen[i] && rahead_ships[i].id) {
            if (rahead_ships[i].tick + 1u == stats.issued &&
                rshot_live(rahead_ships[i].id) != rahead_ships[i].object) { /* it died */
                rahead_grave *r = &rahead_graves[rahead_died++ % RAHEAD_GRAVES];
                r->tick = stats.issued;
                r->parent = rahead_ships[i].parent;
                memcpy(r->at, rahead_ships[i].at, sizeof(r->at));
            }
            rahead_ships[i].id = 0;
        }
    }
    for (unsigned i = 0; i < n; i++) {
        rdisp_item *it = &items[i];
        if (it->fresh && rahead_died) {
            rahead_mourn(it);
        }
        if (!it->ahead) {
            if (!it->moved || it->other || it->parent != rdisp_zone || rdisp_norm3(it->dp) < RAHEAD_REST) {
                continue;
            }
            if (!rahead_is_ship(it->object)) {
                it->other = 1;
                continue;
            } /* asked once */
        }
        if (rahead_left_alone(it->object)) {
            if (it->ahead) {
                rahead_ships[it->ahead - 1].id = 0;
                it->ahead = 0;
            }
            continue;
        }
        double fade = 1.0;
        if (me >= 0 && items[me].parent == it->parent) {
            double d[3];
            for (unsigned k = 0; k < 3; k++) {
                d[k] = (double)it->pose[k] - (double)items[me].pose[k];
            }
            const double away = rdisp_norm3(d);
            fade = away < RAHEAD_NEAR ? 1.0 : (RAHEAD_FAR - away) / (RAHEAD_FAR - RAHEAD_NEAR);
        }
        if (!(fade > 0)) {
            if (it->ahead) {
                rahead_ships[it->ahead - 1].id = 0;
                it->ahead = 0;
            }
            continue;
        }
        if (!it->ahead) {
            while (next < RAHEAD_SHIPS && rahead_ships[next].id) {
                ++next;
            }
            if (next >= RAHEAD_SHIPS) {
                ++rahead_full;
                continue;
            }
            it->ahead = (unsigned short)(next + 1u);
            rahead_ships[next].tick = 0;
        }
        rahead_one(&rahead_ships[it->ahead - 1], it, h * rahead_ramp * fade);
        ++count;
    }
    rahead_count = count;
    if (count > rahead_count_max) {
        rahead_count_max = count;
    }
    ++rahead_steps;
    rahead_drawn += count;
    QueryPerformanceCounter(&t1);
    const uint64_t us = rf_us(t1.QuadPart - t0.QuadPart);
    rahead_us_sum += us;
    if (us > rahead_us_max) {
        rahead_us_max = us;
    }
}
/* The lead in steps of a ship by its component (the manual aim's correction): 0 when it's not drawn ahead. */
static double rahead_steps_of(const void *object) {
    if (!rahead_armed || !(rahead_ramp > 0) || !object) {
        return 0.0;
    }
    for (unsigned i = 0; i < RAHEAD_SHIPS; i++) {
        if (rahead_ships[i].id && rahead_ships[i].object == object &&
            rahead_ships[i].tick + 1u >= stats.issued) {
            return rahead_ships[i].h;
        }
    }
    return 0.0;
}

/* ---- HUD poses in own_predict_hud's scope ---- */

/* X4's scripts place the lead marker (and the boxes hud_boxes.h does not) in slot 6 by the simulated poses.
 * In own_predict_hud's scope the ships have their drawn ones: the own player's target first, then the others,
 * RAHEAD_HUD at most; a ship whose ID is no longer live is left alone. */
static __declspec(align(64)) unsigned char rahead_blocks[RAHEAD_HUD][RDISP_BLOCK_BYTES];
static struct {
    unsigned char *slot, *engine;
} rahead_hud[RAHEAD_HUD];
static unsigned rahead_hud_count;
static uint64_t rahead_huds;
static void rahead_hud_one(const rahead_ship *a, unsigned bank, double offset) {
    unsigned char *parent = NULL, *block = NULL, *mine = rahead_blocks[rahead_hud_count % RAHEAD_HUD];
    float pose[16];
    rdisp_xf d;
    if (rahead_hud_count >= RAHEAD_HUD || !a->id || a->tick + 1u < stats.issued ||
        rshot_live(a->id) != a->object) {
        return;
    }
    unsigned char *vc = rdisp_vc(a->object, bank);
    if (!sample_read(vc, &parent, 8) || parent != a->parent || !sample_read(vc + RDISP_VC_BLOCK, &block, 8) ||
        !block || ((uintptr_t)block & 15) || !sample_read(block, mine, RDISP_BLOCK_BYTES)) {
        return;
    }
    memcpy(pose, mine, 64);
    if (!rdisp_finite(pose)) {
        return;
    }
    rahead_pose(a, (double)(stats.issued - a->tick) + offset, &d);
    rdisp_xf_to(&d, pose);
    for (unsigned i = 0; i < 4; i++) {
        memcpy(mine + 16 * i, pose + 4 * i, 12);
    }
    if (!x4ppath_place_put(vc + RDISP_VC_BLOCK, block, mine)) {
        return;
    }
    rahead_hud[rahead_hud_count].slot = vc + RDISP_VC_BLOCK;
    rahead_hud[rahead_hud_count].engine = block;
    ++rahead_hud_count;
    ++rahead_huds;
}
static void rahead_hud_enter(void) {
    unsigned bank = 2, first = RAHEAD_SHIPS;
    rahead_hud_count = 0;
    if (!rahead_armed || !rahead_count || !stats.slot || !sample_read(X4P(RDISP_VIEW_INDEX), &bank, 4) ||
        bank > 1) {
        return;
    }
    const unsigned char *target = paim_slot_target(stats.slot);
    const double offset = opred_hud_offset();
    for (unsigned i = 0; target && i < RAHEAD_SHIPS && first == RAHEAD_SHIPS; i++) {
        if (rahead_ships[i].id && rahead_ships[i].object == target) {
            first = i;
        }
    }
    if (first < RAHEAD_SHIPS) {
        rahead_hud_one(&rahead_ships[first], bank, offset);
    }
    for (unsigned i = 0; i < RAHEAD_SHIPS && rahead_hud_count < RAHEAD_HUD; i++) {
        if (i != first && rahead_ships[i].id) {
            rahead_hud_one(&rahead_ships[i], bank, offset);
        }
    }
}
static void rahead_hud_leave(void) {
    while (rahead_hud_count) {
        const unsigned i = --rahead_hud_count;
        __try {
            x4ppath_place_take(rahead_hud[i].slot, rahead_blocks[i], rahead_hud[i].engine);
        } /* another pointer there: X4's, it stands */
        __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                   : EXCEPTION_CONTINUE_SEARCH) {
        }
    }
}

/* ---- Arming and status ---- */

static int rahead_arm(int on) {
    if (on != 0 && on != 1) {
        return 0;
    }
    if (rahead_armed) {
        return 1; /* again after a loading-UI reload: the player's switch stays */
    }
    if (stats.issued || !rdisp_motion_mode || !opred_armed) {
        return 0;
    }
    rahead_reset();
    rahead_ramp = 0;
    rahead_on = on;
    rahead_armed = 1;
    ophud_more_enter = rahead_hud_enter;
    ophud_more_leave = rahead_hud_leave;
    return 1;
}
static void rahead_restore(void) {
    rahead_armed = 0;
    rahead_on = 0;
    if (ophud_more_enter == rahead_hud_enter) {
        ophud_more_enter = NULL;
        ophud_more_leave = NULL;
    }
}
static int rahead_status(char *out, size_t capacity) {
    status_row row = status_continue(out, capacity);
    status_word(&row, "ahead:");
    status_int(&row, "armed", rahead_armed);
    status_int(&row, "on", rahead_on);
    status_fixed(&row, "ramp", rahead_ramp, 2);
    status_fixed(&row, "h", rahead_h(), 1);
    status_u64(&row, "huds", rahead_huds);
    status_key(&row, "ships");
    status_append_uint(&row, rahead_count);
    status_append_text(&row, "/");
    status_append_uint(&row, rahead_count_max);
    status_u64(&row, "steps", rahead_steps);
    status_u64(&row, "drawn", rahead_drawn);
    status_u64(&row, "snaps", rahead_snaps);
    status_u64(&row, "full", rahead_full);
    status_u64(&row, "carried", rahead_carried);
    status_fixed(&row, "lead_max", rahead_lead_max, 0);
    status_fixed(&row, "jump_max", rahead_jump_max, 1);
    status_key(&row, "us");
    status_append_fixed(&row, rahead_steps ? (double)rahead_us_sum / (double)rahead_steps : 0.0, 1);
    status_append_text(&row, "/");
    status_append_u64(&row, rahead_us_max);
    status_u64(&row, "died", rahead_died);
    status_key(&row, "kinds");
    for (unsigned k = 0; k < RAHEAD_KINDS && rahead_kinds[k].count && status_fits(&row); k++) {
        status_append_hex(&row, rahead_kinds[k].vt);
        status_append_text(&row, ":");
        status_append_uint(&row, rahead_kinds[k].count);
        status_append_text(&row, ":");
        status_append_fixed(&row, rahead_kinds[k].away, 0);
        status_append_text(&row, ",");
    }
    return status_end(&row);
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "presentation/render/render_ahead/rust_check.h"
#endif
#else
#include "presentation/render/render_ahead/rust.h"
#endif
