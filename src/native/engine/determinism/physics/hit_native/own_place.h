/* Hit native, part: a shot where one PC works a sector out for all (perf/sector_owner/shots.rs says why).
 * There no other PC has the shot, so nobody could find what a claim names. In that sector's Move X4's own hit on a
 * player's ship stands and nothing is claimed; a claim that was under way when the sector got its owner is answered
 * 'projectile' on every PC, as by those that have no such shot. The shot has its name all the same: when the sector is
 * everybody's again, what was shot while it flew is claimed by it.
 * SUCH A SHOT HITS NOTHING THAT EVERY PC WORKS OUT. A ship that flees leaves the sector with the shots behind it, and they
 * are on the owner's PC alone: there it lost shield and hull and its pilot heard of an attack, on no other PC. MEASURED (row
 * 514, count95u2-new-w, both PCs' rings of damages): the ship 80c43218a162e5df came onto a super highway in 65,974, alike on
 * both, was hit in 65,975 on PC 2 alone, 950 to 648 of its shield, and the world's sum read at the end of those steps was
 * unlike. So such a ray meets nothing, and the shot flies on. What it costs: the last shots at somebody who has just got away.
 * TWO WHO FIGHT ACROSS THE BORDER of two sectors of one system mostly lose nothing: all sectors of a system have one owner. But
 * while the system changes hands one sector opens in front of the next: MEASURED in four games, 19 times, 114 to 1,308 steps.
 * In such a spell a shot out of the one that still has its owner meets nothing in the other: counted on one PC alone it would
 * part the game at once, as above. `over_border` counts all hits left out. `_near` are those of them on who has not just got
 * away, that is on no super highway and no ship within 60 steps of its crossing: what such a fight loses. `_by_player`: the gun
 * was on the ship a player flies, and `_at_player`: such a ship was hit; a shot whose gun is gone is nobody's. Each PC's own
 * numbers, and a shot that flies on through a ship may count in more than one step. Are a player's own hits more than a few,
 * the hit has to be told to all PCs.
 * X4MP_HIT_BORDER: 1 (default) | 0, they count as before, the same on every client, for a counter-proof.
 * Not covered: missiles and what bursts beside a ship. */

#ifdef X4_RUST_BRIDGE
extern int32_t x4sown_moves_now(void); /* the Move of a sector with an owner runs */
extern int32_t x4sown_object_owned(uintptr_t object);
extern int32_t x4sown_object_fled(uintptr_t object);
#else
static int32_t test_hitn_moves_now, test_hitn_object_owned; /* tests */
static uintptr_t test_hitn_owned_alone; /* this one alone */
static int32_t test_hitn_fled;
static int32_t x4sown_moves_now(void) {
    return test_hitn_moves_now;
}
static int32_t x4sown_object_owned(uintptr_t object) {
    return test_hitn_object_owned || object == test_hitn_owned_alone;
}
static int32_t x4sown_object_fled(uintptr_t object) {
    return object && test_hitn_fled;
}
#endif
static uint64_t hitn_place_hits;   /* X4's hits on a player's ship that counted at once, on this PC */
static uint64_t hitn_place_claims; /* claims for a shot this PC has in such a sector: each PC's own number */

typedef struct {
    uint64_t all, by_player, at_player;
} hitn_border_count;
/* Hits of such a shot on what every PC works out, left out: each PC's own numbers. [1]: on who has not just got away. */
static hitn_border_count hitn_border[2];
static int hitn_border_off; /* read when the hits are armed: 1, they count as before */

static void hitn_border_read(void) {
    char value[4];
    const DWORD got = GetEnvironmentVariableA("X4MP_HIT_BORDER", value, sizeof(value));
    hitn_border_off = got == 1 && value[0] == '0';
}
/* The slot of the player whose ship has the gun of `bullet`; 0: nobody's, or the gun has left the game. */
static unsigned hitn_border_gun(const unsigned char *bullet) {
    unsigned char *gun = NULL;
    const int is_there = x4_bullet_read_source_weapon_at(bullet, &gun, 8) && gun &&
                         hitn_find(hitn_runtime(gun)) == gun;
    return is_there ? hitn_slot_of(gun) : 0;
}
/* The cast of `bullet` is in `result`. What it hit is every PC's work and the shot is one PC's: it met nothing. */
static void hitn_border_cast(const unsigned char *bullet, unsigned char *result) {
    unsigned char *component = *(unsigned char *volatile *)(result + 0x28);
    if (hitn_border_off || !(*(volatile float *)(result + 0x20) >= 0.0f) || !component ||
        !x4sown_object_owned((uintptr_t)bullet) || x4sown_object_owned((uintptr_t)component)) {
        return;
    }
    hitn_border_count *count = &hitn_border[!x4sown_object_fled((uintptr_t)component)];
    ++count->all;
    count->by_player += hitn_border_gun(bullet) != 0;
    count->at_player += hitn_slot_of(component) != 0;
    *(volatile float *)(result + 0x20) = -1.0f;
    *(unsigned char *volatile *)(result + 0x28) = NULL;
}
static int hitn_place_hit(const unsigned char *result) {
    if (!x4sown_moves_now()) {
        return 0;
    }
    unsigned char *component = *(unsigned char *const volatile *)(result + 0x28);
    hitn_place_hits += *(const volatile float *)(result + 0x20) >= 0.0f && component && hitn_slot_of(component);
    return 1;
}
static int hitn_place_shot(const unsigned char *bullet) {
    const int owned = x4sown_object_owned((uintptr_t)bullet) != 0;
    hitn_place_claims += (unsigned)owned;
    return owned;
}
