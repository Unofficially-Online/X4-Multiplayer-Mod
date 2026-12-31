#ifndef OWN_SNAP_WORDS_OF_H
#define OWN_SNAP_WORDS_OF_H
#ifdef X4_RUST_BRIDGE
/* ---- Every word of every thing of a sector, as it is, for a test (X4MP_SECTOR_WORDS) ----
 * What an owner tells of a sector is a list written by hand, and so are the parts two PCs compare before it opens. A number
 * neither has was found one at a time, by the game it parted: where a gun rests, how far a dish has turned, which ship a player
 * flew last. So a test game writes down behind an opening all that the things of the sector hold, on every PC in the same
 * step, and rigs/share-rig/words.py lays the files side by side: each place in each class that is otherwise, with the things and
 * both values. Nothing is told, changed or compared here, and without the switch none of it runs.
 * Read are: each thing under the given ones, by its key; the players; and what their words point at, `deep` blocks behind each
 * other, each block of X4's allocator once, for the first that points at it. A thing one PC alone has is in its file alone.
 * With a thing go X4's timed events that wait for it, a block of their own: kind, time and first words of each, sorted, for the
 * order of two at one time says nothing.
 * An address says nothing on another PC. The blocks and what an address is come from x4/join/every_word.h; here a word is
 * written as it is, or as one of these: a place in X4's program, a thing (or something inside one) by its key, any other address
 * by the class of what begins there, if it has one. A word can look like an address and be none: X4 keeps x, y, z and a fourth
 * number it never writes, and what lies in that fourth one turns the word of z into an address (MEASURED, test-words-rocks33: the
 * z of a rock that lay elsewhere was "an address" on both PCs). So one that is no multiple of 8, or lies in no block of X4's
 * allocator, is written as its lower half alone, marked as such: the reader compares it as a number.
 * The file <profile>/x4lan-census-s<two digits>.txt: a line of 256 bytes, then for each block own_snap_words_head, a bit for
 * each of its halves of words that is not 0, and those halves. It is written by a thread of its own, not inside the step.
 * Not covered: what lies more than `deep` blocks away or beyond the bytes below (`cut` counts these); words X4 never wrote
 * are otherwise, too: a file of a sector that never had an owner shows which (X4MP_SECTOR_WORDS_AT).
 * Included by turn.h. */
#define OWN_SNAP_WORDS_CODE (0xfff1ull << 48)
#define OWN_SNAP_WORDS_THING (0xfff2ull << 48)
#define OWN_SNAP_WORDS_ADDRESS (0xfff3ull << 48)
#define OWN_SNAP_WORDS_INSIDE (0xfff4ull << 48)
#define OWN_SNAP_WORDS_LONG \
    (0xfff5ull << 48) /* the end of the list the word before begins: how many bytes long it is */
#define OWN_SNAP_WORDS_ROOM (0xfff6ull << 48) /* and how far that could grow, which says nothing */
#define OWN_SNAP_WORDS_HALF (0xfff7ull << 48) /* it looks like an address: its lower half, which may be a number */
#define OWN_SNAP_WORDS_DEEP 4u         /* blocks behind each other at most, a thing's own the first */
#define OWN_SNAP_WORDS_OWN 0x8000u     /* the most bytes read of a thing, */
#define OWN_SNAP_WORDS_POINTED 0x2000u /* and of a block it points at */
#define OWN_SNAP_WORDS_UNKNOWN 0x200u  /* of a thing that lies in no block of X4's allocator */
#define OWN_SNAP_WORDS_PLAYER 0x90000u /* the most of a player, in pieces of OWN */
#define OWN_SNAP_WORDS_PLAYERS (0xffffffffull << 32) /* a piece's key: this, the slot << 8, the piece */
#define OWN_SNAP_WORDS_MOST ((size_t)128u << 20) /* a file's bytes: none is begun behind them */
#define OWN_SNAP_WORDS_ROOTS 8u
#define OWN_SNAP_WORDS_LINE 256u
#define OWN_SNAP_WORDS_NONE 0xffffu
#define OWN_SNAP_WORDS_EVENTS 0xfffeu /* the way to what waits for the thing */
#define OWN_SNAP_WORDS_WAITING 512u   /* events of a thing at most */
/* One of them, and the first words behind its functions. */
typedef struct {
    uint64_t kind, time, says[4];
} own_snap_words_event;
typedef struct {
    uint64_t key;
    uint32_t type; /* where the thing's functions are in X4's program */
    uint16_t way[OWN_SNAP_WORDS_DEEP - 1u]; /* the places of the words that lead there / 4; NONE: no more */
    uint16_t halves; /* of words in this block */
} own_snap_words_head;
_Static_assert(sizeof(own_snap_words_head) == 24, "words.py reads it");
static struct {
    join_buf out;
    uint32_t deep, blocks, cut, over;
} own_snap_words;
/* A file on its way. */
static struct {
    HANDLE thread;
    join_buf out;
    WCHAR path[MAX_PATH];
} own_snap_words_file;

