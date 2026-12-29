/* Row JOIN_SPEAKERS (below); 0 while this part is Rust. */
static int join_speakers_on = 1;
#ifndef X4MP_RUST_JOIN_WORLD
/* Join world part: whose the spoken lines are. Included by session/join/join_world.h only. */

/* presentation/ui/speech_local.h notes for a speaker which player its lines belong to, and every client asks that table
 * in the same step when somebody asks to speak: another player's line in progress holds nothing back and is not ended
 * for it. An unnoted speaker is player 1's. A joiner's table began empty, so a line of player 2's that ran on over the
 * join was player 1's there: the next line of player 1's was refused or cut it, at the joiner alone. The package
 * carries the table place by place, by portable IDs, and where the next note goes when every place is taken; that last
 * record says that the table is whole. A speaker who is no more keeps his place, by an ID nobody has. */
static uint32_t join_speakers_notes, join_speakers_gone, join_speakers_missing, join_speakers_own;
_Static_assert(SPL_SPEAKERS == JOIN_SPEAKERS_MAX && sizeof(spl_speakers) / sizeof(spl_speakers[0]) == JOIN_SPEAKERS_MAX,
               "the speakers' table and its records");

/* The table by its portable IDs, for the rows: the same number at the saver and the joiner. */
static uint64_t join_speakers_hash(const join_speaker_rec *r, uint32_t n) {
    uint64_t h = 14695981039346656037ULL;
    for (uint32_t i = 0; i < n; i++) {
        h = (h ^ lockstep_mix(r[i].portable + r[i].at)) * 1099511628211ULL;
        h = (h ^ lockstep_mix((uint64_t)r[i].owner << 32 | (uint64_t)r[i].kind << 16 | r[i].voice)) * 1099511628211ULL;
    }
    return h;
}
static void join_speakers_row(const char *name, const join_speaker_rec *r, uint32_t n) {
    char row[224];
    const int put = snprintf(row, sizeof(row),
                             "[X4LAN] NATIVE_GATE %s on=%d notes=%u gone=%u missing=%u own=%u next=%u hash=%016llx\r\n",
                             name, join_speakers_on, join_speakers_notes, join_speakers_gone, join_speakers_missing,
                             join_speakers_own, spl_speaker_next, (unsigned long long)join_speakers_hash(r, n));
    if (put > 0 && put < (int)sizeof(row)) {
        crash_note_write(row, put);
    }
}
/* The saver, with the spoken lines. */
static void join_capture_speakers(join_tables *t) {
    uint32_t cap = 0;
    join_speakers_notes = join_speakers_gone = join_speakers_missing = join_speakers_own = 0;
    for (uint32_t at = 0; join_speakers_on && at <= JOIN_SPEAKERS_MAX; at++) {
        join_speaker_rec r = {0, at, spl_speaker_next, 0, 0, 0, 0};
        if (at < JOIN_SPEAKERS_MAX) {
            const spl_speaker_entry *const note = &spl_speakers[at];
            unsigned klass = 0;
            if (!note->id) {
                continue;
            }
            r.portable = join_key(note->id, &klass);
            r.owner = note->owner;
            r.kind = note->kind;
            r.voice = note->voice;
            r.lives = join_object(note->id) != NULL;
            ++join_speakers_notes;
            join_speakers_gone += !r.lives;
        }
        if (!JOIN_PUSH(t->speakers, t->nspeakers, cap, r)) {
            break; /* no last record: the joiner leaves its table */
        }
    }
    join_speakers_row("JOIN_SPEAKERS_SAVED", t->speakers, t->nspeakers);
}
/* The joiner: `mine` has its own runtime IDs. */
static void join_admit_speakers(const join_tables *s, const join_tables *mine) {
    const uint32_t n = s->nspeakers;
    join_speakers_notes = join_speakers_gone = join_speakers_missing = join_speakers_own = 0;
    for (uint32_t at = 0; at < JOIN_SPEAKERS_MAX; at++) {
        join_speakers_own += spl_speakers[at].id != 0;
    }
    if (join_speakers_on && n && s->speakers[n - 1u].at == JOIN_SPEAKERS_MAX) {
        memset(spl_speakers, 0, sizeof(spl_speakers));
        for (uint32_t i = 0; i + 1u < n; i++) {
            const join_speaker_rec *const r = &s->speakers[i];
            spl_speaker_entry *const note = &spl_speakers[r->at];
            const uint64_t runtime = r->portable ? join_runtime_of(mine, r->portable) : 0;
            join_speakers_gone += !runtime && !r->lives;
            join_speakers_missing += !runtime && r->lives;
            note->id = runtime ? runtime : ~(uint64_t)r->at;
            note->owner = r->owner;
            note->kind = r->kind;
            note->voice = r->voice;
            ++join_speakers_notes;
        }
        spl_speaker_next = s->speakers[n - 1u].owner;
    }
    join_speakers_row("JOIN_SPEAKERS", s->speakers, n);
}
#endif
