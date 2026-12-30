/* UI build, part: where a claimed function is, a record's
 * answer into the batch's hash, a batch through, the next record run or skipped. */

/* Where a claimed function is in X4. */
static void *uibuild_entry_of(unsigned claim) {
    if (uibuild_fn.entry) {
        return uibuild_fn.entry(claim);
    }
    return X4B(pnat_base, uiguard_tab[uibuild_guard_of[claim]].rva);
}
/* A record's answer into the batch's hash. */
static void uibuild_fold(uibuild_rx *x, uint64_t result, unsigned ran) {
    unsigned char b[9];
    for (unsigned i = 0; i < 8; i++) {
        b[i] = (unsigned char)(result >> (8 * i));
    }
    b[8] = (unsigned char)ran;
    x->hash = pstk_fnv(b, 9, x->hash);
}
/* The map pays once, then calls SellPlayerShip for each selected hull. Check the
 * actual native records before returning the payment to Lua. Never identify a
 * sale by price: two identical ships at the same wharf may both be sold. */
typedef struct {
    uint64_t tick;
    unsigned count, end[PILOT_SLOTS];
    uint64_t ships[PILOT_SLOTS * UIBUILD_RECORDS_CAP];
} uibuild_sale_set;
static uibuild_sale_set *uibuild_sales(void) {
    static uibuild_sale_set frame;
    return &frame;
}

/* Append to the scratch part of the list. Only a paid selection may advance the committed count. */
static const char *uibuild_sale_ship(unsigned slot, const uibuild_claim *c, uint64_t *args, int gone,
                                     unsigned *count) {
    uibuild_sale_set *sales = uibuild_sales();
    for (unsigned i = 0; i < *count; ++i) {
        if (sales->ships[i] == args[0]) {
            return "already_sold";
        }
    }
    if (*count >= PILOT_SLOTS * UIBUILD_RECORDS_CAP) {
        return "sale_limit";
    }
    unsigned char *object = !gone && args[0] ? uirep_component(args[0]) : NULL;
    if (!object || !args[1] || !uirep_component(args[1])) {
        return "gone";
    }
    const int scoped = uibuild_factions && slot >= 2;
    if (scoped && !uitrade_wanted()) {
        return "needs_trade";
    }
    if (uibuild_other_ship(c, args, slot)) {
        return "other_slot_ship";
    }
    unsigned char *own = scoped ? uitrade_slot_faction(slot) : *uitrade_player_faction();
    if (!own || uitrade_owner(object) != own) {
        return "owner";
    }
    sales->ships[(*count)++] = args[0];
    return NULL;
}

/* The whole batch has already passed the batch check. Only the two component arguments of
 * a contiguous sale are read here. Leave the status row to uibuild_step: this helper requires
 * a validated batch and a real slot, which the standalone status dump cannot provide. */
static int uibuild_sale_check(uibuild_rx *x, unsigned slot, uint64_t tick, const char **declined,
                              const char **why) {
    const unsigned head = uibuild_record_head();
    unsigned at = x->at, next = x->record + 1;
    const char *reason = NULL;
    uibuild_sale_set *sales = uibuild_sales();
    if (sales->tick != tick) {
        sales->tick = tick;
        sales->count = 0;
    }
    unsigned count = sales->count;
    while (next < x->records && x->buf[at] == 'N') {
        const unsigned char *h = x->buf + at;
        const uibuild_claim *c = &uibuild_claims[h[1]];
        if (strcmp(c->name, "SellPlayerShip")) {
            break;
        }
        unsigned n = 0;
        for (unsigned i = 0; i + 3 < head; i++) {
            n |= (unsigned)h[3 + i] << (8 * i);
        }
        uibuild_reader r = {h + head, n, 0, NULL, x, 1};
        uint64_t args[UIBUILD_ARGS] = {0};
        uint32_t bits = 0;
        int gone = 0;
        if (uibuild_decode(c, &r, next, args, &bits, &gone) < 0) {
            x->state = UIBUILD_RX_IDLE;
            *why = r.why ? "ui_build_record" : "ui_ref_mismatch";
            return -1;
        }
        const char *rejected = uibuild_sale_ship(slot, c, args, gone, &count);
        if (rejected) {
            reason = rejected;
        }
        at += head + n;
        ++next;
    }
    if (next == x->record + 1) {
        return 0;
    }
    if (!reason) {
        sales->end[slot - 1] = next;
        return 0;
    }
    /* Reject the price AND every ship in this selection. Preserve the next
     * unrelated record and all receipt positions in the batch. */
    x->at = at;
    while (x->record < next) {
        x->ran[x->record] = 2;
        x->results[x->record++] = 0;
        uibuild_fold(x, 0, 2);
        InterlockedIncrement64(&uibuild_records_skipped);
    }
    *declined = reason;
    return 1;
}

