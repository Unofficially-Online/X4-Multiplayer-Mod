/* Every word of every object, one sum for each place in each class, once after step T+1 of a late join on
 * every PC (with X4MP_JOIN_LOOK, look.h): the file <profile>/x4lan-census-w.txt. Laid side by side
 * (rigs/v3-apart/words.py) the two files name every field in which the joiner's world stands otherwise, also
 * one that no census and no package knows; the look's rows show such a field only once it has done harm.
 * Read are the object's own block and, once each, the blocks its words point at. An address says nothing on
 * another PC: one of an object of the world counts as that object's portable ID, so does a runtime ID, one in
 * X4's image as its place there, any other as "an address". Words that X4 never wrote are unlike too.
 * A line: class, place in the object, place in the block pointed at (-: the word itself), how many are not 0,
 * eight sums of 16 bits, each over an eighth of the objects: how many of them differ says how many do. */
#define JOIN_WORDS_SPAN 0x10000u /* X4's allocator (rpmalloc): blocks of one size in 64 KB, its words first */
#define JOIN_WORDS_FIRST 0x80u   /* where the blocks begin */
#define JOIN_WORDS_LARGE 0x7eu   /* from this class of sizes on the span is one block */
#define JOIN_WORDS_OWN 0x8000u   /* the most bytes read of an object, and of a block it points at */
#define JOIN_WORDS_POINTED 0x400u
#define JOIN_WORDS_SUMS (1u << 21) /* places told apart; our bounds, powers of two */
#define JOIN_WORDS_OBJECTS (1u << 22)
#define JOIN_WORDS_PAGES 4096u
#define JOIN_WORDS_LINE 80u
typedef struct {
    uint64_t key; /* class << 32 | place / 4 << 16 | place in the block pointed at / 4 + 1, 0: none */
    uint32_t n;
    uint16_t sum[8];
} join_words_sum;
typedef struct {
    uint64_t at, portable; /* an address or a runtime ID; 0: free */
} join_words_name;
static struct {
    join_words_sum *sums;
    join_words_name *names;
    uint64_t *seen; /* blocks read already: many objects point at one */
    uint64_t page[JOIN_WORDS_PAGES];
    unsigned char readable[JOIN_WORDS_PAGES];
    uint32_t nsums, nseen, over;
} join_words;
/* 1: an address in X4's image, by the running file's own size of it: no table is asked for any other word. */
static int join_words_image(uint64_t v) {
    return v >= (uintptr_t)image && v < (uintptr_t)X4_OWN(image, JOIN_FLIGHT_IMAGE);
}
static uint64_t join_words_mix(uint64_t v) {
    v = (v ^ (v >> 33)) * 0xff51afd7ed558ccdull;
    v = (v ^ (v >> 33)) * 0xc4ceb9fe1a85ec53ull;
    return v ^ (v >> 33);
}
static void join_words_call(uint64_t at, uint64_t portable) {
    uint32_t i = (uint32_t)join_words_mix(at) & (JOIN_WORDS_OBJECTS - 1u);
    while (join_words.names[i].at && join_words.names[i].at != at) {
        i = (i + 1u) & (JOIN_WORDS_OBJECTS - 1u);
    }
    join_words.names[i] = (join_words_name){at, portable};
}
static uint64_t join_words_named(uint64_t at) {
    uint32_t i = (uint32_t)join_words_mix(at) & (JOIN_WORDS_OBJECTS - 1u);
    while (join_words.names[i].at && join_words.names[i].at != at) {
        i = (i + 1u) & (JOIN_WORDS_OBJECTS - 1u);
    }
    return join_words.names[i].at ? join_words.names[i].portable : 0;
}
/* 1 the first time this block is met. */
static int join_words_new(uint64_t at) {
    uint32_t i = (uint32_t)join_words_mix(at) & (JOIN_WORDS_OBJECTS - 1u);
    while (join_words.seen[i] && join_words.seen[i] != at) {
        i = (i + 1u) & (JOIN_WORDS_OBJECTS - 1u);
    }
    if (join_words.seen[i] || join_words.nseen > JOIN_WORDS_OBJECTS / 2u) {
        join_words.over += !join_words.seen[i];
        return 0;
    }
    join_words.seen[i] = at;
    ++join_words.nseen;
    return 1;
}
static void join_words_add(uint64_t key, uint64_t portable, uint64_t value) {
    uint32_t i = (uint32_t)join_words_mix(key) & (JOIN_WORDS_SUMS - 1u);
    while (join_words.sums[i].n && join_words.sums[i].key != key) {
        i = (i + 1u) & (JOIN_WORDS_SUMS - 1u);
    }
    join_words_sum *const s = &join_words.sums[i];
    if (!s->n && join_words.nsums >= JOIN_WORDS_SUMS / 4u * 3u) {
        ++join_words.over;
        return;
    }
    join_words.nsums += !s->n;
    s->key = key;
    ++s->n;
    const uint64_t mixed = join_words_mix(value ^ join_words_mix(portable + 1u));
    s->sum[join_words_mix(portable) >> 61] += (uint16_t)mixed;
}
/* A block's bytes where p lies in a span of X4's allocator of blocks of one size, as many as fit; or 0. */
static uint32_t join_words_size(uint64_t p, uint32_t span[14]) {
    const uint32_t at = (uint32_t)(p & (JOIN_WORDS_SPAN - 1u));
    if (p < JOIN_WORDS_SPAN || at < JOIN_WORDS_FIRST ||
        !join_read((void *)(p - at), span, 14u * sizeof(*span))) { /* +8 blocks, +0xc class of sizes, +0x24 */
        return 0;                                                  /* a block's bytes, +0x2c spans in a row */
    }
    const uint32_t bytes = span[3] < JOIN_WORDS_LARGE ? span[9] : 0;
    return bytes >= 16u && span[2] == (JOIN_WORDS_SPAN - JOIN_WORDS_FIRST) / bytes ? bytes : 0;
}
/* The bytes from p to the end of its block when a block of X4's allocator begins there, else 0. */
static uint32_t join_words_block(uint64_t p) {
    uint32_t span[14] = {0};
    const uint32_t bytes = join_words_size(p, span), at = (uint32_t)(p & (JOIN_WORDS_SPAN - 1u));
    if (bytes) {
        return (at - JOIN_WORDS_FIRST) % bytes ? 0 : bytes;
    }
    const uint32_t spans = span[3] >= JOIN_WORDS_LARGE && span[3] <= JOIN_WORDS_LARGE + 1u ? span[11] : 0;
    return at == JOIN_WORDS_FIRST && spans && spans < 0x10000u ? spans * JOIN_WORDS_SPAN - at : 0;
}
/* An address that is none of the world's: where memory is; below 4 GB only what lies in a block. */
static int join_words_address(uint64_t v) {
    const uint64_t page = v >> 16;
    const uint32_t i = (uint32_t)page & (JOIN_WORDS_PAGES - 1u);
    unsigned char byte = 0;
    uint32_t span[14];
    if (v >> 47 || v < JOIN_WORDS_SPAN) {
        return 0;
    }
    if (v >> 32 == 0) {
        return join_words_size(v, span) != 0 || join_words_block(v) != 0;
    }
    if (join_words.page[i] != page) {
        join_words.page[i] = page;
        join_words.readable[i] = (unsigned char)(join_read((void *)v, &byte, 1) != 0);
    }
    return join_words.readable[i];
}
/* The words of size bytes at p, those of an object (deep 0) or of a block that a word of its points at. */
static void join_words_range(uint64_t p, uint32_t size, uint64_t base, uint64_t portable, int deep) {
    static unsigned char own[JOIN_WORDS_OWN], pointed[JOIN_WORDS_POINTED]; /* the main thread's alone */
    unsigned char *const bytes = deep ? pointed : own;
    const uint32_t most = deep ? JOIN_WORDS_POINTED : JOIN_WORDS_OWN;
    size = (size > most ? most : size) & ~7u;
    if (!size || !join_read((void *)p, bytes, size)) {
        return;
    }
    for (uint32_t o = 0; o < size; o += 8u) {
        const uint64_t key = deep ? base | (o / 4u + 1u) : base | (uint64_t)(o / 4u) << 16;
        const uint64_t half = deep ? 1u : 1u << 16;
        uint64_t v, end = 0;
        memcpy(&v, bytes + o, 8);
        if (!v) {
            continue;
        }
        const uint64_t name = v >= JOIN_WORDS_SPAN ? join_words_named(v) : 0;
        if (name) {
            join_words_add(key, portable, name);
        } else if (join_words_image(v)) {
            join_words_add(key, portable, X4R(v));
        } else if (join_words_address(v)) {
            uint32_t block = deep ? 0 : join_words_block(v);
            join_words_add(key, portable, 1);
            if (o + 16u <= size) { /* first and end of a vector: behind its end lie old words */
                memcpy(&end, bytes + o + 8u, 8);
            }
            if (block && join_words_new(v)) {
                block = end >= v && end - v < block ? (uint32_t)(end - v) : block;
                join_words_range(v, block, key, portable, 1);
            }
        } else {
            if ((uint32_t)v) {
                join_words_add(key, portable, (uint32_t)v);
            }
            if (v >> 32) {
                join_words_add(key + half, portable, v >> 32);
            }
        }
    }
}
static int join_words_cmp(const void *a, const void *b) {
    const uint64_t x = ((const join_words_sum *)a)->key, y = ((const join_words_sum *)b)->key;
    return x < y ? -1 : x > y;
}
static int join_words_line(char *out, const join_words_sum *s) {
    const uint16_t *const h = s->sum;
    const uint32_t place = (uint32_t)(s->key >> 16 & 0xffffu) * 4u, in = (uint32_t)(s->key & 0xffffu);
    char pointed[8] = "-";
    if (in) {
        snprintf(pointed, sizeof(pointed), "%x", (in - 1u) * 4u);
    }
    return snprintf(out, JOIN_WORDS_LINE, "%08x %x %s %u %04x%04x%04x%04x%04x%04x%04x%04x\n",
                    (uint32_t)(s->key >> 32), place, pointed, s->n, h[0], h[1], h[2], h[3], h[4], h[5], h[6],
                    h[7]);
}
/* The file: the sums by class and place. Its bytes, 0: not written. */
static size_t join_words_write(const WCHAR *path, const char *head) {
    char *const text = malloc((size_t)join_words.nsums * JOIN_WORDS_LINE + 256u);
    size_t bytes = 0;
    uint32_t n = 0;
    if (!text) {
        return 0;
    }
    for (uint32_t i = 0; i < JOIN_WORDS_SUMS; i++) {
        if (join_words.sums[i].n) {
            join_words.sums[n++] = join_words.sums[i];
        }
    }
    qsort(join_words.sums, n, sizeof(*join_words.sums), join_words_cmp);
    bytes = (size_t)snprintf(text, 256, "%s sums=%u over=%u\n", head, n, join_words.over);
    for (uint32_t i = 0; i < n; i++) {
        bytes += (size_t)join_words_line(text + bytes, &join_words.sums[i]);
    }
    const HANDLE file = CreateFileW(path, GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_DELETE, NULL,
                                    CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file != INVALID_HANDLE_VALUE) {
        DWORD done = 0;
        bytes = WriteFile(file, text, (DWORD)bytes, &done, NULL) && done == bytes ? bytes : 0;
        CloseHandle(file);
    } else {
        bytes = 0;
    }
    free(text);
    return bytes;
}
/* t: this PC's objects. By portable ID, so that a block many point at is read for the same one everywhere. */
static void join_words_take(join_tables *t) {
    memset(&join_words, 0, sizeof(join_words));
    join_words.sums = calloc(JOIN_WORDS_SUMS, sizeof(*join_words.sums));
    join_words.names = calloc(JOIN_WORDS_OBJECTS, sizeof(*join_words.names));
    join_words.seen = calloc(JOIN_WORDS_OBJECTS, sizeof(*join_words.seen));
    if (join_words.sums && join_words.names && join_words.seen && t->nids < JOIN_WORDS_OBJECTS / 4u) {
        qsort(t->ids, t->nids, sizeof(*t->ids), join_id_portable_cmp);
        for (uint32_t i = 0; i < t->nids; i++) {
            const uint64_t object = (uintptr_t)join_object(t->ids[i].runtime);
            if (object && t->ids[i].portable) {
                join_words_call(object, t->ids[i].portable);
                join_words_call(t->ids[i].runtime, t->ids[i].portable);
            }
        }
        for (uint32_t i = 0; i < t->nids; i++) {
            const uint64_t object = (uintptr_t)join_object(t->ids[i].runtime);
            uint64_t vtable = 0;
            if (!object || !t->ids[i].portable || !join_read((void *)object, &vtable, 8) ||
                !join_words_image(vtable)) {
                continue;
            }
            const uint32_t block = join_words_block(object);
            const uint64_t klass = (uint64_t)X4R(vtable) << 32;
            join_words_range(object, block ? block : 0x200u, klass, t->ids[i].portable, 0);
        }
    }
}
static void join_words_free(void) {
    free(join_words.sums);
    free(join_words.names);
    free(join_words.seen);
    memset(&join_words, 0, sizeof(join_words));
}
static void join_words_rows(join_tables *t, uint64_t tick) {
    WCHAR path[MAX_PATH];
    char head[128], row[200];
    const uint64_t began = GetTickCount64();
    size_t bytes = 0;
    join_words_take(t);
    const uint32_t sums = join_words.nsums, over = join_words.over;
    snprintf(head, sizeof(head), "JOIN_WORDS_1 tick=%llu joiner=%d objects=%u", (unsigned long long)tick,
             join_shape_joiner, t->nids);
    if (sums && world_record_prefix[0]) {
        memcpy(path, world_record_prefix, sizeof(WCHAR) * world_record_prefix_length);
        memcpy(path + world_record_prefix_length, L"w.txt", sizeof(L"w.txt"));
        bytes = join_words_write(path, head);
    }
    join_words_free();
    const uint64_t took = GetTickCount64() - began;
    const int n = snprintf(row, sizeof(row), "[X4LAN] NATIVE_GATE %s sums=%u over=%u bytes=%llu ms=%llu\r\n",
                           head, sums, over, (unsigned long long)bytes, (unsigned long long)took);
    if (n > 0 && n < (int)sizeof(row)) {
        crash_note_write(row, n);
    }
}
