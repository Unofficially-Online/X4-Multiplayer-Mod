/* Bullet, part: the shots X4 did not test for a hit in the first steps after a start or a join, and why.
 * Included by determinism/physics/bullet.h only. Reads only; crash note BULLET_UNTESTED. */

/* 24 Dec: two clients started from one save flew the same 23 shots and tested 22 and 21 of them, in the first two steps
 * only (docs/native/history/bullet_cadence.md). X4 leaves a shot untested while its next test or its start lies ahead,
 * after its last allowed hit, and while the shot or what carries it is below attention 7 (0xd4f240, 0xd4eef0). The row
 * has them all: times in seconds from now, at= and parent_at= the attentions. */
static void crash_note_write(const char *text, int length); /* diagnostics/crash_note.h */
#define BULLET_START_STEPS 4u
#define BULLET_START_ROWS 24u
static uint64_t bullet_start_first = UINT64_MAX; /* the first step after the start or the join */
static unsigned bullet_start_rows;
/* Before a round's first step and after step T of a join, on every client (hitn_forget). */
static void bullet_start_again(void) {
    bullet_start_first = UINT64_MAX;
    bullet_start_rows = 0;
}
/* After X4's Move of a shot. c: its times before. */
static void bullet_start_note(const unsigned char *bullet, const bullet_cadence_sample *c) {
    const uint64_t step = stats.issued;
    double last = 0, start = 0;
    uint64_t id = 0, carrier = 0;
    unsigned at = 0, carrier_at = 0, hits = 0;
    const unsigned char *parent = NULL;
    if (bullet_start_first == UINT64_MAX) {
        bullet_start_first = step;
    }
    if (step - bullet_start_first >= BULLET_START_STEPS || bullet_start_rows >= BULLET_START_ROWS || !c->valid ||
        !x4_bullet_read_last_test_time_at(bullet, &last, 8) || last == c->now) {
        return;
    }
    (void)read_local(bullet + 8, &id, 8);
    (void)read_local(bullet + 0x1ec, &at, 4);
    (void)x4_bullet_read_start_time_at(bullet, &start, 8);
    (void)x4_bullet_read_hits_at(bullet, &hits, 4);
    if (read_local(bullet + 0x70, &parent, 8) && parent) {
        (void)read_local(parent + 8, &carrier, 8);
        (void)read_local(parent + 0x1ec, &carrier_at, 4);
    }
    ++bullet_start_rows;
    char row[240];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE BULLET_UNTESTED step=%llu id=%llx at=%u parent=%llx parent_at=%u "
                           "last=%.4f next=%.4f start=%.4f hits=%u\r\n",
                           (unsigned long long)step, (unsigned long long)id, at, (unsigned long long)carrier,
                           carrier_at, last - c->now, c->next - c->now, start - c->now, hits);
    if (n > 0) {
        crash_note_write(row, n < (int)sizeof(row) ? n : (int)sizeof(row) - 1);
    }
}
