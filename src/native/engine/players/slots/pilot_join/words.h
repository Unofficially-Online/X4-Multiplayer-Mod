/* Pilot join, part: the seats' flags, the players' and the controllers' own words that a load does not
 * restore. */

/* The pilot tables a joiner needs at T+1 (pilot_state, steps R3 and R4).
 * Named blobs, each the raw bytes of a table of this build (both sides run the same build; the package's
 * build pins say so): "v1|<name>=<hex>|...". Ring entries only for apply ticks after T (captured before T, in
 * rows the joiner's catch-up permits do not carry). Pointers never travel: the slots' frames hold portable
 * targets; a seat's store is X4's own control banks (players/slots/virtual_players.h vpl_regions: values, the
 * autopilot target compared live first). */
typedef struct {
    const char *name;
    void *data;
    size_t size;
} pjoin_blob;
static unsigned char
        pjoin_seat_flags[PILOT_SLOTS + 1]
                        [16]; /* authority, assist[2], agent_mode, no_highway, throttle, length */
static void pjoin_seat_pack(unsigned k) {
    unsigned char *f = pjoin_seat_flags[k];
    const pslot_slot *s = &pslots[k];
    memset(f, 0, 16);
    f[0] = s->authority;
    f[1] = s->assist[0];
    f[2] = s->assist[1];
    f[3] = s->agent_mode;
    f[4] = s->no_highway;
    memcpy(f + 5, &s->throttle, 4);
    memcpy(f + 9, &s->length, 4);
}
/* P_k's own fields that the resume's rebuild (vps_make) starts at their defaults: +0x6a08 (a flag at
 * +0x6a0c), +0x6e48 and +0x6e50 (two times; -1.0 on a new player). Values only, written into the rebuilt P_k
 * after its seat. */
static const unsigned pjoin_pk_offsets[3] = {0x6a08u, 0x6e48u, 0x6e50u};
static uint64_t pjoin_pk_fields[PILOT_SLOTS + 1][3];
static void pjoin_pk_pack(void) {
    memset(pjoin_pk_fields, 0, sizeof(pjoin_pk_fields));
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        for (unsigned i = 0; pslots[k].player && i < 3; i++) {
            if (!read_local(pslots[k].player + pjoin_pk_offsets[i], &pjoin_pk_fields[k][i], 8)) {
                pjoin_pk_fields[k][i] = 0;
            }
        }
    }
}
/* Admission cannot set attention for objects the resume creates a tick later. */
static int join_attn_rebuilt(uint64_t runtime, uint64_t created);
static void pjoin_attn_rebuilt(unsigned k) {
    const pjoin_slot_rx *r = &pjoin_rx[k];
    for (unsigned i = 0; i < r->n; ++i) {
        if (r->created[i]) {
            (void)join_attn_rebuilt(r->ids[i], r->created[i]);
        }
    }
}
static void pjoin_pk_unpack(unsigned k) {
    for (unsigned i = 0; pslots[k].player && i < 3; i++) {
        memcpy(pslots[k].player + pjoin_pk_offsets[i], &pjoin_pk_fields[k][i], 8);
    }
}
static uint64_t pjoin_pctl[PILOT_SLOTS + 1][PJOIN_PCTL_WORDS + 1]; /* [k][0]: 1 when carried */
static unsigned char *pjoin_pctl_of(unsigned k) {
    return k == 1 ? pnat_controller : (k <= PILOT_SLOTS ? pslots[k].controller : NULL);
}
static void pjoin_pctl_pack(void) {
    memset(pjoin_pctl, 0, sizeof(pjoin_pctl));
    for (unsigned k = 1; k <= PILOT_SLOTS; k++) {
        unsigned char *c = pjoin_pctl_of(k);
        int ok = c != NULL;
        for (unsigned i = 0; ok && i < PJOIN_PCTL_WORDS; i++) {
            ok = read_local(c + pjoin_pctl_offsets[i], &pjoin_pctl[k][i + 1], 8);
        }
        if (ok) {
            pjoin_pctl[k][0] = 1;
        } else {
            memset(pjoin_pctl[k], 0, sizeof(pjoin_pctl[k]));
        }
    }
}
/* Diagnostic (gate.pilot_dump which 5 and 6, native_gate_pilot_dump_tick): each slot controller's first
 * PJOIN_SNAP bytes just before and just after the resume writes this blob, to set against the session's
 * controller at T. */
#define PJOIN_SNAP 0x800u
static unsigned char pjoin_snap[2][PILOT_SLOTS + 1][PJOIN_SNAP];
static int pjoin_snap_ok[2][PILOT_SLOTS + 1];
/* Some words go to slot 1 only: a rebuilt slot k's controller builds its containers in its first update, and
 * with those words its transforms came out far from the session's. Of them the three double quaternions are
 * the ULP candidates; native_gate_join_slotk_quats lets them through for slot k as well. */