/* A batch through: its hash into the frame's receipt. */
static void uibuild_done(uint64_t tick, uibuild_rx *x) {
    if (uibuild_frame_tick != tick) {
        uibuild_frame_tick = tick;
        uibuild_frame_batches = 0;
        uibuild_frame_hash = 0;
    }
    ++uibuild_frame_batches;
    uibuild_frame_hash =
            pstk_fnv((const unsigned char *)&x->hash, 8, uibuild_frame_hash ^ 0x5549425549444231ULL);
    x->state = UIBUILD_RX_IDLE;
}
/* The next record of slot `slot`'s ready batch. 1: a claimed call ran or was skipped (what). 2: a Lua record
 * for the Lua core (*lua, *payload, *length, *scope: run it in the slot's faction scope, then
 * uibuild_lua_done). 0: the batch is done. -1: stop (why). */
static void mpp_cmd_note(unsigned slot, uint64_t runtime);
static int uibuild_step(unsigned slot, uint64_t tick, char *what, size_t capacity, unsigned *lua,
                        const unsigned char **payload, unsigned *length, const char **why, int *scope) {
    uibuild_rx *x = slot >= 1 && slot <= PILOT_SLOTS ? &uibuild_rx_slot[slot - 1] : NULL;
    if (scope) {
        *scope = 0;
    }
    if (!x || x->state != UIBUILD_RX_READY) {
        *why = "ui_build_step";
        return -1;
    }
    if (x->record >= x->records) {
        status_row row = status_begin(what, capacity);
        status_word(&row, "batch");
        status_uint(&row, "seq", x->seq);
        status_uint(&row, "records", x->records);
        uibuild_done(tick, x);
        return 0;
    }
    unsigned char *h = x->buf + x->at;
    const unsigned head = uibuild_record_head();
    unsigned kind = h[0], id = h[1], flags = h[2], n = 0, record = x->record;
    for (unsigned i = 0; i + 3 < head; i++) {
        n |= (unsigned)h[3 + i] << (8 * i);
    }
    const unsigned char *data = h + head;
    x->at += head + n;
    if (!record || kind == 'L') {
        uibuild_sales()->end[slot - 1] = 0;
    }
    if (kind == 'L') {
        if (id == 2) { /* TransferMoneyToPlayer */
            const char *declined = NULL;
            int sale = uibuild_sale_check(x, slot, tick, &declined, why);
            if (sale > 0) {
                status_row row = status_begin(what, capacity);
                status_word(&row, "SellPlayerShip");
                status_text(&row, "skipped", declined);
            }
            if (sale) {
                return sale;
            }
        }
        *lua = id;
        *payload = data;
        *length = n;
        x->state = UIBUILD_RX_LUA;
        if (uibuild_factions && slot >= 2) {
            if (id == 3) {
                return 2;
            } /* SetComponentName enforces ownership via K.other_ship and needs no faction swap */
            if ((flags & UIBUILD_FLAG_SCOPED) && (id <= 2 || id == 4) && uitrade_wanted()) {
                if (scope) {
                    *scope = 1;
                }
                return 2;
            } /* the slot's faction pays, or signals shipyard hull repairs in its faction scope */
            /* refused at capture; a client that sent one anyway: skipped everywhere */
            x->state = UIBUILD_RX_READY;
            x->ran[record] = 2;
            uibuild_fold(x, 0, 2);
            ++x->record;
            InterlockedIncrement64(&uibuild_records_skipped);
            status_row row = status_begin(what, capacity);
            status_separate(&row);
            status_append_text(&row, "lua");
            status_append_uint(&row, id);
            status_text(&row, "skipped", "factions");
            return 1;
        }
        return 2;
    }
    if (kind == UIBUILD_KIND_PLOT) {
        uint64_t station_id = 0, sector_id = 0;
        unsigned char plot_box[UIBUILD_PLOT_BOX_BYTES], transform[UIBUILD_PLOT_XFORM_BYTES];
        int gone = 0;
        uibuild_arena_used = 0;
        uibuild_reader r = {data, n, 0, NULL, x, 1};
        if (uibuild_gcomponent(&r, record, &station_id, &gone) < 0 ||
            uibuild_gcomponent(&r, record, &sector_id, &gone) < 0) {
            x->state = UIBUILD_RX_IDLE;
            *why = r.why ? "ui_build_record" : "ui_ref_mismatch";
            return -1;
        }
        uibuild_gbytes(&r, plot_box, UIBUILD_PLOT_BOX_BYTES);
        uibuild_gbytes(&r, transform, UIBUILD_PLOT_XFORM_BYTES);
        if (r.why || r.at != n) {
            x->state = UIBUILD_RX_IDLE;
            *why = "ui_build_record";
            return -1;
        }
        const char *skip = NULL;
        int scoped = uibuild_factions && slot >= 2;
        if (scoped && !uitrade_wanted()) {
            skip = "needs_trade";
        } else if (gone == 1 || !station_id || !sector_id) {
            skip = "gone";
        } else if (gone == 2) {
            skip = "depends";
        } else {
            unsigned char *const object = uirep_component(station_id);
            void *const own = scoped ? uitrade_slot_faction(slot) : *uitrade_player_faction();
            if (!object || !uirep_component(sector_id)) {
                skip = "gone";
            } else if (!own || uitrade_owner(object) != own) {
                skip = "owner";
            }
        }
        if (!skip && scoped) {
            const int s = uitrade_scope_enter(slot);
            if (s < 0) {
                skip = "scope";
            } else if (!s) {
                scoped = 0;
            }
        }
        ++x->record;
        if (skip) {
            x->ran[record] = 2;
            uibuild_fold(x, 0, 2);
            InterlockedIncrement64(&uibuild_records_skipped);
            status_row row = status_begin(what, capacity);
            status_separate(&row);
            status_append_text(&row, "MoveBuildPlot");
            status_text(&row, "skipped", skip);
            return 1;
        }
        int fault = 0;
        __try {
            uibuild_plot_run(station_id, sector_id, plot_box, transform);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        if (scoped && !uitrade_scope_leave() && !fault) {
            *why = "ui_trade_scope";
            return -1;
        }
        if (fault) {
            *why = "ui_fault";
            return -1;
        }
        x->results[record] = 1;
        x->ran[record] = 1;
        uibuild_fold(x, 1, 1);
        InterlockedIncrement64(&uibuild_records_ran);
        mpp_cmd_note(slot, station_id);
        status_row row = status_begin(what, capacity);
        status_separate(&row);
        status_append_text(&row, "MoveBuildPlot");
        return 1;
    }
    const uibuild_claim *c = &uibuild_claims[id];
    uint64_t a[UIBUILD_ARGS] = {0};
    uint32_t bits = 0;
    int gone = 0;
    uibuild_arena_used = 0;
    uibuild_reader r = {data, n, 0, NULL, x, 1};
    int decoded = uibuild_decode(c, &r, record, a, &bits, &gone);
    if (decoded < 0) {
        x->state = UIBUILD_RX_IDLE;
        *why = r.why ? "ui_build_record" : "ui_ref_mismatch";
        return -1;
    }
    if ((flags & UIBUILD_FLAG_REACH) && slot == pstk_capture_slot) {
        x4plot_landed(a[0], stats.issued);
    }
    const char *skip = NULL;
    int plan = !strcmp(c->name, UIBUILD_PLAN_CLAIM), scoped = uibuild_factions && slot >= 2;
    const uint64_t inv_arg =
            (c->slots == UIBUILD_SLOTS_INVENTORY_ARG || c->slots == UIBUILD_SLOTS_TASK6_PAINT) ? a[c->arg]
                                                                                               : 0;
    if (uibuild_slot_refusal(c, slot, inv_arg, &skip)) {
    } else if (gone == 1) {
        skip = "gone";
    } else if (gone == 2) {
        skip = "depends";
    } else if (uibuild_other_ship(c, a, slot)) {
        skip = "other_slot_ship";
    } else if (!strcmp(c->name, "SellPlayerShip") &&
               (record >= uibuild_sales()->end[slot - 1] || x->ran[record - 1] != 1)) {
        skip = "unpaid";
    } else if ((flags & UIBUILD_FLAG_AFTER) &&
               (!record || x->ran[record - 1] != 1 || !x->results[record - 1])) {
        skip = "condition";
    } else if (
            !strcmp(c->name,
                    "ReserveBuildPlot")) { /* the plot's faction: "player", in factions mode slot k's own */
        const char *want = scoped ? uibuild_faction_id[slot - 1] : "player",
                   *given = (const char *)(uintptr_t)a[1];
        if (!want[0] || !given || strcmp(given, want)) {
            skip = "faction";
        }
    }
    /* Factions mode, slots 2+: the call runs with X4's player faction = the slot's (the trade family's
     * scope). */
    if (!skip && scoped) {
        int s = uitrade_scope_enter(slot);
        if (s < 0) {
            skip = "scope";
        } else if (!s) {
            scoped = 0;
        }
    }
    ++x->record;
    if (skip) {
        x->ran[record] = 2;
        uibuild_fold(x, 0, 2);
        InterlockedIncrement64(&uibuild_records_skipped);
        if (plan) {
            InterlockedIncrement64(&uicons_skipped);
        }
        status_row row = status_begin(what, capacity);
        status_separate(&row);
        status_append_text(&row, c->name);
        status_text(&row, "skipped", skip);
        return 1;
    }
    if (!strcmp(c->name, "SellPlayerShip")) {
        uibuild_sale_set *sales = uibuild_sales();
        sales->ships[sales->count++] = a[0];
    }
    /* The plot's size and centre as they are now: the menu read them before its ExtendBuildPlot ran. */
    if (!strcmp(c->name, "PayBuildPlotSize") && (flags & UIBUILD_FLAG_AFTER) && uibuild_fn.plot_size &&
        uibuild_fn.plot_center) {
        uibuild_fn.plot_size((void *)(uintptr_t)a[1], a[0]);
        uibuild_fn.plot_center((void *)(uintptr_t)a[2], a[0]);
    }
    /* A plot that has the asked size already: X4 has nothing to add. */
    const int reached = (flags & UIBUILD_FLAG_REACH) &&
                        !uibuild_plot_reach(a[0], (void *)(uintptr_t)a[1], (void *)(uintptr_t)a[2]);
    void *entry = plan ? NULL : uibuild_entry_of(id);
    uint64_t result = 0;
    int fault = 0, plan_ran = 0;
    const char *plan_skip = NULL;
    /* An inventory mod (or build task with a paintmod) of slots 2+: X4's "the player" is the slot's own for
     * the call. A scope that cannot be entered stops the replay: the record never runs on slot 1's inventory on
     * some clients. For AddBuildTask6 with paint, also mirror slot k's active default paint theme into
     * slot k's player entity (+0x6bb8) so X4's free-default-paint check matches slot k's theme. */
    const int own = slot >= 2 && uibuild_inventory_claim(c, inv_arg);
    unsigned char *const p1 = own && c->slots == UIBUILD_SLOTS_TASK6_PAINT ? pnat_player() : NULL;
    void *paint_theme = NULL;
    if (own && c->slots == UIBUILD_SLOTS_TASK6_PAINT) {
        if (!pss_slot_paint_theme(slot, &paint_theme) && p1) {
            read_local(p1 + UIBUILD_PLAYER_PAINT, &paint_theme, 8);
        }
    }
    if (own) {
        if (!(uibuild_own_enter ? uibuild_own_enter : mpp_call_enter)(slot)) {
            if (scoped) {
                uitrade_scope_leave();
            }
            *why = "ui_build_inventory_scope";
            return -1;
        }
        InterlockedIncrement64(&uibuild_own_scopes);
    }
    unsigned char *pk = NULL;
    void *saved_paint_theme = NULL;
    int paint_swapped = 0;
    if (own && c->slots == UIBUILD_SLOTS_TASK6_PAINT) {
        pk = pnat_player();
        if (pk && pk != p1 && read_local(pk + UIBUILD_PLAYER_PAINT, &saved_paint_theme, 8)) {
            memcpy(pk + UIBUILD_PLAYER_PAINT, &paint_theme, 8);
            paint_swapped = 1;
        }
    }
    const uint64_t expected = plan || reached ? 0 : mpp_expect_push(slot, c->name);
    __try {
        if (reached) {
            result = 1;
        } else if (plan) {
            result = uicons_apply(slot, a[0], &plan_skip,
                                  &plan_ran); /* X4's commit path with the carried plan */
        } else if (strchr(c->spec, 'f')) {
            float v;
            memcpy(&v, &bits, 4);
            ((uibuild_float1_fn)entry)(a[0], v);
        } else {
            result = ((uibuild_call_fn)entry)(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9],
                                              a[10], a[11]);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    if (paint_swapped) {
        memcpy(pk + UIBUILD_PLAYER_PAINT, &saved_paint_theme, 8);
    }
    if (expected && (fault || !(result & UINT8_MAX))) {
        mpp_expect_cancel(expected);
    }
    if (own && !(uibuild_own_leave ? uibuild_own_leave : mpp_call_leave)(slot) && !fault) {
        if (scoped) {
            uitrade_scope_leave();
        }
        *why = "ui_build_inventory_scope";
        return -1;
    }
    if (scoped && !uitrade_scope_leave() && !fault) {
        *why = "ui_trade_scope";
        return -1;
    }
    if (fault) {
        *why = "ui_fault";
        return -1;
    }
    if (plan && !plan_ran) {
        x->ran[record] = 2;
        uibuild_fold(x, 0, 2);
        InterlockedIncrement64(&uibuild_records_skipped);
        InterlockedIncrement64(&uicons_skipped);
        status_row row = status_begin(what, capacity);
        status_separate(&row);
        status_append_text(&row, c->name);
        status_text(&row, "skipped", plan_skip ? plan_skip : "plan");
        return 1;
    }
    if (plan) {
        x->results[record] = result;
        x->ran[record] = 1;
        uibuild_fold(x, result, 1);
        InterlockedIncrement64(&uibuild_records_ran);
        /* the station and the base the plan was made against: the open station menu reloads the plan once the
         * planned sequence is no longer that base (native_gate_ui_build_core.lua K.plan_settle; X4's build
         * storage script takes the new build task over at its next turn, not at this commit) */
        status_row row = status_begin(what, capacity);
        status_separate(&row);
        status_append_text(&row, c->name);
        status_uint(&row, "task", result ? 1u : 0u);
        status_hex64(&row, "plan", result);
        status_hex64(&row, "base", uicons_rx_base());
        status_u64(&row, "station", a[0]);
        return 1;
    }
    const char *reason = NULL;
    uint64_t value = 1;
    switch (c->ret) {
        case UIBUILD_RET_BOOL:
            value = result & 0xffu;
            break;
        case UIBUILD_RET_U64:
            value = result;
            break;
        case UIBUILD_RET_REASON:
            reason = (const char *)(uintptr_t)result;
            value = reason && !reason[0];
            break;
        case UIBUILD_RET_STRUCT_REASON:
            memcpy(&reason, (const void *)(uintptr_t)a[0], 8);
            value = reason && !reason[0];
            break;
        default:
            value = 1;
            break;
    }
    x->results[record] = value;
    x->ran[record] = 1;
    /* The money call needs this client's task ID. The receipt records only whether it was created. */
    uibuild_fold(x, c->pred == UIBUILD_PRED_TOKEN ? (uint64_t)(value != 0) : value, 1);
    InterlockedIncrement64(&uibuild_records_ran);
    for (unsigned i = 0; i < UIBUILD_ARGS && c->spec[i]; i++) {
        if (c->spec[i] == 'I' || c->spec[i] == 'i') {
            mpp_cmd_note(slot, a[i]);
        }
    }
    char text[48] = "";
    if (reason) {
        size_t k = 0;
        for (; reason[k] && k < sizeof(text) - 1; k++) {
            text[k] = (char)(reason[k] == ' ' || reason[k] == ',' ? '_' : reason[k]);
        }
        text[k] = 0;
    }
    if (c->ret == UIBUILD_RET_REASON || c->ret == UIBUILD_RET_STRUCT_REASON) {
        status_row row = status_begin(what, capacity);
        status_key(&row, c->name);
        status_append_text(&row, text[0] ? text : "ok");
    } else if (c->ret == UIBUILD_RET_VOID) {
        status_row row = status_begin(what, capacity);
        status_separate(&row);
        status_append_text(&row, c->name);
    } else {
        status_row row = status_begin(what, capacity);
        status_key(&row, c->name);
        status_append_u64(&row, value);
    }
    return 1;
}
