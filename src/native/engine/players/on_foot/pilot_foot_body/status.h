/* Pilot foot body, part: the status part. */

/* ---- Status ---- */

static int pftr_booth_status(char *out,
                             size_t capacity); /* presentation/ui/menus/ui_compslot/c_kept_booth.h */

/* pfbody_status's fields bodies= to drive= */
static void pfbody_status_bodies(status_row *row) {
    status_text(row, "bodies", pfbody_stage);
    status_text(row, "bodies_why", pfbody_why);
    status_hex(row, "bodies_mask", pfbody_mask);
    status_key(row, "connects");
    status_append_i64(row, pfbody_connects);
    status_append_text(row, "/");
    status_append_i64(row, pfbody_disconnects);
    status_i64(row, "body_checks", pfbody_checks);
    status_key(row, "parks");
    status_append_i64(row, pfbody_parks);
    status_append_text(row, "/");
    status_append_i64(row, pfbody_unparks);
    status_i64(row, "returns", pfbody_returns);
    status_key(row, "kill");
    status_append_int(row, pfbody_kill_installed);
    status_append_text(row, "/");
    status_append_i64(row, pfbody_kill_off);
    status_append_text(row, "/");
    status_append_i64(row, pfbody_kill_spared);
    status_append_text(row, "/");
    status_append_i64(row, pfbody_kill_late);
    status_i64(row, "roomless", pfbody_roomless);
    status_i64(row, "held", pfbody_held);
    status_key(row, "placed");
    status_append_i64(row, pfbody_marks);
    status_append_text(row, "/");
    status_append_i64(row, pfbody_unmarks);
    status_key(row, "moves");
    status_append_i64(row, pfbody_moves_scoped);
    status_append_text(row, "/");
    status_append_i64(row, pfbody_moves_parked);
    status_append_text(row, "/");
    status_append_i64(row, pfbody_moves_plain);
    status_key(row, "drive");
    status_append_int(row, pfbody_room_installed);
    status_append_text(row, "/");
    status_append_i64(row, pfbody_drives);
    status_append_text(row, "/");
    status_append_i64(row, pfbody_drive_skips);
}
/* pfbody_status's fields room= to doors= */
static void pfbody_status_room(status_row *row) {
    status_key(row, "room");
    status_append_i64(row, pfbody_rooms_held);
    status_append_text(row, "/");
    status_append_i64(row, pfbody_rooms_passed);
    status_append_text(row, "/");
    status_append_i64(row, pfbody_rooms_moved);
    status_append_text(row, "/");
    status_append_i64(row, pfbody_rooms_home);
    status_append_text(row, "/");
    status_append_i64(row, pfbody_room_notices);
    status_int(row, "attn", pfbody_drive_attention);
    status_key(row, "room_sat"); /* a transporter's changes X4's player at the controls stayed out of */
    status_append_i64(row, pfbody_rooms_sat);
    status_key(row, "travel");
    status_append_int(row, pftr_installed);
    status_append_text(row, "/");
    status_append_i64(row, pftr_notes);
    status_append_text(row, "/");
    status_append_i64(row, pftr_carried);
    status_append_text(row, "/");
    status_append_i64(row, pftr_skipped);
    status_append_text(row, "/");
    status_append_i64(row, pftr_idle);
    status_key(row, "travel_rest");
    status_append_i64(row, pftr_rest_carries);
    status_append_text(row, "/");
    status_append_i64(row, pftr_rested);
    status_append_text(row, "/");
    status_append_i64(row, pftr_rest_last);
    status_key(row, "doors");
    status_append_int(row, pfdoor_installed);
    status_append_text(row, "/");
    status_append_i64(row, pfdoor_asks);
    status_append_text(row, "/");
    status_append_i64(row, pfdoor_slot_asks);
    status_append_text(row, "/");
    status_append_i64(row, pfdoor_opened);
    status_append_text(row, "/");
    status_append_i64(row, pfdoor_other_room);
    status_append_text(row, "/");
    status_append_i64(row, pfdoor_far);
    status_append_text(row, "/");
    status_append_i64(row, pfdoor_early);
}
/* A part of the stock status row; tools parse its keys. */
static int pfbody_status(char *out, size_t capacity) {
    status_row row = status_continue(out, capacity);
    pfbody_status_bodies(&row);
    pfbody_status_room(&row);
    status_key(&row, "park_attn");
    status_append_int(&row, pfbody_park_levels[0]);
    status_append_text(&row, "/");
    status_append_int(&row, pfbody_park_levels[1]);
    status_append_text(&row, "/");
    status_append_int(&row, pfbody_park_levels[2]);
    status_append_text(&row, "/");
    status_append_i64(&row, pfbody_park_attentions);
    status_key(&row, "agent");
    status_append_int(&row, pfagent_installed);
    status_append_text(&row, "/");
    status_append_i64(&row, pfagent_checks);
    status_append_text(&row, "/");
    status_append_i64(&row, pfagent_kept);
    status_append_text(&row, "/");
    status_append_i64(&row, pfagent_stale);
    status_append_text(&row, "/");
    status_append_i64(&row, pfagent_foreign);
    status_append_text(&row, "/");
    status_append_i64(&row, pfagent_removed);
    status_append_text(&row, "/");
    status_append_i64(&row, pfagent_none);
    status_append_text(&row, "/");
    status_append_i64(&row, pfagent_faults);
    status_key(&row, "people");
    status_append_int(&row, pfppl_installed);
    status_append_text(&row, "/");
    status_append_int(&row, pfppl_cell);
    status_append_text(&row, "/");
    status_append_i64(&row, pfppl_changes);
    status_key(&row, "door_locks");
    status_append_int(&row, pflock_installed);
    status_append_text(&row, "/");
    status_append_i64(&row, pflock_updates);
    status_append_text(&row, "/");
    status_append_i64(&row, pflock_changed);
    status_append_text(&row, "/");
    status_append_i64(&row, pflock_faults);
    status_key(&row, "camera");
    status_append_int(&row, pfbody_parent_installed);
    status_append_text(&row, "/");
    status_append_i64(&row, pfbody_camera_guarded);
    status_append_text(&row, "/");
    status_append_i64(&row, pfbody_camera_reverted);
    status_key(&row, "camera_caller");
    if (pfbody_camera_caller) {
        status_append_hex_u64(&row, (uint64_t)pfbody_camera_caller);
    } else {
        status_append_text(&row, "-");
    }
    status_i64(&row, "made_unheard", script_rng_load.made_unheard);
    const int n = status_end(&row);
    if (n <= 0 || (size_t)n >= capacity) {
        return n;
    }
    /* The booth snapshots (presentation/ui/menus/ui_compslot/c_kept_booth.h). */
    const int booth = pftr_booth_status(out + n, capacity - (size_t)n);
    return booth ? n + booth : n;
}
