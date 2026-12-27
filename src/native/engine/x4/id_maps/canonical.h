#include "x4/id_maps/banks.h"

/* The ID the next AssignNewID hands out (no bank due: free stays at 0x2000 or above), 0 none. */
static uint64_t idm_next(unsigned char *map) {
    const uint32_t head = *(volatile uint32_t *)(map + IDM_F_HEAD);
    if (!head || ((head - 1u) >> 15) >= IDM_BANKS) {
        return 0;
    }
    unsigned char *bank = idm_bank(map, (head - 1u) >> 15);
    return bank ? ((uint64_t)idm_generation(bank, (head - 1u) & 0x7fffu) << 18) | head : 0;
}
/* The empty slots in bank zero are linked in slot order. Live entries retain the same object and ID.
 * A map without a live entry becomes what a process that never used it has: there X4 makes the bank itself,
 * and its slots begin at generation 0. With a live entry they begin at 1: an ID of generation 0 names nothing,
 * and the account handle 1 stays X4's 'none' while slot 1's first object is gone. */
static int idm_rebuild(unsigned char *map, unsigned char *bank0, idm_result_t *r) {
    uint64_t digest = 0xcbf29ce484222325ULL;
    uint32_t prev = 0, used = 0, unused = 0, laid = 0;
    for (uint32_t i = 0; i < IDM_BANK_SLOTS && !laid; i++) {
        laid = idm_used(bank0, i) ? IDM_GENERATION : 0u;
    }
    for (uint32_t i = 0; i < IDM_BANK_SLOTS; i++) {
        unsigned e;
        unsigned char *g = idm_group(bank0, i, &e);
        const uint32_t slot = i + 1u;
        if (idm_used(bank0, i)) {
            ++used;
            const uint64_t id = ((uint64_t)idm_generation(bank0, i) << 18) | slot;
            for (unsigned k = 0; k < 8; k++) {
                digest ^= (id >> (8u * k)) & 0xffu;
                digest *= 0x100000001b3ULL;
            }
            continue;
        }
        volatile uint32_t *gen = (volatile uint32_t *)(g + 0x18u + (e >> 1) * 4u);
        *gen = (*gen & ~(0xffffu << ((e & 1u) * 16u))) | (laid << ((e & 1u) * 16u));
        *(volatile uint32_t *)(g + 0x1c) &= ~(0xfu << (16u + 4u * e));
        *(volatile uint64_t *)(g + (size_t)e * 8u) = prev;
        /* next filled by the slot after it */
        if (prev) {
            unsigned pe;
            unsigned char *pg = idm_group(bank0, prev - 1u, &pe);
            volatile uint64_t *p = (volatile uint64_t *)(pg + (size_t)pe * 8u);
            *p = (*p & 0xffffffffULL) | ((uint64_t)slot << 32);
        } else {
            *(volatile uint32_t *)(map + IDM_F_HEAD) = slot;
        }
        prev = slot;
        ++unused;
    }
    if (!unused) {
        *(volatile uint32_t *)(map + IDM_F_HEAD) = 0;
    }
    *(volatile uint32_t *)(map + IDM_F_TAIL) = prev;
    for (unsigned b = 1; b < IDM_BANKS; b++) {
        if (idm_bank(map, b)) {
            void *none = NULL;
            memcpy(map + IDM_F_BANKS + b * 8u, &none, 8);
            ++r->dropped;
        }
    }
    *(volatile uint64_t *)(map + IDM_F_INSERTS) = 0;
    *(volatile uint32_t *)(map + IDM_F_LIVE) = used;
    *(volatile uint32_t *)(map + IDM_F_FREE) = unused;
    *(volatile uint32_t *)(map + IDM_F_PEAK) = used;
    *(volatile uint32_t *)(map + IDM_F_GENERATION) = 0;
    r->used = used;
    r->unused = unused;
    r->used_digest = used ? digest : 0;
    r->next_after = idm_next(map);
    r->why = "canonical";
    r->done = 1;
    return 1;
}

/* Under the map's lock. 1 made canonical (or nothing to do: no bank yet, as GameClient::Init left it), 0
 * refused (r->why). */
static int idm_canon(unsigned char *map, idm_result_t *r) {
    memset(r, 0, sizeof(*r));
    r->live_before = *(volatile uint32_t *)(map + IDM_F_LIVE);
    r->free_before = *(volatile uint32_t *)(map + IDM_F_FREE);
    r->head_before = *(volatile uint32_t *)(map + IDM_F_HEAD);
    r->tail_before = *(volatile uint32_t *)(map + IDM_F_TAIL);
    r->next_before = idm_next(map);
    unsigned char *bank0 = idm_bank(map, 0);
    if (!bank0) {
        for (unsigned b = 1; b < IDM_BANKS; b++) {
            if (idm_bank(map, b)) {
                r->why = "bank_gap";
                return 0;
            }
        }
        if (r->live_before || r->free_before || r->head_before || r->tail_before) {
            r->why = "fields";
            return 0;
        }
        r->why = "fresh";
        r->done = 1;
        return 1;
    }
    for (unsigned b = 1; b < IDM_BANKS; b++) {
        unsigned char *bank = idm_bank(map, b);
        if (!bank) {
            continue;
        }
        for (uint32_t i = 0; i < idm_bank_slots(b); i++) {
            if (idm_used(bank, i)) {
                r->why = "used_above";
                r->why_bank = b;
                return 0;
            }
        }
    }
    return idm_rebuild(map, bank0, r);
}
