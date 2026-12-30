/* UI build, part: a fresh writer, the claimed call's decision in a local phase and the menu's predicted
 * answer; a Lua record into the open batch. */

/* ---- A claimed call or a Lua record into the open batch ---- */

/* A fresh writer on the record buffer and its string pool. */
static void uibuild_writer_start(uibuild_writer *w) {
    w->b = uibuild_record_buffer;
    w->n = 0;
    w->capacity = uibuild_batch_limit() - UIBUILD_HEAD - uibuild_record_head();
    w->why = NULL;
    w->string_at = uibuild_stream.record_string_at;
    w->strings = uibuild_open_strings;
    memcpy(w->string_at, uibuild_open_string_at, sizeof(unsigned) * uibuild_open_strings);
    w->pool = uibuild_record_pool;
    memcpy(w->pool, uibuild_open_pool, uibuild_open_pool_length);
    w->pool_length = uibuild_open_pool_length;
}
/* Only a ship in this quote, at its yard, and once. The UI can visit the rows in a different order. */
static int uibuild_take_sale(uint64_t ship, uint64_t yard) {
    if (ship && yard && uibuild_stream.sale_records && uibuild_stream.sale_ids[0] == yard) {
        for (unsigned i = 1; i < uibuild_stream.sale_records; ++i) {
            if (uibuild_stream.sale_ids[i] == ship) {
                uibuild_stream.sale_ids[i] = 0;
                return 1;
            }
        }
    }
    uibuild_stream.sale_ids[0] = 0;
    return 0;
}
/* The claimed call, in a local phase (the guard's rule): 1 = handled, *ret the menu's answer; 0 = the guard
 * decides. */
