/* Pilot join modules: the per-slot modules' state at the join save T, carried to the joiner.
 * The saver packs each slot's death record, leased guns, UI replay queues and staged sections, staged hit
 * claims, posts and pending starts; the joiner checks them before R1 and applies them after R4.
 * Turn on: with pilot_join (native_gate_join_in_window, set in games with open slots).
 * Limits: a slot dead or in its suit, missiles in flight or a gun the simulation holds refuse it (stop 91).
 * History: docs/native/history/pilot_join.md */

#ifndef X4MP_RUST_PILOT_JOIN_MODULES /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * The package's entries after R3/R4's: m5 (one record of every slot's module state), dh (slot 1's held keys),
 * urK_I (the UI replay's staged sections due after T), hrI (the hit claims staged for after T) and hc (the
 * consumed projectile keys), pe (T and the pilots' ledger through T, while pilot early is on: it runs from the
 * session's first step, so a joiner that began its own would refuse the first record it checks), uf (the faction
 * records run since the first step: their hash, which the receipt compares, and X4's ID for each token), cs (the number
 * of the last call or notice started, which an answer names, and each slot's long-range scan being charged), uxK (slot
 * K + 1's faction record of which some parts had come by T: the joiner sees only the rest), bd (T and the ships that
 * left a dock in it: they keep the dock's speed limit one step longer, body_pose/dock_contact.h), b1 (T and what player
 * 1's hands hold: X4's bank of the stick, keys and throttle, and the rest of the controller, hands.h), tg (T and what
 * each player has selected, targets.h), st (T, the number the next rule of each kind gets and the own settings of slots
 * 2..8, settings.h), fr (T and the object in whose frame each player's ship is held, frames.h).
 * The joiner binds each leased gun to its own object by runtime ID, takes the
 * session's ID for a slot ship built after the load, and takes every slot's post and start as pending.
 * Included after presentation/ui/replay/ui_replay.h, for the UI replay's types. */

/* Entry points (all called by players/slots/pilot_join.h).
 *   pjoin_m5_put(out, capacity, n, t)          the saver in frame T: its entries after R3/R4's
 *   pjoin_m5_reset()                           the joiner, before it parses the package
 *   pjoin_m5_get(name, length, value, chars)   the joiner's parse, per entry: 1 taken, 0 refused, -1 not R5's
 *   pjoin_m5_complete(t)                       the joiner: every needed entry seen and consistent
 *   pjoin_m5_check()                           the joiner before R1: every refusal; guns bound to its objects
 *   pjoin_m5_adopt_ships()                     the joiner after the checks: slot ships built after the load
 *   pjoin_m5_apply()                           the joiner after R4: the checked state in
 *   pjoin_m5_foot_state()                      pilot_join, tests: slot 1's foot state at T, as carried */

/* Switches: none of its own; it runs with pilot_join's join inside the window (native_gate_join_in_window).
 * Stop: the pilot stop 91 (stage join_resume); the why is pjoin_resume_why (status join_resume=):
 *   state_m5, state_ui, state_hit, state_ledger, state_faction, state_calls, state_docks, state_hands,
 *   state_targets, state_settings, state_frames, state_missing
 *   m5_version, modules_armed, death_at_T, slot_ship_missing, missiles_at_T, foot_at_T, post_name,
 *   post_unknown, start_kind, fire_count, fire_foreign, fire_gun, fire_controller, hit_ring, frame_object   the checks
 *   slot_ship_unresolved                           the adoption of a slot ship */

#include "players/slots/pilot_join_modules/types.h"
static unsigned char pjoin_dh_rx[2][512]; /* dh: slot 1's held keys (pdeath_held) */
static int pjoin_m5_seen, pjoin_dh_seen;
static uint64_t pjoin_pe_rx[2]; /* pe: T, the pilots' ledger through T (players/input/pilot_early.h) */
static int pjoin_pe_seen;
typedef struct {
    uint64_t hash;
    uint32_t count, next;
    uifac_mapping map[UIFAC_TOKENS];
} pjoin_uf;
static pjoin_uf pjoin_uf_tx, pjoin_uf_rx; /* uf: players/factions/ui_faction's hash and token table at T */
static int pjoin_uf_seen;
typedef struct {
    uint32_t seq, count, next, length;
    unsigned char buf[UIFAC_RECORD_MAX];
} pjoin_ux;
static pjoin_ux pjoin_ux_tx, pjoin_ux_rx[PILOT_SLOTS]; /* uxK: the record's parts so far; count 0: none */
#define PJOIN_BD_MAX 257u
static uint64_t pjoin_bd_tx[PJOIN_BD_MAX], pjoin_bd_rx[PJOIN_BD_MAX]; /* bd: T, then the ships' IDs */
static unsigned pjoin_bd_count;
static unsigned bpose_departed_at(uint64_t tick, uint64_t *ids, unsigned capacity); /* below, body_pose */
static int bpose_departing(uint64_t id, uint64_t tick, int undock);
typedef struct {
    uint32_t calls, pad;
    scl_slot_t scan[PILOT_SLOTS];
} pjoin_cs;
static pjoin_cs pjoin_cs_tx, pjoin_cs_rx; /* cs: md_media's last number, scan_long's slots at T */
static int pjoin_cs_seen;
static uint32_t pjoin_m5_foot_state(void) {
    return pjoin_m5_seen ? pjoin_m5_rx.foot_state : PFOOT_SEATED;
}
static uirep_staged pjoin_ui_ring[PILOT_SLOTS][UIREP_RING]; /* urK_I */
/* hrI: the hit claims staged for a tick after T, by ring index; hc: the consumed projectile keys. */
static uint64_t pjoin_hit_tick[HIT_RING];
static unsigned pjoin_hit_count[HIT_RING];
static hit_staged pjoin_hit_ring[HIT_RING][HIT_STAGED_MAX];
static uint64_t pjoin_hit_consumed[HIT_CONSUMED_CAP];
static unsigned pjoin_hit_consumed_count;
static int pjoin_m5_refuse(const char *why) {
    pjoin_resume_why = why;
    return 0;
}
#include "players/slots/pilot_join_modules/c_shared.h"
#include "x4/input/walker_floor.h"
#include "players/slots/pilot_join_modules/walk.h"
#include "players/slots/pilot_join_modules/hands.h" /* b1 */
#include "players/slots/pilot_join_modules/targets.h" /* tg */
#include "players/slots/pilot_join_modules/settings.h" /* st */
#include "players/slots/pilot_join_modules/frames.h" /* fr */
/* pjoin_ships_adopted (status adopted_ships=) is players/slots/pilot_join.h's (session.h). */

/* ---- The saver ---- */

static unsigned pjoin_m5_armed(void) {
    return (pdeath_armed ? 1u : 0u) | (pfire_armed ? 2u : 0u) | (pfoot_armed ? 4u : 0u) |
           (pfslot_armed ? 8u : 0u) | (uirep_armed ? 16u : 0u) | (hitn_armed ? 32u : 0u) |
           (prat_on ? 128u : 0u) | (prat_first ? 256u : 0u);
}
static void pjoin_m5_pack(pjoin_m5 *m) {
    memset(m, 0, sizeof(*m));
    m->version = PJOIN_M5_VERSION;
    m->armed = pjoin_m5_armed();
    m->death_delay = pdeath_delay;
    m->death_suit = (uint32_t)pdeath_suit;
    m->death_dead = pdeath_dead;
    m->death_released = pdeath_released;
    m->death_retired = pdeath_retired;
    m->vehicle_suit = pveh_in_suit != 0;
    m->vehicle_until[0] = pveh_allow_until;
    m->vehicle_until[1] = pveh_aboard_until;
    m->foot_state = pfoot_armed ? pfoot_state : PFOOT_SEATED;
    m->dropped = pilot_dropped;
    memcpy(m->drop_from, pilot_drop_from, sizeof(m->drop_from));
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        /* on foot, or at a post of another ship: not carried yet (foot_at_T) */
        if ((pfslot_armed && pfslots[k].walking) || pslots[k].aboard) {
            m->walking |= 1u << (k - 1);
        }
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (pslots[k].seated) {
            if (pslots[k].at_post &&
                !pslot_post_name(pslots[k].at_post, m->post[k - 1], sizeof(m->post[k - 1]))) {
                m->post[k - 1][0] = 0;
            }
        } else {
            memcpy(m->post[k - 1], pslot_start_post[k], sizeof(m->post[k - 1]));
        }
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        m->start[k - 1].kind = pstart[k].kind;
        m->start[k - 1].id = pstart[k].id;
        memcpy(m->start[k - 1].place, pstart[k].place, sizeof(pstart[k].place));
        memcpy(m->start[k - 1].post, pstart[k].post, sizeof(pstart[k].post));
    }
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        m->runtime[i] = pilot_slots[i].runtime;
        memcpy(&m->death[i], &pdeath_slots[i], sizeof(pdeath_slot));
        if (pfire_missiles[i].shooting) {
            m->missiles |= 1u << i;
        }
        const pfire_slot *f = &pfire_slots[i];
        pjoin_fire_tx *x = &m->fire[i];
        x->leased = f->leased;
        x->count = f->count;
        x->empty = f->empty;
        x->group = f->group;
        for (unsigned g = 0; g < f->count && g < PFIRE_GUNS; g++) {
            x->runtime[g] = f->guns[g].runtime;
            x->flag[g] = f->guns[g].flag;
            x->foreign[g] = f->guns[g].foreign;
        }
    }
    m->q_count = uirep_q_alias_count;
    memcpy(m->q_applied, uirep_q_applied, sizeof(m->q_applied));
    memcpy(m->q, uirep_q_aliases, sizeof(m->q));
}
/* The saver: the entries after R3/R4's (players/slots/pilot_join.h pjoin_tables_state); the new length, -1
 * when it does not fit. */
