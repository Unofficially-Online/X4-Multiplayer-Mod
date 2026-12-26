/* Pilot stock, part: the replay of every slot's record of a tick, on every client. */

/* ---- The tick's records ---- */

/* A step without a record (pilot_held, the delay that follows the step rate): the slot's last one without its
 * events. The last records are the same on every client (a joiner's never: protocol 5 has none). */
static pstk_record pstk_last_record[PILOT_SLOTS];
static void pstk_hold_record(unsigned slot, pstk_record *r) {
    *r = pstk_last_record[slot - 1];
    r->count = 0;
    r->has_ledger = 0;
    r->flags &= (unsigned char)~PSTK_FLAG_HITCH;
}
/* The SETA key's events with a value are no key: the player's own PC says that X4 ends its SETA. Noted here, for
 * a dead slot too, and taken out: no handler sees them. */
static void pstk_seta_told(unsigned slot, pstk_record *r) {
    unsigned kept = 0;
    for (unsigned i = 0; i < r->count; i++) {
        const pstk_event x = r->events[i];
        if (x.kind == PSTK_ACTION && x.id == PSTK_ACTION_SETA && x.value) {
            seta_told(slot, (int)x.value);
        } else {
            r->events[kept++] = x;
        }
    }
    r->count = kept;
}
/* Replay of this tick's record (every client, path_release, before the pass). */
static int pstk_frame(uint64_t tick, const char **why) {
    pstk_frame_tick = tick;
    pstk_frame_events = 0;
    pstk_frame_hash = 0;
    pstk_settings_hold(pnat_base);
    if (!(pstk_settings = pstk_settings_using(pnat_base))) {
        *why = "stock_settings";
        return 0;
    }
    if (tick < pstk_first_apply || tick > pilot_stop) {
        seta_end_votes();
        return 1;
    }
    pstk_staged *e = &pstk_ring[0][tick % PSTK_RING];
    pstk_record r;
    double now = 0;
    /* Slot 1 dropped (protocol 5): no record from c+delay. The canonical update replays nothing (no view, no
     * trigger), its hash is 0, the slots 2..N below go on. */
    const int silent1 =
            (pstk_slot_mask & 1u) && tick >= pilot_delay && pilot_slot_dropped(1, tick - pilot_delay);
    unsigned char *map = pnat_input ? pnat_input + 0x63e0 : NULL;
    if (silent1) {
        if (e->present && e->tick == tick) {
            *why = "stock_absent_record";
            return 0;
        }
        if (!map) {
            *why = "stock_time";
            return 0;
        }
        /* its keys released and the stop action, once */
        if (pstk_release_due(1, tick) && !pilot_slots[0].dead) {
            pstk_record q;
            pstk_release_record(1, &q);
            for (unsigned i = 0; i < q.count; i++) {
                if (!pstk_replay_handlers_ok(map, &q.events[i])) {
                    *why = "stock_foreign_handler";
                    return 0;
                }
            }
            for (unsigned i = 0; i < q.count; i++) {
                pstk_replay_walk(map + 0x40 * q.events[i].kind, q.events[i].kind, q.events[i].id,
                                 q.events[i].value);
            }
            pstk_frame_events = q.count;
        }
        pstk_fly_replay(1, NULL);
        pview_replay(1, tick, 0, 0, 0.0f, 0);
        pstk_fire_tick[0] = tick;
        pstk_fire_on[0] = 0;
        pstk_fire2_on[0] = 0;
        pstk_pick_replay(1, tick, NULL);
        InterlockedIncrement64(&pilot_drop_skips);
        if (pfoot_armed) {
            pfoot_frame();
        }
        pstk_frame_hash = 0;
    } else if (!pilot_held && (!e->present || e->tick != tick)) {
        *why = "stock_missing";
        return 0;
    }
    if (!silent1) {
        if (pilot_held) {
            pstk_hold_record(1, &r);
        } else if (!pstk_decode(e->bytes, e->length, &r) || r.capture16 != (uint16_t)(tick - pilot_delay)) {
            *why = "stock_delay_mismatch";
            return 0;
        } else {
            pstk_last_record[0] = r;
            pstk_seta_told(1, &r);
        }
        if (!pnat_input || !pnat_fn.time(&now)) {
            *why = "stock_time";
            return 0;
        }
        pstk_fly_replay(1, &r);
        /* consumed and ignored: its hash stays in the declared state, cursor and aim stay neutral */
        if (pilot_slots[0].dead) {
            pview_replay(1, tick, 0, 0, 0.0f, 0);
            pstk_fire_tick[0] = tick;
            pstk_fire_on[0] = 0;
            pstk_fire2_on[0] = 0;
        } else {
            for (unsigned i = 0; i < r.count; i++) { /* every handler is a stock one before any runs */
                pstk_event *x = &r.events[i];
                if (x->kind == PSTK_SPACE) {
                    continue;
                }
                if (!pstk_replay_handlers_ok(map, x)) {
                    *why = "stock_foreign_handler";
                    return 0;
                }
            }
            for (unsigned i = 0; i < r.count; i++) {
                pstk_event *x = &r.events[i];
                if (x->kind == PSTK_SPACE && x->id == PFOOT_CONTEXT) {
                    pfoot_context_replay((unsigned char)x->value, tick);
                } else if (x->kind == PSTK_SPACE) {
                    pstk_space_replay((unsigned char)x->value, now);
                } else {
                    LONG volatile *talk = NULL;
                    const LONG state = x->kind == PSTK_ACTION && (x->id == PFOOT_GET_UP || x->id == 0xd3u)
                                               ? cvo_talk_aside(&talk)
                                               : 0;
                    pstk_replay_walk(map + 0x40 * x->kind, x->kind, x->id, x->value);
                    cvo_talk_back(talk, state);
                    pstk_hold(1, x);
                    if (pdeath_armed) {
                        pdeath_note(x);
                    }
                    pfoot_note_replay(x->kind, x->id, tick);
                }
            }
            InterlockedExchangeAdd64(&pstk_replayed, (LONG64)r.count);
            if (r.flags & PSTK_FLAG_CURSOR) {
                memcpy(pstk_cursor_replay, r.cursor, sizeof(pstk_cursor_replay));
            } else {
                memset(pstk_cursor_replay, 0, sizeof(pstk_cursor_replay));
            }
            pstk_aim_valid_replay = (r.flags & PSTK_FLAG_AIM) != 0;
            memcpy(pstk_aim_replay, r.aim, sizeof(pstk_aim_replay));
            pstk_aim_steer_replay = r.steer;
            pstk_aim_tick = tick;
            pview_replay(1, tick, (r.flags & PSTK_FLAG_VIEW) != 0, r.view, r.fov, r.target);
            pstk_fire_tick[0] = tick;
            pstk_fire_on[0] = (r.flags & PSTK_FLAG_FIRE) != 0;
            pstk_fire2_on[0] = (r.flags & PSTK_FLAG_FIRE2) != 0;
            pstk_pick_replay(1, tick, &r);
            pstk_cursor_tick = tick;
            pstk_frame_events = r.count;
        }
        if (pfoot_armed) {
            pfoot_frame();
        }
        pstk_frame_hash = pilot_held ? 0 : pstk_fnv(e->bytes, e->length, PSTK_DOMAIN);
        if (!pilot_held) {
            e->present = 0;
            InterlockedIncrement64(&pstk_records);
        }
    }
    /* Slots 2..N: staged here, replayed in their scopes after the canonical update (pilot_slots). */
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (!(pstk_slot_mask >> (k - 1) & 1u)) {
            continue;
        }
        pstk_staged *s = &pstk_ring[k - 1][tick % PSTK_RING];
        pstk_slot_frame *f = &pstk_slot_frames[k - 1];
        pstk_record q;
        /* Absent (hot join): no record before H+delay; dropped (protocol 5): none from c+delay. Neutral: no
         * events, no view, no trigger; its frame keeps its last tick, so the receipt says S<k>:0:0. */
        if (pilot_slot_silent(k, tick, pilot_delay)) {
            if (s->present && s->tick == tick) {
                *why = "stock_absent_record";
                return 0;
            }
            /* its keys released and the stop action, once */
            if (pstk_release_due(k, tick) && !pilot_slots[k - 1].dead) {
                pstk_release_record(k, &f->r);
                for (unsigned i = 0; i < f->r.count; i++) {
                    if (!pstk_replay_handlers_ok(map, &f->r.events[i])) {
                        *why = "stock_foreign_handler";
                        return 0;
                    }
                }
                f->tick = tick;
                f->hash = 0;
            }
            pstk_fly_replay(k, NULL);
            pview_replay(k, tick, 0, 0, 0.0f, 0);
            pstk_fire_tick[k - 1] = tick;
            pstk_fire_on[k - 1] = 0;
            pstk_fire2_on[k - 1] = 0;
            pstk_pick_replay(k, tick, NULL);
            InterlockedIncrement64(tick >= pilot_delay && pilot_slot_dropped(k, tick - pilot_delay)
                                           ? &pilot_drop_skips
                                           : &pilot_absent_skips);
            continue;
        }
        if (pilot_held) {
            pstk_hold_record(k, &q);
        } else {
            if (!s->present || s->tick != tick) {
                *why = "stock_missing_slot";
                return 0;
            }
            if (!pstk_decode(s->bytes, s->length, &q) || q.capture16 != (uint16_t)(tick - pilot_delay) ||
                !pstk_slot_record_ok(&q, k)) {
                *why = "stock_delay_mismatch";
                return 0;
            }
            pstk_last_record[k - 1] = q;
            pstk_seta_told(k, &q);
        }
        for (unsigned i = 0; i < q.count; i++) {
            pstk_event *x = &q.events[i];
            if (x->kind == PSTK_SPACE) {
                continue;
            }
            if (!pstk_replay_handlers_ok(map, x)) {
                *why = "stock_foreign_handler";
                return 0;
            }
        }
        pstk_fly_replay(k, &q);
        f->tick = tick;
        f->r = q;
        f->hash = pilot_held ? 0 : pstk_fnv(s->bytes, s->length, PSTK_DOMAIN + k);
        if (!pilot_held) {
            s->present = 0;
        }
        /* A dead slot's record is consumed the same way: pslot_replay skips it (not seated). */
        int dead = pilot_slots[k - 1].dead != 0;
        pview_replay(k, tick, !dead && (q.flags & PSTK_FLAG_VIEW) != 0, q.view, q.fov, q.target);
        pstk_fire_tick[k - 1] = tick;
        pstk_fire_on[k - 1] = !dead && (q.flags & PSTK_FLAG_FIRE) != 0;
        pstk_fire2_on[k - 1] = !dead && (q.flags & PSTK_FLAG_FIRE2) != 0;
        pstk_pick_replay(k, tick, dead ? NULL : &q);
        InterlockedIncrement64(&pstk_records);
    }
    seta_end_votes(); /* sector loading on: here, as every PC passes here every step */
    return 1;
}

