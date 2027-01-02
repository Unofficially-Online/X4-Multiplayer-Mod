/* UI build, part: the record of one claimed call (its arguments by spec letter), the slot rules at the
 * capture, and a whole record appended to the open batch. */

/* ---- Capture ---- */

/* A float argument in xmm0..3 as the guard's shared routine saved them, below the integer registers. */
static uint32_t uibuild_xmm(const uint64_t *frame, unsigned i) {
    uint32_t v = 0;
    memcpy(&v, (const unsigned char *)frame - 0x40 + 16 * i, 4);
    return v;
}
/* presentation/ui/menus/ui_construct.h: the confirm's plan into the record. */
static void uicons_plan_out(uibuild_writer *w, uint64_t container, uint64_t holomap);
/* ReserveBuildPlot names the plot's faction by ID: in factions mode slot k's "player" is its own faction's
 * ID. */
static const char *uibuild_plot_faction(const uibuild_claim *c, unsigned i, const char *given,
                                        uibuild_writer *w) {
    if (strcmp(c->name, "ReserveBuildPlot") || i != 1 || !uibuild_factions || pstk_capture_slot < 2 ||
        pstk_capture_slot > PILOT_SLOTS) {
        return given;
    }
    const char *own = uibuild_faction_id[pstk_capture_slot - 1];
    char text[UIBUILD_FACTION_ID + 1];
    unsigned n = 0;
    if (!own[0] || !given || !uibuild_read_string(given, text, &n) || n > UIBUILD_FACTION_ID) {
        w->why = "faction";
        return given;
    }
    text[n] = 0;
    if (!strcmp(text, "player") || !strcmp(text, own)) {
        return own;
    }
    w->why = "faction";
    return given;
}
/* The record of one claimed call; 0 when it cannot be encoded (w->why). Binding: the token of an earlier
 * AddBuildTask6 of this batch, a 0 plot after ReserveBuildPlot. */
