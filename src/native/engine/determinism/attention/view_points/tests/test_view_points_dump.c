/* The view points' text output in 6,000 states, built once with the C module and once with the Rust port
 * (build_native_gate.py --test --rust-view-points): the two outputs must be byte-identical.
 * Every status field is set from one seeded generator, at every capacity edge (snprintf's truncation and
 * return value), in the test program's widest mode; the rows and the callers table at their capacities.
 * Owned memory only. */
#include "diagnostics/tests/test_wide_snprintf.h"
#define snprintf test_wide_snprintf
#include "core/gate.c"
#ifdef NDEBUG
#undef NDEBUG
#endif
#include <assert.h>

/* xorshift64 from the first fraction bits of pi. */
static uint64_t dump_next(void) {
    static uint64_t rng = 2611923443488327891ull;
    rng ^= rng << 13;
    rng ^= rng >> 7;
    rng ^= rng << 17;
    return rng;
}
/* Small values mostly (what a session shows), sometimes the widest. */
static uint64_t dump_value(void) {
    const uint64_t r = dump_next();
    switch (r & 7u) {
        case 0:
            return 0;
        case 1:
            return UINT64_MAX;
        case 2:
            return r >> 3;
        default:
            return (r >> 3) % 100000u;
    }
}
static const char *const dump_stages[] = {
        "idle",        "armed",        "pins",          "site",           "page",          "cas",
        "frame_guard", "site_changed", "block_changed", "foreign_module", "trigger_sites", "ui_camera"};

static void dump_buffer(const char *label, const char *text, int n, size_t cap) {
    printf("%s n=%d cap=%llu [", label, n, (unsigned long long)cap);
    for (size_t i = 0; i < cap && text[i]; i++) {
        putchar(text[i]);
    }
    printf("]\n");
}

/* The counts the status row prints, from the generator. */
static void dump_set_counts(void) {
    view_mode = (int)(dump_next() % 3u);
    view_active = (LONG)(dump_next() % 3u) - 1;
    view_installed = (int)(dump_next() % 2u);
    stats.issued = dump_value();
    view_tick = dump_next() % 3u ? stats.issued : (dump_next() & 1u ? UINT64_MAX : dump_value());
    view_points_latched.source = (unsigned)(dump_next() % 5u);
    view_count = (unsigned)(dump_next() % (VIEW_MAX + 1u));
    for (unsigned i = 0; i < VIEW_MAX; i++) {
        view_ids[i] = dump_value();
    }
    view_points_counts.frame_calls = dump_value();
    view_points_counts.frame_evaluations = dump_value();
    view_points_counts.frame_differ = dump_value();
    for (unsigned i = 0; i < VIEW_LEVELS; i++) {
        view_points_counts.frame_levels[i] = dump_value();
    }
    view_points_counts.calls = dump_value();
    view_points_counts.evaluations = dump_value();
    view_points_counts.differ = dump_value();
    view_points_counts.first_differ = dump_value();
    view_points_counts.refreshes = dump_value();
    view_points_counts.latches = dump_value();
    view_points_counts.unreadable = dump_value();
}

/* The rest of the fields the status row prints, from the generator. */
static void dump_set_modes(void) {
    view_points_arming.foreign = (LONG64)dump_value();
    view_points_arming.restored = (int)(dump_next() % 2u);
    view_points_arming.stage = dump_stages[dump_next() % (sizeof(dump_stages) / sizeof(*dump_stages))];
    view_failures = (LONG64)dump_value();
    view_trigger_mode = (int)(dump_next() % 3u);
    for (unsigned i = 0; i < VIEW_TRIGGERS; i++) {
        view_points_filter_counts.trigger_counts[i] = dump_value();
    }
    view_trigger_blocked = dump_value();
    view_points_source.mode = (int)(dump_next() % 2u);
    view_points_source.ship_misses = dump_value();
    view_points_rows.caller_count = 0;
    view_points_rows.caller_other = dump_value();
    for (unsigned i = 0, n = (unsigned)(dump_next() % 30u); i < n; i++) {
        view_caller_add((uint32_t)dump_next(), (uint32_t)(dump_next() % 3u ? dump_next() : UINT32_MAX));
    }
    view_rows_armed = (int)(dump_next() % 2u);
    view_ui_mode = (int)(dump_next() % 3u);
    for (unsigned i = 0; i < VIEW_UI_SCOPES; i++) {
        view_points_filter_counts.ui_counts[i] = dump_value();
    }
    view_points_filter_counts.ui_blocked = dump_value();
    view_points_filter_counts.ui_local = dump_value();
    view_points_source.slot_mask = (unsigned)(dump_next() % 300u);
    view_points_source.masked = dump_value();
    view_points_refresh.sector_moves = dump_value();
    view_points_phantom_set.count = (unsigned)(dump_next() % 17u);
    view_points_phantoms.players = (unsigned)(dump_next() % 17u);
    view_points_phantoms.moves = dump_value();
    view_points_phantoms.gone = dump_value();
    view_point_floors = dump_value();
    view_connect_call.installed = (int)(dump_next() % 2u);
    view_points_sites.connect_raises = (LONG64)dump_value();
    view_points_sites.connect_calls = (LONG64)dump_value();
    view_points_latched.suits = (unsigned)(dump_next() % 9u);
    pilot_view_present = (int)(dump_next() % 3u);
    view_points_source.nobody_mask = (unsigned)(dump_next() % 256u);
    view_points_source.nobody = dump_value();
}

