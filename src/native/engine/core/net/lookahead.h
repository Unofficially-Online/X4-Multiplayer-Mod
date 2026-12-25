/* Lookahead: protocol 4, the input wire with a permit window of k ticks (1..8).
 * Tick T's permit comes once every client reported tick T-1-k, and it carries the proposals sealed then.
 * A client runs at most k ticks ahead of the last tick all reported, and never guesses an input.
 * Turn on: native_gate_lookahead = 1 (the session default; gate.lookahead(k) after gate.wire(3, N)).
 * Limits: fail closed: a permit past the window, two permits for one tick or a changed own proposal stop.
 * History: docs/native/history/lookahead.md */

#ifndef X4MP_RUST_LOOKAHEAD /* the C module; Rust: src/native/rust/engine */
/* How it works.
 * The client keeps the sealed reports of ticks completed-k..completed, sent once and resent while it waits,
 * and the permits that came for ticks completed+1..completed+1+k. It reads the socket without blocking every
 * frame, so a relay stop is seen at once. Peer links (peer.h), the relay's drops (k/<mask>) and the step rate
 * (~E.N.H, core/tick_rate.h) ride on the same permits; with them off nothing changes. */

/* Entry points (core/gate.c and the Linux gate).
 *   lookahead_reset()                            start_gate (UI thread): the window, peer links, sync view
 *   lookahead_frame(packet, n, reply, capacity)  every gated frame (main thread; also render_frames.h):
 *                                                seal and send the report, wait for the next permit
 *   lookahead_status(out, capacity)              gate.lookahead_status (core/gate_lua_wire.h)
 *   lookahead_decimal(s, n, &value)              also adaptive.h and peer.h */

/* Switches (session defaults: tools/dev/native_gate_defaults.lua).
 *   native_gate_lookahead   1 (default, with the protocol 3 wire); 'adaptive' is protocol 5 (adaptive.h)
 *   Stops: LOOKAHEAD_STOP_AHEAD 102, LOOKAHEAD_STOP_CONFLICT 103, LOOKAHEAD_STOP_DROPPED 193, 56 (a changed
 *   own proposal), PEER_STOP_MISMATCH 104, TRATE_STOP_REASON 232, the wire crypto's (wcg.stop), and the
 *   gate's 1 (relay stop), 5 (clock drift), 6 (window closed), 7 (relay timeout), 8 (socket error). */

#include "core/net/lookahead/types.h"

/* ---- Window state ---- */

static lookahead_report lookahead_reports[LOOKAHEAD_RING];
static lookahead_permit lookahead_permits[LOOKAHEAD_RING];
static char lookahead_scratch[GATE_CLIENTS_MAX][GATE_BLOB_HEX_MAX + 1];
static uint64_t lookahead_ready, lookahead_ahead_max, lookahead_idle, lookahead_resends, lookahead_stale,
        lookahead_duplicates;
static unsigned lookahead_dropped; /* the drop mask of the permits taken so far */
static unsigned lookahead_recv_err_streak;
/* Canonical decimal (no sign, no leading zero) at s[0..n): digits used, or 0. */
static size_t lookahead_decimal(const char *s, size_t n, uint64_t *out) {
    size_t i = 0;
    uint64_t value = 0;
    for (; i < n && s[i] >= '0' && s[i] <= '9'; i++) {
        unsigned digit = (unsigned)(s[i] - '0');
        if ((i && s[0] == '0') || value > (UINT64_MAX - digit) / 10) {
            return 0;
        }
        value = value * 10 + digit;
    }
    if (i) {
        *out = value;
    }
    return i;
}

#include "core/net/lookahead/neighbours.h" /* peer links, hot join, sync view */

static void lookahead_reset(void) {
    memset(lookahead_reports, 0, sizeof(lookahead_reports));
    memset(lookahead_permits, 0, sizeof(lookahead_permits));
    lookahead_ready = lookahead_ahead_max = lookahead_idle = lookahead_resends = lookahead_stale =
            lookahead_duplicates = 0;
    lookahead_dropped = 0;
    lookahead_recv_err_streak = 0;
    peer_reset();
    sync_view_reset();
}