static int uibuild_encode(const uibuild_claim *c, const uint64_t *frame, uibuild_writer *w) {
    const char *spec = c->spec;
    for (unsigned i = 0; spec[i] && !w->why; i++) {
        uint64_t a = uiguard_arg(frame, i);
        switch (spec[i]) {
            case 'h':
            case 'k':
            case 'n':
                break;
            case 'Q':
                uicons_plan_out(w, uiguard_arg(frame, 0), a);
                break;
            case 'I':
                uibuild_component(w, a, 0);
                break;
            case 'i':
                uibuild_component(w, a, 1);
                break;
            case 'B': {
                if (a) {
                    uibuild_component(w, a, 0);
                    break;
                }
                int bound = -1;
                for (unsigned r = uibuild_open_records; r-- > 0;) {
                    unsigned k = uibuild_open_claim[r];
                    if (k && uibuild_claims[k - 1].pred == UIBUILD_PRED_BIND) {
                        bound = (int)r;
                        break;
                    }
                }
                if (bound < 0) {
                    uibuild_u8(w, UIBUILD_REF_ZERO);
                } else {
                    uibuild_u8(w, UIBUILD_REF_RESULT);
                    uibuild_u8(w, (unsigned)bound);
                }
                break;
            }
            case 't': {
                int bound = -1;
                for (unsigned r = 0; r < uibuild_open_records; r++) {
                    if (uibuild_tokens[r] == a && uibuild_open_claim[r]) {
                        bound = (int)r;
                    }
                }
                if (bound < 0) {
                    w->why = "token";
                } else {
                    uibuild_u8(w, UIBUILD_REF_RESULT);
                    uibuild_u8(w, (unsigned)bound);
                }
                break;
            }
            case 'U':
                if (!uifac_unit_company(a)) {
                    w->why = "unmapped";
                    break;
                }
                uibuild_u64(w, a);
                break;
            case 'u':
                uibuild_u64(w, a);
                break;
            case 'K': {
                unsigned list = 0;
                uint32_t index = 0;
                if (!uibuild_task_find(uirep_component(uiguard_arg(frame, 0)), a, &list, &index)) {
                    w->why = "task";
                } else {
                    const unsigned k = pstk_capture_slot;
                    const int own =
                            uibuild_factions && k >= 2 && k <= PILOT_SLOTS && uibuild_faction_id[k - 1][0];
                    const char *as = own ? uibuild_faction_id[k - 1] : NULL;
                    const uint32_t mark = uibuild_task_mark(a, as); /* without a mark: the place alone */
                    uibuild_u8(w, mark ? list | UIBUILD_TASK_MARKED : list);
                    uibuild_u32(w, index);
                    if (mark) {
                        uibuild_u32(w, mark);
                    }
                }
                break;
            }
            case 'b':
                uibuild_u8(w, a & 0xffu);
                break;
            case 's':
                uibuild_string(w, (const char *)(uintptr_t)a, 0);
                break;
            case 'z':
                uibuild_string(w, uibuild_plot_faction(c, i, (const char *)(uintptr_t)a, w), 1);
                break;
            case 'f':
                if (i >= 4) {
                    w->why = "float";
                } else {
                    uibuild_u32(w, uibuild_xmm(frame, i));
                }
                break;
            case 'F':
                uibuild_u32(w, (uint32_t)a);
                break;
            case 'P': {
                unsigned char v[24];
                if (uibuild_read((const void *)(uintptr_t)a, v, 24, w)) {
                    uibuild_put(w, v, 24);
                }
                break;
            }
            case 'C': {
                unsigned char v[12];
                if (uibuild_read((const void *)(uintptr_t)a, v, 12, w)) {
                    uibuild_put(w, v, 12);
                }
                break;
            }
            case 'L':
                uibuild_loadout_out(w, (const void *)(uintptr_t)a);
                break;
            case 'T': {
                uibuild_xferinfo2 t;
                if (!uibuild_read((const void *)(uintptr_t)a, &t, sizeof(t), w)) {
                    break;
                }
                uibuild_xfer2_out(w, t.removed, t.nremoved);
                uibuild_xfer2_out(w, t.added, t.nadded);
                uibuild_xfer2_out(w, t.transferred, t.ntransferred);
                break;
            }
            case 'X': {
                if (!a) {
                    uibuild_u8(w, 0);
                    break;
                }
                uibuild_task6info x;
                if (!uibuild_read((const void *)(uintptr_t)a, &x, sizeof(x), w)) {
                    break;
                }
                uibuild_u8(w, 1);
                uibuild_typeids_out(w, x.blacklists, x.nblacklists);
                uibuild_typeids_out(w, x.fightrules, x.nfightrules);
                uibuild_string(w, x.paint, 1);
                break;
            }
            case 'G': {
                uibuild_actor g;
                if (!uibuild_read((const void *)(uintptr_t)a, &g, sizeof(g), w)) {
                    break;
                }
                uibuild_component(w, g.entity, 1);
                uibuild_component(w, g.personcontrollable, 1);
                uibuild_u64(w, g.seed);
                break;
            }
            case 'N': {
                unsigned n = uibuild_count(uiguard_arg(frame, i + 1), w);
                uibuild_u16(w, n);
                for (unsigned e = 0; e < n && !w->why; e++) {
                    uint64_t seed = 0;
                    if (uibuild_read((const uint64_t *)(uintptr_t)a + e, &seed, 8, w)) {
                        uibuild_u64(w, seed);
                    }
                }
                break;
            }
            case 'W':
            case 'w': { /* 32-bit values; the count is the spec's next n */
                const char *at = strchr(spec + i, 'n');
                if (!at) {
                    w->why = "spec";
                    break;
                }
                unsigned n = uibuild_count(uiguard_arg(frame, (unsigned)(at - spec)), w);
                uibuild_u16(w, n);
                for (unsigned e = 0; e < n && !w->why; e++) {
                    uint32_t v = 0;
                    if (uibuild_read((const uint32_t *)(uintptr_t)a + e, &v, 4, w)) {
                        uibuild_u32(w, v);
                    }
                }
                break;
            }
            case 'R': {
                unsigned n = uibuild_count(uiguard_arg(frame, i + 1), w);
                uibuild_u16(w, n);
                for (unsigned e = 0; e < n && !w->why; e++) {
                    uibuild_xfer x;
                    if (!uibuild_read((const uibuild_xfer *)(uintptr_t)a + e, &x, sizeof(x), w)) {
                        break;
                    }
                    uibuild_string(w, x.role, 1);
                    uibuild_u64(w, x.seed);
                    uibuild_u32(w, x.amount);
                }
                break;
            }
            default:
                w->why = "spec";
                break;
        }
    }
    return !w->why;
}
/* Nonzero when AddBuildTask6's additionalinfo carries a non-empty paintmod ware ID. */
static int uibuild_task6_has_paint(uint64_t arg) {
    if (!arg) {
        return 0;
    }
    uibuild_task6info x;
    char first = 0;
    if (!read_local((const void *)(uintptr_t)arg, &x, sizeof(x)) || !x.paint) {
        return 0;
    }
    return read_local(x.paint, &first, 1) && first != 0;
}
/* A claim that takes from or gives to the player's inventory (a paint mod or build task with a paint mod). */
static int uibuild_inventory_claim(const uibuild_claim *c, uint64_t arg) {
    return c->slots == UIBUILD_SLOTS_INVENTORY || (c->slots == UIBUILD_SLOTS_INVENTORY_ARG && (arg & 0xffu)) ||
           (c->slots == UIBUILD_SLOTS_TASK6_PAINT && uibuild_task6_has_paint(arg));
}
/* The slot rule of a claim at the capture: 1 refused, with why. */
static int uibuild_slot_refusal(const uibuild_claim *c, unsigned slot, uint64_t arg, const char **why) {
    /* factions mode, slots 2+: only the construction claims, and only with the trade family's faction
     * scope */
    if (slot >= 2 && uibuild_factions && !(uibuild_claim_scoped(c) && uitrade_wanted())) {
        *why = "factions";
        return 1;
    }
    if (slot >= 2 && uibuild_inventory_claim(c, arg) && !mpp_armed) {
        *why = "inventory";
        return 1;
    } /* no scope of its own for the slot */
    return 0;
}
/* A component argument (I, i) that is another player's ship, as slot `slot` sees it (presentation/ui/replay/
 * ui_replay.h uirep_other_slot_ship): such a claim is refused at capture and skipped at the apply by every
 * client. Another player's ship is never this player's to rename, crew, sell, store, upgrade or mod. A crew
 * claim (uibuild_claim_crew) in coop is refused only on a ship another player holds a post on now. */
