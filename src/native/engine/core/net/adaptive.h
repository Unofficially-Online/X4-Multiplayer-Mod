/* Adaptive: protocol 5: the relay chooses the input lag from measured round trips and may change it in play.
 * The plan and later entries ride in every permit; each client checks every permit against that schedule.
 * With forwarding a client may run ahead on forwarded copies of the inputs, which the permits confirm later.
 * Turn on: native_gate_lookahead = 'adaptive' (set by the session); native_gate_adaptive_forward.
 * Limits: no peer links, no wire crypto; a permit off the schedule stops the session.
 * History: docs/native/history/adaptive.md */

#ifndef X4MP_RUST_ADAPTIVE /* the C module; Rust: src/native/rust/engine */
/* How it works (docs/LOCKSTEP-NSLOT-WIRE.txt, PROTOCOL 5, FORWARDING; tools/dev/native_gate_adaptive.py).
 * A proposal sealed with tick c applies at c+L(c). A larger lag leaves gap permits without inputs; a
 * smaller one by d makes the d ticks before c quiet: sealed empty, carried by no permit. Each permit names
 * the proposal tick it carries, so nothing is lost, applied twice or applied before it was sealed. epoch
 * counts the schedule entries; mask (two hex digits, bit s-1) names the slots the relay dropped, whose
 * blobs are then empty. */