static int pjoin_m5_put(char *out, size_t capacity, int n, uint64_t t) {
    static pjoin_m5 m;
    static unsigned char hit[16 + HIT_STAGED_MAX * sizeof(hit_staged)];
    pjoin_m5_pack(&m);
    n += snprintf(out + n, capacity - (size_t)n, "|m5=");
    if (n <= 0 || (size_t)n >= capacity ||
        (n = pjoin_hex_put(out, capacity, n, (const unsigned char *)&m, sizeof(m))) < 0) {
        return -1;
    }
    n += snprintf(out + n, capacity - (size_t)n, "|dh=");
    if (n <= 0 || (size_t)n >= capacity ||
        (n = pjoin_hex_put(out, capacity, n, &pdeath_held[0][0], sizeof(pdeath_held))) < 0) {
        return -1;
    }
    if (pilot_early) {
        const uint64_t pe[2] = {t, pearly_state};
        uint32_t noted = 0;
        if (pearly_state && !pearly_ledger_at(t, &noted)) {
            return -1; /* the ledger is not T's: a joiner would stop at its first checked record */
        }
        n += snprintf(out + n, capacity - (size_t)n, "|pe=");
        if (n <= 0 || (size_t)n >= capacity ||
            (n = pjoin_hex_raw(out, capacity, n, (const unsigned char *)pe, sizeof(pe))) < 0) {
            return -1;
        }
    }
    memset(&pjoin_cs_tx, 0, sizeof(pjoin_cs_tx));
    pjoin_cs_tx.calls = mdv_seq;
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        pjoin_cs_tx.scan[i].charging = scl_slots[i].charging;
        pjoin_cs_tx.scan[i].held = scl_slots[i].held;
        pjoin_cs_tx.scan[i].start = scl_slots[i].start;
        pjoin_cs_tx.scan[i].duration = scl_slots[i].duration;
    }
    n += snprintf(out + n, capacity - (size_t)n, "|cs=");
    if (n <= 0 || (size_t)n >= capacity ||
        (n = pjoin_hex_put(out, capacity, n, (const unsigned char *)&pjoin_cs_tx, sizeof(pjoin_cs_tx))) < 0) {
        return -1;
    }
    pjoin_b1_pack(t);
    n += snprintf(out + n, capacity - (size_t)n, "|b1=");
    if (n <= 0 || (size_t)n >= capacity ||
        (n = pjoin_hex_put(out, capacity, n, (const unsigned char *)&pjoin_b1_tx, sizeof(pjoin_b1_tx))) < 0) {
        return -1;
    }
    pjoin_tg_pack(t);
    n += snprintf(out + n, capacity - (size_t)n, "|tg=");
    if (n <= 0 || (size_t)n >= capacity ||
        (n = pjoin_hex_put(out, capacity, n, (const unsigned char *)&pjoin_tg_tx, sizeof(pjoin_tg_tx))) < 0) {
        return -1;
    }
    pjoin_st_pack(t);
    n += snprintf(out + n, capacity - (size_t)n, "|st=");
    if (n <= 0 || (size_t)n >= capacity ||
        (n = pjoin_hex_put(out, capacity, n, (const unsigned char *)&pjoin_st_tx, sizeof(pjoin_st_tx))) < 0) {
        return -1;
    }
    pjoin_fr_pack(t);
    n += snprintf(out + n, capacity - (size_t)n, "|fr=");
    if (n <= 0 || (size_t)n >= capacity ||
        (n = pjoin_hex_put(out, capacity, n, (const unsigned char *)&pjoin_fr_tx, sizeof(pjoin_fr_tx))) < 0) {
        return -1;
    }
    if (uifac_armed) {
        memset(&pjoin_uf_tx, 0, sizeof(pjoin_uf_tx));
        pjoin_uf_tx.hash = uifac_hash;
        pjoin_uf_tx.count = uifac_map_count;
        pjoin_uf_tx.next = uifac_map_next;
        memcpy(pjoin_uf_tx.map, uifac_map, sizeof(pjoin_uf_tx.map));
        n += snprintf(out + n, capacity - (size_t)n, "|uf=");
        if (n <= 0 || (size_t)n >= capacity ||
            (n = pjoin_hex_put(out, capacity, n, (const unsigned char *)&pjoin_uf_tx, sizeof(pjoin_uf_tx))) <
                    0) {
            return -1;
        }
    }
    for (unsigned k = 0; uifac_armed && k < PILOT_SLOTS; k++) {
        const uifac_rx *x = &uifac_rx_slot[k];
        if (x->state == UIFAC_RX_IDLE) {
            continue;
        }
        if (x->state != UIFAC_RX_PARTS || x->length > sizeof(x->buf)) {
            return -1; /* whole, but not run: no state of a finished step */
        }
        memset(&pjoin_ux_tx, 0, sizeof(pjoin_ux_tx));
        pjoin_ux_tx.seq = x->seq;
        pjoin_ux_tx.count = x->count;
        pjoin_ux_tx.next = x->next;
        pjoin_ux_tx.length = x->length;
        memcpy(pjoin_ux_tx.buf, x->buf, x->length);
        n += snprintf(out + n, capacity - (size_t)n, "|ux%u=", k);
        if (n <= 0 || (size_t)n >= capacity ||
            (n = pjoin_hex_put(out, capacity, n, (const unsigned char *)&pjoin_ux_tx, sizeof(pjoin_ux_tx))) <
                    0) {
            return -1;
        }
    }
    for (unsigned k = 0; k < PILOT_SLOTS; k++) {
        for (unsigned i = 0; i < UIREP_RING; i++) {
            const uirep_staged *e = &uirep_ring[k][i];
            if (!e->present || e->tick <= t) {
                continue;
            }
            n += snprintf(out + n, capacity - (size_t)n, "|ur%u_%u=", k, i);
            if (n <= 0 || (size_t)n >= capacity ||
                (n = pjoin_hex_raw(out, capacity, n, (const unsigned char *)e, sizeof(*e))) < 0) {
                return -1;
            }
        }
    }
    for (unsigned i = 0; i < HIT_RING; i++) {
        const unsigned count = hit_stage_count[i];
        if (hit_stage_tick[i] <= t || !count || count > HIT_STAGED_MAX) {
            continue;
        }
        memset(hit, 0, sizeof(hit));
        memcpy(hit, &hit_stage_tick[i], 8);
        memcpy(hit + 8, &count, 4);
        memcpy(hit + 16, hit_stage_ring[i], count * sizeof(hit_staged));
        n += snprintf(out + n, capacity - (size_t)n, "|hr%u=", i);
        if (n <= 0 || (size_t)n >= capacity ||
            (n = pjoin_hex_raw(out, capacity, n, hit, 16 + count * sizeof(hit_staged))) < 0) {
            return -1;
        }
    }
    pjoin_bd_tx[0] = t;
    const unsigned departed = bpose_departed_at(t, pjoin_bd_tx + 1, PJOIN_BD_MAX - 1u);
    if (departed) {
        n += snprintf(out + n, capacity - (size_t)n, "|bd=");
        if (n <= 0 || (size_t)n >= capacity ||
            (n = pjoin_hex_raw(out, capacity, n, (const unsigned char *)pjoin_bd_tx, (departed + 1u) * 8u)) <
                    0) {
            return -1;
        }
    }
    if (hit_consumed_count && hit_consumed_count <= HIT_CONSUMED_CAP) {
        n += snprintf(out + n, capacity - (size_t)n, "|hc=");
        if (n <= 0 || (size_t)n >= capacity ||
            (n = pjoin_hex_raw(out, capacity, n, (const unsigned char *)hit_consumed,
                               hit_consumed_count * 8u)) < 0) {
            return -1;
        }
    }
    return n > 0 && (size_t)n < capacity ? n : -1;
}

