/* Pilot foot slots, part: the status part. */

/* ---- Status ---- */

static int pchair_status(char *out, size_t capacity) {
    long long posted = 0, untagged = 0, skipped = 0;
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        posted += pchairs[k].posted;
        untagged += pchairs[k].untagged;
        skipped += pchairs[k].skipped;
    }
    status_row row = status_continue(out, capacity);
    status_key(&row, "chair");
    status_append_text(&row, pchair_stage);
    status_append_text(&row, "/");
    status_append_i64(&row, posted);
    status_append_text(&row, "/");
    status_append_i64(&row, untagged);
    status_append_text(&row, "/");
    status_append_i64(&row, skipped);
    status_append_text(&row, "/");
    status_append_hex64(&row, pchair_digest);
    status_text(&row, "chair_why", pchair_why);
    for (unsigned k = 2; status_fits(&row) && k <= PILOT_SLOTS; k++) {
        const pchair_slot *c = &pchairs[k];
        if (!(pslot_mask >> (k - 1) & 1u)) {
            continue;
        }
        /* seats and sit-downs that posted, found no tagged record, were held; instant posts; the last
         * config */
        status_key_indexed(&row, "chair", k);
        status_append_i64(&row, c->posted);
        status_append_text(&row, "/");
        status_append_i64(&row, c->untagged);
        status_append_text(&row, "/");
        status_append_i64(&row, c->skipped);
        status_append_text(&row, "/");
        status_append_i64(&row, c->instant);
        status_append_text(&row, "/");
        status_append_hex(&row, c->config);
    }
    return status_end(&row);
}
/* The docked seats' part: the mask, the takes after an undocking, the sit-downs and get-ups at a dock, then
 * the posts and, per docked seat, its ship's controller (vtable RVA), X4's own answer about its dock and the
 * one-time check. */
