/* The sum of the notes the simulation wrote of what a waiting build lacks (presentation/ui/replay/ui_lazy/detours.h).
 * A note is a list of wares, each with the second since when it is missing: at the build, with its length and whether its
 * first entries lie in the list itself. X4's writer adds what is missing now and takes out what is there again.
 * An entry is 16 bytes: the ware, hidden by the entry's own address, then the second, hidden by the low 31 bits of that word
 * (X4's 0x8f1200). As it stands there the second is another number on every PC, and after every move of the entry. */
#define UL_NOTE_LIST 0x340u /* of a build */
#define UL_NOTE_ROOM 0x20u  /* of a list: 2: its entries lie in it */
#define UL_NOTE_COUNT 0x28u
#define UL_NOTE_HIDES 0x7fffffffu
#define UL_NOTE_MOST 4096u
/* Counted anew every so many steps, for the PCs have the same steps, but not the same past: who joined has a sum of its own
 * only until the next of these windows. */
#define UL_NOTE_STEPS 1800u
typedef struct {
    uint64_t window, changes, sum;
} ul_note_sums;
static struct {
    ul_note_sums now, last; /* the window that runs, and the one before */
} ul_notes;

/* One number for the note of `build`, whatever the order of its wares: X4 has them by address. 0: it has none. */
static uint64_t ul_note_is(const void *build) {
    const unsigned char *list = NULL, *at = NULL;
    uint64_t room = 0, count = 0, sum = 0;
    if (!read_local((const unsigned char *)build + UL_NOTE_LIST, &list, 8) || !list ||
        !read_local(list + UL_NOTE_ROOM, &room, 8) || !read_local(list + UL_NOTE_COUNT, &count, 8) ||
        !(room == 2 ? (at = list, 1) : read_local(list, &at, 8)) || count > UL_NOTE_MOST) {
        return 0;
    }
    for (uint64_t i = 0; i < count; i++) {
        uint32_t entry[4] = {0};
        (void)read_local(at + 16u * i, entry, sizeof(entry));
        const uint32_t since = entry[2] ^ (entry[0] & UL_NOTE_HIDES);
        sum += lockstep_mix(since + 1u);
    }
    return sum;
}
/* The step `tick` is of this window. */
static void ul_note_window(uint64_t tick) {
    const uint64_t window = tick / UL_NOTE_STEPS;
    if (window != ul_notes.now.window) {
        const ul_note_sums none = {window ? window - 1u : 0, 0, 0};
        ul_notes.last = ul_notes.now.window + 1u == window ? ul_notes.now : none;
        ul_notes.now = (ul_note_sums){window, 0, 0};
    }
}
/* The note of the build `id` was `before`, and is `after` since the step `tick`. Added up: two builds of a step may come in
 * any order. */
static void ul_note_wrote(uint64_t id, uint64_t before, uint64_t after, uint64_t tick) {
    ul_note_window(tick);
    if (before != after) {
        ul_notes.now.changes++;
        ul_notes.now.sum += lockstep_mix(id ^ lockstep_mix(after ^ lockstep_mix(tick)));
    }
}
/* Of the last window that is over: 0 its first step, 1 how many notes changed in it, 2 their sum. */
static uint64_t ul_note_last(unsigned what) {
    ul_note_window(stats.issued);
    return what == 0 ? ul_notes.last.window * UL_NOTE_STEPS : what == 1 ? ul_notes.last.changes : ul_notes.last.sum;
}
static void ul_note_clear(void) {
    memset(&ul_notes, 0, sizeof(ul_notes));
}