static int uibuild_claim_decide(unsigned index, const uint64_t *frame, uint64_t *ret) {
    const uibuild_claim *c = index < UIGUARD_MAX ? uibuild_claim_at[index] : NULL;
    if (!c || !uibuild_armed || !(uirep_families & c->family)) {
        return 0;
    }
    const uiguard_entry *e = &uiguard_tab[index];
    const char *why = NULL;
    uint64_t neutral = 0;
    if (c->ret == UIBUILD_RET_REASON) {
        neutral = (uint64_t)(uintptr_t)"x4lan_refused";
    } else if (c->ret == UIBUILD_RET_STRUCT_REASON) {
        unsigned char *out = (unsigned char *)(uintptr_t)uiguard_arg(frame, 0);
        if (out) {
            static const char refused[] = "x4lan_refused";
            const char *text = refused;
            memset(out, 0, e->size ? e->size : 24);
            memcpy(out, &text, 8);
        }
        neutral = (uint64_t)(uintptr_t)out;
    }
    int sale = !strcmp(c->name, "SellPlayerShip");
    if (sale && !uibuild_take_sale(uiguard_arg(frame, 0), uiguard_arg(frame, 1))) {
        uibuild_note(c->name, "unquoted_ship");
        *ret = neutral;
        return 1;
    }
    unsigned slot = pstk_capture_slot;
    uint64_t inv_arg = (c->slots == UIBUILD_SLOTS_INVENTORY_ARG || c->slots == UIBUILD_SLOTS_TASK6_PAINT)
                               ? uiguard_arg(frame, c->arg)
                               : 0;
    if (uibuild_slot_refusal(c, slot, inv_arg, &why)) {
        uibuild_note(c->name, why);
        *ret = neutral;
        return 1;
    }
    {
        uint64_t args[UIBUILD_ARGS];
        for (unsigned i = 0; i < UIBUILD_ARGS; i++) {
            args[i] = uiguard_arg(frame, i);
        }
        if (uibuild_other_ship(c, args, slot)) {
            uibuild_note(c->name, "other_slot_ship");
            *ret = neutral;
            return 1;
        }
    }
    /* A plan only for a station of the slot's own faction (coop: the player faction; checked again at the
     * apply). */
    int plan = !strcmp(c->name, UIBUILD_PLAN_CLAIM);
    if (plan) {
        unsigned char *object = uirep_component(uiguard_arg(frame, 0));
        void *own = uibuild_factions && slot >= 2 ? uitrade_slot_faction(slot) : *uitrade_player_faction();
        if (!object || !own || uitrade_owner(object) != own) {
            uibuild_note(c->name, object ? "owner" : "unmapped");
            *ret = neutral;
            return 1;
        }
    }
    /* What the menu reads at once, decided before anything is queued: the query's answer for a call with a
     * check-only flag. */
    uint64_t answer = neutral;
    if (c->pred == UIBUILD_PRED_CHECK) {
        uint64_t a[UIBUILD_ARGS];
        for (unsigned i = 0; i < UIBUILD_ARGS; i++) {
            a[i] = uiguard_arg(frame, i);
        }
        int k = e->checkonly;
        if (k < 0 || (unsigned)k >= UIBUILD_ARGS) {
            uibuild_note(c->name, "checkonly");
            *ret = neutral;
            return 1;
        }
        a[k] = 1;
        uibuild_tramp_fn f = (uibuild_tramp_fn)uiguard_tramp[index];
        answer = f(a[0], a[1], a[2], a[3], a[4], a[5], a[6], a[7], a[8], a[9], a[10], a[11]);
        InterlockedIncrement64(&uibuild_checks);
    }
    uibuild_writer w;
    unsigned flags = 0;
    float want[UIBUILD_HALVES], stands[UIBUILD_HALVES];
    for (int attempt = 0; attempt < 2; attempt++) {
        uibuild_writer_start(&w);
        if (!uibuild_encode(c, frame, &w)) {
            uibuild_note(c->name, w.why);
            *ret = neutral;
            return 1;
        }
        const uint64_t station = uiguard_arg(frame, 0);
        const int wish = uibuild_is_resize(c) && uibuild_plot_wish(station, &w, want, stands);
        const unsigned reach = wish ? UIBUILD_FLAG_REACH : 0;
        flags = 0;
        if (c->after && uibuild_open_records) {
            unsigned k = uibuild_open_claim[uibuild_open_records - 1];
            if (k && !strcmp(uibuild_claims[k - 1].name, c->after)) {
                flags |= UIBUILD_FLAG_AFTER;
            }
        }
        int appended = uibuild_append('N', (unsigned)(c - uibuild_claims), flags | reach, w.b, w.n, &w);
        if (appended > 0) {
            if (wish) {
                x4plot_sent(station, want, stands, stats.issued);
            }
            break;
        }
        if (sale || appended == 0 || attempt || !uibuild_open_records) {
            uibuild_note(c->name, "too_long");
            *ret = neutral;
            return 1;
        }
        /* the open batch is full: it goes out first, this call starts the next one (a reference into it is
         * lost: refuse) */
        uibuild_flush("full");
        if (strpbrk(c->spec, "tB") || flags) {
            uibuild_note(c->name, "split");
            *ret = neutral;
            return 1;
        }
    }
    InterlockedIncrement64(&uibuild_captured);
    if (plan) {
        InterlockedIncrement64(&uicons_captured);
    }
    unsigned record = uibuild_open_records - 1;
    switch (c->pred) {
        case UIBUILD_PRED_TRUE:
            *ret = 1;
            break;
        case UIBUILD_PRED_CHECK:
            *ret = answer;
            break;
        case UIBUILD_PRED_TOKEN:
            uibuild_tokens[record] = UIBUILD_TOKEN | ((uint64_t)uibuild_seq << 8) | record;
            *ret = uibuild_tokens[record];
            break;
        default:
            *ret = 0;
            break;
    }
    return 1;
}
/* A Lua record from the Lua core, its codec's bytes: 1 = in the open batch. scoped: made inside a
 * construction scope (the budget's money, a plot, a builder's fee, shipyard repair); in factions mode slots
 * 2+ may rename (id == 3, guarded by K.other_ship) and make scoped money/repair calls (id <= 2 || id == 4). */
