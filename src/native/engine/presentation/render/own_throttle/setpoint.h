/* Own throttle, part: the setpoint. The bank, the records, and X4's throttle rules run through them. */

/* ---- The bank ---- */

static int othr_bank_get(unsigned slot, othr_bank *b) {
    memset(b, 0, sizeof(*b));
    return opred_bank_read(slot, OTHR_SETPOINT, &b->s, 4) &&
           opred_bank_read(slot, OTHR_DESIRED, &b->desired, 4) &&
           opred_bank_read(slot, OTHR_SMOOTHED, &b->smoothed, 4) &&
           opred_bank_read(slot, OTHR_MIN, &b->lo, 4) && opred_bank_read(slot, OTHR_MAX, &b->hi, 4) &&
           opred_bank_read(slot, OTHR_STEP_LAST, &b->step, 4) &&
           opred_bank_read(slot, OTHR_HOLD_UNTIL, &b->hold_until, 8) &&
           opred_bank_read(slot, OTHR_RAMP_BASE, &b->m, 4) &&
           opred_bank_read(slot, OTHR_LINEAR_Z, &b->linear_z, 4) &&
           opred_bank_read(slot, OTHR_RATE_UP, &b->up, 4) &&
           opred_bank_read(slot, OTHR_RATE_DOWN, &b->down, 4) &&
           opred_bank_read(slot, OTHR_AUTOPILOT, &b->autopilot, 8) &&
           opred_bank_read(slot, OTHR_FLIGHT, &b->flight, 1) &&
           opred_bank_read(slot, OTHR_MATCH, &b->match, 1) &&
           opred_bank_read(slot, OTHR_FULL_STOP, b->stop, 2) &&
           opred_bank_read(slot, OTHR_HIGHWAY, &b->highway, 1) && isfinite(b->s) && isfinite(b->desired) &&
           isfinite(b->smoothed) && isfinite(b->lo) && isfinite(b->hi) && b->lo <= b->hi &&
           isfinite(b->step) && isfinite(b->m) && isfinite(b->up) && isfinite(b->down);
}
/* Why the setpoint does not drive the targeted speed and the throttle now (OTHR_ABSTAINS: it does). */
static unsigned othr_abstain(const othr_bank *b) {
    if (!b->flight) {
        return OTHR_ABSTAIN_FLIGHT;
    }
    if (b->autopilot) {
        return OTHR_ABSTAIN_AUTOPILOT;
    }
    if (b->match) {
        return OTHR_ABSTAIN_MATCH;
    }
    if (b->highway) {
        return OTHR_ABSTAIN_HIGHWAY;
    }
    /* vfunc33 without flight assist: the strafe's z (0x2f4b790) is the desired throttle. Otherwise desired is
     * the setpoint, or one key step behind it (vfunc33 before d95180's key step). */
    if (fabs((double)b->linear_z) >= OTHR_ZERO && fabs((double)b->desired - (double)b->linear_z) < 1e-6 &&
        fabs((double)b->desired - (double)b->s) >= OTHR_ZERO) {
        return OTHR_ABSTAIN_ASSIST;
    }
    return OTHR_ABSTAINS;
}

/* ---- Records ---- */

static int othr_state_index(unsigned id) {
    return opred_index(pstk_replay_states, OPRED_STATES, id);
}
static int othr_held_state(const opred_held *h, unsigned id) {
    int i = othr_state_index(id);
    return i >= 0 && h->state[i];
}
/* The held controls after the records applied up to tick (a copy: the stored fold stays at its own tick). */
static void othr_held_at(unsigned slot, uint64_t tick, opred_held *out) {
    opred_held h = othr_held;
    uint64_t from = othr_held_tick;
    if (!from || tick < from || tick - from > PSTK_RING / 2) {
        memset(&h, 0, sizeof(h));
        from = tick ? tick - 1 : 0;
    }
    for (uint64_t t = from + 1; t <= tick; t++) {
        pstk_record r;
        if (opred_record_applied(slot, t, &r)) {
            opred_fold(&h, &r, NULL, NULL);
        }
    }
    *out = h;
}
/* The record that applies at t (> now) for the own slot; for the newest tick, the one this frame's dispatch
 * is building when the capture has not run yet (slot 6 before the probe's frame). */
