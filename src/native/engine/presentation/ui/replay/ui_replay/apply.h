/* UI replay, part: the apply of the tick's native events (path_release); a reference refused out of sync. */

/* ---- A reference that differs in a game known out of sync (both builds; the refusal is the C build's) ----
 * In sync a reference that resolves to another object stops the replay (UIREP_STOP_REASON): a real fault.
 * Once Lua's split rule says 'apart' (gate.ui_replay_split('apart'): a real desync that stays) the worlds
 * differ and such a reference is expected: the slot's action of that tick is refused (none of it applies),
 * the session runs on, and Lua writes UI_REF_REFUSED and the line on the screen
 * (native_gate_ui_replay_core.lua). */
static struct {
    volatile LONG apart; /* Lua's split verdict: 1 apart */
    volatile LONG64 sections; /* native sections refused, whole */
    volatile LONG64 refs; /* references refused, native and Lua-run */
    uint64_t tick; /* the last refused section's tick, slot and kind */
    unsigned slot;
    const char *kind;
    uint64_t drop_tick; /* the slots of drop_mask: their Lua-run events of drop_tick are dropped too */
    unsigned drop_mask;
} uirep_split = {0, 0, 0, 0, 0, "-", 0, 0};
/* X4 has done the start or the stop of the autopilot the player in `slot` asked for
 * (perf/sector_owner/comes_out.rs); it said `said` to a press to take off (perf/sector_owner/trade_computer.rs). */
#ifdef X4_RUST_BRIDGE
extern void x4sown_autopilot_pressed(uint32_t slot);
extern void x4sown_takes_off(uint32_t said);
#else
static void x4sown_autopilot_pressed(uint32_t slot) {
    (void)slot;
}
static void x4sown_takes_off(uint32_t said) {
    (void)said;
}
#endif
/* A reference differs: 1 refused (the game is known apart), 0 it stops the replay. */
static __attribute__((unused)) int uirep_ref_refuse(const char *why) {
    if (!why || strcmp(why, "ui_ref_mismatch") || !InterlockedCompareExchange(&uirep_split.apart, 0, 0)) {
        return 0;
    }
    InterlockedIncrement64(&uirep_split.refs);
    return 1;
}
/* Slot k's whole section of the tick refused: counted, and its Lua-run events of the tick dropped. */
static __attribute__((unused)) void uirep_section_refused(uint64_t tick, unsigned slot, const char *kind) {
    InterlockedIncrement64(&uirep_split.sections);
    uirep_split.tick = tick;
    uirep_split.slot = slot;
    uirep_split.kind = kind ? kind : "-";
    if (uirep_split.drop_tick != tick) {
        uirep_split.drop_tick = tick;
        uirep_split.drop_mask = 0;
    }
    uirep_split.drop_mask |= 1u << (slot - 1);
}
/* Slot k's Lua-run events of the tick dropped (its native part refused). */
static __attribute__((unused)) int uirep_section_dropped(uint64_t tick, unsigned slot) {
    return uirep_split.drop_tick == tick && (uirep_split.drop_mask >> (slot - 1) & 1u);
}

#ifndef X4MP_RUST_UI_REPLAY /* this part's C; Rust: src/native/rust/engine/presentation/ui/replay */
/* ---- Apply: native events of the tick (path_release) ---- */

static unsigned char *uirep_component(uint64_t runtime) {
    void *map = NULL;
    if (!uirep_fn.find || !read_local(X4B(pnat_base, UIREP_MAP), &map, 8)) {
        return NULL;
    }
    return (unsigned char *)uirep_fn.find(map, runtime, 4);
}
/* The object by its lasting identity (ui_replay/natives_apply.rs), 0 when no one object has it. Asked when the sender's
 * runtime ID does not name it here. That can be in every game: one shot made a step apart takes IDs of its own, and until
 * the next lists are agreed every new object has another ID on one PC while the worlds are alike (a player's target was
 * set on their own PC only). It is the rule with sector loading on (each PC makes the objects of its own sectors in full)
 * and in a journal replay (test only, X4LAN_REPLAY_INPUTS=1: another build recorded it). */
