/* UI replay, part: the tick's frame, the Lua-run events and their results; the soft target sweep and
 * the receipt. */

#ifndef X4MP_RUST_UI_REPLAY /* this part's C; Rust: src/native/rust/engine/presentation/ui/replay */
/* ---- Apply: the tick's frame, the Lua-run events, the results ---- */

static int uirep_has_native(const uirep_staged *e) {
    unsigned count = e->bytes[3], at = UIREP_HEAD;
    for (unsigned i = 0; i < count; i++) {
        if (e->bytes[at] < UIREP_OP_LUA_FIRST) {
            return 1;
        }
        at += 2u + e->bytes[at + 1];
    }
    return 0;
}
/* Out of sync (apply.h's uirep_split): slot k's section with a reference that differs is refused whole,
 * before any of it applies. In sync nothing is checked here: a differing reference stops at its event. */
static int uirep_refused_whole(uint64_t tick, unsigned slot, const uirep_staged *e) {
    int apart = InterlockedCompareExchange(&uirep_split.apart, 0, 0) != 0;
    const char *differs = apart ? uirep_section_refs_differ(e) : NULL;
    if (differs) {
        InterlockedIncrement64(&uirep_split.refs);
        uirep_section_refused(tick, slot, differs);
    }
    return differs != NULL;
}
static int uirep_frame_run(uint64_t tick, const char **why) {
    uirep_frame_tick = tick;
    uirep_frame_events = 0;
    uirep_frame_hash = 0;
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        const uirep_staged *e = uirep_arrived(k, tick);
        if (e) {
            uirep_frame_events += e->bytes[3];
            uirep_frame_hash = pstk_fnv(e->bytes, e->length, uirep_frame_hash ^ (UIREP_DOMAIN + k));
        }
        uirep_line_in(k, tick);
        uirep_line_out(k, tick, 1);
        e = uirep_section_now(k, tick);
        if (!e || !uirep_has_native(e)) {
            continue;
        }
        if (pdeath_armed && (pdeath_dead >> (k - 1) & 1u)) {
            InterlockedIncrement64(&uirep_stale);
            continue;
        } /* no ship: the hash stays, nothing applies */
        if (uirep_refused_whole(tick, k, e)) {
            continue;
        } /* out of sync, a reference differs: the hash stays, nothing applies */
        int scoped = k >= 2, ok = 0, left = 1, fault = 0;
        if (scoped && !uirep_fn.enter(k)) {
            *why = "ui_scope";
            return 0;
        }
        InterlockedExchange(&uirep_replaying, 1);
        __try {
            ok = uirep_run_section(k, e, why);
        } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                     : EXCEPTION_CONTINUE_SEARCH) {
            fault = 1;
        }
        InterlockedExchange(&uirep_replaying, 0);
        if (scoped) {
            left = uirep_fn.leave(k);
        }
        if (fault) {
            *why = "ui_fault";
            return 0;
        }
        if (!left) {
            *why = "ui_scope_leave";
            return 0;
        }
        if (!ok && uirep_ref_refuse(*why)) {
            uirep_section_refused(tick, k, "ui_event"); /* a family's own reference (plan events, slots) */
            continue;
        }
        if (!ok) {
            return 0;
        }
    }
    return 1;
}
static int uirep_frame(uint64_t tick, const char **why) {
    return uirep_frame_run(tick, why) || uirep_fail(*why);
}
/* The Lua-run events of this tick for the probe's frame: "slot:op:hex;...", NULL when none. */
static int uirep_lua_events(uint64_t tick, char *out, size_t capacity) {
    int n = 0;
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        uirep_line_out(k, tick, 0); /* the owner's records of this tick are done (wait.h) */
        uirep_staged *e = uirep_section_now(k, tick);
        if (!e) {
            continue;
        }
        unsigned count = e->bytes[3], at = UIREP_HEAD;
        int dropped = uirep_section_dropped(tick, k); /* its native part refused: none of it runs */
        for (unsigned i = 0; i < count; i++) {
            unsigned op = e->bytes[at], length = e->bytes[at + 1];
            if (op >= UIREP_OP_LUA_FIRST && !dropped) {
                char hex[2 * UIREP_EVENT_MAX + 1];
                pilot_hex(e->bytes + at + 2, length, hex);
                int more = snprintf(out + n, capacity - (size_t)n, "%s%u:%u:%s", n ? ";" : "", k, op, hex);
                if (more < 0 || (size_t)more >= capacity - (size_t)n) {
                    return -1;
                }
                n += more;
                InterlockedIncrement64(&uirep_applied_lua);
            }
            at += 2u + length;
        }
        e->present = 0;
    }
    return n;
}
static void uirep_result(uint64_t tick, int ok) {
    if (uirep_results_tick != tick) {
        uirep_results_tick = tick;
        uirep_results_hash = 0;
    }
    unsigned char b = (unsigned char)(ok != 0);
    uirep_results_hash = pstk_fnv(&b, 1, uirep_results_hash ^ UIREP_DOMAIN);
    if (!ok) {
        InterlockedIncrement64(&uirep_lua_errors);
    }
}
#endif /* X4MP_RUST_UI_REPLAY */
/* An image region's bytes in slot k's store (the slot's own values while no scope is open). C in both builds
 * (the slots' store layout; the Rust receipt reads it by import). */