/* Entry points (main thread unless named; platform-neutral like lookahead.h).
 *   adapt_reset()                          start_gate (UI thread)
 *   adapt_configure(kmax), adapt_forward_configure(on)   gate.lookahead_adaptive, gate.adaptive_forward
 *   adapt_frame(packet, n, reply, capacity)   every gated frame (core/gate.c; render_frames.h)
 *   adapt_held(tick)                       presentation/render/render_frames.h: is the permit held
 *   adapt_quiet, adapt_lag, adapt_e        core/net/lua/adaptive_lua.h and the pilot modules
 *   adapt_status(out, capacity)            gate.adaptive_status
 * ADAPT_WITH_PILOT (core/gate.c) adds the pilot delay's adoption. */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_lookahead          'adaptive': protocol 5 (the relay's --adaptive); 1 (default) is protocol 4
 *   native_gate_lookahead_max      4: the largest window this client follows
 *   native_gate_adaptive_forward   when the launcher sets it, with the relay's --adaptive-forward
 *   X4LAN_REPLAY_INPUTS=1          test only: journal replay, the own-slot comparison skipped
 *   Stops: ADAPT_STOP_PLAN 190 (a plan or entry this client cannot follow), ADAPT_STOP_SOURCE 191 (not the
 *   proposal tick the schedule names), ADAPT_STOP_QUIET 192 (input at a quiet tick), ADAPT_STOP_DROPPED 193,
 *   ADAPT_STOP_PILOT 194 (a change the wire pilot records cannot follow), ADAPT_STOP_FORWARD 114,
 *   ADAPT_STOP_FORWARD_TWICE 115, TRATE_STOP_REASON 232; 102, 103 and 56 as in protocol 4. */

/* Wire: NGSTATE|5|<token>|<slot>|<tick>|<game>|<real>|<digest>|<clients>|<epoch>|<blob>
 *   NGGO|5|<token>|<slot>|<T>|<source or ->|<epoch>|<start>:<lag>:<pilot>|<mask>[~E.N.H]|<blob 1>|...
 *   NGPING|5|<token>|<slot>|<nonce>  ->  NGPONG|5|<token>|<slot>|<nonce>|<held_us>
 *   NGPART|5|<token>|<slot>|<T>|<part>|<parts>|<bytes>|<crc32>|<text>: a permit too large for one packet,
 *   cut every ADAPT_PART_TEXT bytes, to a client that sent NGPARTON|5|<token>|<slot>|1
 *   NGSTOP|5, NGDROP|5, NGFWDON|5, NGFWDW|5, NGFWD|5|<token>|<to>|<from>|<tick>|<blob> */

/* ---- State ---- */

#include "core/net/adaptive/types.h"
#ifndef JOIN_UNSEALED_OK
#define JOIN_UNSEALED_OK(source) (0)
#endif
static unsigned adapt_kmax; /* largest window this client follows (rings hold kmax+1) */
static unsigned adapt_epoch, adapt_mask; /* entries held; dropped slots so far */
static adapt_entry adapt_entries[ADAPT_ENTRIES];
static int adapt_follows; /* an entry changed the pilot delay with the lag (pilot_early.h "follows") */
static adapt_entry *adapt_e(unsigned i) {
    return &adapt_entries[i % ADAPT_ENTRIES];
}
static unsigned adapt_e0(void) {
    return adapt_epoch > ADAPT_LOOK ? adapt_epoch - ADAPT_LOOK : 0;
}
static uint64_t adapt_cursor; /* the next non-quiet proposal tick a permit must carry */
#include "core/net/adaptive/c_shared.h"
static adapt_permit adapt_permits[LOOKAHEAD_RING];
static char adapt_scratch[GATE_CLIENTS_MAX][GATE_BLOB_HEX_MAX + 1];
static LARGE_INTEGER adapt_empty; /* when the socket was last found empty */
static int adapt_forward; /* gate.adaptive_forward(1) */
/* W = k+m, the forwarding window: 8, or what the relay grants (NGFWDW, up to GATE_FORWARD_MAX) once every
 * client said it can. It says only how far a client may run ahead of the confirmations; inputs stay the
 * same. */
static unsigned adapt_fwd_top = GATE_LOOKAHEAD_MAX;
static adapt_fwd adapt_fwds[ADAPT_FWD_RING];
static adapt_run adapt_runs[LOOKAHEAD_RING];
static uint64_t adapt_conf[LOOKAHEAD_RING]; /* tick+1 of a confirmed tick (its permit taken or matched) */
static uint64_t adapt_final; /* F */
static uint64_t adapt_fwd_runs, adapt_fwd_checked, adapt_fwd_received, adapt_fwd_dupes, adapt_fwd_stale,
        adapt_fwd_hellos;
static adapt_parts_row adapt_parts[ADAPT_PARTS_RING];
static uint64_t adapt_parts_hellos, adapt_parts_received, adapt_parts_joined;
/* A lost permit: reports sent again while this client ran on, and how often a tick waited for the report ring. */
static uint64_t adapt_lost_asked, adapt_ring_waits;
static uint64_t adapt_pings, adapt_gaps, adapt_idle, adapt_resends, adapt_stale, adapt_duplicates,
        adapt_ahead_max;
static const char *adapt_why = "none";
static int adapt_recv_err = -1;
static unsigned adapt_recv_err_streak;
static uint64_t adapt_replay_own;
static void adapt_reset(void) {
    memset(adapt_entries, 0, sizeof(adapt_entries));
    memset(adapt_permits, 0, sizeof(adapt_permits));
    adapt_epoch = adapt_mask = 0;
    adapt_follows = 0;
    adapt_cursor = adapt_source = 0;
    adapt_source_set = 0;
    adapt_pings = adapt_gaps = adapt_ready = adapt_idle = adapt_resends = adapt_stale = adapt_duplicates =
            adapt_ahead_max = 0;
    adapt_why = "none";
    adapt_recv_err = -1;
    adapt_recv_err_streak = 0;
    QueryPerformanceCounter(&adapt_empty);
    memset(adapt_fwds, 0, sizeof(adapt_fwds));
    memset(adapt_runs, 0, sizeof(adapt_runs));
    memset(adapt_conf, 0, sizeof(adapt_conf));
    adapt_final = 0;
    adapt_fwd_top = GATE_LOOKAHEAD_MAX;
    adapt_fwd_runs = adapt_fwd_checked = adapt_fwd_received = adapt_fwd_dupes = adapt_fwd_stale =
            adapt_fwd_hellos = 0;
    memset(adapt_parts, 0, sizeof(adapt_parts));
    adapt_parts_hellos = adapt_parts_received = adapt_parts_joined = 0;
    adapt_lost_asked = adapt_ring_waits = 0;
    if (lookahead_redundant > LOOKAHEAD_REDUNDANT) { /* the last session's line lost packets (NGCARRY) */
        lookahead_redundant = LOOKAHEAD_REDUNDANT;
    }
}

/* ---- Forwarding ---- */

static void adapt_confirm(uint64_t tick) {
    if (tick <= adapt_final) {
        return;
    }
    adapt_conf[tick % LOOKAHEAD_RING] = tick + 1;
    while (adapt_conf[(adapt_final + 1) % LOOKAHEAD_RING] == adapt_final + 2) {
        ++adapt_final;
    }
}
/* The window k of the newest change: the longer lag of the last two entries, less one (0 before the plan). */
static unsigned adapt_newest_k(void) {
    if (!adapt_epoch) {
        return 0;
    }
    unsigned lag = adapt_e(adapt_epoch - 1)->lag;
    if (adapt_epoch > 1 && adapt_e(adapt_epoch - 2)->lag > lag) {
        lag = adapt_e(adapt_epoch - 2)->lag;
    }
    return lag - 1;
}
/* m: how far past F a tick may run on copies (the relay takes reports that far past its newest permit). */
static uint64_t adapt_fwd_window(void) {
    if (!adapt_forward || !adapt_epoch || (adapt_epoch != 1 && !adapt_follows)) {
        return 0;
    }
    const unsigned k = adapt_newest_k(); /* the rings hold k+1+m reports */
    return k < adapt_fwd_top ? adapt_fwd_top - k : 0;
}
/* The proposal tick whose report brings the permit of a tick run on copies (a gap's: the one before its cursor). */
static uint64_t adapt_brought_by(const adapt_run *ran) {
    return ran->gap ? ran->source - 1 : ran->source;
}
static int adapt_quiet(uint64_t c);
static uint64_t adapt_next_source(uint64_t c);
static unsigned adapt_lag(uint64_t c);
/* Forwarding: the oldest report still needed. It brings the permit of F+1 (again, when that one was lost), and this
 * client checks it against that report. The quiet ticks before it free no permit, so none tells that the relay has
 * their reports, and it takes no later one without them. An F+1 that has not run: any delay reaches back kmax at most
 * (the newest two entries say less: a third may be known while steps of the first delay still wait), and the first
 * report from there on that frees it is the one: every report sent again goes to all the others too. */
static uint64_t adapt_oldest_needed(void) {
    const adapt_run *ran = &adapt_runs[(adapt_final + 1) % LOOKAHEAD_RING];
    uint64_t t = adapt_final > adapt_kmax ? adapt_final - adapt_kmax : 0;
    if (ran->used && ran->tick == adapt_final + 1) {
        t = adapt_brought_by(ran);
    } else {
        /* a report frees the steps before its next source's own */
        for (uint64_t next = adapt_next_source(t);
             t < adapt_final && next + adapt_lag(next) <= adapt_final + 1; next = adapt_next_source(t)) {
            ++t;
        }
    }
    while (t && adapt_quiet(t - 1)) {
        --t;
    }
    return t;
}
/* Whether tick, once run, leaves that report in the ring: a tick further on waits, its own permit held or not. */
static int adapt_in_ring(uint64_t tick) {
    if (!adapt_forward || !adapt_epoch || tick < adapt_oldest_needed() + LOOKAHEAD_RING) {
        return 1;
    }
    ++adapt_ring_waits;
    return 0;
}
/* Whether tick want can run on copies now (1; 2: a gap of the schedule, no inputs); out (when given): its
 * inputs in slot order. An entry not heard yet governs none of these ticks: the relay announces one beyond
 * the window. */
static int adapt_fwd_ready(uint64_t want, char out[][GATE_BLOB_HEX_MAX + 1]) {
    const uint64_t m = adapt_fwd_window(), c = adapt_cursor;
    if (!m || want > adapt_final + m) {
        return 0;
    }
    const uint64_t apply = c + adapt_lag(c);
    if (apply > want && adapt_epoch > 1 && want > 1 && c) {
        if (out) {
            for (unsigned i = 0; i < wire_clients; i++) {
                out[i][0] = 0;
            }
        }
        return 2;
    }
    if (apply != want) {
        return 0;
    }
    const lookahead_report *r = &lookahead_reports[c % LOOKAHEAD_RING];
    const adapt_fwd *f = &adapt_fwds[c % ADAPT_FWD_RING];
    if (!r->used || r->tick != c) {
        return 0;
    }
    for (unsigned i = 0; i < wire_clients; i++) {
        const char *b;
        if (i + 1 == stats.slot) {
            b = r->blob;
        } else if (adapt_mask >> i & 1u) {
            b = "";
        } else if (f->used && f->source == c && (f->have >> i & 1u)) {
            b = f->blobs[i];
        } else {
            return 0;
        }
        if (out) {
            memcpy(out[i], b, strlen(b) + 1);
        }
    }
    return 1;
}
/* NGFWD|5|<token>|<own slot>|<from>|<tick>|<blob>: 0 kept or ignored, else the stop reason. */
static unsigned adapt_fwd_receive(const char *reply, size_t length) {
    char head[64];
    uint64_t from = 0, source = 0;
    size_t at, n;
    int h = snprintf(head, sizeof(head), "NGFWD|5|%s|%u|", secret, stats.slot);
    if (h <= 0 || (size_t)h >= sizeof(head) || length <= (size_t)h || memcmp(reply, head, (size_t)h)) {
        return 0;
    }
    at = (size_t)h;
    if (!(n = lookahead_decimal(reply + at, length - at, &from))) {
        return 0;
    }
    at += n;
    if (at >= length || reply[at++] != '|' || !(n = lookahead_decimal(reply + at, length - at, &source))) {
        return 0;
    }
    at += n;
    if (at >= length || reply[at++] != '|') {
        return 0;
    }
    const char *blob = reply + at;
    const size_t size = length - at;
    if (!adapt_forward || !from || from > wire_clients || from == stats.slot || !gate_blob_span(blob, size)) {
        return 0;
    }
    if (source < adapt_cursor || source >= adapt_cursor + ADAPT_FWD_RING) {
        ++adapt_fwd_stale;
        return 0;
    }
    adapt_fwd *f = &adapt_fwds[source % ADAPT_FWD_RING];
    if (!f->used || f->source != source) {
        f->used = 1;
        f->source = source;
        f->have = 0;
    }
    const unsigned bit = 1u << (from - 1);
    if (f->have & bit) {
        if (strlen(f->blobs[from - 1]) != size || memcmp(f->blobs[from - 1], blob, size)) {
            adapt_why = "forward_twice";
            return ADAPT_STOP_FORWARD_TWICE;
        }
        ++adapt_fwd_dupes;
        return 0;
    }
    memcpy(f->blobs[from - 1], blob, size);
    f->blobs[from - 1][size] = 0;
    f->have |= bit;
    ++adapt_fwd_received;
    return 0;
}
/* NGFWDON|5|<token>|<slot>|1 beside the tick 0 report: a forwarding relay plans from the pairs only when
 * every client said so. */
static void adapt_fwd_hello(void) {
    char hello[96];
#ifdef ADAPT_WITH_PILOT
    if (pilot_early) { /* a plan whose pilot delay is the lag is fine here (players/input/pilot_early.h) */
        int m = snprintf(hello, sizeof(hello), "NGEARLY|5|%s|%u|1", secret, stats.slot);
        if (m > 0 && (size_t)m < sizeof(hello)) {
            gate_wire_send(hello, (size_t)m);
        }
        m = snprintf(hello, sizeof(hello), "NGDELAY|5|%s|%u|1", secret,
                     stats.slot); /* and one that follows the step rate */
        if (m > 0 && (size_t)m < sizeof(hello)) {
            gate_wire_send(hello, (size_t)m);
        }
    }
#endif
    if (!adapt_forward) {
        return;
    }
    int n = snprintf(hello, sizeof(hello), "NGFWDON|5|%s|%u|1", secret, stats.slot);
    if (n > 0 && (size_t)n < sizeof(hello)) {
        gate_wire_send(hello, (size_t)n);
        ++adapt_fwd_hellos;
    }
    n = snprintf(hello, sizeof(hello), "NGFWDON|5|%s|%u|%u", secret, stats.slot,
                 GATE_FORWARD_MAX); /* the widest window this client can run */
    if (n > 0 && (size_t)n < sizeof(hello)) {
        gate_wire_send(hello, (size_t)n);
    }
}

/* NGPARTON|5|<token>|<slot>|1: the relay may send this client a large permit in parts. With the first report
 * and with every resend: a path that loses a large permit makes this client send its report again, and this
 * comes along. */
static void adapt_parts_hello(void) {
    char hello[96];
    int n = snprintf(hello, sizeof(hello), "NGPARTON|5|%s|%u|1", secret, stats.slot);
    if (n > 0 && (size_t)n < sizeof(hello)) {
        gate_wire_send(hello, (size_t)n);
        ++adapt_parts_hellos;
    }
}

/* ---- The schedule (tools/dev/native_gate_adaptive.py Schedule) ---- */

static unsigned adapt_lag(uint64_t c) {
    const unsigned first = adapt_e0();
    unsigned lag = adapt_e(first)->lag;
    for (unsigned i = first + 1; i < adapt_epoch; i++) {
        if (adapt_e(i)->start <= c) {
            lag = adapt_e(i)->lag;
        }
    }
    return lag;
}
static int adapt_quiet(uint64_t c) {
    for (unsigned i = adapt_e0() + 1; i < adapt_epoch; i++) {
        unsigned before = adapt_e(i - 1)->lag, lag = adapt_e(i)->lag;
        if (lag < before && c < adapt_e(i)->start && c + (before - lag) >= adapt_e(i)->start) {
            return 1;
        }
    }
    return 0;
}
static uint64_t adapt_next_source(uint64_t c) {
    do {
        ++c;
    } while (adapt_quiet(c));
    return c;
}
/* The earliest proposal tick entry i changes (its start, or its first quiet tick); 0 for the plan. */
static uint64_t adapt_first_affected(unsigned i) {
    if (!i) {
        return 0;
    }
    unsigned before = adapt_e(i - 1)->lag, lag = adapt_e(i)->lag;
    return adapt_e(i)->start - (lag < before ? before - lag : 0);
}
/* Whether e may follow the entries held (Schedule.valid). The pilot delay is above the lag, or with
 * native_gate_pilot_early (players/input/pilot_early.h) at least the lag. */
#ifdef ADAPT_WITH_PILOT
static unsigned adapt_pilot_min(unsigned lag) {
    return pilot_early ? lag : lag + 1;
}
#else
static unsigned adapt_pilot_min(unsigned lag) {
    return lag + 1;
}
#endif
/* The delay follows the step rate: every record applies in the step its inputs arrive in. */
#ifdef ADAPT_WITH_PILOT
static int adapt_pilot_armed(void);
static int adapt_may_follow(const adapt_entry *before, const adapt_entry *e) {
    return pilot_early && before->pilot == before->lag && e->pilot == e->lag && adapt_pilot_armed() &&
           !predict_armed && pearly_ready();
}
#else
static int adapt_may_follow(const adapt_entry *before, const adapt_entry *e) {
    (void)before;
    (void)e;
    return 0;
}
#endif
static int adapt_entry_valid(const adapt_entry *e) {
    if (e->lag < 1 || e->lag > adapt_kmax + 1 || e->pilot < adapt_pilot_min(e->lag) ||
        e->pilot > ADAPT_PILOT_MAX) {
        return 0;
    }
    if (!adapt_epoch) {
        return e->start == 0;
    }
    const adapt_entry *p = adapt_e(adapt_epoch - 1);
    if (e->lag == p->lag) {
        return 0;
    }
    if (e->pilot != p->pilot) {
        if (adapt_epoch >= ADAPT_EPOCH_MAX || !adapt_may_follow(p, e)) {
            return 0;
        }
    } else if (adapt_epoch >= ADAPT_ENTRIES) {
        return 0;
    }
    uint64_t quiet = p->lag > e->lag ? p->lag - e->lag : 0;
    return e->start > p->start + quiet;
}

/* ---- Pilot records: the plan's delay, before the first gated step ---- */

#ifdef ADAPT_WITH_PILOT
static int adapt_pilot_armed(void) {
    return pilot_armed && pilot_source == PILOT_SOURCE_WIRE;
}
static int adapt_pilot_adopt(const adapt_entry *plan) {
    if (!adapt_pilot_armed()) {
        return 1; /* no wire pilot records: the delay is not used */
    }
    if (predict_armed || stats.issued) {
        return 0; /* the prediction horizon is the armed delay */
    }
    if (plan->pilot < plan->lag + 1 && !pearly_ready()) {
        return 0; /* players/input/pilot_early.h stages stock records only */
    }
    if (!pilot_config_valid(pilot_slot_count, pilot_source, plan->pilot, pilot_start, pilot_stop,
                            pilot_suppress) ||
        !pilot_delay_covers(PILOT_SOURCE_WIRE, plan->pilot, plan->lag - 1)) {
        return 0;
    }
    pilot_delay = plan->pilot;
    opred_delay_adopted();
    return 1;
}
#else
static int adapt_pilot_armed(void) {
    return 0;
}
static int adapt_pilot_adopt(const adapt_entry *plan) {
    (void)plan;
    return 1;
}
#endif
/* A new entry from a permit (receive time). 0, or the stop reason. */
static unsigned adapt_adopt(const adapt_entry *e, uint64_t completed) {
    if (!adapt_entry_valid(e)) {
        adapt_why = "entry_refused";
        return ADAPT_STOP_PLAN;
    }
    const adapt_entry held = *adapt_e(adapt_epoch);
    *adapt_e(adapt_epoch) = *e; /* counted below, once accepted */
    if (adapt_epoch) {
        const int follows = e->pilot != adapt_e(adapt_epoch - 1)->pilot;
        /* Ahead of every tick it changes: this client has not sealed one of them. */
        uint64_t first = adapt_first_affected(adapt_epoch);
        if (first <= completed) {
            *adapt_e(adapt_epoch) = held;
            adapt_why = "entry_late";
            return ADAPT_STOP_PLAN;
        }
        /* Wire pilot records keep the plan's delay: a quiet tick would leave an apply tick unrecorded. */
        if (adapt_pilot_armed() && first < e->start && !follows) {
            adapt_why = "pilot_quiet";
            return ADAPT_STOP_PILOT;
        }
    } else if (!adapt_pilot_adopt(e)) {
        adapt_why = "pilot_delay";
        return ADAPT_STOP_PILOT;
    }
    if (adapt_epoch && e->pilot != adapt_e(adapt_epoch - 1)->pilot) {
        adapt_follows = 1;
#ifdef ADAPT_WITH_PILOT
        pilot_quiet_of = adapt_quiet;
        pilot_delay_of = adapt_lag; /* from here a record's delay is its proposal's lag */
#endif
    }
    ++adapt_epoch;
    if (adapt_epoch == 1) {
        wire_lookahead = e->lag - 1;
    }
    return 0;
}

/* ---- Permits ---- */

static size_t adapt_hex2(const char *s, size_t n, unsigned *out) {
    unsigned v = 0;
    if (n < 2) {
        return 0;
    }
    for (unsigned i = 0; i < 2; i++) {
        char c = s[i];
        if (c >= '0' && c <= '9') {
            v = v * 16 + (unsigned)(c - '0');
        } else if (c >= 'a' && c <= 'f') {
            v = v * 16 + (unsigned)(c - 'a' + 10);
        } else {
            return 0;
        }
    }
    *out = v;
    return 2;
}
/* NGGO|5 for this client: 0 held (or an identical copy, or ignored: stale, not ours, malformed);
 * otherwise the stop reason. */
static unsigned adapt_permit_receive(const char *reply, size_t length, uint64_t completed) {
    char head[64];
    uint64_t tick = 0, source = 0, epoch = 0, start = 0, lag = 0, pilot = 0;
    unsigned mask = 0;
    int gap = 0;
    size_t at, n;
    int h = snprintf(head, sizeof(head), "NGGO|5|%s|%u|", secret, stats.slot);
    if (!reply || h <= 0 || (size_t)h >= sizeof(head) || length >= GATE_PERMIT_MAX || length <= (size_t)h ||
        memcmp(reply, head, (size_t)h)) {
        return 0;
    }
    at = (size_t)h;
    if (!(n = lookahead_decimal(reply + at, length - at, &tick))) {
        return 0;
    }
    at += n;
    if (at >= length || reply[at++] != '|') {
        return 0;
    }
    if (at < length && reply[at] == '-') {
        gap = 1;
        ++at;
    } else {
        if (!(n = lookahead_decimal(reply + at, length - at, &source))) {
            return 0;
        }
        at += n;
    }
    if (at >= length || reply[at++] != '|' || !(n = lookahead_decimal(reply + at, length - at, &epoch))) {
        return 0;
    }
    at += n;
    if (at >= length || reply[at++] != '|' || !(n = lookahead_decimal(reply + at, length - at, &start))) {
        return 0;
    }
    at += n;
    if (at >= length || reply[at++] != ':' || !(n = lookahead_decimal(reply + at, length - at, &lag))) {
        return 0;
    }
    at += n;
    if (at >= length || reply[at++] != ':' || !(n = lookahead_decimal(reply + at, length - at, &pilot))) {
        return 0;
    }
    at += n;
    if (at >= length || reply[at++] != '|' || !(n = adapt_hex2(reply + at, length - at, &mask))) {
        return 0;
    }
    at += n;
    trate_entry rate;
    const int rate_n =
            trate_field(reply + at, length - at, &rate); /* ~E.N.H after the mask (core/tick_rate.h) */
    if (rate_n < 0) {
        return 0;
    }
    at += (size_t)rate_n;
    if (at >= length || reply[at] != '|' || lag > ADAPT_KMAX_MAX + 1 || pilot > ADAPT_PILOT_MAX ||
        epoch > ADAPT_EPOCH_MAX) {
        return 0;
    }
    const adapt_run *ran = &adapt_runs[tick % LOOKAHEAD_RING];
    const int late = tick <= completed && adapt_forward && ran->used &&
                     ran->tick == tick; /* a tick run on copies: checked below */
    if (tick <= completed && !late) {
        ++adapt_stale;
        return 0;
    }
    if (!late && tick - completed > 1 + adapt_kmax) {
        adapt_why = "ahead";
        return LOOKAHEAD_STOP_AHEAD;
    }
    const char *own = "";
    if (!gap) {
        if (JOIN_UNSEALED_OK(source)) {
            if (source >= tick || tick - source > adapt_kmax + 1) {
                adapt_why = "source_window";
                return LOOKAHEAD_STOP_AHEAD;
            }
            own = gate_proposal_any;
        } else {
            const lookahead_report *r = &lookahead_reports[source % LOOKAHEAD_RING];
            if (source >= tick || source > completed || tick - source > adapt_kmax + 1 || !r->used ||
                r->tick != source) {
                adapt_why = "source_window";
                return LOOKAHEAD_STOP_AHEAD;
            }
            own = r->blob;
            if (adapt_replay) {
                own = gate_proposal_any;
            }
        }
    }
    char prefix[224];
    if (at >= sizeof(prefix)) {
        return 0;
    }
    memcpy(prefix, reply, at);
    prefix[at] = 0;
    int ok = gate_permit_blobs(reply, length, prefix, stats.slot, wire_clients, own, adapt_scratch);
    if (ok < 0) {
        adapt_why = "own_proposal";
        return 56;
    }
    if (ok > 0 && adapt_replay && !gap) {
        const lookahead_report *r = &lookahead_reports[source % LOOKAHEAD_RING];
        if (strcmp(adapt_scratch[stats.slot - 1], r->blob)) {
            ++adapt_replay_own;
        }
    }
    if (!ok) {
        return 0;
    }
    if (mask >> wire_clients) {
        return 0;
    }
    if (mask >> (stats.slot - 1) & 1u) {
        adapt_why = "dropped";
        return ADAPT_STOP_DROPPED;
    }
    for (unsigned i = 0; i < wire_clients; i++) {
        if (adapt_scratch[i][0] && (gap || (mask >> i & 1u))) {
            adapt_why = gap ? "gap_inputs" : "dropped_inputs";
            return LOOKAHEAD_STOP_AHEAD;
        }
    }
    /* The rate entry, also on a tick run on forwarded copies: its first carrier may come after that tick. */
    if (trate_note(&rate, completed)) {
        adapt_why = "tick_rate";
        return TRATE_STOP_REASON;
    }
    adapt_entry e = {start, (unsigned)lag, (unsigned)pilot};
    if (!epoch || epoch > adapt_epoch + 1) {
        adapt_why = "epoch";
        return ADAPT_STOP_PLAN;
    }
    if (epoch == adapt_epoch + 1) {
        unsigned reason = adapt_adopt(&e, completed);
        if (reason) {
            return reason;
        }
    } else if (adapt_epoch - epoch < ADAPT_ENTRIES) {
        const adapt_entry *held = adapt_e((unsigned)epoch - 1);
        if (held->start != e.start || held->lag != e.lag || held->pilot != e.pilot) {
            adapt_why = "entry_copy";
            return ADAPT_STOP_PLAN;
        }
    }
    if (late) { /* a tick run on forwarded copies: the same source and inputs, or the session stops */
        int same = ran->gap == gap && (gap || ran->source == source) && ran->mask == mask;
        for (unsigned i = 0; same && i < wire_clients; i++) {
            same = !strcmp(ran->blobs[i], adapt_scratch[i]);
        }
        if (!same) {
            adapt_why = "forward_differs";
            return ADAPT_STOP_FORWARD;
        }
        adapt_runs[tick % LOOKAHEAD_RING].used = 0;
        ++adapt_fwd_checked;
        adapt_confirm(tick);
        return 0;
    }
    adapt_permit *p = &adapt_permits[tick % LOOKAHEAD_RING];
    if (p->used && p->tick == tick) {
        int same = p->gap == gap && p->source == (gap ? 0 : source) && p->epoch == (unsigned)epoch &&
                   p->mask == mask && p->entry.start == e.start && p->entry.lag == e.lag &&
                   p->entry.pilot == e.pilot;
        for (unsigned i = 0; same && i < wire_clients; i++) {
            same = !strcmp(p->blobs[i], adapt_scratch[i]);
        }
        if (!same) {
            adapt_why = "conflict";
            return LOOKAHEAD_STOP_CONFLICT;
        }
        ++adapt_duplicates;
        return 0;
    }
    p->tick = tick;
    p->used = 1;
    p->gap = gap;
    p->source = gap ? 0 : source;
    p->epoch = (unsigned)epoch;
    p->mask = mask;
    p->entry = e;
    for (unsigned i = 0; i < wire_clients; i++) {
        memcpy(p->blobs[i], adapt_scratch[i], strlen(adapt_scratch[i]) + 1);
    }
    if (!gap) {
        itime_mark(ITIME_PERMIT, source);
    }
    if (tick - completed > adapt_ahead_max) {
        adapt_ahead_max = tick - completed;
    }
    return 0;
}
/* The held permit for tick, checked against the schedule: 1 taken (s.inputs), 0 not held, else the stop
 * reason + 1. */
static unsigned adapt_take(uint64_t tick) {
    adapt_permit *p = &adapt_permits[tick % LOOKAHEAD_RING];
    if (!adapt_in_ring(tick)) {
        return 0;
    }
    if ((!p->used || p->tick != tick) &&
        adapt_fwd_ready(tick, NULL)) { /* no permit yet: the forwarded copies */
        adapt_run *r = &adapt_runs[tick % LOOKAHEAD_RING];
        adapt_fwd_ready(tick, r->blobs);
        r->tick = tick;
        r->source = adapt_cursor;
        r->mask = adapt_mask;
        r->used = 1;
        r->gap = adapt_fwd_ready(tick, NULL) == 2;
        for (unsigned i = 0; i < wire_clients; i++) {
            memcpy(blob_inputs[i], r->blobs[i], strlen(r->blobs[i]) + 1);
        }
        if (r->gap) {
            adapt_source_set = 0;
            ++adapt_gaps;
            ++adapt_fwd_runs;
            return 1;
        }
        adapt_fwds[adapt_cursor % ADAPT_FWD_RING].used = 0;
        adapt_source = adapt_cursor;
        adapt_source_set = 1;
        wire_lookahead = adapt_lag(adapt_cursor) - 1;
        adapt_cursor = adapt_next_source(adapt_cursor);
        ++adapt_fwd_runs;
        return 1;
    }
    if (!p->used || p->tick != tick) {
        return 0;
    }
    if (!adapt_epoch) {
        adapt_why = "no_plan";
        return ADAPT_STOP_PLAN + 1;
    }
    uint64_t apply = adapt_cursor + adapt_lag(adapt_cursor);
    if (apply < tick || (apply == tick) == p->gap || (!p->gap && p->source != adapt_cursor)) {
        adapt_why = "source";
        return ADAPT_STOP_SOURCE + 1;
    }
    if ((p->mask & adapt_mask) != adapt_mask) {
        adapt_why = "mask";
        return ADAPT_STOP_SOURCE + 1;
    }
    adapt_mask = p->mask;
    for (unsigned i = 0; i < wire_clients; i++) {
        memcpy(blob_inputs[i], p->blobs[i], strlen(p->blobs[i]) + 1);
    }
    if (p->gap) {
        adapt_source_set = 0;
        ++adapt_gaps;
    } else {
#ifdef ADAPT_WITH_PILOT
        if (adapt_mask) {
            pilot_drop_note(adapt_mask,
                            adapt_cursor); /* a dropped slot's rows stop with this proposal tick */
        }
#endif
        adapt_source = adapt_cursor;
        adapt_source_set = 1;
        wire_lookahead = adapt_lag(adapt_cursor) - 1; /* hit claims reconstruct the source as T-1-k */
        adapt_cursor = adapt_next_source(adapt_cursor);
    }
    p->used = 0;
    adapt_confirm(tick);
    return 1;
}

/* ---- Datagrams and the wait ---- */

static int adapt_matches(const char *reply, size_t length, const char *kind, uint64_t *value) {
    char head[64];
    size_t digits;
    int n = snprintf(head, sizeof(head), "%s|5|%s|%u|", kind, secret, stats.slot);
    if (n <= 0 || (size_t)n >= sizeof(head) || length <= (size_t)n || memcmp(reply, head, (size_t)n)) {
        return 0;
    }
    digits = lookahead_decimal(reply + n, length - (size_t)n, value);
    return digits && (size_t)n + digits == length;
}
/* The CRC-32 of zlib. */
static unsigned adapt_crc32(const char *text, size_t n) {
    unsigned crc = 0xFFFFFFFFu;
    for (size_t i = 0; i < n; i++) {
        crc ^= (unsigned char)text[i];
        for (unsigned bit = 0; bit < 8; bit++) {
            crc = (crc >> 1) ^ (0xEDB88320u & (0u - (crc & 1u)));
        }
    }
    return ~crc;
}
/* One NGPART datagram: kept by tick; with the last missing one the joined text is read like a permit that came
 * whole, so parts never decide which inputs a tick gets. Malformed: ignored. A lost one comes again with the
 * report's resend. */
static unsigned adapt_parts_receive(const char *reply, size_t length) {
    char head[64], whole[ADAPT_PARTS_MAX * ADAPT_PART_TEXT + 1];
    uint64_t v[4]; /* tick, part, parts, bytes */
    unsigned check = 0;
    int h = snprintf(head, sizeof(head), "NGPART|5|%s|%u|", secret, stats.slot);
    if (h <= 0 || (size_t)h >= sizeof(head) || length <= (size_t)h || memcmp(reply, head, (size_t)h)) {
        return 0;
    }
    size_t at = (size_t)h;
    for (unsigned i = 0; i < 4; i++) {
        size_t n = lookahead_decimal(reply + at, length - at, &v[i]);
        if (!n || at + n >= length || reply[at + n] != '|') {
            return 0;
        }
        at += n + 1;
    }
    if (length - at < 9 || reply[at + 8] != '|') {
        return 0;
    }
    for (unsigned i = 0; i < 8; i++) {
        const char c = reply[at + i];
        if (!((c >= '0' && c <= '9') || (c >= 'a' && c <= 'f'))) {
            return 0;
        }
        check = check << 4 | (unsigned)(c <= '9' ? c - '0' : c - 'a' + 10);
    }
    at += 9;
    if (!v[0] || !v[3] || v[3] > ADAPT_PARTS_MAX * ADAPT_PART_TEXT ||
        v[2] != (v[3] + ADAPT_PART_TEXT - 1) / ADAPT_PART_TEXT || v[1] >= v[2]) {
        return 0;
    }
    const size_t total = (size_t)v[3], from = (size_t)v[1] * ADAPT_PART_TEXT;
    const size_t size = total - from < ADAPT_PART_TEXT ? total - from : ADAPT_PART_TEXT;
    if (length - at != size) {
        return 0;
    }
    ++adapt_parts_received;
    adapt_parts_row *row = &adapt_parts[v[0] % ADAPT_PARTS_RING];
    if (v[0] < row->tick) {
        return 0;
    }
    if (row->tick != v[0] || row->total != total || row->check != check) {
        row->tick = v[0];
        row->total = (unsigned)total;
        row->check = check;
        row->have = 0;
    }
    memcpy(row->text + from, reply + at, size);
    row->have |= 1u << v[1];
    if (row->have != (1u << v[2]) - 1) {
        return 0;
    }
    memcpy(whole, row->text, total);
    whole[total] = 0;
    memset(row, 0, sizeof(*row));
    if (adapt_crc32(whole, total) != check) {
        return 0;
    }
    ++adapt_parts_joined;
    return adapt_permit_receive(whole, total, stats.completed);
}
/* One datagram read held_us after it may have arrived: 0 to go on, otherwise the stop reason. */
static unsigned adapt_datagram(char *reply, int count, uint64_t held_us) {
    uint64_t value = 0;
    if (count > 0 && blane_is_raw(reply, (size_t)count)) { /* bytes as they are: no text, a 0 may stand in it */
        blane_receive(reply, (size_t)count);
        return 0;
    }
    reply[count] = 0;
    if ((size_t)count != strlen(reply)) {
        return 0;
    }
    if (sync_view_receive(reply, (size_t)count)) {
        return 0; /* the relay's sync view: presentation only */
    }
    if (blane_receive(reply, (size_t)count)) {
        return 0; /* the bulk lane (core/net/bulk_lane.h): records beside the inputs */
    }
    if (adapt_matches(reply, (size_t)count, "NGSTOP", &value)) {
        return value <= stats.completed ? 1u : 0u;
    }
    if (!strncmp(reply, "NGFWD|5|", 8)) {
        return adapt_fwd_receive(reply, (size_t)count);
    }
    if (!strncmp(reply, "NGPART|5|", 9)) {
        return adapt_parts_receive(reply, (size_t)count); /* a permit too large for one packet */
    }
    if (adapt_matches(reply, (size_t)count, "NGFWDW",
                      &value)) { /* the relay's grant: wider only, within this client's rings */
        if (adapt_forward && value > adapt_fwd_top && value <= GATE_FORWARD_MAX) {
            adapt_fwd_top = (unsigned)value;
        }
        return 0;
    }
    if (adapt_matches(reply, (size_t)count, "NGCARRY", &value)) {
        /* this line loses packets, or no longer (1): what a new report takes along */
        if (value && value <= ADAPT_CARRY_MAX) {
            lookahead_redundant = (unsigned)value;
        }
        return 0;
    }
    if (adapt_matches(reply, (size_t)count, "NGDROP", &value)) {
        adapt_why = "dropped";
        return ADAPT_STOP_DROPPED;
    }
    if (adapt_matches(reply, (size_t)count, "NGPING", &value)) {
        char pong[128];
        int n = snprintf(pong, sizeof(pong), "NGPONG|5|%s|%u|%llu|%llu", secret, stats.slot,
                         (unsigned long long)value,
                         (unsigned long long)(held_us > 1000000000ULL ? 1000000000ULL : held_us));
        if (n > 0 && (size_t)n < sizeof(pong)) {
            send(connection, pong, n, 0);
            ++adapt_pings;
        }
        return 0;
    }
    return adapt_permit_receive(reply, (size_t)count, stats.completed);
}
/* A failed UDP receive: idle errors return 0; recoverable OS/ICMP errors retry up to 64 consecutive
 * errors before stopping with 8; fatal errors stop immediately and record the diagnostic label and code. */
static const char *adapt_recv_error_label(int error) {
    switch (error) {
        case WSA_IO_PENDING:
            return "socket_iopending";
        case WSAEMSGSIZE:
            return "socket_msgsize";
        case WSAENETDOWN:
            return "socket_netdown";
        case WSAENETUNREACH:
            return "socket_netunreach";
        case WSAENETRESET:
            return "socket_netreset";
        case WSAECONNABORTED:
            return "socket_connaborted";
        case WSAECONNRESET:
            return "socket_connreset";
        case WSAENOBUFS:
            return "socket_nobufs";
        case WSAECONNREFUSED:
            return "socket_connrefused";
        case WSAEHOSTUNREACH:
            return "socket_hostunreach";
        case WSAENOTSOCK:
            return "socket_notsock";
        case 0:
            return "socket_zero";
        default:
            return "socket";
    }
}
static unsigned adapt_recv_error_stop(int error) {
    if (error == WSAETIMEDOUT || error == WSAEWOULDBLOCK || error == WSAEINTR) {
        return 0u;
    }
    /* WSA_IO_PENDING: a recv whose time limit ran out in the moment something arrived (x4/src/net.rs). */
    if (error == WSA_IO_PENDING || error == WSAEMSGSIZE || error == WSAENETDOWN || error == WSAENETUNREACH ||
        error == WSAENETRESET || error == WSAECONNABORTED || error == WSAECONNRESET || error == WSAENOBUFS ||
        error == WSAECONNREFUSED || error == WSAEHOSTUNREACH) {
        if (++adapt_recv_err_streak < 64u) {
            return 0u;
        }
    }
    adapt_recv_err = error;
    adapt_why = adapt_recv_error_label(error);
    return 8u;
}
/* Forwarding: a tick run on copies whose permit is missing while a later tick's came: that datagram was lost (or
 * overtaken). The one report that brings it again goes out at once, not first when this client has to wait. */
static void adapt_ask_lost(ULONGLONG now) {
    uint64_t newest = 0; /* the newest confirmed tick, plus 1 */
    int sent = 0;
    for (unsigned i = 0; i < LOOKAHEAD_RING; i++) {
        if (adapt_conf[i] > newest) {
            newest = adapt_conf[i];
        }
    }
    if (newest <= adapt_final + 1) {
        return;
    }
    for (unsigned i = 0; i < LOOKAHEAD_RING; i++) {
        const adapt_run *ran = &adapt_runs[i];
        const uint64_t source = adapt_brought_by(ran);
        lookahead_report *r = &lookahead_reports[source % LOOKAHEAD_RING];
        if (!ran->used || ran->tick + 1 >= newest || !r->used || r->tick != source ||
            now - r->sent < LOOKAHEAD_RESEND_MS) {
            continue;
        }
        lookahead_send(r, now);
        ++adapt_lost_asked;
        sent = 1;
    }
    if (sent) {
        adapt_parts_hello();
    }
}
/* Every datagram already queued, without blocking; a ping's hold is the time since the queue was empty. */
static unsigned adapt_drain(char *reply, size_t capacity) {
    for (unsigned i = 0; i < 4 * LOOKAHEAD_RING; i++) {
        u_long queued = 0;
        LARGE_INTEGER now;
        if (ioctlsocket(connection, FIONREAD, &queued)) {
            return 0;
        }
        QueryPerformanceCounter(&now);
        if (!queued) {
            adapt_empty = now;
            adapt_ask_lost(GetTickCount64());
            return 0;
        }
        int count = recv(connection, reply, (int)capacity - 1, 0);
        if (count < 0) {
            return adapt_recv_error_stop(WSAGetLastError());
        }
        adapt_recv_err_streak = 0;
        unsigned reason = adapt_datagram(reply, count, ft_us(adapt_empty, now));
        if (reason) {
            return reason;
        }
    }
    return 0;
}
static void adapt_resend(uint64_t completed, ULONGLONG now) {
    /* Every report whose permit has not come. Forwarding: from the one the permit of F+1 waits for, however far
     * back that is; without it the window's kmax. */
    uint64_t t = completed > adapt_kmax ? completed - adapt_kmax : 0;
    if (adapt_forward && adapt_epoch) {
        t = adapt_oldest_needed();
    }
    int sent = 0;
    for (; t <= completed; t++) {
        lookahead_report *r = &lookahead_reports[t % LOOKAHEAD_RING];
        if (r->used && r->tick == t && now - r->sent >= LOOKAHEAD_RESEND_MS) {
            lookahead_send(r, now);
            ++adapt_resends;
            sent = 1;
            if (!t) {
                adapt_fwd_hello();
            }
        }
    }
    if (sent) {
        adapt_parts_hello();
    }
}
/* Only the first permit waits for the slowest loader. */
static uint64_t adapt_wait_limit(uint64_t want) {
    return want <= 1 && first_wait_ms > timeout_ms ? first_wait_ms : timeout_ms;
}
/* Longest a wait goes on without a ping of the relay (the probe's MP_RELAY_SILENT_S), in real time: a relay that lives
 * pings every waiting player, so a silent one is gone, or this PC's connection is. Behind the first permit only once
 * the relay has pinged this player (one who joins a running game waits for permits before its first ping). */
#define ADAPT_SILENT_MS 60000u
static int adapt_relay_gone(uint64_t want, int pinged, uint64_t silent_ms) {
    return (want <= 1 || pinged) && silent_ms > (timeout_ms < ADAPT_SILENT_MS ? timeout_ms : ADAPT_SILENT_MS);
}
/* 0: the permit for completed+1 is taken; otherwise the stop reason. */
static unsigned adapt_wait(char *reply, size_t capacity) {
    uint64_t want = stats.completed + 1;
    ULONGLONG start = GetTickCount64();
    ULONGLONG heard = start; /* when the newest ping was answered */
    uint64_t pings = adapt_pings;
    int blocked = 0;
    for (;;) {
        ULONGLONG now = GetTickCount64();
        double drift = fabs(*(double *)(X4P(GAME_RVA)) - stats.game);
        if (drift > stats.wait_game_delta) {
            stats.wait_game_delta = drift;
        }
        if (drift > 0) {
            return 5;
        }
        if (closed_window()) {
            return 6;
        }
        unsigned reason = adapt_drain(reply, capacity);
        if (reason) {
            return reason;
        }
        reason = adapt_take(want);
        if (reason == 1) {
            if (!blocked) {
                ++adapt_ready;
            }
            return 0;
        }
        if (reason) {
            return reason - 1;
        }
        if (now - start > adapt_wait_limit(want)) {
            return 7;
        }
        if (adapt_pings != pings) {
            pings = adapt_pings;
            heard = now;
        }
        if (adapt_relay_gone(want, pings != 0, now - heard)) {
            adapt_why = "relay_silent";
            return 7;
        }
        adapt_resend(stats.completed, now);
        blocked = 1;
        /* The queue was just found empty: what this receive returns arrived while it blocked (held 0). */
        swatch_wait();
        int count = recv(connection, reply, (int)capacity - 1, 0);
        int recv_error = count < 0 ? WSAGetLastError() : 0;
        swatch_waited(); /* diagnostics/watches/step_watch.h: the relay's wait */
        if (count < 0) {
            unsigned stop = adapt_recv_error_stop(recv_error);
            if (stop) {
                return stop;
            }
            QueryPerformanceCounter(&adapt_empty);
            ++adapt_idle;
            continue;
        }
        adapt_recv_err_streak = 0;
        reason = adapt_datagram(reply, count, 0);
        if (reason) {
            return reason;
        }
    }
}

/* ---- Frame ---- */

/* Whether tick can be taken now (the render-only frames' plan, presentation/render/render_frames.h). */
static int adapt_held(uint64_t tick) {
    const adapt_permit *p = &adapt_permits[tick % LOOKAHEAD_RING];
    return ((p->used && p->tick == tick) || adapt_fwd_ready(tick, NULL)) && adapt_in_ring(tick);
}
/* A proposal at a quiet tick stops the session before it is sealed (192); 0 otherwise. */
static unsigned adapt_quiet_check(void) {
    if (adapt_epoch && blob_proposal[0] && adapt_quiet(stats.completed)) {
        adapt_why = "quiet_input";
        return ADAPT_STOP_QUIET;
    }
    return 0;
}
/* One gated frame: seal the report of stats.completed (quiet ticks carry nothing), send it, wait for the next
 * permit. */
static unsigned adapt_frame(const char *packet, size_t length, char *reply, size_t capacity) {
    unsigned quiet = adapt_quiet_check();
    if (quiet) {
        return quiet;
    }
    if (!lookahead_seal(stats.completed, packet, length, blob_proposal)) {
        return 56;
    }
    itime_mark(ITIME_SEND, stats.completed);
    lookahead_send_new(stats.completed, GetTickCount64());
    if (!stats.completed) {
        adapt_fwd_hello();
    }
    if (!adapt_parts_hellos) {
        adapt_parts_hello(); /* with this client's first report, a joiner's too */
    }
    return adapt_wait(reply, capacity);
}

/* ---- Configuration and status ---- */

/* gate.adaptive_forward(on) after gate.lookahead_adaptive, before the start; then only the same value. */
static int adapt_forward_configure(int on) {
    if (used) {
        return wire_adaptive && adapt_forward == (on != 0);
    }
    if (!wire_adaptive) {
        return 0;
    }
    adapt_forward = on != 0;
    return 1;
}
/* Protocol 5 (0 keeps protocols 2-4): after gate.wire(3, N), before the start; once started only the same
 * maximum. */
static int adapt_configure(unsigned kmax) {
    int valid = wire_version == 3 && kmax >= 1 && kmax <= ADAPT_KMAX_MAX &&
                !peer_on(); /* peer links extend protocol 4 only */
    if (used) {
        return valid && wire_adaptive && kmax == adapt_kmax;
    }
    if (!valid) {
        return 0;
    }
    /* Until the plan, the window maximum bounds every check that reads the window (pilot_delay_covers). */
    wire_adaptive = 1;
    adapt_kmax = kmax;
    wire_lookahead = kmax;
    char replay[8] = {0};
    adapt_replay =
            GetEnvironmentVariableA("X4LAN_REPLAY_INPUTS", replay, sizeof(replay)) == 1 && replay[0] == '1';
    return 1;
}
/* Hot-join (X4MJ JOIN_SEC_ADAPT): snapshot live protocol-5 adaptive state at save tick T. 1 when active. */
static __attribute__((unused)) int adapt_join_snapshot(uint64_t *entry_start, uint64_t *cursor,
                                                       unsigned *kmax, unsigned *epoch, unsigned *lag,
                                                       unsigned *pilot, unsigned *mask, unsigned *follows,
                                                       unsigned *forward) {
    if (!wire_adaptive || !adapt_epoch) {
        return 0;
    }
    const adapt_entry *e = adapt_e(adapt_epoch - 1);
    *entry_start = e->start;
    *cursor = adapt_cursor;
    *kmax = adapt_kmax;
    *epoch = adapt_epoch;
    *lag = e->lag;
    *pilot = e->pilot;
    *mask = adapt_mask;
    *follows = adapt_follows ? 1u : 0u;
    *forward = adapt_forward ? 1u : 0u;
    return 1;
}
/* Hot-join admission (X4MJ JOIN_SEC_ADAPT): restore the session's live protocol-5 schedule at tick base_tick
 * so the joiner replays ticks T+1..L under the exact same adaptive transitions. 1 accepted, 0 refused. */
static __attribute__((unused)) int adapt_join_adopt(uint64_t base_tick, uint64_t entry_start, uint64_t cursor,
                                                    unsigned epoch, unsigned lag, unsigned pilot,
                                                    unsigned mask, unsigned follows) {
    if (!wire_adaptive || !epoch || epoch > ADAPT_EPOCH_MAX || lag < 1 || lag > adapt_kmax + 1 ||
        pilot < adapt_pilot_min(lag) || pilot > ADAPT_PILOT_MAX || follows > 1u) {
        adapt_why = "join_adapt";
        return 0;
    }
    const adapt_entry e = {entry_start, lag, pilot};
    if (!adapt_pilot_adopt(&e)) {
        adapt_why = "join_pilot_delay";
        return 0;
    }
    memset(adapt_entries, 0, sizeof(adapt_entries));
    memset(adapt_permits, 0, sizeof(adapt_permits));
    *adapt_e(epoch - 1) = e;
    adapt_epoch = epoch;
    adapt_cursor = cursor;
    adapt_mask =
            stats.slot >= 1 && stats.slot <= GATE_CLIENTS_MAX ? (mask & ~(1u << (stats.slot - 1))) : mask;
    adapt_follows = follows ? 1 : 0;
    if (adapt_follows) {
#ifdef ADAPT_WITH_PILOT
        pilot_quiet_of = adapt_quiet;
        pilot_delay_of = adapt_lag;
#endif
    }
    wire_lookahead = lag - 1;
    adapt_final = base_tick;
    return 1;
}
static int adapt_status(char *out, size_t capacity) {
    const adapt_entry *e = adapt_epoch ? adapt_e(adapt_epoch - 1) : NULL;
    int n = snprintf(
            out, capacity,
            "adaptive kmax=%u epoch=%u k=%d lag=%u pilot=%u start=%llu cursor=%llu mask=%02x gaps=%llu pings=%llu ready=%llu "
            "ahead_max=%llu idle=%llu resends=%llu stale=%llu duplicates=%llu forward=%d window=%u final=%llu fwd_runs=%llu fwd_checked=%llu "
            "fwd_received=%llu fwd_dupes=%llu fwd_stale=%llu why=%s replay=%d/%llu parts=%llu/%llu lost=%llu/%llu "
            "carry=%u/%llu",
            adapt_kmax, adapt_epoch, e ? (int)e->lag - 1 : -1, e ? e->lag : 0u, e ? e->pilot : 0u,
            (unsigned long long)(e ? e->start : 0), (unsigned long long)adapt_cursor, adapt_mask,
            (unsigned long long)adapt_gaps, (unsigned long long)adapt_pings, (unsigned long long)adapt_ready,
            (unsigned long long)adapt_ahead_max, (unsigned long long)adapt_idle,
            (unsigned long long)adapt_resends, (unsigned long long)adapt_stale,
            (unsigned long long)adapt_duplicates, adapt_forward ? (int)adapt_fwd_window() : -1, adapt_fwd_top,
            (unsigned long long)adapt_final, (unsigned long long)adapt_fwd_runs,
            (unsigned long long)adapt_fwd_checked, (unsigned long long)adapt_fwd_received,
            (unsigned long long)adapt_fwd_dupes, (unsigned long long)adapt_fwd_stale, adapt_why, adapt_replay,
            (unsigned long long)adapt_replay_own, (unsigned long long)adapt_parts_received,
            (unsigned long long)adapt_parts_joined, (unsigned long long)adapt_lost_asked,
            (unsigned long long)adapt_ring_waits, lookahead_redundant, (unsigned long long)lookahead_copies);
    if (n > 0 && (size_t)n < capacity && adapt_recv_err >= 0) {
        n += snprintf(out + n, capacity - (size_t)n, " recv_err=%d", adapt_recv_err);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#else
#include "core/net/adaptive/rust.h"
#endif