static uint64_t own_snap_words_name(uint64_t key) {
    return key ? join_words_mix(key) >> 16 : 0;
}
/* The key of the thing that begins at `at`, a block's begin, or 0; *type: where its functions are, 0: it has none. */
static uint64_t own_snap_words_key(uint64_t at, uint32_t *type) {
    uint64_t head[2] = {0}, key = join_words_named(at);
    *type = join_read((void *)at, head, sizeof(head)) && join_words_image(head[0]) ? (uint32_t)X4R(head[0])
                                                                                   : 0;
    if (!key && *type && head[1] && (uintptr_t)join_object(head[1]) == at) {
        key = world_identity_portable(head[1]);
    }
    return key;
}
/* What the word `v` says, the same on every PC when it means the same. *block: the bytes of X4's block that begins there and is
 * no thing, 0: none does. */
static uint64_t own_snap_words_say(uint64_t v, uint32_t *block) {
    uint32_t span[14] = {0}, type = 0;
    *block = 0;
    if (v < JOIN_WORDS_SPAN || v >> 47) {
        return v;
    }
    if (join_words_image(v)) {
        return OWN_SNAP_WORDS_CODE | X4R(v);
    }
    uint64_t key = join_words_named(v);
    key = key || !join_object(v) ? key : world_identity_portable(v);
    if (key) {
        return OWN_SNAP_WORDS_THING | own_snap_words_name(key);
    }
    if (!join_words_address(v)) {
        return v;
    }
    const uint32_t bytes = join_words_size(v, span), at = (uint32_t)(v & (JOIN_WORDS_SPAN - 1u));
    if (v & 7u || (!bytes && !join_words_block(v))) {
        return OWN_SNAP_WORDS_HALF | (uint32_t)v;
    }
    const uint64_t begin = bytes ? v - (at - JOIN_WORDS_FIRST) % bytes : v;
    const uint32_t whole = join_words_block(begin);
    if (whole) {
        key = own_snap_words_key(begin, &type);
    }
    if (key) {
        return (begin == v ? OWN_SNAP_WORDS_THING : OWN_SNAP_WORDS_INSIDE) | own_snap_words_name(key);
    }
    *block = begin == v ? whole : 0;
    return OWN_SNAP_WORDS_ADDRESS | type;
}
/* A block's halves of words go to the file. */
static void own_snap_words_put(own_snap_words_head *head, const unsigned char *bytes, uint32_t size) {
    static uint32_t half[OWN_SNAP_WORDS_OWN / 4u];
    uint32_t mark[OWN_SNAP_WORDS_OWN / 128u] = {0}, n = 0;
    head->halves = (uint16_t)(size / 4u);
    for (uint32_t i = 0; i < head->halves; i++) {
        memcpy(&half[n], bytes + i * 4u, 4);
        mark[i / 32u] |= half[n] ? 1u << (i % 32u) : 0;
        n += half[n] != 0;
    }
    own_snap_add(&own_snap_words.out, head, sizeof(*head));
    own_snap_add(&own_snap_words.out, mark, (size_t)(head->halves + 31u) / 32u * 4u);
    own_snap_add(&own_snap_words.out, half, (size_t)n * 4u);
    ++own_snap_words.blocks;
}
/* The block `at` of `size` bytes, `deep` others before it on the way `head` has, and what it points at. */
static void own_snap_words_block(uint64_t at, uint32_t size, const own_snap_words_head *head, uint32_t deep) {
    static struct {
        unsigned char bytes[OWN_SNAP_WORDS_OWN];
        uint64_t to[OWN_SNAP_WORDS_OWN / 8u];
        uint32_t of[OWN_SNAP_WORDS_OWN / 8u], whole[OWN_SNAP_WORDS_OWN / 8u];
    } level[OWN_SNAP_WORDS_DEEP]; /* the frame thread's alone */
    unsigned char *const bytes = level[deep].bytes;
    const uint32_t most = deep ? OWN_SNAP_WORDS_POINTED : OWN_SNAP_WORDS_OWN;
    own_snap_words_head own = *head;
    own_snap_words.cut += size > most;
    size = size > most ? most : size;
    const uint32_t end_of_words = (size + 7u) & ~7u; /* a block of X4's has a multiple of 16 bytes */
    if (own_snap_words.out.size > OWN_SNAP_WORDS_MOST || !size ||
        !join_read((void *)at, bytes, end_of_words)) {
        own_snap_words.over += size != 0;
        return;
    }
    memset(bytes + size, 0, end_of_words - size); /* behind the end of a list */
    for (uint32_t o = 0, list = 0; o < end_of_words; o += 8u) {
        uint64_t v, end = 0;
        uint32_t block = 0;
        memcpy(&v, bytes + o, 8);
        if (o + 16u <= end_of_words) { /* the first and the end of a list: behind its end lie old words */
            memcpy(&end, bytes + o + 8u, 8);
        }
        /* A list that fills its block ends where the next one begins, with something else in it on each PC. */
        const uint32_t i = o / 8u, first = list ? list : i;
        const uint64_t from = first ? level[deep].to[first - 1u] : 0;
        /* Right behind the block it is the end only of a list with no room left: its third word is the same. Else another block
         * begins there, made right after this one, and somebody points at both. */
        const uint32_t whole = first ? level[deep].whole[first - 1u] : 0;
        const int is_of_list =
                whole && v >= from && (v - from < whole || (v - from == whole && (list || end == v)));
        const uint64_t said = !is_of_list ? own_snap_words_say(v, &block)
                              : list      ? OWN_SNAP_WORDS_ROOM
                                          : OWN_SNAP_WORDS_LONG | (v - from);
        list = is_of_list && !list ? i : 0;
        memcpy(bytes + o, &said, 8);
        level[deep].to[i] = v;
        level[deep].whole[i] = block;
        level[deep].of[i] = end >= v && end - v < block ? (uint32_t)(end - v) : block;
    }
    own_snap_words_put(&own, bytes, (size + 3u) & ~3u);
    for (uint32_t o = 0; deep + 1u < own_snap_words.deep && o < end_of_words; o += 8u) {
        if (level[deep].of[o / 8u] && join_words_new(level[deep].to[o / 8u])) {
            own.way[deep] = (uint16_t)(o / 4u);
            own_snap_words_block(level[deep].to[o / 8u], level[deep].of[o / 8u], &own, deep + 1u);
        }
    }
}
static int own_snap_words_event_cmp(const void *a, const void *b) {
    const uint64_t *x = a, *y = b;
    for (size_t i = 0; i < sizeof(own_snap_words_event) / 8u; i++) {
        if (x[i] != y[i]) {
            return x[i] < y[i] ? -1 : 1;
        }
    }
    return 0;
}
/* X4's timed events that wait for the thing at `object`, which `of` names. */
static void own_snap_words_events(uint64_t object, const own_snap_words_head *of) {
    static own_snap_words_event all[OWN_SNAP_WORDS_WAITING];
    uint64_t queue = 0, node = 0, event = 0, count = 0;
    uint32_t n = 0, block = 0;
    if (!join_read((void *)(object + X4_OFF_EVENT_SOURCE_QUEUE), &queue, 8) || !join_words_address(queue) ||
        !join_words_block(queue) || !join_read((void *)(queue + X4_OFF_EVENT_QUEUE_COUNT), &count, 8) ||
        !join_read((void *)(queue + X4_OFF_EVENT_QUEUE_FIRST), &node, 8)) {
        return;
    }
    own_snap_words.cut += count > OWN_SNAP_WORDS_WAITING;
    for (; n < count && n < OWN_SNAP_WORDS_WAITING && node && node != queue; n++) {
        own_snap_words_event *const own = &all[n];
        uint64_t word[5] = {0};
        if (!join_read((void *)(node + X4_OFF_EVENT_QUEUE_NODE_TIME), &own->time, 8) ||
            !join_read((void *)(node + X4_OFF_EVENT_QUEUE_NODE_EVENT), &event, 8) ||
            !join_words_address(event) || !join_words_block(event)) {
            break;
        }
        block = join_words_block(event);
        if (!join_read((void *)event, word, block < sizeof(word) ? block & ~7u : sizeof(word)) ||
            !join_words_image(word[0])) {
            break;
        }
        own->kind = OWN_SNAP_WORDS_CODE | X4R(word[0]);
        for (unsigned i = 0; i < 4u; i++) {
            own->says[i] = own_snap_words_say(word[i + 1u], &block);
        }
        node = n + 1u < count ? (uintptr_t)eev_next((unsigned char *)(uintptr_t)node) : 0;
    }
    if (n) {
        own_snap_words_head head = *of;
        head.way[0] = OWN_SNAP_WORDS_EVENTS;
        qsort(all, n, sizeof(all[0]), own_snap_words_event_cmp);
        own_snap_words_put(&head, (const unsigned char *)all, (uint32_t)(n * sizeof(all[0])));
    }
}
/* The things `t`, by their keys, and the players at `player` (0: nobody there) are written down. 0: no memory. */
static int own_snap_words_take(join_tables *t, const uint64_t *player, size_t players, uint32_t deep) {
    memset(&join_words, 0, sizeof(join_words));
    memset(&own_snap_words, 0, sizeof(own_snap_words));
    own_snap_words.deep = deep < 1u ? 1u : deep > OWN_SNAP_WORDS_DEEP ? OWN_SNAP_WORDS_DEEP : deep;
    join_words.names = calloc(JOIN_WORDS_OBJECTS, sizeof(*join_words.names));
    join_words.seen = calloc(JOIN_WORDS_OBJECTS, sizeof(*join_words.seen));
    static const char room[OWN_SNAP_WORDS_LINE];
    own_snap_add(&own_snap_words.out, room, sizeof(room));
    if (!join_words.names || !join_words.seen || t->nids >= JOIN_WORDS_OBJECTS / 4u) {
        join_words_free();
        return 0;
    }
    own_snap_words_head head = {0, 0, {OWN_SNAP_WORDS_NONE, OWN_SNAP_WORDS_NONE, OWN_SNAP_WORDS_NONE}, 0};
    if (t->nids > 1) {
        qsort(t->ids, t->nids, sizeof(*t->ids), join_id_portable_cmp);
    }
    for (uint32_t i = 0; i < t->nids; i++) {
        const uint64_t object = (uintptr_t)join_object(t->ids[i].runtime);
        if (object && t->ids[i].portable) {
            join_words_call(object, t->ids[i].portable);
            join_words_call(t->ids[i].runtime, t->ids[i].portable);
        }
    }
    for (uint32_t i = 0; i < t->nids; i++) {
        const uint64_t object = (uintptr_t)join_object(t->ids[i].runtime);
        head.key = object ? own_snap_words_key(object, &head.type) : 0;
        if (head.key && head.type) {
            const uint32_t block = join_words_block(object);
            own_snap_words_block(object, block ? block : OWN_SNAP_WORDS_UNKNOWN, &head, 0);
            own_snap_words_events(object, &head);
        }
    }
    for (size_t i = 0; i < players; i++) {
        uint32_t block = player[i] ? join_words_block(player[i]) : 0;
        block = block > OWN_SNAP_WORDS_PLAYER ? OWN_SNAP_WORDS_PLAYER : block;
        if (block) {
            (void)own_snap_words_key(player[i], &head.type);
        }
        for (uint32_t at = 0; at < block; at += OWN_SNAP_WORDS_OWN) {
            head.key = OWN_SNAP_WORDS_PLAYERS | (uint64_t)(i + 1u) << 8 | at / OWN_SNAP_WORDS_OWN;
            own_snap_words_block(player[i] + at,
                                 block - at < OWN_SNAP_WORDS_OWN ? block - at : OWN_SNAP_WORDS_OWN, &head, 0);
        }
    }
    join_words_free();
    return !own_snap_words.out.failed;
}
static void own_snap_words_drop(void) {
    free(own_snap_words_file.out.data);
    memset(&own_snap_words_file.out, 0, sizeof(own_snap_words_file.out));
}
static DWORD WINAPI own_snap_words_write(void *unused) {
    (void)unused;
    const HANDLE file =
            CreateFileW(own_snap_words_file.path, GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_DELETE, NULL,
                        CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file != INVALID_HANDLE_VALUE) {
        DWORD done = 0;
        (void)WriteFile(file, own_snap_words_file.out.data, (DWORD)own_snap_words_file.out.size, &done, NULL);
        CloseHandle(file); /* too short for its line: words.py says so */
    }
    own_snap_words_drop();
    return 0;
}
/* What was taken goes into the file `number`, and the one before it is through. */
static void own_snap_words_send(uint32_t number) {
    if (own_snap_words_file.thread) {
        WaitForSingleObject(own_snap_words_file.thread, INFINITE);
        CloseHandle(own_snap_words_file.thread);
    }
    WCHAR name[] = L"s00.txt";
    name[1] = (WCHAR)(L'0' + number / 10u % 10u);
    name[2] = (WCHAR)(L'0' + number % 10u);
    memcpy(own_snap_words_file.path, world_record_prefix, sizeof(WCHAR) * world_record_prefix_length);
    memcpy(own_snap_words_file.path + world_record_prefix_length, name, sizeof(name));
    own_snap_words_file.out = own_snap_words.out;
    memset(&own_snap_words.out, 0, sizeof(own_snap_words.out));
    own_snap_words_file.thread = CreateThread(NULL, 0, own_snap_words_write, NULL, 0, NULL);
    if (!own_snap_words_file.thread) { /* no file then: a step writes none */
        own_snap_words_drop();
    }
}
/* The first step in which the relay found two PCs otherwise, 0: none. Each PC hears of it in a step of its own. */
static uint64_t own_snap_words_unlike(void) {
    static char text[SYNC_VIEW_TEXT_MAX + 128u];
    const char *at = sync_view_status(text, sizeof(text)) > 0 ? strstr(text, "view=") : NULL;
    for (unsigned field = 0; at && field < 2u; field++) {
        at = strchr(at, '|');
        at = at ? at + 1 : NULL;
    }
    return at && *at >= '0' && *at <= '9' ? strtoull(at, NULL, 10) : 0;
}
/* Every PC behind step `tick`: all under the things with these keys, and the players, into the file `number`. Its bytes, 0: no
 * thing of them is here, or no memory. */