/* ---- The joiner's parse ---- */

static void pjoin_m5_reset(void) {
    memset(&pjoin_m5_rx, 0, sizeof(pjoin_m5_rx));
    memset(pjoin_dh_rx, 0, sizeof(pjoin_dh_rx));
    memset(pjoin_pe_rx, 0, sizeof(pjoin_pe_rx));
    memset(&pjoin_uf_rx, 0, sizeof(pjoin_uf_rx));
    memset(&pjoin_cs_rx, 0, sizeof(pjoin_cs_rx));
    memset(pjoin_ux_rx, 0, sizeof(pjoin_ux_rx));
    memset(&pjoin_b1_rx, 0, sizeof(pjoin_b1_rx));
    memset(&pjoin_tg_rx, 0, sizeof(pjoin_tg_rx));
    memset(&pjoin_st_rx, 0, sizeof(pjoin_st_rx));
    memset(&pjoin_fr_rx, 0, sizeof(pjoin_fr_rx));
    pjoin_m5_seen = pjoin_dh_seen = pjoin_pe_seen = pjoin_uf_seen = pjoin_cs_seen = pjoin_b1_seen = 0;
    pjoin_tg_seen = pjoin_st_seen = pjoin_fr_seen = 0;
    memset(pjoin_ui_ring, 0, sizeof(pjoin_ui_ring));
    memset(pjoin_hit_tick, 0, sizeof(pjoin_hit_tick));
    memset(pjoin_hit_count, 0, sizeof(pjoin_hit_count));
    pjoin_hit_consumed_count = 0;
    pjoin_bd_count = 0;
}
/* The joiner's parse, one entry: 1 taken, 0 refused (pjoin_resume_why), -1 not an R5 name. */
static int pjoin_m5_get(const char *name, size_t length, const char *value, size_t chars) {
    unsigned k = 0, i = 0;
    int used = 0;
    if (length == 2 && !memcmp(name, "m5", 2)) {
        if (pjoin_m5_seen ||
            !pjoin_hex_get(value, chars, (unsigned char *)&pjoin_m5_rx, sizeof(pjoin_m5_rx))) {
            return pjoin_m5_refuse("state_m5");
        }
        pjoin_m5_seen = 1;
        return 1;
    }
    if (length == 2 && !memcmp(name, "dh", 2)) {
        if (pjoin_dh_seen || !pjoin_hex_get(value, chars, &pjoin_dh_rx[0][0], sizeof(pjoin_dh_rx))) {
            return pjoin_m5_refuse("state_m5");
        }
        pjoin_dh_seen = 1;
        return 1;
    }
    if (length == 2 && !memcmp(name, "pe", 2)) {
        if (pjoin_pe_seen ||
            !pjoin_hex_get(value, chars, (unsigned char *)pjoin_pe_rx, sizeof(pjoin_pe_rx))) {
            return pjoin_m5_refuse("state_ledger");
        }
        pjoin_pe_seen = 1;
        return 1;
    }
    if (length == 2 && !memcmp(name, "cs", 2)) {
        if (pjoin_cs_seen ||
            !pjoin_hex_get(value, chars, (unsigned char *)&pjoin_cs_rx, sizeof(pjoin_cs_rx))) {
            return pjoin_m5_refuse("state_calls");
        }
        pjoin_cs_seen = 1;
        return 1;
    }
    if (length == 2 && !memcmp(name, "b1", 2)) {
        if (pjoin_b1_seen ||
            !pjoin_hex_get(value, chars, (unsigned char *)&pjoin_b1_rx, sizeof(pjoin_b1_rx))) {
            return pjoin_m5_refuse("state_hands");
        }
        pjoin_b1_seen = 1;
        return 1;
    }
    if (length == 2 && !memcmp(name, "tg", 2)) {
        if (pjoin_tg_seen ||
            !pjoin_hex_get(value, chars, (unsigned char *)&pjoin_tg_rx, sizeof(pjoin_tg_rx))) {
            return pjoin_m5_refuse("state_targets");
        }
        pjoin_tg_seen = 1;
        return 1;
    }
    if (length == 2 && !memcmp(name, "st", 2)) {
        if (pjoin_st_seen ||
            !pjoin_hex_get(value, chars, (unsigned char *)&pjoin_st_rx, sizeof(pjoin_st_rx)) ||
            !pjoin_st_sound(&pjoin_st_rx)) {
            return pjoin_m5_refuse("state_settings");
        }
        pjoin_st_seen = 1;
        return 1;
    }
    if (length == 2 && !memcmp(name, "fr", 2)) {
        if (pjoin_fr_seen ||
            !pjoin_hex_get(value, chars, (unsigned char *)&pjoin_fr_rx, sizeof(pjoin_fr_rx))) {
            return pjoin_m5_refuse("state_frames");
        }
        pjoin_fr_seen = 1;
        return 1;
    }
    if (length == 2 && !memcmp(name, "uf", 2)) {
        if (pjoin_uf_seen ||
            !pjoin_hex_get(value, chars, (unsigned char *)&pjoin_uf_rx, sizeof(pjoin_uf_rx)) ||
            pjoin_uf_rx.count > UIFAC_TOKENS || pjoin_uf_rx.next >= UIFAC_TOKENS) {
            return pjoin_m5_refuse("state_faction");
        }
        pjoin_uf_seen = 1;
        return 1;
    }
    if (length == 2 && !memcmp(name, "bd", 2)) {
        if (pjoin_bd_count || chars < 32 || chars % 16 || chars / 16 > PJOIN_BD_MAX ||
            !pjoin_hex_get(value, chars, (unsigned char *)pjoin_bd_rx, chars / 2)) {
            return pjoin_m5_refuse("state_docks");
        }
        pjoin_bd_count = (unsigned)(chars / 16) - 1u;
        return 1;
    }
    if (length == 2 && !memcmp(name, "hc", 2)) {
        if (pjoin_hit_consumed_count || !chars || chars % 16 || chars / 16 > HIT_CONSUMED_CAP ||
            !pjoin_hex_get(value, chars, (unsigned char *)pjoin_hit_consumed, chars / 2)) {
            return pjoin_m5_refuse("state_hit");
        }
        pjoin_hit_consumed_count = (unsigned)(chars / 16);
        return 1;
    }
    if (length == 3 && name[0] == 'u' && name[1] == 'x') {
        k = (unsigned)(name[2] - '0');
        pjoin_ux *x = k < PILOT_SLOTS ? &pjoin_ux_rx[k] : NULL;
        if (!x || x->count || !pjoin_hex_get(value, chars, (unsigned char *)x, sizeof(*x)) ||
            x->count > UIFAC_PARTS_MAX || !x->next || x->next >= x->count || x->seq > 255u ||
            x->length > sizeof(x->buf) || x->length > x->next * UIFAC_PART_DATA) {
            return pjoin_m5_refuse("state_faction");
        }
        return 1;
    }
    if (length > 2 && name[0] == 'u' && name[1] == 'r') {
        if (sscanf(name, "ur%u_%u%n", &k, &i, &used) != 2 || (size_t)used != length || k >= PILOT_SLOTS ||
            i >= UIREP_RING || pjoin_ui_ring[k][i].present ||
            !pjoin_hex_get(value, chars, (unsigned char *)&pjoin_ui_ring[k][i], sizeof(uirep_staged)) ||
            !pjoin_ui_ring[k][i].present || pjoin_ui_ring[k][i].length > UIREP_SECTION_MAX) {
            return pjoin_m5_refuse("state_ui");
        }
        return 1;
    }
    if (length > 2 && name[0] == 'h' && name[1] == 'r') {
        static unsigned char hit[16 + HIT_STAGED_MAX * sizeof(hit_staged)];
        unsigned count = 0;
        if (sscanf(name, "hr%u%n", &i, &used) != 1 || (size_t)used != length || i >= HIT_RING ||
            pjoin_hit_count[i] || chars < 32 || chars % 2 || chars / 2 > sizeof(hit) ||
            !pjoin_hex_get(value, chars, hit, chars / 2)) {
            return pjoin_m5_refuse("state_hit");
        }
        memcpy(&pjoin_hit_tick[i], hit, 8);
        memcpy(&count, hit + 8, 4);
        if (!count || count > HIT_STAGED_MAX || chars / 2 != 16 + count * sizeof(hit_staged) ||
            pjoin_hit_tick[i] % HIT_RING != i) {
            return pjoin_m5_refuse("state_hit");
        }
        memcpy(pjoin_hit_ring[i], hit + 16, count * sizeof(hit_staged));
        pjoin_hit_count[i] = count;
        return 1;
    }
    return -1;
}
static int pjoin_m5_complete(uint64_t t) {
    if (!pjoin_m5_seen || !pjoin_dh_seen || !pjoin_cs_seen || !pjoin_b1_seen || !pjoin_tg_seen ||
        !pjoin_st_seen || !pjoin_fr_seen) {
        return pjoin_m5_refuse("state_missing");
    }
    if (pjoin_pe_seen != (pilot_early != 0) || (pjoin_pe_seen && pjoin_pe_rx[0] != t)) {
        return pjoin_m5_refuse("state_ledger");
    }
    if (pjoin_bd_count && pjoin_bd_rx[0] != t) {
        return pjoin_m5_refuse("state_docks");
    }
    if (pjoin_b1_rx.tick && pjoin_b1_rx.tick != t) { /* 0: the saver could not read player 1's (hands.h) */
        return pjoin_m5_refuse("state_hands");
    }
    if (pjoin_tg_rx.tick && pjoin_tg_rx.tick != t) { /* 0: as b1 (targets.h) */
        return pjoin_m5_refuse("state_targets");
    }
    if (pjoin_st_rx.tick && pjoin_st_rx.tick != t) { /* 0: as b1 (settings.h) */
        return pjoin_m5_refuse("state_settings");
    }
    if (pjoin_fr_rx.tick && pjoin_fr_rx.tick != t) { /* 0: as b1 (frames.h) */
        return pjoin_m5_refuse("state_frames");
    }
    if (pjoin_uf_seen != (uifac_armed != 0)) {
        return pjoin_m5_refuse("state_faction");
    }
    for (unsigned k = 0; k < PILOT_SLOTS; k++) {
        for (unsigned i = 0; i < UIREP_RING; i++) {
            if (pjoin_ui_ring[k][i].present &&
                (pjoin_ui_ring[k][i].tick <= t || pjoin_ui_ring[k][i].tick % UIREP_RING != i)) {
                return pjoin_m5_refuse("state_ui");
            }
        }
    }
    for (unsigned i = 0; i < HIT_RING; i++) {
        if (pjoin_hit_count[i] && pjoin_hit_tick[i] <= t) {
            return pjoin_m5_refuse("state_hit");
        }
    }
    return 1;
}