#ifdef X4_RUST_BRIDGE
extern uint64_t x4replay_runtime_by_check(uint32_t check);
extern uint32_t x4perf_satt_mode(void);
#else
static __inline uint64_t x4replay_runtime_by_check(uint32_t check) {
    (void)check;
    return 0;
}
static __inline uint32_t x4perf_satt_mode(void) {
    return 0;
}
#endif
static int adapt_replay; /* core/net/adaptive.h */
/* X4 has ended this object: its life byte is 2 from the step of its end on, the same on every client. It leaves the ID
 * table only when its last handle is given up, and a client's own menus hold handles: found by its ID, it says nothing
 * about the other PCs. A wreck is not ended: its byte stays 0 and it can be clicked. */
static volatile LONG64 uirep_ended_refs; /* references found ended (ended= in the row): each PC's own number */
static int uirep_ended(const unsigned char *component) {
    unsigned char life = 0;
    if (!read_local(component + 0xd3, &life, 1) || life != 2) {
        return 0;
    }
    InterlockedIncrement64(&uirep_ended_refs);
    return 1;
}
static volatile LONG64 uirep_elsewhere; /* references found under another runtime ID than the sender's */
static volatile LONG64 uirep_strangers; /* references gone here though their ID names a living object: a stranger */
static uint64_t uirep_elsewhere_test; /* tests: the search answers this ID */
static int uirep_apart_test; /* tests: sector loading is on */
/* The object with this identity under its ID on this PC; NULL when there is none. */
static unsigned char *uirep_by_check(uint32_t check, uint64_t *runtime) {
    const uint64_t found = uirep_elsewhere_test ? uirep_elsewhere_test : check ? x4replay_runtime_by_check(check) : 0;
    unsigned char *component = found && uirep_check_of(found) == check ? uirep_component(found) : NULL;
    if (component && uirep_ended(component)) {
        return NULL;
    }
    if (component) {
        *runtime = found;
        InterlockedIncrement64(&uirep_elsewhere);
    }
    return component;
}
/* 1 = resolved, 0 = gone (the same on every client), -1 = known out of sync and the identities differ: the section is
 * refused. An object X4 has ended is gone, whether this PC still has it in the ID table or not, and before its identity
 * is asked, which it may have lost: every click, call and script event comes through here.
 * The sender's ID names another object here and no living one has the identity: gone too. At the sender nothing has that
 * ID any more, so a stop here would be this PC's alone; an object that only one PC has is the step's check to find.
 * With sector loading on a runtime ID alone names nothing: it can be a stranger's on another PC. So a reference sent
 * without an identity is gone on every PC, the sender's too, and an identity that is not here is gone, whoever has the
 * ID (at the sender an object that has just died). */
static int uirep_resolve(const unsigned char *data, uint64_t *runtime, unsigned char **component) {
    uint32_t check = 0;
    *runtime = uirep_get_ref(data, &check);
    if (check == UIREP_NAMELESS) {
        *component = NULL;
        return 0;
    }
    *component = *runtime ? uirep_component(*runtime) : NULL;
    if (*component && uirep_ended(*component)) {
        *component = NULL;
    }
    const int apart = uirep_apart_test || x4perf_satt_mode() == 2u; /* sector loading on */
    if (apart && !check) {
        *component = NULL;
        return 0;
    }
    /* Sent without an identity (check 0): an object made in that very step (a dropped lockbox), which got its identity
     * at the step's end, as on every client. */
    if (*component && (!check || uirep_check_of(*runtime) == check)) {
        return 1;
    }
    if (check) {
        unsigned char *other = uirep_by_check(check, runtime);
        if (other) {
            *component = other;
            return 1;
        }
    }
    if (!*component || adapt_replay || apart) { /* a journal replay: gone on every replaying client alike */
        *component = NULL;
        return 0;
    }
    if (InterlockedCompareExchange(&uirep_split.apart, 0, 0)) {
        return -1;
    }
    *component = NULL;
    InterlockedIncrement64(&uirep_strangers);
    return 0;
}
/* The bytes a call argument of spec letter s takes in the event, as uirep_run_native reads them. */
static unsigned uirep_spec_bytes(char s, const unsigned char *at) {
    switch (s) {
        case 'C':
        case 'I':
        case 'i':
            return UIREP_REF;
        case 'b':
            return 1;
        case 'w':
            return 4;
        case 'V':
            return 16;
        case 's':
            return 1u + at[0];
        default:
            return 0;
    }
}
/* A call's references (its spec's C, I and i), checked before any of the section applies: 0 when one
 * differs. */