static int uibuild_other_ship(const uibuild_claim *c, const uint64_t *a, unsigned slot) {
    const int crew = uibuild_claim_crew(c);
    for (unsigned i = 0; c->spec[i] && i < UIBUILD_ARGS; i++) {
        if ((c->spec[i] != 'I' && c->spec[i] != 'i') || !a[i]) {
            continue;
        }
        const int other = uirep_other_slot_ship(a[i], slot);
        if (crew ? uirep_ship_held_other(a[i], slot) || (uibuild_factions && other) : other) {
            return 1;
        }
    }
    return 0;
}
/* Why a call about a lost ship (U, the first argument) is not slot `slot`'s, NULL when it is: built or given up
 * since the click, or of another company's fleet. The same on every client. */
static const char *uibuild_unit_refused(const uibuild_claim *c, uint64_t number, unsigned slot) {
    if (c->spec[0] != 'U') {
        return NULL;
    }
    void *const company = uifac_unit_company(number),
               *own = uibuild_factions && slot >= 2 ? uitrade_slot_faction(slot) : *uitrade_player_faction();
    return !company ? "gone" : company != own ? "owner" : NULL;
}
/* Appends a whole record to the open batch, flushing it first when the record does not fit: 0 = refused. */
static int uibuild_flush(const char *reason);
static int uibuild_append(unsigned kind, unsigned id, unsigned flags, const unsigned char *payload,
                          unsigned length, uibuild_writer *strings) {
    /* A different record closes this selection first, leaving unrelated calls in their own batch. */
    if (uibuild_stream.sale_records && (kind != 'N' || strcmp(uibuild_claims[id].name, "SellPlayerShip"))) {
        return -1;
    }
    const unsigned limit = uibuild_batch_limit(), head = uibuild_record_head();
    if ((!uibuild_stream.enabled && length > UINT16_MAX) || head + length > limit - UIBUILD_HEAD) {
        return 0;
    }
    if (uibuild_open_records >= uibuild_records_limit() ||
        uibuild_open_length + head + length > limit - UIBUILD_HEAD) {
        return -1;
    }
    /* A ship's order leaves room for its payment, the menu's next call: a payment names its order by the
     * place in this batch, so behind a flush it is refused and the order stands unpaid. */
    if (kind == 'N' && uibuild_claims[id].pred == UIBUILD_PRED_TOKEN && uibuild_open_records &&
        (uibuild_open_records + 1 >= uibuild_records_limit() ||
         uibuild_open_length + head + length + head + UIBUILD_PAYMENT > limit - UIBUILD_HEAD)) {
        InterlockedIncrement64(&uibuild_stream.pairs);
        return -1;
    }
    unsigned char *r = uibuild_open + uibuild_open_length;
    r[0] = (unsigned char)kind;
    r[1] = (unsigned char)id;
    r[2] = (unsigned char)flags;
    for (unsigned i = 0; i + 3 < head; i++) {
        r[3 + i] = (unsigned char)(length >> (8 * i));
    }
    memcpy(r + head, payload, length);
    uibuild_open_length += head + length;
    uibuild_open_claim[uibuild_open_records] = (unsigned char)(kind == 'N' ? id + 1 : 0);
    uibuild_tokens[uibuild_open_records] = 0;
    ++uibuild_open_records;
    if (strings) {
        memcpy(uibuild_open_pool, strings->pool, strings->pool_length);
        uibuild_open_pool_length = strings->pool_length;
        memcpy(uibuild_open_string_at, strings->string_at, sizeof(unsigned) * strings->strings);
        uibuild_open_strings = strings->strings;
    }
    return 1;
}