/* ---- Reports: seal, send, resend ---- */

/* Keep the report of tick: its datagram and the sealed local proposal. The ring holds k+1 consecutive ticks,
 * so their slots never collide. */
static int lookahead_seal(uint64_t tick, const char *packet, size_t length, const char *blob) {
    size_t size = blob ? strlen(blob) : GATE_BLOB_HEX_MAX + 1;
    if (!packet || !length || length >= GATE_STATE_MAX || !gate_blob_valid(blob, size)) {
        return 0;
    }
    lookahead_report *r = &lookahead_reports[tick % LOOKAHEAD_RING];
    r->tick = tick;
    r->used = 1;
    r->sent = 0;
    r->length = length;
    memcpy(r->packet, packet, length);
    r->packet[length] = 0;
    memcpy(r->blob, blob, size + 1);
    return 1;
}
static void lookahead_send(lookahead_report *r, ULONGLONG now) {
    gate_wire_send(r->packet, r->length);
    r->sent = now;
    ++stats.waits;
}
/* the copies of older reports a new report takes along (LOOKAHEAD_REDUNDANT, lookahead/types.h) */
static unsigned lookahead_redundant = LOOKAHEAD_REDUNDANT; /* the tests of exact datagram counts set 0 */
static uint64_t lookahead_copies;
static void lookahead_send_new(uint64_t tick, ULONGLONG now) {
    lookahead_send(&lookahead_reports[tick % LOOKAHEAD_RING], now);
    for (unsigned i = 1; i <= lookahead_redundant && i < LOOKAHEAD_RING && i <= tick; i++) {
        const lookahead_report *r = &lookahead_reports[(tick - i) % LOOKAHEAD_RING];
        if (r->used && r->tick == tick - i) {
            gate_wire_send(r->packet, r->length);
            ++lookahead_copies;
        }
    }
}
/* While waiting: every report of the window not sent for 100 ms. The report of tick completed-k is the one
 * the awaited permit needs. */
static void lookahead_resend(uint64_t completed, ULONGLONG now) {
    for (uint64_t t = peer_resend_from(completed > wire_lookahead ? completed - wire_lookahead : 0);
         t <= completed; t++) {
        lookahead_report *r = &lookahead_reports[t % LOOKAHEAD_RING];
        if (r->used && r->tick == t && now - r->sent >= LOOKAHEAD_RESEND_MS) {
            lookahead_send(r, now);
            ++lookahead_resends;
        }
    }
}

/* ---- Permits: receive, take ---- */

/* NGGO|4|<token>|<slot>|<T>|<k>[/<mask>][~E.N.H]|<blob 1>|...|<blob N>. Answers:
 *   1    held, or an identical copy
 *   0    not this client's permit, malformed, or for a tick already run (with peer links still checked)
 *   -1   a different own proposal (56)
 *   -2   beyond the window, or proposals before tick 0 (102)
 *   -3   a different copy of a held permit, or a smaller drop mask (103)
 *   -4   a peer copy differs (104, peer links only)
 *   -5   this client is dropped (193)
 *   -6   a step-rate entry refused (232) */
