/* Every word of every thing (own_snap/words_of.h): the files of two PCs whose memory lies otherwise are alike, and one number that is
 * another is so in its own place alone. The two PCs' memory is that of x4/tests/join/test_every_word.h. Included by
 * test_own_snap_parts.h. */
#define TWOF_LINE OWN_SNAP_WORDS_LINE
/* What a PC writes of its two things, `deep` blocks deep, and of a player where its data block is, if `player`. */
static join_buf twof_take(unsigned pc, uint32_t deep, int player) {
    const uint64_t first = pc ? 0x20001u : 0x10001u, at = (uintptr_t)twords_block(pc, 2);
    join_id_rec ids[2] = {{.runtime = first + 8u, .portable = 0x72u}, {.runtime = first, .portable = 0x71u}};
    join_tables t;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 2;
    twords_pc = pc;
    assert(own_snap_words_take(&t, &at, player ? 1u : 0u, deep) && !own_snap_words.over &&
           !own_snap_words.cut);
    const join_buf taken = own_snap_words.out;
    memset(&own_snap_words.out, 0, sizeof(own_snap_words.out));
    return taken;
}
/* How many halves of words are otherwise; the files are as long as each other. */
static unsigned twof_unlike(const join_buf *a, const join_buf *b) {
    unsigned n = 0;
    assert(a->size == b->size && a->size > TWOF_LINE);
    for (size_t i = 0; i + 4u <= a->size; i += 4u) {
        n += memcmp(a->data + i, b->data + i, 4) != 0;
    }
    return n;
}
static void test_own_snap_words(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    own_snap_words_head head;
    join_buf a, b;
    for (unsigned pc = 0; pc < 2u; pc++) {
        twords_span[pc] = VirtualAlloc(NULL, JOIN_WORDS_SPAN, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        assert(twords_span[pc]);
        twords_make(pc);
        twords_put(pc, 0, 0x48, (uintptr_t)twords_block(pc, 1) + 0x10u); /* the middle of the other thing */
    }
    join_world_find = twords_find;
    join_world_map = twords_span;
    /* Two things, the data both point at once, and the list of one word: what lies behind its end is not read. */
    a = twof_take(0, 4, 0);
    assert(own_snap_words.blocks == 4u);
    b = twof_take(1, 4, 0);
    assert(own_snap_words.blocks == 4u && twof_unlike(&a, &b) == 0);
    memcpy(&head, a.data + TWOF_LINE, sizeof(head));
    assert(head.key == 0x71u && head.type == 0x2b764d8u && head.way[0] == OWN_SNAP_WORDS_NONE &&
           head.halves == TWORDS_BLOCK / 4u);
    free(b.data);
    twords_put(1, 2, 0x10, 0x40b2d6d645a1ce11ull); /* the last bit of one number of the data */
    b = twof_take(1, 4, 0);
    assert(twof_unlike(&a, &b) == 1u);
    free(a.data);
    free(b.data);
    /* A list that fills its block ends where another block begins, not the same one on each PC. */
    twords_put(1, 2, 0x10, 0x40b2d6d645a1ce10ull);
    for (unsigned pc = 0; pc < 2u; pc++) {
        twords_put(pc, 3, 8, 0x99u);
        twords_put(pc, 0, 0x30, (uintptr_t)twords_block(pc, 3) + TWORDS_BLOCK);
        twords_put(pc, 0, 0x38, (uintptr_t)twords_block(pc, 3) + TWORDS_BLOCK);
    }
    a = twof_take(0, 4, 0);
    b = twof_take(1, 4, 0);
    assert(own_snap_words.blocks == 4u && twof_unlike(&a, &b) == 0);
    free(a.data);
    free(b.data);
    /* Two blocks somebody points at, the second right behind the first on one PC alone: that is no list. */
    twords_put(0, 0, 0x30, (uintptr_t)twords_block(0, 4));
    twords_put(1, 0, 0x30, (uintptr_t)twords_block(1, 4));
    for (unsigned pc = 0; pc < 2u; pc++) {
        twords_put(pc, 0, 0x38, 0);
        twords_put(pc, 4, 0x40, 0x77u);
    }
    a = twof_take(0, 4, 0);
    assert(own_snap_words.blocks == 5u);
    b = twof_take(1, 4, 0);
    assert(own_snap_words.blocks == 5u && twof_unlike(&a, &b) == 0);
    free(a.data);
    free(b.data);
    /* One of a single half: it is read, what lies behind it is not; and how far it could grow is no difference. */
    for (unsigned pc = 0; pc < 2u; pc++) {
        twords_put(pc, 3, 0, pc ? 0x600000007ull : 0x500000007ull);
        twords_put(pc, 0, 0x30, (uintptr_t)twords_block(pc, 3) + 4u);
        twords_put(pc, 0, 0x38, (uintptr_t)twords_block(pc, 3) + (pc ? 8u : TWORDS_BLOCK));
    }
    a = twof_take(0, 4, 0);
    b = twof_take(1, 4, 0);
    assert(own_snap_words.blocks == 4u && twof_unlike(&a, &b) == 0);
    free(b.data);
    twords_put(1, 3, 0, 0x600000006ull);
    b = twof_take(1, 4, 0);
    assert(twof_unlike(&a, &b) == 1u);
    free(a.data);
    free(b.data);
    /* The things alone: the data are not looked at. */
    twords_put(1, 2, 0x10, 0x40b2d6d645a1ce11ull);
    a = twof_take(0, 1, 0);
    assert(own_snap_words.blocks == 2u);
    b = twof_take(1, 1, 0);
    assert(twof_unlike(&a, &b) == 0);
    free(a.data);
    free(b.data);
    /* A player is no thing of a sector: a piece of its own, with its slot in its key. */
    a = twof_take(0, 1, 1);
    assert(own_snap_words.blocks == 3u);
    b = twof_take(1, 1, 1);
    assert(twof_unlike(&a, &b) == 1u);
    free(a.data);
    free(b.data);
    /* Two events wait for both things, in another order on each PC; then one of them a hair later. */
    for (unsigned pc = 0; pc < 2u; pc++) {
        for (unsigned i = 0; i < 2u; i++) {
            twords_put(pc, 4u + i, X4_OFF_EVENT_QUEUE_NODE_TIME, 0x40c3880000000010ull);
            twords_put(pc, 4u + i, X4_OFF_EVENT_QUEUE_NODE_EVENT, (uintptr_t)twords_block(pc, 6u + (i ^ pc)));
            twords_put(pc, 6u + i, 0, (uintptr_t)X4P(0x2b7d738u + 0x100u * i));
            twords_put(pc, 6u + i, 8, (pc ? 0x20001u : 0x10001u) + 8u); /* it names the other thing */
        }
        twords_put(pc, 4, 0, (uintptr_t)twords_block(pc, 2));
        twords_put(pc, 4, 0x10, (uintptr_t)twords_block(pc, 5)); /* the one behind it */
        twords_put(pc, 5, 0, (uintptr_t)twords_block(pc, 4));
        twords_put(pc, 2, X4_OFF_EVENT_QUEUE_FIRST, (uintptr_t)twords_block(pc, 4));
        twords_put(pc, 2, X4_OFF_EVENT_QUEUE_COUNT, 2);
    }
    a = twof_take(0, 1, 0);
    assert(own_snap_words.blocks == 4u);
    b = twof_take(1, 1, 0);
    assert(own_snap_words.blocks == 4u && twof_unlike(&a, &b) == 0);
    free(b.data);
    twords_put(1, 4, X4_OFF_EVENT_QUEUE_NODE_TIME,
               0x40c3880000000011ull); /* a half that is 0 is not written */
    b = twof_take(1, 1, 0);
    assert(twof_unlike(&a, &b) == 2u);
    free(a.data);
    free(b.data);
    /* An address of nothing we know is one on every PC, a number stays what it is. */
    uint32_t block = 1;
    join_words.names = calloc(JOIN_WORDS_OBJECTS, sizeof(*join_words.names));
    assert(join_words.names);
    assert(own_snap_words_say(0x99u, &block) == 0x99u && !block);
    assert(own_snap_words_say((uintptr_t)twords_block(0, 3), &block) == OWN_SNAP_WORDS_ADDRESS &&
           block == TWORDS_BLOCK);
    assert(own_snap_words_say((uintptr_t)twords_block(0, 3) + 8u, &block) == OWN_SNAP_WORDS_ADDRESS &&
           !block);
    /* What only looks like one keeps its lower half: 3343.9775 beside a rest of something else, and a place that is no block. */
    const uint64_t place = ((uintptr_t)twords_block(0, 3) & ~0xffffull) | 0xf9a5u;
    assert(own_snap_words_say(place, &block) == (OWN_SNAP_WORDS_HALF | (uint32_t)place) && !block);
    const uint64_t here = (uintptr_t)&join_words & ~7ull;
    assert(join_words_image(here) || own_snap_words_say(here, &block) == (OWN_SNAP_WORDS_HALF | (uint32_t)here));
    join_words_free();
    join_world_find = find;
    join_world_map = map;
    assert(VirtualFree(twords_span[0], 0, MEM_RELEASE) && VirtualFree(twords_span[1], 0, MEM_RELEASE));
    printf("own_snap words: two PCs' files are alike, and a number that is not is so in its place alone PASS\n");
}