static int uirep_call_refs_hold(const unsigned char *data) {
    const uirep_call_spec *c = uirep_spec_of(data[0]);
    uint64_t runtime = 0;
    unsigned char *component = NULL;
    unsigned at = 1;
    for (unsigned i = 0; c && c->spec[i]; i++) {
        char s = c->spec[i];
        if ((s == 'C' || s == 'I' || s == 'i') && uirep_resolve(data + at, &runtime, &component) < 0) {
            return 0;
        }
        at += uirep_spec_bytes(s, data + at);
    }
    return 1;
}
/* Out of sync (uirep_split.apart): the section's native references before any of it applies. NULL when
 * every one holds (or is gone), else the kind of the event whose reference differs. */
static const char *uirep_section_refs_differ(const uirep_staged *e) {
    unsigned count = e->bytes[3], at = UIREP_HEAD;
    uint64_t runtime = 0;
    unsigned char *component = NULL;
    for (unsigned i = 0; i < count; i++) {
        unsigned op = e->bytes[at];
        const unsigned char *data = e->bytes + at + 2;
        int target = op == UIREP_OP_TARGET_SET || op == UIREP_OP_TARGET_CLEAR;
        if ((target && uirep_resolve(data, &runtime, &component) < 0) ||
            (op == UIREP_OP_CALL && !uirep_call_refs_hold(data))) {
            return uirep_op_name(op);
        }
        at += 2u + e->bytes[at + 1];
    }
    return NULL;
}
static int uirep_run_native(unsigned slot, unsigned op, const unsigned char *data, const char **why) {
    uint64_t runtime = 0;
    unsigned char *component = NULL;
    switch (op) {
        case UIREP_OP_ACTIVITY_START:
            if (slot >= 2) {
                uirep_adapter_start(&pslots[slot], data[0]);
            } else {
                uirep_fn.start(NULL, data[0], data[1]);
            }
            break;
        case UIREP_OP_ACTIVITY_STOP:
            if (slot >= 2) {
                uirep_adapter_stop(&pslots[slot], data[0]);
            } else {
                uirep_fn.stop(NULL, data[0], data[1]);
            }
            break;
        case UIREP_OP_TARGET_SET:
        case UIREP_OP_TARGET_CLEAR: {
            int resolved = uirep_resolve(data, &runtime, &component);
            /* Out of the world counts as gone: when a destroyed component leaves the ID table differs. Asked before the
             * identity, which it has lost. */
            {
                unsigned char alive = 0;
                if (resolved && (!read_local(component + 0xd1, &alive, 1) || !alive)) {
                    resolved = 0;
                }
            }
            if (resolved < 0) {
                *why = "ui_ref_mismatch";
                return 0;
            }
            if (!resolved) {
                InterlockedIncrement64(&uirep_stale);
                break;
            }
            /* The stock functions also write the cycling hint: it stays what this client's UI left. */
            uint64_t hint = uirep_get_hint();
            if (op == UIREP_OP_TARGET_SET) {
                unsigned char offset[UIREP_OFFSET];
                memcpy(offset, data + UIREP_REF + 1, UIREP_OFFSET);
                uirep_fn.target_set(component + UIREP_ASSOCIATION, offset, data[UIREP_REF]);
            } else {
                uirep_fn.target_clear(component + UIREP_ASSOCIATION);
            }
            uirep_set_hint(hint);
            break;
        }
        case UIREP_OP_CALL: {
            const uirep_call_spec *c = uirep_spec_of(data[0]);
            uint64_t a[UIREP_ARGS] = {0};
            static __attribute__((aligned(16))) unsigned char vectors[UIREP_ARGS][16];
            static char strings[UIREP_ARGS][UIREP_STRING_MAX + 1];
            unsigned at = 1;
            for (unsigned i = 0; c->spec[i]; i++) {
                switch (c->spec[i]) {
                    case 'P':
                        a[i] = (uint64_t)(uintptr_t)pnat_player();
                        break;
                    case 'C':
                    case 'I': {
                        int resolved = uirep_resolve(data + at, &runtime, &component);
                        at += UIREP_REF;
                        if (resolved < 0) {
                            *why = "ui_ref_mismatch";
                            return 0;
                        }
                        if (!resolved) {
                            InterlockedIncrement64(&uirep_stale);
                            InterlockedIncrement64(&uirep_applied_native);
                            return 1;
                        }
                        a[i] = c->spec[i] == 'C' ? (uint64_t)(uintptr_t)component : runtime;
                        break;
                    }
                    case 'i': { /* 0 as sent; else as 'I' */
                        uint32_t check = 0;
                        if (!uirep_get_ref(data + at, &check) && !check) {
                            at += UIREP_REF;
                            a[i] = 0;
                            break;
                        }
                        int resolved = uirep_resolve(data + at, &runtime, &component);
                        at += UIREP_REF;
                        if (resolved < 0) {
                            *why = "ui_ref_mismatch";
                            return 0;
                        }
                        if (!resolved) {
                            InterlockedIncrement64(&uirep_stale);
                            InterlockedIncrement64(&uirep_applied_native);
                            return 1;
                        }
                        a[i] = runtime;
                        break;
                    }
                    case 'b':
                        a[i] = data[at++];
                        break;
                    case 'w': {
                        uint32_t w = 0;
                        for (unsigned b = 0; b < 4; b++) {
                            w |= (uint32_t)data[at + b] << (8 * b);
                        }
                        at += 4;
                        a[i] = w;
                        break;
                    }
                    case 'V':
                        memcpy(vectors[i], data + at, 16);
                        at += 16;
                        a[i] = (uint64_t)(uintptr_t)vectors[i];
                        break;
                    case 's': {
                        unsigned len = data[at++];
                        memcpy(strings[i], data + at, len);
                        strings[i][len] = 0;
                        at += len;
                        a[i] = (uint64_t)(uintptr_t)strings[i];
                        break;
                    }
                    default:
                        a[i] = 0;
                        break;
                }
            }
            /* Another player's ship as this player's own: refused at capture, skipped here everywhere. */
            if (uirep_call_other_ship(c->spec, data[0], a, slot)) {
                InterlockedIncrement64(&uirep_other_ship_skipped);
                break;
            }
            /* A walking slot's dock request is its way out through the airlock (players/slots/pilot_death.h
             * pvehk_*); a slot in its own spacesuit gets X4's handler, as in the plain game (0 from
             * pvehk_home_key, the tick noted). */
            if (slot >= 2 &&
                (data[0] == UIREP_H_QUICKDOCK || data[0] == UIREP_H_DOCKAT ||
                 data[0] == UIREP_H_DOCKREASON) &&
                pvehk_home_key(slot, 0xafu)) {
                InterlockedIncrement64(&uirep_calls_applied);
                break;
            }
            const uint64_t said = uirep_forward(data[0], a);
            if (data[0] == UIREP_H_AP_START || data[0] == UIREP_H_AP_STOP) {
                x4sown_autopilot_pressed(slot);
            }
            if (data[0] == UIREP_H_UNDOCK) {
                x4sown_takes_off((uint32_t)said);
            }
            if (slot == 1 && data[0] == UIREP_H_UNDOCK) {
                pveh_allow(stats.issued);
            }
            InterlockedIncrement64(&uirep_calls_applied);
            break;
        }
        case UIPEV_OP:
            if (!uipev_run(slot, data, why)) {
                return 0;
            }
            break;
        case UICS_OP:
            if (!uics_run(slot, data, why)) {
                return 0;
            }
            break;
        default:
            break;
    }
    InterlockedIncrement64(&uirep_applied_native);
    return 1;
}
static int uirep_run_section(unsigned slot, const uirep_staged *e, const char **why) {
    unsigned count = e->bytes[3], at = UIREP_HEAD;
    for (unsigned i = 0; i < count; i++) {
        unsigned op = e->bytes[at], length = e->bytes[at + 1];
        const unsigned char *data = e->bytes + at + 2;
        if (op < UIREP_OP_LUA_FIRST && !uirep_run_native(slot, op, data, why)) {
            return 0;
        }
        at += 2u + length;
    }
    return 1;
}
#endif /* X4MP_RUST_UI_REPLAY */