static int lookahead_permit_receive(const char *reply, size_t length, uint64_t completed) {
    char head[64], prefix[192];
    uint64_t tick = 0, k = wire_lookahead;
    int n = snprintf(head, sizeof(head), "NGGO|4|%s|%u|", secret, stats.slot);
    if (!reply || n <= 0 || (size_t)n >= sizeof(head) || length >= GATE_PERMIT_MAX || length <= (size_t)n ||
        memcmp(reply, head, (size_t)n) || !lookahead_decimal(reply + n, length - (size_t)n, &tick)) {
        return 0;
    }
    int p = snprintf(prefix, sizeof(prefix), "%s%llu|%u", head, (unsigned long long)tick, wire_lookahead);
    if (p <= 0 || (size_t)p >= sizeof(prefix) || length < (size_t)p || memcmp(reply, prefix, (size_t)p)) {
        return 0;
    }
    unsigned mask = 0;
    if (length > (size_t)p + 3 &&
        reply[p] == '/') { /* k/<mask>: the relay dropped these slots (DropBarrier) */
        const char hi = reply[p + 1], lo = reply[p + 2];
        const int h = hi >= '0' && hi <= '9'   ? hi - '0'
                      : hi >= 'a' && hi <= 'f' ? hi - 'a' + 10
                                               : -1,
                  l = lo >= '0' && lo <= '9'   ? lo - '0'
                      : lo >= 'a' && lo <= 'f' ? lo - 'a' + 10
                                               : -1;
        if (h < 0 || l < 0 || (size_t)p + 3 >= sizeof(prefix)) {
            return 0;
        }
        mask = (unsigned)(h * 16 + l);
        if (!mask || (mask >> wire_clients) || peer_on()) {
            return -2;
        }
        if (mask >> (stats.slot - 1) & 1u) {
            return -5;
        }
        memcpy(prefix + p, reply + p, 3);
        p += 3;
        prefix[p] = 0;
    }
    /* ~E.N.H: the newest rate entry when the relay issued this permit (core/tick_rate.h), if any. */
    trate_entry rate;
    const int rate_n = trate_field(reply + p, length - (size_t)p, &rate);
    if (rate_n < 0 || (rate_n > 0 && (size_t)(p + rate_n) >= sizeof(prefix))) {
        return 0;
    }
    if (rate_n > 0) {
        if (peer_on()) {
            return -2; /* peer links run past the permits: no rate changes there */
        }
        memcpy(prefix + p, reply + p, (size_t)rate_n);
        p += rate_n;
        prefix[p] = 0;
    }
    int stale = tick <= completed;
    if (stale && !peer_on()) {
        ++lookahead_stale;
        return 0;
    }
    if (!stale && tick - completed > 1 + k) {
        return -2;
    }
    const char *own = "";
    if (tick > k) {
        uint64_t source = tick - 1 - k;
        const lookahead_report *r = &lookahead_reports[source % LOOKAHEAD_RING];
        if (JOIN_UNSEALED_OK(source)) {
            own = gate_proposal_any;
        } else {
            if (!r->used || r->tick != source) {
                if (stale) {
                    ++lookahead_stale;
                    return 0;
                }
                return -2;
            }
            own = r->blob;
        }
    }
    int ok = gate_permit_blobs(reply, length, prefix, stats.slot, wire_clients, own, lookahead_scratch);
    if (ok <= 0) {
        return ok;
    }
    if (tick <= k) {
        for (unsigned i = 0; i < wire_clients; i++) {
            if (lookahead_scratch[i][0]) {
                return -2;
            }
        }
    }
    if (mask && tick <= k) {
        return -2;
    }
    for (unsigned i = 0; i < wire_clients; i++) {
        if ((mask >> i & 1u) && lookahead_scratch[i][0]) {
            return -2; /* a stand-in carries nothing */
        }
    }
    if (!stale && (mask & lookahead_dropped) != lookahead_dropped) {
        return -3; /* a drop is never undone */
    }
    if (stale) {
        ++lookahead_stale;
        ok = peer_permit(tick, lookahead_scratch);
        return ok < 0 ? ok : 0;
    } /* peer links: a tick already run is checked */
    if (trate_note(&rate, completed)) {
        return -6; /* stop 232 (trate_why) */
    }
    lookahead_permit *e = &lookahead_permits[tick % LOOKAHEAD_RING];
    if (e->used && e->tick == tick) {
        if (e->mask != mask) {
            return -3;
        }
        for (unsigned i = 0; i < wire_clients; i++) {
            if (strcmp(e->blobs[i], lookahead_scratch[i])) {
                return -3;
            }
        }
        ++lookahead_duplicates;
        return peer_permit(tick, lookahead_scratch);
    }
    e->tick = tick;
    e->used = 1;
    e->mask = mask;
    for (unsigned i = 0; i < wire_clients; i++) {
        memcpy(e->blobs[i], lookahead_scratch[i], strlen(lookahead_scratch[i]) + 1);
    }
    if (tick - completed > lookahead_ahead_max) {
        lookahead_ahead_max = tick - completed;
    }
    return peer_permit(tick, lookahead_scratch);
}
/* The held permit for tick becomes s.inputs (the proposals of tick-1-k); with peer links, never more than
 * m ticks past the permits, else the peer records. */