/* ---- The joiner's checks and the ships it adopts ---- */

/* The joiner, before R1 (nothing has changed when one refuses): every check, and the guns bound to this
 * client's objects. */
static pfire_slot pjoin_fire_rx[PILOT_SLOTS];
static int pjoin_m5_check(void) {
    const pjoin_m5 *m = &pjoin_m5_rx;
    if (m->version != PJOIN_M5_VERSION) {
        return pjoin_m5_refuse("m5_version");
    }
    if (m->armed != pjoin_m5_armed() ||
        (pdeath_armed && (m->death_delay != pdeath_delay || (int)m->death_suit != pdeath_suit))) {
        return pjoin_m5_refuse("modules_armed");
    }
    if (m->death_dead) {
        return pjoin_m5_refuse("death_at_T");
    }
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        const pdeath_slot *d = &m->death[i];
        if (d->state != PDEATH_ALIVE || d->lost || d->in_suit || d->suit_tick) {
            return pjoin_m5_refuse("death_at_T");
        }
    }
    pjoin_ship_adopt = 0;
    /* a ship built after the load: the session's ID must be a live object here */
    for (unsigned i = 0; i < pilot_slot_count && i < PILOT_SLOTS; i++) {
        unsigned char *object = NULL;
        uint64_t id = 0;
        if (m->runtime[i] == pilot_slots[i].runtime) {
            continue;
        }
        if (!m->runtime[i] || !pdeath_find || !(object = pdeath_find(pdeath_map, m->runtime[i], 4)) ||
            !read_local(object + 8, &id, 8) || id != m->runtime[i]) {
            return pjoin_m5_refuse("slot_ship_missing");
        }
        pjoin_ship_adopt |= 1u << i;
    }
    if (m->missiles) {
        return pjoin_m5_refuse("missiles_at_T");
    }
    if ((m->foot_state != PFOOT_SEATED && m->foot_state != PFOOT_POST && m->foot_state != PFOOT_WALKING &&
         m->foot_state != PFOOT_DOCKED) ||
        m->walking) {
        return pjoin_m5_refuse("foot_at_T");
    }
    /* each slot's post by name: a lower-case word that ends inside its field */
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        const char *name = m->post[k - 1];
        size_t n = 0;
        while (n < sizeof(m->post[k - 1]) && name[n]) {
            if (!((name[n] >= 'a' && name[n] <= 'z') || (name[n] >= '0' && name[n] <= '9') ||
                  name[n] == '_')) {
                return pjoin_m5_refuse("post_name");
            }
            n++;
        }
        if (n >= sizeof(m->post[k - 1]) || (n && !(name[0] >= 'a' && name[0] <= 'z'))) {
            return pjoin_m5_refuse("post_name");
        }
        if (n && !pslot_post_index(name)) {
            return pjoin_m5_refuse("post_unknown");
        }
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (m->start[k - 1].kind > PSTART_TRAVEL || m->start[k - 1].post[PSLOT_POST_NAME_MAX]) {
            return pjoin_m5_refuse("start_kind");
        }
    }
    memset(pjoin_fire_rx, 0, sizeof(pjoin_fire_rx));
    for (unsigned i = 0; pfire_armed && i < PILOT_SLOTS; i++) {
        const pjoin_fire_tx *x = &m->fire[i];
        pfire_slot *f = &pjoin_fire_rx[i];
        if (x->count > PFIRE_GUNS || (x->count && !x->leased)) {
            return pjoin_m5_refuse("fire_count");
        }
        f->leased = x->leased;
        f->count = x->count;
        f->empty = x->empty;
        f->group = x->group;
        for (unsigned g = 0; g < x->count; g++) {
            unsigned char *gun = (unsigned char *)pfire_find(x->runtime[g]), *controller = NULL;
            if (x->foreign[g]) {
                return pjoin_m5_refuse("fire_foreign");
            }
            if (!gun || !read_local(gun + PFIRE_CONTROLLER, &controller, 8)) {
                return pjoin_m5_refuse("fire_gun");
            }
            if (!pfire_is(controller, PFIRE_MINDLESS_VTABLE)) {
                return pjoin_m5_refuse("fire_controller");
            }
            f->guns[g].object = gun;
            f->guns[g].controller = controller;
            f->guns[g].runtime = x->runtime[g];
            f->guns[g].flag = x->flag[g];
        }
    }
    for (unsigned i = 0; i < HIT_RING && !join_hits_forgotten(); i++) {
        if (pjoin_hit_count[i] && hit_stage_tick[i] == pjoin_hit_tick[i] &&
            pjoin_hit_count[i] + hit_stage_count[i] > HIT_STAGED_MAX) {
            return pjoin_m5_refuse("hit_ring");
        }
    }
    if (!pjoin_fr_check()) {
        return pjoin_m5_refuse("frame_object");
    }
    /* every slot's post as the session has it at T: the pending first seats here (R1, the handover seats) */
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        memcpy(pslot_start_post[k], m->post[k - 1], sizeof(pslot_start_post[k]));
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        pstart[k] = m->start[k - 1];
    }
    return 1;
}
/* The joiner, after the checks and before R1: each slot whose ship is not the window's takes the session's
 * runtime ID for it and resolves it (the joiner's objects sit at the session's IDs, native_gate_join_ids). */