static int pjoin_pctl_quat(unsigned short at) {
    return (at >= 0x428 && at < 0x448) || (at >= 0x530 && at < 0x550) || (at >= 0x5d0 && at < 0x5f0);
}
/* native_gate_join_slotk_words = mask (experiment): the slot-1-only word groups slot k takes as well. Bits: 1
 * the three double quaternions, 2 the step's dt +0x3c0, 4 +0x3f8..+0x420, 8 +0x4d8/+0x4e0, 16 the factors
 * +0x6f8..+0x710, 32 the transform copy +0x320..+0x358. */
static unsigned pjoin_pctl_group(unsigned short at) {
    if (pjoin_pctl_quat(at)) {
        return 1u;
    }
    if (at == 0x3c0) {
        return 2u;
    }
    if (at >= 0x3f8 && at <= 0x420) {
        return 4u;
    }
    if (at == 0x4d8 || at == 0x4e0) {
        return 8u;
    }
    if (at >= 0x6f8 && at <= 0x710) {
        return 16u;
    }
    if (at >= 0x320 && at <= 0x358) {
        return 32u;
    }
    return 0u;
}
static int pjoin_pctl_slot1_only(unsigned short at) {
    if (pjoin_slotk_quats && pjoin_pctl_quat(at)) {
        return 0;
    }
    if (pjoin_slotk_mask & pjoin_pctl_group(at)) {
        return 0;
    }
    return (at >= 0x320 && at <= 0x358) || at == 0x3c0 || (at >= 0x3f8 && at <= 0x430) || at == 0x440 ||
           at == 0x4d8 || at == 0x4e0 || at == 0x530 || at == 0x538 || at == 0x548 || at == 0x5d0 ||
           at == 0x5d8 || at == 0x5e8 || (at >= 0x6f8 && at <= 0x710);
}
static void pjoin_pctl_unpack(unsigned k) {
    unsigned char *c = pjoin_pctl_of(k);
    if (!c || !pjoin_pctl[k][0]) {
        return;
    }
    if (k <= PILOT_SLOTS) {
        pjoin_snap_ok[0][k] = read_local(c, pjoin_snap[0][k], PJOIN_SNAP);
    }
    for (unsigned i = 0; i < PJOIN_PCTL_WORDS; i++) {
        if (k == 1 || !pjoin_pctl_slot1_only(pjoin_pctl_offsets[i])) {
            memcpy(c + pjoin_pctl_offsets[i], &pjoin_pctl[k][i + 1], 8);
        }
    }
    if (k <= PILOT_SLOTS) {
        pjoin_snap_ok[1][k] = read_local(c, pjoin_snap[1][k], PJOIN_SNAP);
    }
}
static void pjoin_seat_unpack(unsigned k) {
    const unsigned char *f = pjoin_seat_flags[k];
    pslot_slot *s = &pslots[k];
    s->authority = f[0];
    s->assist[0] = f[1];
    s->assist[1] = f[2];
    s->agent_mode = f[3];
    s->no_highway = f[4];
    memcpy(&s->throttle, f + 5, 4);
    memcpy(&s->length, f + 9, 4);
    /* P_k's place for MD from the joiner's first step, as in the session, where a park keeps it. Without it the
     * scripts here took another friend for gone until the bodies came back (PFBODY_SETTLE ticks). */
    pfbody_place_seat(k);
}
/* P_k's offer discovery memory (player + PJOIN_OFD_MEMORY): carried in pilot_state as |ofd<k>=<hex> so
 * rebuilt guest players keep every offer they already discovered (and its exact expiry timestamp) without
 * firing PlayerDiscoveredMissionOfferEvent on the joiner alone at the next ofd_pass (Issue #35). */
