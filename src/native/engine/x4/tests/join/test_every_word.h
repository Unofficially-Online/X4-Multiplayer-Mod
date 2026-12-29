/* The sums of every word (x4/join/every_word.h): alike on two PCs whose memory lies otherwise, and a word
 * that is another one is unlike at its own place alone. Included by session/join/tests/test_join.h only. */

/* A PC's memory: one span of X4's allocator in blocks of 0x100 bytes; 0 and 1 are objects, then data. */
#define TWORDS_BLOCK 0x100u
static unsigned char *twords_span[2]; /* from VirtualAlloc: that begins at a multiple of 64 KB */
static unsigned twords_pc;
static unsigned char *twords_block(unsigned pc, unsigned block) {
    return twords_span[pc] + JOIN_WORDS_FIRST + ((pc ? 9u - block : block) * TWORDS_BLOCK);
}
static void *twords_find(void *map, uint64_t runtime, unsigned mode) {
    const uint64_t first = twords_pc ? 0x20001u : 0x10001u;
    (void)map;
    (void)mode;
    return runtime == first || runtime == first + 8u ? twords_block(twords_pc, runtime != first) : NULL;
}
static void twords_put(unsigned pc, unsigned block, unsigned at, uint64_t v) {
    memcpy(twords_block(pc, block) + at, &v, 8);
}
static void twords_make(unsigned pc) {
    uint32_t head[14] = {0};
    const uint64_t first = pc ? 0x20001u : 0x10001u;
    memset(twords_span[pc], 0, JOIN_WORDS_SPAN);
    head[2] = 0xffu;
    head[3] = 1;
    head[9] = TWORDS_BLOCK;
    head[11] = 1;
    memcpy(twords_span[pc], head, sizeof(head));
    for (unsigned o = 0; o < 2u; o++) {
        twords_put(pc, o, 0, (uintptr_t)X4P(o ? 0x2b7d738u : 0x2b764d8u));
        twords_put(pc, o, 8, first + 8u * o);
    }
    twords_put(pc, 0, 0x10, 0x3f8000004048f5c3ull);                     /* two floats */
    twords_put(pc, 0, 0x18, (uintptr_t)twords_block(pc, 1));            /* the other object */
    twords_put(pc, 0, 0x20, (uintptr_t)twords_block(pc, 2));            /* data of its own */
    twords_put(pc, 0, 0x28, (uintptr_t)twords_block(pc, 3));            /* a vector of one word */
    twords_put(pc, 0, 0x30, (uintptr_t)twords_block(pc, 3) + 8u);
    twords_put(pc, 0, 0x40, first + 8u);                                /* the other's runtime ID */
    twords_put(pc, 1, 0x20, (uintptr_t)twords_block(pc, 2));            /* the same data once more */
    twords_put(pc, 2, 0x10, 0x40b2d6d645a1ce10ull);
    twords_put(pc, 2, 0x18, (uintptr_t)twords_block(pc, 0));
    twords_put(pc, 3, 0, 7);
    twords_put(pc, 3, 8, pc ? 0x1234u : 0x99u); /* behind the vector's end */
}
/* The sums of a PC, by key. */
static uint32_t twords_take(unsigned pc, join_words_sum *out, uint32_t most) {
    const uint64_t first = pc ? 0x20001u : 0x10001u;
    join_id_rec ids[2] = {{.runtime = first + 8u, .portable = 0x72u}, {.runtime = first, .portable = 0x71u}};
    join_tables t;
    uint32_t n = 0;
    memset(&t, 0, sizeof(t));
    t.ids = ids;
    t.nids = 2;
    twords_pc = pc;
    join_words_take(&t);
    assert(!join_words.over && join_words.nsums <= most);
    for (uint32_t i = 0; i < JOIN_WORDS_SUMS; i++) {
        if (join_words.sums[i].n) {
            out[n++] = join_words.sums[i];
        }
    }
    join_words_free();
    qsort(out, n, sizeof(*out), join_words_cmp);
    return n;
}
static void test_join_every_word(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    static join_words_sum sums[2][64];
    char line[JOIN_WORDS_LINE];
    for (unsigned pc = 0; pc < 2u; pc++) {
        twords_span[pc] = VirtualAlloc(NULL, JOIN_WORDS_SPAN, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        assert(twords_span[pc] && !((uintptr_t)twords_span[pc] & (JOIN_WORDS_SPAN - 1u)));
    }
    join_world_find = twords_find;
    join_world_map = twords_span;
    twords_make(0);
    twords_make(1);
    const uint32_t n = twords_take(0, sums[0], 64);
    /* object 0: vtable, ID, two halves, five words; object 1: three; the data: two halves and an object, the
     * vector's word. The data are read once, for the first that points at them. */
    assert(n == 9u + 3u + 3u + 1u && twords_take(1, sums[1], 64) == n);
    assert(!memcmp(sums[0], sums[1], sizeof(sums[0])));
    twords_put(1, 2, 0x10, 0x40b2d6d645a1ce11ull); /* the last bit of one number of the data */
    assert(twords_take(1, sums[1], 64) == n);
    for (uint32_t i = 0, unlike = 0; i < n; i++) {
        const uint64_t place = 0x2b764d8ull << 32 | 0x20u / 4u << 16 | (0x10u / 4u + 1u);
        assert(sums[0][i].key == sums[1][i].key && sums[0][i].n == sums[1][i].n);
        unlike += memcmp(sums[0][i].sum, sums[1][i].sum, sizeof(sums[0][i].sum)) != 0;
        assert(unlike == (sums[0][i].key >= place));
        if (sums[0][i].key == place) {
            assert(join_words_line(line, &sums[0][i]) < (int)sizeof(line));
            assert(!strncmp(line, "02b764d8 20 10 1 ", 17));
        }
    }
    assert(!join_words_block((uintptr_t)twords_block(0, 1) + 8u) && !join_words_address(0x7ffull));
    join_world_find = find;
    join_world_map = map;
    assert(VirtualFree(twords_span[0], 0, MEM_RELEASE) && VirtualFree(twords_span[1], 0, MEM_RELEASE));
    printf("join words: every word's sum is alike on two PCs, and one that is not says where PASS\n");
}