static int lookahead_take(uint64_t tick) {
    if (peer_holds(tick)) {
        return 0;
    }
    lookahead_permit *e = &lookahead_permits[tick % LOOKAHEAD_RING];
    if (!e->used || e->tick != tick) {
        return peer_take(tick);
    }
    for (unsigned i = 0; i < wire_clients; i++) {
        memcpy(blob_inputs[i], e->blobs[i], strlen(e->blobs[i]) + 1);
    }
    lookahead_dropped |= e->mask;
#ifdef LOOKAHEAD_WITH_PILOT
    if (e->mask && tick > wire_lookahead) {
        pilot_drop_note(e->mask, tick - 1 - wire_lookahead); /* the proposals this permit carries */
    }
#endif
    e->used = 0;
    return 1;
}

/* ---- Stops and drops ---- */

/* NGSTOP|4|<token>|<slot>|<tick> for any tick this client reported: the relay answers the report it is
 * holding, which may lag the newest by up to k. */
static int lookahead_stop(const char *reply, size_t length, uint64_t completed) {
    char head[64];
    uint64_t tick = 0;
    size_t digits;
    int n = snprintf(head, sizeof(head), "NGSTOP|4|%s|%u|", secret, stats.slot);
    if (!reply || n <= 0 || (size_t)n >= sizeof(head) || length <= (size_t)n ||
        memcmp(reply, head, (size_t)n)) {
        return 0;
    }
    digits = lookahead_decimal(reply + n, length - (size_t)n, &tick);
    return digits && (size_t)n + digits == length && tick <= completed;
}
/* NGDROP|4|<token>|<slot>|<tick>: the relay dropped this client. */
static int lookahead_dropped_notice(const char *reply, size_t length) {
    char head[64];
    uint64_t tick = 0;
    size_t digits;
    int n = snprintf(head, sizeof(head), "NGDROP|4|%s|%u|", secret, stats.slot);
    if (!reply || n <= 0 || (size_t)n >= sizeof(head) || length <= (size_t)n ||
        memcmp(reply, head, (size_t)n)) {
        return 0;
    }
    digits = lookahead_decimal(reply + n, length - (size_t)n, &tick);
    return digits && (size_t)n + digits == length;
}

/* ---- Receive loop ---- */

/* One received datagram: 0 to go on, otherwise the stop reason. */
static unsigned lookahead_datagram(char *reply, int count) {
    reply[count] = 0;
    if ((size_t)count != strlen(reply)) {
        return 0;
    }
    if (sync_view_receive(reply, (size_t)count)) {
        return 0;
    }
    if (lookahead_stop(reply, (size_t)count, stats.completed)) {
        return 1;
    }
    if (lookahead_dropped_notice(reply, (size_t)count)) {
        return LOOKAHEAD_STOP_DROPPED;
    }
    int accepted = lookahead_permit_receive(reply, (size_t)count, stats.completed);
    return accepted == -1   ? 56u
           : accepted == -2 ? LOOKAHEAD_STOP_AHEAD
           : accepted == -3 ? LOOKAHEAD_STOP_CONFLICT
           : accepted == -4 ? PEER_STOP_MISMATCH
           : accepted == -5 ? LOOKAHEAD_STOP_DROPPED
           : accepted == -6 ? TRATE_STOP_REASON
                            : 0u;
}
static unsigned lookahead_recv_error_stop(int error) {
    if (error == WSAETIMEDOUT || error == WSAEWOULDBLOCK || error == WSAEINTR) {
        return 0u;
    }
    if (error == WSA_IO_PENDING || error == WSAEMSGSIZE || error == WSAENETDOWN || error == WSAENETUNREACH || error == WSAENETRESET ||
        error == WSAECONNABORTED || error == WSAECONNRESET || error == WSAENOBUFS ||
        error == WSAECONNREFUSED || error == WSAEHOSTUNREACH) {
        if (++lookahead_recv_err_streak < 64u) {
            return 0u;
        }
    }
    return 8u;
}
/* Every datagram already queued, without blocking and bounded per call: held permits are counted when they
 * arrive, and a relay stop is seen next frame. */