static int uibuild_add_lua(unsigned id, const unsigned char *payload, unsigned length, int scoped,
                           const char **why) {
    if (!uibuild_armed || !id || id > UIBUILD_LUA_MAX || !(uirep_families & uibuild_lua_family[id])) {
        *why = "family";
        return 0;
    }
    if (uibuild_factions && pstk_capture_slot >= 2 && id != 3 &&
        !(scoped && (id <= 2 || id == 4) && uitrade_wanted())) {
        *why = "factions";
        return 0;
    }
    for (int attempt = 0; attempt < 2; attempt++) {
        int appended = uibuild_append('L', id, scoped ? UIBUILD_FLAG_SCOPED : 0, payload, length, NULL);
        if (appended > 0) {
            InterlockedIncrement64(&uibuild_captured);
            return 1;
        }
        if (appended == 0 || attempt || !uibuild_open_records) {
            break;
        }
        uibuild_flush("full");
    }
    *why = "too_long";
    return 0;
}
/* The optional fourth argument of ui_build_add is a local array of full-width IDs. Keep this
 * payment separate from earlier records so an incomplete confirmation can be dropped alone. */
static int uibuild_add_sale(const unsigned char *payload, unsigned length, const char *selection, size_t size,
                            const char **why) {
    const unsigned width = sizeof(uint64_t);
    if (size > uibuild_records_limit() * width) {
        *why = "sale_limit";
        return 0;
    }
    *why = "incomplete_sale";
    if (size < 2 * width || size % width || (uibuild_open_records && !uibuild_flush("sale"))) {
        return 0;
    }
    memcpy(uibuild_stream.sale_ids, selection, size);
    unsigned records = (unsigned)(size / width);
    for (unsigned i = 0; i < records; ++i) {
        if (!uibuild_stream.sale_ids[i]) {
            return 0;
        }
        for (unsigned j = 0; j < i; ++j) {
            if (uibuild_stream.sale_ids[i] == uibuild_stream.sale_ids[j]) {
                return 0;
            }
        }
    }
    if (!uibuild_add_lua(2, payload, length, 1, why)) {
        return 0;
    }
    uibuild_stream.sale_records = records;
    return 1;
}
/* A native HoloMap build-plot move (BuildPlotPlacementMapBehavior::apply_build_plot_placement) captured in a
 * local UI phase: station, target sector, plot box (48B) and sector-relative transform (64B) into the open
 * batch. 1 = queued, 0 = refused (noted in the refusal ring). */
static int uibuild_capture_plot(uint64_t station_id, uint64_t sector_id, const unsigned char *plot_box,
                                const unsigned char *transform) {
    if (!uibuild_armed || !(uirep_families & UIREP_FAMILY_BUILD)) {
        return 0;
    }
    const unsigned slot = pstk_capture_slot;
    if (uibuild_factions && slot >= 2 && !uitrade_wanted()) {
        uibuild_note("MoveBuildPlot", "needs_trade");
        return 0;
    }
    unsigned char *const object = uirep_component(station_id);
    void *const own = uibuild_factions && slot >= 2 ? uitrade_slot_faction(slot) : *uitrade_player_faction();
    if (!object || !own || uitrade_owner(object) != own) {
        uibuild_note("MoveBuildPlot", object ? "owner" : "unmapped");
        return 0;
    }
    if (!sector_id || !uirep_component(sector_id)) {
        uibuild_note("MoveBuildPlot", "unmapped");
        return 0;
    }
    uibuild_writer w;
    for (int attempt = 0; attempt < 2; attempt++) {
        uibuild_writer_start(&w);
        uibuild_component(&w, station_id, 0);
        uibuild_component(&w, sector_id, 0);
        uibuild_put(&w, plot_box, UIBUILD_PLOT_BOX_BYTES);
        uibuild_put(&w, transform, UIBUILD_PLOT_XFORM_BYTES);
        if (w.why) {
            uibuild_note("MoveBuildPlot", w.why);
            return 0;
        }
        const int appended = uibuild_append(UIBUILD_KIND_PLOT, 0, 0, w.b, w.n, &w);
        if (appended > 0) {
            InterlockedIncrement64(&uibuild_captured);
            return 1;
        }
        if (appended == 0 || attempt || !uibuild_open_records) {
            break;
        }
        uibuild_flush("full");
    }
    uibuild_note("MoveBuildPlot", "too_long");
    return 0;
}
