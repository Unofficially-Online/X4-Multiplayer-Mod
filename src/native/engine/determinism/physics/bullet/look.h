/* Bullet, part: the shots that move in a step, as they stood before it, for X4MP_JOIN_LOOK (session/join/join/look.h).
 * Included by determinism/physics/bullet.h only. Reads only. */

/* 25 Dec: behind two joins into a battle the joiner had fewer hits than the host (17 in 31 steps, 38 in 60) long before a
 * ship flew otherwise, and no part of the step check holds a shot. Every shot passes X4's Move once a step, also one that
 * is flown after the walk (core/gate/fight_guns.h); its number is the same on every client. One the worker gives back
 * comes a second time: the first is kept, from before any flight. */
#define BULLET_LOOKS 1024u /* shots in a step; our bound */
static struct {
    uint64_t id, last, start; /* when it was tested last, and when it began: X4's times as they lie there */
    uint64_t gun; /* runtime ID of who fired it; 0 none */
    uint32_t hits;
} bullet_looks[BULLET_LOOKS];
static uint32_t bullet_looks_n, bullet_looks_over;
static int bullet_look_on;
static void bullet_look(const unsigned char *bullet) {
    const unsigned char *gun = NULL;
    uint64_t id = 0;
    if (!bullet_look_on || GetCurrentThreadId() != ui_thread) {
        return;
    }
    (void)read_local(bullet + 8, &id, 8);
    for (uint32_t i = 0; i < bullet_looks_n; i++) {
        if (bullet_looks[i].id == id) {
            return;
        }
    }
    if (bullet_looks_n >= BULLET_LOOKS) {
        ++bullet_looks_over;
        return;
    }
    memset(&bullet_looks[bullet_looks_n], 0, sizeof(bullet_looks[0]));
    bullet_looks[bullet_looks_n].id = id;
    if (x4_bullet_read_source_weapon_at(bullet, &gun, 8) && gun) {
        (void)read_local(gun + 8, &bullet_looks[bullet_looks_n].gun, 8);
    }
    (void)x4_bullet_read_last_test_time_at(bullet, &bullet_looks[bullet_looks_n].last, 8);
    (void)x4_bullet_read_start_time_at(bullet, &bullet_looks[bullet_looks_n].start, 8);
    (void)x4_bullet_read_hits_at(bullet, &bullet_looks[bullet_looks_n].hits, 4);
    ++bullet_looks_n;
}