static __attribute__((unused)) int uirep_store_read(const pslot_slot *s, unsigned rva, void *out,
                                                    unsigned size) {
    unsigned n = 0;
    if (!s->length) {
        return 0;
    }
    for (unsigned i = 0; i < VPL_REGION_COUNT; i++) {
        const vpl_region *r = &vpl_regions[i];
        if (r->base != VPL_BASE_IMAGE || !(PSLOT_CLASSES >> r->cls & 1u)) {
            continue;
        }
        if (rva >= r->offset && rva + size <= r->offset + r->size) {
            memcpy(out, s->store + n + (rva - r->offset), size);
            return 1;
        }
        n += r->size;
    }
    return 0;
}
#ifndef X4MP_RUST_UI_REPLAY /* this part's C; Rust: src/native/rust/engine/presentation/ui/replay */

/* ---- Soft targets that left the world, and the receipt ---- */

/* A soft target that left the world, at the slot's replay of the tick (slot 1 canonical, slot k inside its
 * scope). When X4 deletes a destroyed component differs by client, and the deletion tells the player's
 * scripts. So the target is cleared with X4's own clear as soon as the component is out of the world, the
 * same tick everywhere. */
static volatile LONG64 uirep_target_swept;
static void uirep_target_sweep(const unsigned char *player) {
    uint64_t target = 0;
    unsigned char alive = 1, *component = NULL;
    if (!uirep_armed || !(uirep_families & UIREP_FAMILY_TARGET) || !uirep_fn.target_clear || !player) {
        return;
    }
    if (!read_local(player + PRES_TARGET, &target, 8) || !target || !(component = uirep_component(target))) {
        return;
    }
    if (!read_local(component + 0xd1, &alive, 1) || alive) {
        return;
    }
    const uint64_t hint =
            uirep_get_hint(); /* the stock function also writes the cycling hint: this client's UI's */
    uirep_fn.target_clear(component + UIREP_ASSOCIATION);
    uirep_set_hint(hint);
    InterlockedIncrement64(&uirep_target_swept);
}
/* Diagnosis (gate.scan_trace): slot 1's soft target as each tick's receipt met it, when it changed: the raw
 * field, whether the ID resolved, the component's in-the-world byte. */
