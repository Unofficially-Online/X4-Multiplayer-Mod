/* Hit native, part: X4 reads (the registry lookup, bullets, ships and their read banks, the game clock). */

static void *hitn_find(uint64_t runtime) {
    void *map = NULL;
    if (hitn_find_override) {
        return hitn_find_override(NULL, runtime, 4);
    }
    if (!runtime || !read_local(X4P(HITN_MAP), &map, 8) || !map) {
        return NULL;
    }
    return ((hitn_find_fn)(X4P(HITN_FIND)))(map, runtime, 4);
}
#include "core/v3_probe.h"
static int sample_copy_guarded(uint8_t *dest, const unsigned char *source, size_t bytes); /* core/gate/reads.h */
/* X4MP_V3_PROBE part 1: a plain store that fails on a fault, where the way before asks Windows (a system call a hit).
 * Compared: the store first, then Windows' write, the bytes and the answers of both. */
static int hitn_write(void *destination, const void *source, size_t bytes) {
    SIZE_T done = 0;
    const int way = x4_v3_probe(V3_PROBE_HITS);
    unsigned char stored[8] = {0};
    int plain = 0;
    if (way) {
        plain = destination && sample_copy_guarded((uint8_t *)destination, (const unsigned char *)source, bytes);
        if (way == 2) {
            x4_v3_probe_count(V3_PROBE_HITS, -1);
            return plain;
        }
        plain = plain && bytes <= sizeof(stored) && read_local(destination, stored, bytes);
    }
    const int written = destination &&
                        WriteProcessMemory(GetCurrentProcess(), destination, source, bytes, &done) &&
                        done == bytes;
    if (way) {
        x4_v3_probe_count(V3_PROBE_HITS, plain == written && (!plain || !memcmp(stored, source, bytes)));
    }
    return written;
}
static int hitn_vtable_is(const unsigned char *object, unsigned rva) {
    uintptr_t vtable = 0;
    return object && read_local(object, &vtable, 8) &&
           pslot_canonical_vtable(vtable) == (uintptr_t)(X4P(rva));
}
static int uitrade_ship_given(unsigned slot, const unsigned char *ship); /* included later: ui_trade/factions.h */
/* Slot (1..N) of the resolved pilot slot ship that contains component, else 0. A ship its player gave away is not theirs. An absent slot's ship
 * (hot join) is nobody's before its handover: its hits stay native, as any ship's, and it claims none. */
static unsigned hitn_slot_of(unsigned char *component) {
    for (unsigned depth = 0; component && depth < HITN_DEPTH; depth++) {
        for (unsigned i = 0; i < pilot_slot_count; i++) {
            if (pilot_slots[i].resolved && pilot_slots[i].object == component &&
                !uitrade_ship_given(i + 1, component)) {
                return pilot_slot_present(i + 1, stats.issued) ? i + 1 : 0;
            }
        }
        unsigned char *parent = NULL;
        if (!x4_component_read_parent_at(component, &parent, 8) || parent == component) {
            return 0;
        }
        component = parent;
    }
    return 0;
}
/* The read bank of a ship driven by a navigation/player controller. */
static int hitn_bank(unsigned char *ship, float bank[24]) {
    unsigned char *controller = NULL, *slots = NULL;
    unsigned index = 2;
    return ship && read_local(ship + 0x200, &controller, 8) && controller &&
           (hitn_vtable_is(controller, HITN_NAV_VTABLE) || hitn_vtable_is(controller, HITN_PLAYER_VTABLE)) &&
           read_local(controller + 0x30, &slots, 8) && slots && read_local(X4P(0x38f4ee4), &index, 4) &&
           index < 2 && read_local(slots + index * 0x1a0, bank, 24 * sizeof(float));
}
/* The ship (component with a read bank) that contains component. */
static unsigned char *hitn_ship_of(unsigned char *component) {
    float bank[24];
    for (unsigned depth = 0; component && depth < HITN_DEPTH; depth++) {
        if (hitn_bank(component, bank)) {
            return component;
        }
        unsigned char *parent = NULL;
        if (!read_local(component + 0x70, &parent, 8) || parent == component) {
            return NULL;
        }
        component = parent;
    }
    return NULL;
}
static uint64_t hitn_runtime(const unsigned char *object) {
    uint64_t id = 0;
    return object && read_local(object + 8, &id, 8) ? id : 0;
}
static uint64_t hitn_runtime_of(uint64_t portable) {
    /* A slot ship built after a death answers to the slot's saved ID (players/slots/pilot_death.h). */
    for (unsigned i = 0; portable && i < pilot_slot_count; i++) {
        if (pilot_slots[i].renewed && pilot_slots[i].saved == portable) {
            return pilot_slots[i].runtime;
        }
    }
    uint64_t created = created_runtime_of(portable);
    return created ? created : pilot_reverse(portable);
}
/* Bullet facts: defaults via the native getter (a lookup by macro). */
static int hitn_bullet_flags(unsigned char *bullet, unsigned *flags, unsigned *limit) {
    uintptr_t macro = 0;
    unsigned char *defaults = NULL, beam = 0;
    unsigned hits_limit = 0;
    if (!read_local(bullet + 0x60, &macro, 8)) {
        return 0;
    }
    defaults = ((hitn_defaults_fn)(X4P(HITN_DEFAULTS)))(macro);
    if (!defaults || !read_local(defaults + 0x4a0, &beam, 1) ||
        !read_local(defaults + 0x354, &hits_limit, 4)) {
        return 0;
    }
    *flags = (beam ? HITN_BEAM : 0) | (hits_limit > 1 ? HITN_PIERCE : 0);
    *limit = hits_limit;
    return 1;
}
/* Position (zone frame, as the native controller extrapolates it) and velocity. */
static int hitn_bullet_motion(unsigned char *bullet, double now, float position[3], float velocity[3]) {
    unsigned char *controller = NULL;
    float start[3];
    double t0 = 0;
    if (!read_local(bullet + 0x200, &controller, 8) || !hitn_vtable_is(controller, HITN_LINEAR_VTABLE) ||
        !read_local(controller + 0x20, start, 12) || !read_local(controller + 0x60, &t0, 8) ||
        !read_local(controller + 0x80, velocity, 12)) {
        return 0;
    }
    float dt = (float)(now - t0);
    for (unsigned i = 0; i < 3; i++) {
        position[i] = dt * velocity[i] + start[i];
        if (!isfinite(position[i]) || !isfinite(velocity[i])) {
            return 0;
        }
    }
    return 1;
}
static double hitn_now(void) {
    if (hitn_now_override) {
        return hitn_now_override;
    }
    void **slots = *(void ***)((unsigned char *)NtCurrentTeb() + 0x58);
    double now = 0;
    if (!slots || !slots[0] || !read_local((unsigned char *)slots[0] + 0x300, &now, 8)) {
        return 0;
    }
    return now;
}