static int othr_record_pending(unsigned slot, uint64_t t, uint64_t now, pstk_record *r) {
    if (opred_record_pending(slot, 1, t, r)) {
        return 1;
    }
    if (t == now + pilot_delay && stats.issued == now && pstk_capturing && pstk_capture_slot == slot &&
        pstk_build.count) {
        *r = pstk_build;
        return 1;
    }
    return 0;
}
static int othr_record(unsigned slot, uint64_t t, uint64_t now, pstk_record *r) {
    return t <= now ? opred_record_applied(slot, t, r) : othr_record_pending(slot, t, now, r);
}

/* ---- The setpoint: X4's rules with the fitted step sizes ---- */

/* 0xd88fe0 for one step: the hold at zero (while the direction stays), the crossing, the clamp. */
static void othr_ramp(othr_run *r, double delta, int hold_zero) {
    const int dir = othr_sign(delta), last = othr_sign(r->step);
    if (dir != last) {
        r->hold = 0.0;
    } else if (r->hold > 1e-9) {
        r->step = delta;
        return;
    }
    double s = r->s;
    if (hold_zero && fabs(s) >= OTHR_ZERO && othr_sign(s) != othr_sign(s + delta)) {
        s = 0.0;
        r->hold = OTHR_ZERO_HOLD;
    } else {
        s += delta;
    }
    s = othr_clamp(s, r->lo, r->hi);
    if (fabs(s) < OTHR_ZERO) {
        s = othr_clamp(0.0, r->lo, r->hi);
    }
    r->s = s;
    r->step = delta;
}
/* The events of one record in order (the handlers in path_release). */
static void othr_events(othr_run *r, const pstk_record *rec) {
    double x[OTHR_DIM];
    for (unsigned i = 0; rec && i < rec->count; i++) {
        const pstk_event *e = &rec->events[i];
        float f;
        memcpy(&f, &e->value, 4);
        if (e->kind == PSTK_ACTION && e->id == OTHR_ID_STOP) {
            r->s = othr_clamp(0.0, r->lo, r->hi);
            r->boost_on = 0;
        } else if (e->kind == PSTK_STATE) {
            const unsigned char on = e->value != 0;
            if (e->id == OTHR_ID_ACCELERATE || e->id == OTHR_ID_DECELERATE) {
                if (on) {
                    r->m = r->s; /* 0xd872e5: the ramp base at the press */
                } else {
                    r->hold = 0.0; /* 0xd8732d: the release ends a hold (the throttle axis at rest) */
                }
                if (e->id == OTHR_ID_ACCELERATE) {
                    r->acc = on;
                } else {
                    r->dec = on;
                }
            } else if (e->id == OTHR_ID_FULL_FORWARD) {
                if (on && !r->full_forward) {
                    r->s = othr_clamp(1.0, r->lo, r->hi);
                    r->full_forward = 1;
                } else if (!on && r->full_forward) {
                    r->s = othr_clamp(0.0, r->lo, r->hi);
                    r->full_forward = 0;
                }
            } else if (e->id == OTHR_ID_BOOST) {
                const unsigned char want = r->toggle ? (on ? !r->boost_on : r->boost_on) : on;
                if (want && !r->boost_on) {
                    r->s = othr_clamp(1.0, r->lo, r->hi); /* 0xd878f7 */
                }
                r->boost_on = want;
            } else if (e->id == OTHR_ID_FULL_REVERSE || e->id == OTHR_ID_INVERT || e->id == OTHR_ID_MATCH) {
                ++r->partial;
            }
        } else if (e->kind == PSTK_RANGE && e->id == OTHR_ID_WHEEL && isfinite(f) && fabs(f) >= OTHR_ZERO) {
            if (othr_fit_ready(&othr_fits[OTHR_FIT_WHEEL])) {
                othr_wheel_x(r->s, x);
                r->m = r->s;
                othr_ramp(r, (double)f * othr_fit_eval(&othr_fits[OTHR_FIT_WHEEL], x), 1);
            } else {
                ++r->partial;
            }
        } else if (e->kind == PSTK_RANGE && e->id == OTHR_ID_AXIS && isfinite(f)) {
            if (othr_fit_ready(&othr_fits[OTHR_FIT_AXIS])) {
                othr_axis_x(f, x);
                r->s = othr_clamp(othr_fit_eval(&othr_fits[OTHR_FIT_AXIS], x), r->lo, r->hi);
            } else {
                ++r->partial;
            }
        }
    }
}
/* The tick's key step (d95180 at 0xd954e7). */
static void othr_key(othr_run *r) {
    double x[OTHR_DIM];
    const int key = (int)r->acc - (int)r->dec;
    if (key) {
        const othr_fit *fit = &othr_fits[key > 0 ? OTHR_FIT_UP : OTHR_FIT_DOWN];
        if (othr_fit_ready(fit)) {
            othr_key_x(r->m, r->s, x);
            othr_ramp(r, (double)key * othr_fit_eval(fit, x), 1);
        } else {
            ++r->partial;
        }
    }
}
/* vfunc33's smoothing towards the desired throttle at the rates per second (0xd98251). */
static double othr_smoothed(double smoothed, double desired, double up, double down, double dt) {
    const double d = desired - smoothed;
    if (fabs(d) < OTHR_ZERO) {
        return desired;
    }
    return smoothed + (d > 0 ? (d < up * dt ? d : up * dt) : (d > -down * dt ? d : -down * dt));
}
/* One tick: the hold's clock, the handlers, vfunc33 (before the key step or after it), the key step. */
static void othr_tick(othr_run *r, const pstk_record *rec, double dt, int order_b) {
    if (r->hold > 0.0) {
        r->hold = r->hold > dt ? r->hold - dt : 0.0;
    }
    othr_events(r, rec);
    if (order_b) {
        r->desired = r->s;
        r->smoothed = othr_smoothed(r->smoothed, r->desired, r->up, r->down, dt);
        othr_key(r);
    } else {
        othr_key(r);
        r->desired = r->s;
        r->smoothed = othr_smoothed(r->smoothed, r->desired, r->up, r->down, dt);
    }
}
/* This PC's player's own "Boost Toggle" (pilot_stock/c_kept_flight.h; X4's option byte without own options). */
static int othr_toggle(void) {
    return pstk_fly_toggles();
}
static void othr_run_start(othr_run *r, const othr_bank *b, const opred_held *h, double now) {
    memset(r, 0, sizeof(*r));
    r->s = b->s;
    r->lo = b->lo;
    r->hi = b->hi;
    r->m = b->m;
    r->step = b->step;
    r->smoothed = b->smoothed;
    r->up = b->up;
    r->down = b->down;
    r->desired = b->desired;
    r->hold = now > 0 && b->hold_until > now ? b->hold_until - now : 0.0;
    r->acc = (unsigned char)othr_held_state(h, OTHR_ID_ACCELERATE);
    r->dec = (unsigned char)othr_held_state(h, OTHR_ID_DECELERATE);
    r->full_forward = (unsigned char)othr_held_state(h, OTHR_ID_FULL_FORWARD);
    r->boost_on = (unsigned char)othr_held_state(h, OTHR_ID_BOOST);
    r->toggle = (unsigned char)othr_toggle();
}
/* The setpoint at the end of T+n through the pending records (the targeted speed it makes), and the smoothed
 * throttle at T+1..T+n (path, n <= OTHR_PATH_MAX). OTHR_ABSTAINS when the setpoint drives the targeted speed
 * now, else the abstain cause (the path is then not made). */
static unsigned othr_predict(unsigned slot, uint64_t T, unsigned n, othr_bank *b, double *s_out, double *path,
                             unsigned *partial) {
    *partial = 0;
    if (!othr_bank_get(slot, b)) {
        return OTHR_ABSTAIN_READ;
    }
    *s_out = b->s;
    const unsigned why = othr_abstain(b);
    if (why != OTHR_ABSTAINS) {
        return why;
    }
    opred_held h;
    othr_held_at(slot, T, &h);
    othr_run r;
    othr_run_start(&r, b, &h, othr_now());
    const double dt = othr_tick_dt();
    const int order_b = othr_order_b();
    for (unsigned k = 0; k < n && k < OTHR_PATH_MAX; k++) {
        pstk_record rec;
        const int have = othr_record_pending(slot, T + 1 + k, T, &rec);
        othr_tick(&r, have ? &rec : NULL, dt, order_b);
        if (path) {
            path[k] = r.smoothed;
        }
    }
    *s_out = r.s;
    *partial =
            r.partial; /* the setpoint at the end of T+n: vfunc13's answer then, or (vfunc33 before the key step) a tick later */
    return OTHR_ABSTAINS;
}