static int pjoin_m5_adopt_ships(void) {
    const pjoin_m5 *m = &pjoin_m5_rx;
    for (unsigned i = 0; i < pilot_slot_count && i < PILOT_SLOTS; i++) {
        pilot_slot *s = &pilot_slots[i];
        if (!(pjoin_ship_adopt >> i & 1u)) {
            continue;
        }
        s->runtime = m->runtime[i];
        s->reversed = 1;
        s->renewed = 1;
        s->dead = 0;
        s->seen = 0;
        if (!pilot_resolve(s, pdeath_find, pdeath_map, pdeath_player)) {
            return pjoin_m5_refuse("slot_ship_unresolved");
        }
        ++pjoin_ships_adopted;
    }
    pjoin_ship_adopt = 0;
    return 1;
}

/* ---- The joiner's apply ---- */

/* The joiner, after R4: the checked state in. The hit claims staged after T go first in their apply tick (the
 * session staged them from earlier rows than any the joiner has). */
static void pjoin_m5_apply(void) {
    const pjoin_m5 *m = &pjoin_m5_rx;
    for (unsigned i = 0; i < PILOT_SLOTS; i++) {
        if (m->dropped >> i & 1u) {
            pilot_drop_from[i] = m->drop_from[i];
            pilot_dropped |= 1u << i;
        }
    }
    if (pdeath_armed) {
        memcpy(pdeath_slots, m->death, sizeof(pdeath_slots));
        memcpy(pdeath_held, pjoin_dh_rx, sizeof(pdeath_held));
        pdeath_released = m->death_released;
        pdeath_retired = m->death_retired;
        pveh_in_suit = m->vehicle_suit != 0;
        pveh_allow_until = m->vehicle_until[0];
        pveh_aboard_until = m->vehicle_until[1];
    }
    if (pfire_armed) {
        memcpy(pfire_slots, pjoin_fire_rx, sizeof(pfire_slots));
    }
    if (uirep_armed) {
        uirep_q_alias_count = m->q_count;
        memcpy(uirep_q_applied, m->q_applied, sizeof(uirep_q_applied));
        memcpy(uirep_q_aliases, m->q, sizeof(uirep_q_aliases));
        for (unsigned k = 0; k < PILOT_SLOTS; k++) {
            for (unsigned i = 0; i < UIREP_RING; i++) {
                const uirep_staged *e = &pjoin_ui_ring[k][i];
                if (e->present && !(uirep_ring[k][i].present && uirep_ring[k][i].tick == e->tick)) {
                    uirep_ring[k][i] = *e;
                }
            }
        }
    }
    if (pjoin_pe_seen && pjoin_pe_rx[1]) { /* before the first pilot pass here notes T+1 */
        pearly_row *r = &pearly_rows[pjoin_pe_rx[0] % PEARLY_ROWS];
        pearly_state = pjoin_pe_rx[1];
        r->tick = pjoin_pe_rx[0];
        r->hash = (uint32_t)(pjoin_pe_rx[1] ^ (pjoin_pe_rx[1] >> 32));
    }
    for (unsigned i = 0; i < pjoin_bd_count; i++) {
        (void)bpose_departing(pjoin_bd_rx[1 + i], pjoin_bd_rx[0], 1);
    }
    pjoin_b1_apply();
    pjoin_tg_apply();
    pjoin_st_apply();
    pjoin_fr_apply();
    join_pilots_rows(pjoin_tables_t); /* once more: as this client flies on with them */
    mdv_seq = pjoin_cs_rx.calls;
    memcpy(scl_slots, pjoin_cs_rx.scan, sizeof(pjoin_cs_rx.scan));
    if (pjoin_uf_seen) {
        uifac_hash = pjoin_uf_rx.hash;
        uifac_map_count = pjoin_uf_rx.count;
        uifac_map_next = pjoin_uf_rx.next;
        memcpy(uifac_map, pjoin_uf_rx.map, sizeof(pjoin_uf_rx.map));
        /* A slot that was played before: the new player's tokens begin behind its last one, or a record would
         * find the old player's rule under the same number. */
        for (unsigned i = 0; i < pjoin_uf_rx.count; i++) {
            const uint32_t token = pjoin_uf_rx.map[i].token, number = token & 0xffffu;
            if (uifac_is_token((int32_t)token) && ((token >> 16) & 0xffu) == stats.slot &&
                number > uifac_token_seq) {
                uifac_token_seq = number;
            }
        }
        for (unsigned k = 0; k < PILOT_SLOTS; k++) {
            const pjoin_ux *from = &pjoin_ux_rx[k];
            uifac_rx *x = &uifac_rx_slot[k];
            if (!from->count) {
                continue;
            }
            x->state = UIFAC_RX_PARTS;
            x->seq = (unsigned char)from->seq;
            x->count = (unsigned char)from->count;
            x->next = (unsigned char)from->next;
            x->length = from->length;
            memcpy(x->buf, from->buf, from->length);
        }
    }
    if (join_hits_forgotten()) {
        return; /* the hits are the last thing carried */
    }
    for (unsigned i = 0; i < HIT_RING; i++) {
        if (!pjoin_hit_count[i]) {
            continue;
        }
        static hit_staged merged[HIT_STAGED_MAX];
        unsigned n = pjoin_hit_count[i];
        memcpy(merged, pjoin_hit_ring[i], n * sizeof(hit_staged));
        if (hit_stage_tick[i] == pjoin_hit_tick[i]) {
            memcpy(merged + n, hit_stage_ring[i], hit_stage_count[i] * sizeof(hit_staged));
            n += hit_stage_count[i];
        }
        memcpy(hit_stage_ring[i], merged, n * sizeof(hit_staged));
        hit_stage_tick[i] = pjoin_hit_tick[i];
        hit_stage_count[i] = n;
    }
    if (pjoin_hit_consumed_count) {
        memcpy(hit_consumed, pjoin_hit_consumed, pjoin_hit_consumed_count * 8u);
        hit_consumed_count = pjoin_hit_consumed_count;
    }
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "players/slots/pilot_join_modules/rust_check.h"
#endif
#else
#include "players/slots/pilot_join_modules/rust.h"
#endif