static uirep_target_trace_t uirep_target_trace[24];
static unsigned uirep_target_traced;
static void uirep_target_trace_note(uint64_t tick, uint64_t raw) {
    const unsigned char *component = raw ? uirep_component(raw) : NULL;
    unsigned char alive = 0;
    if (component) {
        read_local(component + 0xd1, &alive, 1);
    }
    const uirep_target_trace_t *last =
            uirep_target_traced ? &uirep_target_trace[(uirep_target_traced - 1) % 24u] : NULL;
    if (last && last->raw == raw && last->found == (component != NULL) && last->alive == alive) {
        return;
    }
    uirep_target_trace[uirep_target_traced++ % 24u] =
            (uirep_target_trace_t){tick, raw, component != NULL, alive};
}
static int uirep_target_trace_text(char *out, size_t capacity) {
    int n = 0;
    const unsigned first = uirep_target_traced > 24u ? uirep_target_traced - 24u : 0;
    for (unsigned i = first; i < uirep_target_traced && n >= 0 && (size_t)n < capacity; i++) {
        const uirep_target_trace_t *t = &uirep_target_trace[i % 24u];
        n += snprintf(out + n, capacity - (size_t)n, "%s%llu:%llx/%d/%d", i > first ? "," : "",
                      (unsigned long long)t->tick, (unsigned long long)t->raw, t->found, t->alive);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
static int uirep_frame_text(char *out, size_t capacity) {
    int n = snprintf(out, capacity, "PUIREP_1:%llu:%u:%016llx:%016llx", (unsigned long long)uirep_frame_tick,
                     uirep_frame_events, (unsigned long long)uirep_frame_hash,
                     (unsigned long long)(uirep_results_tick == uirep_frame_tick ? uirep_results_hash : 0));
    for (unsigned k = 1; n > 0 && (size_t)n < capacity && k <= pilot_slot_count && k <= PILOT_SLOTS; k++) {
        const unsigned char *player = k == 1 ? pnat_player() : pslots[k].player;
        int activity = 0;
        uint64_t target = 0;
        if (player) {
            read_local(player + UIREP_PLAYER_ACTIVITY, &activity, 4);
            read_local(player + PRES_TARGET, &target, 8);
        }
        if (k == 1) {
            uirep_target_trace_note(uirep_frame_tick, target);
        }
        /* Dead: 9fcd70 clears the field when someone asks, and a destroyed component leaves the ID table at a
         * moment that differs by client. So out of the world counts as no target. */
        if (target) {
            const unsigned char *component = uirep_component(target);
            unsigned char alive = 0;
            if (!component || !read_local(component + 0xd1, &alive, 1) || !alive) {
                target = 0;
            }
        }
        int more = snprintf(out + n, capacity - (size_t)n, "%s%d/%llx", k == 1 ? "|" : ",", activity,
                            (unsigned long long)target);
        if (more < 0 || (size_t)more >= capacity - (size_t)n) {
            return 0;
        }
        n += more;
        const unsigned char *ship = pilot_slots[k - 1].resolved ? pilot_slots[k - 1].object : NULL;
        if (uirep_families & (UIREP_FAMILY_AUTOPILOT | UIREP_FAMILY_DOCK | UIREP_FAMILY_WEAPONS)) {
            /* autopilot on (the bank's target, slot 1 live, slot k in its store), the ship's active groups */
            uint64_t autopilot = 0;
            int32_t groups[2] = {-2, -2};
            if (k == 1) {
                read_local(X4B(pnat_base, UIREP_AUTOPILOT), &autopilot, 8);
            } else {
                uirep_store_read(&pslots[k], UIREP_AUTOPILOT, &autopilot, 8);
            }
            if (ship) {
                read_local(ship + UIREP_GROUP_PRIMARY, groups, 8);
            }
            more = snprintf(out + n, capacity - (size_t)n, "/%d/%d.%d", autopilot != 0, groups[0], groups[1]);
            if (more < 0 || (size_t)more >= capacity - (size_t)n) {
                return 0;
            }
            n += more;
        }
        if (uirep_families & UIREP_FAMILY_FLIGHT) {
            /* the flight family: the player's flight assist, its ship's drones armed (types 2, 1, 3) */
            unsigned char assist = 0, drones[3] = {0, 0, 0};
            if (player) {
                read_local(player + UIREP_PLAYER_ASSIST, &assist, 1);
            }
            if (ship) {
                read_local(ship + UIREP_SHIP_DRONES, drones, 3);
            }
            more = snprintf(out + n, capacity - (size_t)n, "/f%u.%u%u%u", assist != 0, drones[0] != 0,
                            drones[1] != 0, drones[2] != 0);
            if (more < 0 || (size_t)more >= capacity - (size_t)n) {
                return 0;
            }
            n += more;
        }
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#endif /* X4MP_RUST_UI_REPLAY */
