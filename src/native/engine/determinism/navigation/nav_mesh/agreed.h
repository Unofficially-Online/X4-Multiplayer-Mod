/* Nav meshes, part: the 'agreed' release. */

/* ---- The 'agreed' release ----
 * 'apart', where sectors are loaded by need: a PC asks for the plans of what is near its own player, so one may wait for a plan the
 * others never make. A report there is the last step whose plans this PC is through with, and every PC sends one in every step,
 * so the others hear of a PC that has nothing as well. One of a sector this PC alone works out (owned.h) is none of theirs.
 * Without that a plan was released at T + K there, and the step of T + K stood still until the slowest PC had it: loading what a
 * part looks like is most of the work, and K knows nothing of that. MEASURED: docks14-walk (0514) stood 10.3 and 11.4 seconds
 * in step 930, docks14-pilot1 3.0 and 2.0 seconds in 2,633, docks15-stop1 1.1 in 2,246; with 'agreed' (14 logs of games
 * without loading by need) no step stood, and a plan came 8 to 13 steps behind its take in the mean of a game.
 * Its highest bit says that X4's thread has a plan in hand on that PC: everybody's plans wait for one that is none of theirs
 * (in_turn.h). */

/* Under the lock, 'apart': every plan this PC took up to that step is built, but for those nobody else asks for. */
static uint64_t nmesh_through_locked(void) {
    const uint64_t step = nmesh_joining && nmesh_join_tick ? nmesh_join_tick - 1u : nmesh_join_tick;
    const int is_built = nmesh_b.released || nmesh_tstate == NS_RELEASE_WAIT || nmesh_tstate == NS_RELEASING;
    const int is_alone = nmesh_b.judged && nmesh_b.owned && !nmesh_b.shared;
    const int is_open = !nmesh_b.active || !nmesh_b.async || is_built || is_alone || nmesh_b.from > step;
    return is_open ? step : nmesh_b.from ? nmesh_b.from - 1u : 0;
}

/* This client's 'navmesh' section: 8 hex (u32 little endian, the take it built); 0 while no build waits for
 * agreement or this client's is not done. 'apart': the step it is through with. Local (the proposal). */
static int nmesh_report_text(char *out, size_t cap) {
    if (!nmesh_agreed || nmesh_mode != NMESH_ASYNC || !nmesh_installed || !nmesh_lock_ready ||
        cap < 2 * NMESH_AGREE_BYTES + 1) {
        return 0;
    }
    EnterCriticalSection(&nmesh_lock);
    const int is_apart = nmesh_agreed == NMESH_APART;
    const uint64_t waiting = is_apart ? 1u : nmesh_ag_take;
    const uint64_t ready = is_apart ? nmesh_through_locked() : nmesh_ready_take;
    const uint32_t holds = is_apart && nmesh_held ? NMESH_HOLDS : 0;
    LeaveCriticalSection(&nmesh_lock);
    if (!waiting || ready < waiting || ready >= NMESH_HOLDS) {
        return 0;
    }
    const uint32_t word = (uint32_t)ready | holds;
    for (unsigned i = 0; i < NMESH_AGREE_BYTES; i++) {
        snprintf(out + 2 * i, 3, "%02x", word >> (8 * i) & 0xffu);
    }
    ++nmesh_agree_reports;
    return 2 * NMESH_AGREE_BYTES;
}
/* Under the lock: each of the `clients` but the silent ones is through with that step, and, if `free`, has none in hand. */
static int nmesh_all_through_locked(uint64_t step, unsigned clients, unsigned silent, int free) {
    int every = 1;
    for (unsigned k = 0; k < clients && every; k++) {
        const int is_through = nmesh_slot_seen[k] && nmesh_slot_ready[k] >= step;
        every = (silent >> k & 1u) || (is_through && !(free && nmesh_slot_holds[k]));
    }
    return every;
}
/* Two lowercase hex digits. */
static int nmesh_hex_byte(const char *h, unsigned *v) {
    unsigned x = 0;
    for (unsigned i = 0; i < 2; i++) {
        char c = h[i];
        unsigned d = c >= '0' && c <= '9'   ? (unsigned)(c - '0')
                     : c >= 'a' && c <= 'f' ? (unsigned)(c - 'a' + 10)
                                            : 16;
        if (d > 15) {
            return 0;
        }
        x = x << 4 | d;
    }
    *v = x;
    return 1;
}
/* Admission of tick A, every client with the identical blobs. payloads: the slots' 'navmesh' sections, comma
 * separated ('' for none); silent: bit k-1 for a slot whose blob is not its own client's. The build waiting
 * for agreement is released at the join of A when every other slot covers it. The receipt (NMA_1), 0 refused.
 * MoveWorker. */