static int64_t own_snap_words_of(const uint64_t *keys, size_t nkeys, const uint64_t *player, size_t players,
                                 uint64_t tick, uint32_t number, uint32_t deep) {
    const unsigned char *roots[OWN_SNAP_WORDS_ROOTS];
    const uint32_t nodes = own_snap_scope_nodes; /* a row's number of another walk */
    const uint64_t began = GetTickCount64();
    char row[OWN_SNAP_WORDS_LINE + 64u];
    unsigned n = 0;
    join_tables t;
    memset(&t, 0, sizeof(t));
    for (size_t i = 0; i < nkeys && n < OWN_SNAP_WORDS_ROOTS; i++) {
        roots[n] = own_snap_anywhere(keys[i]);
        n += roots[n] != NULL;
    }
    int ok = n && world_record_prefix[0] && own_snap_ids_under(&t, roots, n);
    own_snap_scope_nodes = nodes;
    ok = ok && own_snap_words_take(&t, player, players, deep);
    const size_t bytes = ok ? own_snap_words.out.size : 0;
    const int length = snprintf(
            row, OWN_SNAP_WORDS_LINE,
            "SECTOR_WORDS_1 tick=%llu file=s%02u of=%llx roots=%u things=%u blocks=%u cut=%u over=%u "
            "deep=%u bytes=%llu",
            (unsigned long long)tick, number % 100u, (unsigned long long)(nkeys ? keys[0] : 0), n, t.nids,
            own_snap_words.blocks, own_snap_words.cut, own_snap_words.over, own_snap_words.deep,
            (unsigned long long)bytes);
    join_tables_free(&t);
    if (ok) {
        memset(own_snap_words.out.data, ' ', OWN_SNAP_WORDS_LINE);
        memcpy(own_snap_words.out.data, row, (size_t)length);
        own_snap_words.out.data[OWN_SNAP_WORDS_LINE - 1u] = '\n';
        own_snap_words_send(number);
    }
    free(own_snap_words.out.data); /* what was not sent */
    memset(&own_snap_words.out, 0, sizeof(own_snap_words.out));
    char said[sizeof(row) + 64u];
    const int all = snprintf(said, sizeof(said), "[X4LAN] NATIVE_GATE %s ms=%llu\r\n", row,
                             (unsigned long long)(GetTickCount64() - began));
    crash_note_write(said, all);
    return (int64_t)bytes;
}
#endif
#endif