static unsigned lookahead_drain(char *reply, size_t capacity) {
    for (unsigned i = 0; i < 4 * LOOKAHEAD_RING; i++) {
        u_long queued = 0;
        if (ioctlsocket(connection, FIONREAD, &queued) || !queued) {
            return 0;
        }
        int count = gate_wire_recv(reply, (int)capacity - 1);
        if (count < 0) {
            return lookahead_recv_error_stop(WSAGetLastError());
        }
        lookahead_recv_err_streak = 0;
        if (wcg.stop) {
            return wcg.stop; /* wire crypto: an authentic datagram with invalid content */
        }
        unsigned reason = lookahead_datagram(reply, count);
        if (reason) {
            return reason;
        }
    }
    return 0;
}
/* 0: the permit for completed+1 is taken; otherwise the stop reason. */
static unsigned lookahead_wait(char *reply, size_t capacity) {
    uint64_t want = stats.completed + 1;
    ULONGLONG start = GetTickCount64();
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
        unsigned reason = lookahead_drain(reply, capacity);
        if (!reason) {
            reason = peer_poll(now);
        }
        if (reason) {
            return reason;
        }
        if (lookahead_take(want)) {
            if (!blocked) {
                ++lookahead_ready;
            }
            return 0;
        }
        if (now - start > timeout_ms) {
            return 7;
        }
        lookahead_resend(stats.completed, now);
        if (wcg.stop) {
            return wcg.stop;
        }
        blocked = 1;
        if (peer_socket != INVALID_SOCKET) { /* peer links: wake on either socket */
            swatch_wait();
            int ready = peer_block(25, &reason);
            swatch_waited(); /* diagnostics/watches/step_watch.h: the relay's wait */
            if (reason) {
                return reason;
            }
            if (ready < 0) {
                return 8;
            }
            if (!ready) {
                ++lookahead_idle;
            }
            continue;
        }
        swatch_wait();
        int count = gate_wire_recv(reply, (int)capacity - 1);
        int recv_error = count < 0 ? WSAGetLastError() : 0;
        swatch_waited();
        if (count < 0) {
            unsigned stop = lookahead_recv_error_stop(recv_error);
            if (stop) {
                return stop;
            }
            ++lookahead_idle;
            continue;
        }
        lookahead_recv_err_streak = 0;
        if (wcg.stop) {
            return wcg.stop;
        }
        reason = lookahead_datagram(reply, count);
        if (reason) {
            return reason;
        }
    }
}

/* ---- Frame ---- */

/* One gated frame: seal and send the report of stats.completed, then wait for the permit of the next tick,
 * often already held. */
static unsigned lookahead_frame(const char *packet, size_t length, char *reply, size_t capacity) {
    if (!lookahead_seal(stats.completed, packet, length, blob_proposal)) {
        return 56;
    }
    lookahead_send_new(stats.completed, GetTickCount64());
    unsigned reason = peer_sealed(stats.completed, lookahead_reports[stats.completed % LOOKAHEAD_RING].blob);
    return reason ? reason : lookahead_wait(reply, capacity);
}

/* ---- Status ---- */

static int lookahead_status(char *out, size_t capacity) {
    int n = snprintf(
            out, capacity,
            "lookahead=%u ready=%llu ahead_max=%llu idle=%llu resends=%llu stale=%llu duplicates=%llu",
            wire_lookahead, (unsigned long long)lookahead_ready, (unsigned long long)lookahead_ahead_max,
            (unsigned long long)lookahead_idle, (unsigned long long)lookahead_resends,
            (unsigned long long)lookahead_stale, (unsigned long long)lookahead_duplicates);
    if (n > 0 && (size_t)n < capacity && lookahead_dropped) {
        n += snprintf(out + n, capacity - (size_t)n, " dropped=%02x", lookahead_dropped);
    }
    return n > 0 && (size_t)n < capacity ? n : 0;
}
#ifdef X4MP_RUST_SHELL_CHECK
#include "core/net/lookahead/rust_check.h"
#endif
#else
#include "core/net/lookahead/rust.h"
#endif