static pjoin_ofd_entry pjoin_ofd[PILOT_SLOTS + 1][PJOIN_OFD_MAX];
static unsigned pjoin_ofd_count[PILOT_SLOTS + 1];
static pjoin_ofd_entry pjoin_ofd_rx[PILOT_SLOTS + 1][PJOIN_OFD_MAX];
static unsigned pjoin_ofd_rx_count[PILOT_SLOTS + 1];
static int pjoin_ofd_pack(void) {
    memset(pjoin_ofd_count, 0, sizeof(pjoin_ofd_count));
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (!(pslot_mask >> (k - 1) & 1u) || !pslots[k].player) {
            continue;
        }
        unsigned char *tree = pslots[k].player + PJOIN_OFD_MEMORY + PJOIN_OFD_TREE;
        uintptr_t self_ptr = 0, root = 0, leftmost = 0;
        uint64_t count = 0;
        if (!read_local(tree, &self_ptr, 8) || self_ptr != (uintptr_t)tree ||
            !read_local(tree + PJOIN_OFD_TREE_ROOT, &root, 8) ||
            !read_local(tree + PJOIN_OFD_TREE_LEFTMOST, &leftmost, 8) ||
            !read_local(tree + PJOIN_OFD_TREE_COUNT, &count, 8)) {
            continue;
        }
        if (!count || !root || leftmost == (uintptr_t)tree) {
            continue;
        }
        if (count > PJOIN_OFD_MAX) {
            return 0;
        }
        uintptr_t cur = leftmost;
        unsigned visited = 0, got = 0, steps = 0;
        const unsigned max_steps = (unsigned)count * 4u + 64u;
        while (cur && cur != (uintptr_t)tree && visited < count && steps < max_steps) {
            uint64_t id = 0, expiry_bits = 0;
            uintptr_t right = 0;
            if (!read_local((const void *)(cur + PJOIN_OFD_NODE_ID), &id, 8) ||
                !read_local((const void *)(cur + PJOIN_OFD_NODE_EXPIRY), &expiry_bits, 8) ||
                !read_local((const void *)(cur + PJOIN_OFD_NODE_RIGHT), &right, 8)) {
                return 0;
            }
            if (id) {
                pjoin_ofd[k][got].id = id;
                pjoin_ofd[k][got].expiry_bits = expiry_bits;
                got++;
            }
            visited++;
            if (right) {
                cur = right;
                uintptr_t left = 0;
                while (steps++ < max_steps && read_local((const void *)(cur + PJOIN_OFD_NODE_LEFT), &left, 8) &&
                       left) {
                    cur = left;
                }
            } else {
                uintptr_t p = 0;
                if (!read_local((const void *)(cur + PJOIN_OFD_NODE_PARENT), &p, 8)) {
                    return 0;
                }
                while (p && p != (uintptr_t)tree && steps++ < max_steps) {
                    uintptr_t p_left = 0;
                    if (!read_local((const void *)(p + PJOIN_OFD_NODE_LEFT), &p_left, 8)) {
                        return 0;
                    }
                    if (p_left == cur) {
                        break;
                    }
                    cur = p;
                    if (!read_local((const void *)(p + PJOIN_OFD_NODE_PARENT), &p, 8)) {
                        return 0;
                    }
                }
                cur = p;
            }
        }
        if (visited != count || cur != (uintptr_t)tree) {
            return 0;
        }
        pjoin_ofd_count[k] = got;
    }
    return 1;
}
/* Restores slot k's received OFD_MEMORY entries via X4's memory->vtable[+0x08] (Add without MD event,
 * registers listener 0x102 on MissionManager for universe->player when called inside pslot_enter(k)), then
 * writes the exact serialized expiry timestamp into each inserted RB-tree node. */
static void pjoin_ofd_unpack(unsigned k) {
    unsigned char *player = k >= 2 && k <= PILOT_SLOTS ? pslots[k].player : NULL;
    const unsigned count = k >= 2 && k <= PILOT_SLOTS ? pjoin_ofd_rx_count[k] : 0u;
    if (!player || !count || count > PJOIN_OFD_MAX) {
        return;
    }
    unsigned char *memory = player + PJOIN_OFD_MEMORY;
    unsigned char *vtable = NULL;
    pjoin_ofd_add_fn add_fn = NULL;
    if (!read_local(memory, &vtable, 8) || !vtable ||
        !read_local(vtable + PJOIN_OFD_MEMORY_ADD, &add_fn, 8) || !add_fn) {
        return;
    }
    unsigned char *tree = memory + PJOIN_OFD_TREE;
    for (unsigned i = 0; i < count; i++) {
        const uint64_t id = pjoin_ofd_rx[k][i].id;
        const uint64_t expiry_bits = pjoin_ofd_rx[k][i].expiry_bits;
        if (!id) {
            continue;
        }
        (void)add_fn(memory, id, 60.0);
        uintptr_t cur = 0;
        if (!read_local(tree + PJOIN_OFD_TREE_ROOT, &cur, 8)) {
            continue;
        }
        for (unsigned step = 0; cur && step < 64u; step++) {
            uint64_t key = 0;
            if (!read_local((const void *)(cur + PJOIN_OFD_NODE_ID), &key, 8)) {
                break;
            }
            if (key == id) {
                memcpy((unsigned char *)cur + PJOIN_OFD_NODE_EXPIRY, &expiry_bits, 8);
                break;
            }
            uintptr_t next = 0;
            const unsigned branch = id < key ? PJOIN_OFD_NODE_LEFT : PJOIN_OFD_NODE_RIGHT;
            if (!read_local((const void *)(cur + branch), &next, 8)) {
                break;
            }
            cur = next;
        }
    }
}
