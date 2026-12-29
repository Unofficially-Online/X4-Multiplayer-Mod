/* What a person does next. An animation is a row of clips; the one a script asks for next waits until the
 * running one is over. X4 saves both, but its load reads the running one only. So behind a late join a person
 * who was just getting up got up again and again at the joiner, while she stood there for everybody else
 * (radar-0296m23-late, joined 5,115, apart from 5,169 on). The package carries what waits (records.h, CLIPS);
 * the joiner writes it for all who are in the same row of clips as there. Crash notes JOIN_CLIPS_SAVED
 * people= (host); JOIN_CLIPS people=, other= those for whom something else waited here, above 0 = the case
 * this is for; nothing is written for: missing= no such person, or without an animation; still= in no clip
 * yet; apart= in another row (X4 takes the waiting row's number as it is, so it has to be this table's).
 * Included by session/join/join_world_parts.h only. History: docs/native/history/join_world.md */
#define JOIN_CLIP_NOW 0x1f0u   /* U::BodyClass's state: the row of clips it is in, among its character's */
#define JOIN_CLIP_NEXT 0x1f8u  /* the row that waits */
#define JOIN_CLIP_ENTRY 0x208u /* the clip in it to begin with, where one is named */
#define JOIN_CLIP_MARKS 0x210u /* bytes: in a clip; one waits; its first is named; three on how it begins */
#define JOIN_CLIP_BYTES 6u
#ifndef X4MP_RUST_JOIN_WORLD
static struct {
    uint32_t people, other, missing, still, apart;
} join_clips; /* the rows' numbers */
/* The state of a person's animation, else NULL. */
static unsigned char *join_clip_state(unsigned char *person) {
    unsigned char *state = NULL;
    uintptr_t vtable = 0;
    return person && join_read(person, &vtable, 8) && vtable == (uintptr_t)X4P(JOIN_NPC_VT) &&
                           join_read(person + JOIN_NPC_SLOT, &state, 8)
                   ? state
                   : NULL;
}
static void join_clips_row(const char *name) {
    char row[160];
    const int n = snprintf(row, sizeof(row),
                           "[X4LAN] NATIVE_GATE %s people=%u other=%u missing=%u still=%u apart=%u\r\n", name,
                           join_clips.people, join_clips.other, join_clips.missing, join_clips.still,
                           join_clips.apart);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
/* The saver, for every object of the world (LDC's walk, a helper's thread). */
static void join_clip_capture(join_tables *t, uint32_t *cap, uint64_t portable, unsigned char *object) {
    unsigned char *const state = portable ? join_clip_state(object) : NULL;
    unsigned char marks[JOIN_CLIP_BYTES];
    uint64_t now = 0, next = 0, entry = 0;
    join_clip_rec r;
    if (!state || !join_read(state + JOIN_CLIP_MARKS, marks, sizeof(marks)) || !marks[0] || !marks[1] ||
        !join_read(state + JOIN_CLIP_NOW, &now, 8) || !join_read(state + JOIN_CLIP_NEXT, &next, 8) ||
        !join_read(state + JOIN_CLIP_ENTRY, &entry, 8)) {
        return;
    }
    if (now >= JOIN_CLIP_MOST || next >= JOIN_CLIP_MOST || entry >= JOIN_CLIP_MOST) {
        return;
    }
    r.portable = portable;
    r.now = (uint32_t)now;
    r.next = (uint32_t)next;
    r.entry = (uint32_t)entry;
    for (unsigned k = 0; k < sizeof(r.how); k++) {
        r.how[k] = marks[2u + k] != 0;
    }
    (void)JOIN_PUSH(t->clips, t->nclips, *cap, r);
}
static int join_clip_cmp(const void *a, const void *b) {
    const uint64_t x = ((const join_clip_rec *)a)->portable, y = ((const join_clip_rec *)b)->portable;
    return x < y ? -1 : x > y;
}
static void join_clips_saved(join_tables *t) {
    uint32_t kept = 0;
    if (t->nclips > 1) {
        qsort(t->clips, t->nclips, sizeof(*t->clips), join_clip_cmp);
    }
    for (uint32_t i = 0; i < t->nclips; i++) {
        if (!kept || t->clips[kept - 1].portable != t->clips[i].portable) {
            t->clips[kept++] = t->clips[i];
        }
    }
    t->nclips = kept;
    memset(&join_clips, 0, sizeof(join_clips));
    join_clips.people = kept;
    join_clips_row("JOIN_CLIPS_SAVED");
}
/* The joiner: every person of the session's for whom a clip waits. */
static void join_admit_clips(const join_tables *s, const join_tables *mine) {
    memset(&join_clips, 0, sizeof(join_clips));
    join_clips.people = s->nclips;
    for (uint32_t i = 0; i < s->nclips; i++) {
        const join_clip_rec *r = &s->clips[i];
        unsigned char *const state = join_clip_state(join_object(join_runtime_of(mine, r->portable)));
        const uint64_t next = r->next, entry = r->entry;
        unsigned char marks[JOIN_CLIP_BYTES] = {1, 1};
        uint64_t now = 0;
        unsigned char in = 0;
        if (!state || !join_read(state + JOIN_CLIP_MARKS, &in, 1) ||
            !join_read(state + JOIN_CLIP_NOW, &now, 8)) {
            ++join_clips.missing;
            continue;
        }
        if (!in || now != r->now) {
            join_clips.still += !in;
            join_clips.apart += in != 0;
            continue;
        }
        memcpy(marks + 2, r->how, sizeof(r->how));
        int other = join_poke((uintptr_t)(state + JOIN_CLIP_NEXT), &next, 8);
        other |= join_poke((uintptr_t)(state + JOIN_CLIP_ENTRY), &entry, 8);
        other |= join_poke((uintptr_t)(state + JOIN_CLIP_MARKS), marks, sizeof(marks));
        join_clips.other += (unsigned)other;
    }
    join_clips_row("JOIN_CLIPS");
}
#endif