/* ---- Slot k's record in its scope ---- */

/* Slot k's record of this tick, replayed inside its scope (X4's player is the slot's player, the bank the
 * slot's): SPACE edges through the simulation half of X4's edge, every other event through X4's handlers. */
static int pstk_slot_replay(unsigned k, double now) {
    pstk_slot_frame *f = &pstk_slot_frames[k - 1];
    if (k < 2 || k > PILOT_SLOTS || f->tick != stats.issued || !pnat_input) {
        return 0;
    }
    unsigned char *map = pnat_input + 0x63e0;
    for (unsigned i = 0; i < f->r.count; i++) {
        pstk_event *x = &f->r.events[i];
        if (x->kind == PSTK_SPACE) {
            pstk_space_replay_slot(k, (unsigned char)x->value, now);
        } else if (x->kind == PSTK_ACTION && pvehk_home_key(k, x->id)) {
            /* pilot_death's: GET_UP in its suit (void), a walking slot's dock key */
        } else if (x->kind == PSTK_ACTION && x->id == PFOOT_GET_UP && (pfslot_armed || x->value)) {
            /* never X4's get-up handler for slot k's player */
            if (!pfslot_get_up(k, now, x->value)) {
                return 0; /* the key, or (PFOOT_SEAT_CLICK) its click on its own seat */
            }
        } else {
            pstk_replay_walk(map + 0x40 * x->kind, x->kind, x->id, x->value);
            pstk_hold(k, x);
        }
    }
    pstk_menu_hold_turned(k, &f->r, now);
    InterlockedExchangeAdd64(&pstk_replayed, (LONG64)f->r.count);
    return 1;
}