static int nmesh_agree_text(uint64_t tick, unsigned clients, const char *payloads, unsigned silent, char *out,
                            size_t cap) {
    if (!nmesh_agreed || nmesh_mode != NMESH_ASYNC || !nmesh_installed || !nmesh_lock_ready || !payloads ||
        clients < 1 || clients > GATE_CLIENTS_MAX) {
        return 0;
    }
    const unsigned all = (1u << clients) - 1u;
    silent &= all;
    uint64_t parsed[GATE_CLIENTS_MAX];
    int has[GATE_CLIENTS_MAX];
    memset(has, 0, sizeof(has));
    const char *at = payloads;
    for (unsigned k = 0; k < clients; k++) {
        size_t n = strcspn(at, ",");
        if (n == 2 * NMESH_AGREE_BYTES) {
            uint64_t v = 0;
            for (unsigned i = 0; i < NMESH_AGREE_BYTES; i++) {
                unsigned b;
                if (!nmesh_hex_byte(at + 2 * i, &b)) {
                    return 0;
                }
                v |= (uint64_t)b << (8 * i);
            }
            parsed[k] = v;
            has[k] = 1;
        } else if (n) {
            return 0;
        }
        at += n;
        if (k + 1 < clients) {
            if (*at != ',') {
                return 0;
            }
            ++at;
        }
    }
    if (*at) {
        return 0;
    }
    EnterCriticalSection(&nmesh_lock);
    ++nmesh_agree_admissions;
    for (unsigned k = 0; k < clients; k++) {
        const uint64_t step = has[k] ? parsed[k] & (NMESH_HOLDS - 1u) : 0;
        if (has[k] && (!nmesh_slot_seen[k] || step > nmesh_slot_ready[k])) {
            nmesh_slot_ready[k] = step;
            nmesh_slot_seen[k] = 1;
        }
        nmesh_slot_holds[k] = has[k] ? parsed[k] >= NMESH_HOLDS : nmesh_slot_holds[k];
    }
    nmesh_agree_silent = silent;
    if (nmesh_shut && silent != all && nmesh_all_through_locked(nmesh_shut, clients, silent, 1)) {
        nmesh_opens = 1; /* the join of this step has everybody's plans go on (in_turn.h) */
    }
    if (nmesh_ag_take && silent != all) { /* nobody plays: nothing to agree on (the cap releases it) */
        if (nmesh_all_through_locked(nmesh_ag_take, clients, silent, 0)) {
            const uint64_t release = tick > nmesh_ag_take ? tick : nmesh_ag_take + 1u;
            if (nmesh_b.active && nmesh_b.async && nmesh_b.snapped && nmesh_b.from == nmesh_ag_take &&
                release < nmesh_b.release) {
                nmesh_b.release = release;
                nmesh_b.k = release - nmesh_b.take;
            }
            const uint64_t wait = release - nmesh_ag_take;
            ++nmesh_agreements;
            nmesh_agree_wait += wait;
            if (wait > nmesh_agree_max_wait) {
                nmesh_agree_max_wait = wait;
            }
            if (silent) {
                ++nmesh_agree_unheard;
            }
            nmesh_ag_take = 0;
        }
    }
    LeaveCriticalSection(&nmesh_lock);
    int n = snprintf(out, cap, "NMA_1");
    return n > 0 && (size_t)n < cap ? n : 0;
}