static void pfslot_status_docks(status_row *row) {
    unsigned docked = 0; /* docked seats (mask) / takes after an undocking / docked sit-downs, get-ups */
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (pslots[k].seated && pslots[k].docked) {
            docked |= 1u << (k - 1);
        }
    }
    status_key(row, "docked");
    status_append_hex(row, docked);
    status_append_text(row, "/");
    status_append_i64(row, pfslot_dock_takes);
    status_append_text(row, "/");
    status_append_i64(row, pfslot_dock_sits);
    status_append_text(row, "/");
    status_append_i64(row, pfslot_dock_getups);
    status_i64(row, "dock_inside", pfslot_dock_inside);
    status_key(row, "reseat");
    status_append_i64(row, pfslot_reseats);
    status_append_text(row, "/");
    status_append_i64(row, pfslot_foreign);
    status_i64(row, "carrier_seat", pfslot_carrier_seats);
    status_i64(row, "docked_seats", pslot_docked_seats);
    status_i64(row, "dock_left", pfslot_dock_leftovers);
    status_i64(row, "giveback", pfslot_giveback_drops);
    unsigned posts = 0; /* slots at a secondary post (mask) / sit-downs at a post / get-ups */
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (pslots[k].seated && pslots[k].at_post) {
            posts |= 1u << (k - 1);
        }
    }
    if (status_fits(row)) {
        status_key(row, "posts");
        status_append_hex(row, posts);
        status_append_text(row, "/");
        status_append_i64(row, pfslot_post_sits);
        status_append_text(row, "/");
        status_append_i64(row, pfslot_post_getups);
        status_i64(row, "aboard", pfslot_aboard_sits);
    }
    for (unsigned k = 2; k <= PILOT_SLOTS && status_fits(row); k++) {
        if (pslots[k].seated && pslots[k].docked && pslots[k].ship && pnat_base) {
            unsigned char *c = NULL, *dock = NULL;
            void *vt = NULL;
            int fault = 0;
            if (read_local(pslots[k].ship + 0x200, &c, 8) && c) {
                read_local(c, &vt, 8);
            }
            if (pvehk_poll_on) {
                __try {
                    (void)((void *(*)(void *, void **))(void *)(X4B(pnat_base, PVEHK_DOCKED)))(
                            pslots[k].ship, (void **)&dock);
                } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                             : EXCEPTION_CONTINUE_SEARCH) {
                    fault = 1;
                }
            }
            status_key_indexed(row, "dock", k);
            status_append_hex_u64(row,
                                  vt ? (unsigned long long)(X4RB(pnat_base, (unsigned char *)vt)) : 0ull);
            status_append_text(row, "/");
            status_append_int(row, fault ? -1 : dock != NULL);
            status_append_text(row, "/");
            status_append_int(row, pslots[k].dock_checked);
        }
    }
}
/* pfslot_status's fields foot_slots= to walk_keys= */
static void pfslot_status_foot_slots(status_row *row) {
    status_text(row, "foot_slots", pfslot_stage);
    status_text(row, "foot_slots_why", pfslot_why);
    status_key(row, "foot_slots_hook");
    status_append_int(row, pfslot_hook_installed);
    status_append_text(row, "/");
    status_append_i64(row, pfslot_hook_calls);
    status_append_text(row, "/");
    status_append_i64(row, pfslot_late);
    status_i64(row, "claimed", pfslot_getups_claimed);
    status_i64(row, "dying_skips", pfslot_dying_skips);
    status_i64(row, "early", pfslot_early);
    status_key(row, "stand_seed");
    status_append_i64(row, pfslot_seeded);
    status_append_text(row, "/");
    status_append_i64(row, pfslot_unseeded);
    status_append_text(row, "/");
    status_append_i64(row, pfslot_settled);
    status_append_text(row, "/");
    status_append_int(row, pfslot_settle_on);
    status_append_text(row, "/");
    status_append_int(row, pfslot_seed_on);
    status_i64(row, "seat_clicks", pfslot_seat_clicks);
    status_i64(row, "walk_keys", pfslot_walk_keys);
    status_key(row, "owner"); /* ships that changed hands under a slot's player / they stood up / had left the seat */
    status_append_i64(row, pfslot_owner_asked);
    status_append_text(row, "/");
    status_append_i64(row, pfslot_owner_stood);
    status_append_text(row, "/");
    status_append_i64(row, pfslot_owner_left);
    status_key(row, "lost_refused"); /* get-ups for a lost ship X4 refused: counted dead instead / the last reason */
    status_append_i64(row, pfslot_lost_refused);
    status_append_text(row, "/");
    status_append_text(row, pfslot_lost_why);
}
static int pfslot_status(char *out, size_t capacity) {
    status_row row = status_continue(out, capacity);
    pfslot_status_foot_slots(&row);
    if (!status_fits(&row)) {
        return 0;
    }
    pfslot_status_docks(&row);
    for (unsigned k = 2; status_fits(&row) && k <= PILOT_SLOTS; k++) {
        pfslot_slot *f = &pfslots[k];
        if (!(pslot_mask >> (k - 1) & 1u)) {
            continue;
        }
        /* walking/getups/kept/stood/sat/ignored/updates/placed/unplaced/lost (lost: the ship went while it
         * walked) */
        status_key_indexed(&row, "fs", k);
        status_append_int(&row, f->walking);
        status_append_text(&row, "/");
        status_append_i64(&row, f->getups);
        status_append_text(&row, "/");
        status_append_i64(&row, f->kept);
        status_append_text(&row, "/");
        status_append_i64(&row, f->stood);
        status_append_text(&row, "/");
        status_append_i64(&row, f->sat);
        status_append_text(&row, "/");
        status_append_i64(&row, f->ignored);
        status_append_text(&row, "/");
        status_append_i64(&row, f->updates);
        status_append_text(&row, "/");
        status_append_i64(&row, f->placed);
        status_append_text(&row, "/");
        status_append_i64(&row, f->unplaced);
        status_append_text(&row, "/");
        status_append_i64(&row, f->lost);
        if (f->walking && status_fits(&row)) { /* the last receipt's halves: the bank, the FPC's pose */
            status_key_indexed(&row, "fw", k);
            status_append_hex64(&row, f->frame_bank);
            status_append_text(&row, "/");
            status_append_hex64(&row, f->frame_pose);
        }
    }
    if (pchair_armed && status_fits(&row)) {
        const int more = pchair_status(status_at(&row), status_room(&row));
        if (!more) {
            return 0;
        }
        status_counted(&row, more);
    }
    if (phelm_armed && status_fits(&row)) {
        const int more = phelm_status(status_at(&row), status_room(&row));
        if (!more) {
            return 0;
        }
        status_counted(&row, more);
    }
    return status_end(&row);
}