static void dump_state(unsigned k) {
    dump_set_counts();
    dump_set_modes();
    char text[8192];
    char label[32];
    sprintf(label, "status %u", k);
    if (test_wide) {
        /* The widest mode measures lengths: test_wide_snprintf writes only the first 511 bytes of a long %s
         * piece (it counts the rest), so the text is not compared, the lengths (the answers) are. */
        int n = view_status(text, sizeof(text));
        printf("%s widest n=%d\n", label, n);
        n = view_status(text, 2048);
        printf("%s widest in 2048: n=%d\n", label, n);
        return;
    }
    memset(text, 'x', sizeof(text));
    int n = view_status(text, sizeof(text));
    dump_buffer(label, text, n, sizeof(text));
    /* A capacity at, around and below the row's length: snprintf's truncation and the module's 0. */
    const size_t full = strlen(text);
    const size_t caps[] = {1, 2, full / 2, full - 1, full, full + 1, full + 2};
    for (unsigned c = 0; c < sizeof(caps) / sizeof(*caps); c++) {
        if (caps[c] == 0 || caps[c] > sizeof(text)) {
            continue;
        }
        memset(text, 'x', sizeof(text));
        n = view_status(text, caps[c]);
        dump_buffer(label, text, n, caps[c]);
    }
    char callers[96];
    for (size_t cap = 2; cap <= sizeof(callers); cap += 23) {
        memset(callers, 'x', sizeof(callers));
        view_callers_text(callers, cap);
        dump_buffer("callers", callers, -1, cap);
    }
}

static void dump_rows(void) {
    for (unsigned i = 0; i < 64; i++) {
        view_row_t r;
        memset(&r, 0, sizeof(r));
        r.tick = dump_value();
        r.key = dump_value();
        r.vtable = (uint32_t)dump_next();
        r.trigger = dump_next() & 1u ? UINT32_MAX : (uint32_t)dump_next();
        for (unsigned c = 0; c < VIEW_ROW_CHAIN; c++) {
            r.chain[c] = (uint32_t)dump_next();
        }
        r.level = (int)(dump_next() % 13u) - 1;
        r.camera = (int)(dump_next() % 13u) - 1;
        r.klass = (unsigned char)(dump_next() % 4u);
        view_points_rows.ring[i] = r;
    }
    const LONG64 counts[] = {0, 1, 64, (LONG64)VIEW_ROW_RING + 10};
    for (unsigned c = 0; c < sizeof(counts) / sizeof(*counts); c++) {
        view_points_rows.count = counts[c];
        for (uint64_t index = 0; index < 70; index += 3) {
            const size_t caps[] = {256, 120, 40, 18, 1};
            for (unsigned k = 0; k < sizeof(caps) / sizeof(*caps); k++) {
                char row[256];
                memset(row, 'x', sizeof(row));
                const int n = view_row(index, row, caps[k]);
                char label[48];
                sprintf(label, "row %lld/%llu", (long long)counts[c], (unsigned long long)index);
                dump_buffer(label, row, n, caps[k]);
            }
        }
    }
    view_points_rows.count = 0;
}

#ifdef X4MP_RUST_VIEW_POINTS
/* The Rust state's layouts are the C declarations' (the generated layout getters, x4/rust_checks.h; index 0:
 * the size; the lock's type is checked by the shell); prints nothing, so both outputs agree. */
uint64_t x4view_layout_view_row_t(uint32_t index);
uint64_t x4view_layout_view_row_seen_t(uint32_t index);
uint64_t x4view_layout_view_caller_t(uint32_t index);
uint64_t x4view_layout_view_extra_route_t(uint32_t index);
static void dump_layouts(void) {
    assert(x4view_layout_view_row_t(0u) == sizeof(view_row_t) &&
           x4view_layout_view_row_seen_t(0u) == sizeof(view_row_seen_t));
    assert(x4view_layout_view_caller_t(0u) == sizeof(view_caller_t) &&
           x4view_layout_view_extra_route_t(0u) == sizeof(view_extra_route_t));
    assert(VIEW_MAX == PILOT_SLOTS);
    assert(sizeof(x4_component) == sizeof(uintptr_t));
}
#else
static void dump_layouts(void) {
}
#endif

/* Player one, in no place: owed= asks where every player is, and without an object of its own it would ask X4,
 * which is not loaded here. */
static unsigned char dump_player[4096];

int main(void) {
    dump_layouts();
    pslot_p1 = dump_player;
    setvbuf(stdout, NULL, _IONBF, 0);
    for (unsigned k = 0; k < 5000; k++) {
        dump_state(k);
    }
    test_wide = 1; /* every integer at the widest value of its C type */
    for (unsigned k = 5000; k < 6000; k++) {
        dump_state(k);
    }
    dump_rows();
    test_wide = 0;
    dump_rows();
    return 0;
}
