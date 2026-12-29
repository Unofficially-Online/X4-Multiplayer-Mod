/* The equipment walk takes a module's or a hull's groups by their names, not by their numbers.
 * X4 keys a group by the number its string table gave the name on this PC (first met, first counted). A
 * player's own loadouts are read before X4's station plans, so one saved loadout of a station module gave
 * two groups other numbers on that PC, and the walk's one stream of draws dealt them each other's turrets
 * and shields. Two jumps in the walk (its first group, its next group) ask slotw_next_by_name instead.
 * The tree itself stays as it is: X4 looks groups up in it by number. */
#define SLOTW_NAME_PLACES 2u
#define SLOTW_NAME_STUBS 0x40u /* on the walk's page, behind its call stub */
#define SLOTW_NAME_STUB 0xd0u
#define SLOTW_NAME_CALL 0xb8u /* in a stub: the pointer to our function, then the way back */
#define SLOTW_NAME_FRAME 0xb0u
#define SLOTW_NAME_BYTES 64u
#define SLOTW_GROUPS_MAX 4096u
#define SLOTW_MARK_EVERY 128u /* names between two marks of the whole table */
#define SLOTW_MARKS 16u
#define SLOTW_STRINGS X4_RVA_CONTROL_POST_POSITION_NAMES
#define SLOTW_NO_NAME X4_RVA_PLAYER_CONTROL_POSITION_NONE
/* r13 the tree's header, r14 the group; X4 keeps the group in [rbp-0x28] too. Both builds alike. */
typedef struct {
    unsigned site, back;
    unsigned char native[8], behind[3]; /* X4's bytes at site and at back */
} slotw_name_place;
static const slotw_name_place slotw_name_places[SLOTW_NAME_PLACES] = {
        /* mov r14,[r13+0x20]; mov [rbp-0x28],r14 -> cmp r14,r13 */
        {0x4faf4fu, 0x4faf57u, {0x4d, 0x8b, 0x75, 0x20, 0x4c, 0x89, 0x75, 0xd8}, {0x4d, 0x3b, 0xf5}},
        /* mov rax,[r14+0x10]; test rax,rax (the successor, 0x55 bytes) -> cmp r14,r13 */
        {0x4fc15eu, 0x4fc1b3u, {0x49, 0x8b, 0x46, 0x10, 0x48, 0x85, 0xc0, 0x74}, {0x4d, 0x3b, 0xf5}},
};
typedef struct {
    uint64_t size;
    uint32_t number;
    char text[SLOTW_NAME_BYTES];
} slotw_name;
typedef struct {
    uint64_t begin, count;
    uint32_t none;
} slotw_strings;

static uint64_t slotw_at(uint64_t address) {
    uint64_t value = 0;
    return read_local((const void *)(uintptr_t)address, &value, 8) ? value : 0;
}
static int slotw_strings_read(slotw_strings *s) {
    const uint64_t table = slotw_at((uint64_t)(uintptr_t)X4P(SLOTW_STRINGS));
    uint64_t ends[2];
    if (!table || !read_local((const void *)(uintptr_t)(table + 0x40), ends, 16) || ends[1] < ends[0] ||
        !read_local(X4P(SLOTW_NO_NAME), &s->none, 4)) {
        return 0;
    }
    s->begin = ends[0];
    s->count = (ends[1] - ends[0]) / 32;
    return 1;
}
/* The name with this number. 0: unreadable or longer than any name of X4 and its mods. */
static int slotw_string_read(const slotw_strings *s, uint64_t number, slotw_name *name) {
    uint64_t raw[4];
    if (number >= s->count ||
        !read_local((const void *)(uintptr_t)(s->begin + 32ull * number), raw, sizeof(raw)) ||
        raw[2] >= SLOTW_NAME_BYTES || raw[3] < raw[2]) {
        return 0;
    }
    name->size = raw[2];
    if (raw[3] > 15) {
        return !raw[2] || read_local((const void *)(uintptr_t)raw[0], name->text, (size_t)raw[2]);
    }
    memcpy(name->text, raw, (size_t)raw[2]);
    return 1;
}
/* What stands for the name with this number on every PC, for a late join's package (SHGR): 0 when the name
 * cannot be read. X4's own "no name" is the empty one. */
static int slotw_number_key(uint32_t number, uint32_t *key) {
    slotw_strings s;
    slotw_name name = {0};
    if (!slotw_strings_read(&s) || (number != s.none && !slotw_string_read(&s, number, &name))) {
        return 0;
    }
    uint64_t hash = 0xcbf29ce484222325ull;
    for (uint64_t i = 0; i < name.size; i++) {
        hash = (hash ^ (unsigned char)name.text[i]) * 0x100000001b3ull;
    }
    *key = (uint32_t)(hash ^ hash >> 32);
    return 1;
}
/* A group's name; "" for X4's own "no name". */
static int slotw_name_read(const slotw_strings *s, uint64_t group, slotw_name *name) {
    memset(name, 0, sizeof(*name));
    if (!read_local((const void *)(uintptr_t)(group + 0x20), &name->number, 4)) {
        return 0;
    }
    if (name->number == s->none) {
        return 1;
    }
    return slotw_string_read(s, name->number, name);
}
/* By the bytes, then the length; the number only so that no group can be lost. */
static int slotw_name_compare(const slotw_name *a, const slotw_name *b) {
    const int c = memcmp(a->text, b->text, SLOTW_NAME_BYTES);
    if (c) {
        return c;
    }
    if (a->size != b->size) {
        return a->size < b->size ? -1 : 1;
    }
    return a->number < b->number ? -1 : a->number > b->number;
}
/* X4's own successor: the next group by number, the header behind the last; 0 when unreadable. */
static uint64_t slotw_next_by_number(uint64_t group) {
    uint64_t up = slotw_at(group + 0x10);
    if (up) {
        for (uint64_t left = slotw_at(up + 8); left; left = slotw_at(up + 8)) {
            up = left;
        }
        return up;
    }
    for (up = slotw_at(group); up && slotw_at(up + 8) != group; up = slotw_at(up)) {
        group = up;
    }
    return up;
}
/* The walk begins with a tree: whether this PC's numbers would have given another order (moved), and the
 * sum of those orders over the simulation's walks (numbers), alike on two PCs whose tables are alike. */
static void slotw_note_begin(int moved, uint64_t order) {
    InterlockedIncrement64(&slotw.named);
    if (moved) {
        InterlockedIncrement64(&slotw.moved);
    }
    if (!slotw.menu) {
        InterlockedExchangeAdd64(&slotw.numbers, (LONG64)order);
    }
}
/* Called by the two stubs: the group with the smallest name (group 0: the walk begins), else the one with the
 * next larger name, else the header. A tree with a name that cannot be read is walked by number, whole. */
static uint64_t slotw_next_by_name(uint64_t header, uint64_t group) {
    slotw_strings strings;
    slotw_name last, now, best, prior;
    uint64_t found = header, order = 0;
    const uint64_t first = slotw_at(header + 0x20);
    unsigned count = 0;
    int moved = 0,
        readable = slotw_strings_read(&strings) && (!group || slotw_name_read(&strings, group, &last));
    for (uint64_t at = first; readable && at != header; at = slotw_next_by_number(at)) {
        if (!at || ++count > SLOTW_GROUPS_MAX || !slotw_name_read(&strings, at, &now)) {
            readable = 0;
            break;
        }
        if (!group) {
            moved |= count > 1 && slotw_name_compare(&prior, &now) > 0;
            order = lockstep_mix(order ^ slotw_fnv(now.text));
            prior = now;
        } else if (slotw_name_compare(&now, &last) <= 0) {
            continue;
        }
        if (found == header || slotw_name_compare(&now, &best) < 0) {
            found = at;
            best = now;
        }
    }
    if (!readable) {
        InterlockedIncrement64(&slotw.unnamed);
        found = group ? slotw_next_by_number(group) : first;
        return found ? found : header;
    }
    if (!group && count) {
        slotw_note_begin(moved, order);
    }
    return found;
}

/* ---- The whole table, for the row ---- */

/* The names seen so far, their sum in the order of their numbers, and that sum behind every 128th name: two
 * PCs whose marks are alike up to one have the same names under the same numbers up to there. UI thread. */
typedef struct {
    uint64_t count, sum;
    uint32_t marks[SLOTW_MARKS];
} slotw_table;
static slotw_table slotw_names;

/* X4 only adds names. A table that moved while it was read counts from the next row on. */
static void slotw_names_look(void) {
    slotw_strings s, after;
    slotw_table to = slotw_names;
    if (!slotw_strings_read(&s) || s.count < to.count) {
        return;
    }
    while (to.count < s.count) {
        slotw_name name;
        memset(&name, 0, sizeof(name));
        slotw_string_read(&s, to.count, &name); /* one that cannot be read counts as empty */
        to.sum = lockstep_mix(to.sum ^ slotw_fnv(name.text) ^ name.size);
        to.count++;
        if (!(to.count % SLOTW_MARK_EVERY) && to.count / SLOTW_MARK_EVERY <= SLOTW_MARKS) {
            to.marks[to.count / SLOTW_MARK_EVERY - 1] = (uint32_t)to.sum;
        }
    }
    if (slotw_strings_read(&after) && after.begin == s.begin) {
        slotw_names = to;
    }
}
/* names=COUNT/SUM:MARK,MARK,...; the sum also speaks for the names behind the last mark. */
static int slotw_names_status(char *out, size_t cap) {
    slotw_names_look();
    int n = snprintf(out, cap, " names=%llu/%016llx", (unsigned long long)slotw_names.count,
                     (unsigned long long)slotw_names.sum);
    for (unsigned i = 0; n > 0 && (size_t)n < cap && i < SLOTW_MARKS; i++) {
        if ((i + 1ull) * SLOTW_MARK_EVERY > slotw_names.count) {
            break;
        }
        n += snprintf(out + n, cap - (size_t)n, "%c%08x", i ? ',' : ':', slotw_names.marks[i]);
    }
    return n > 0 && (size_t)n < cap ? n : 0;
}

/* ---- The two places ---- */

static unsigned char *slotw_name_stub(unsigned i) {
    return slotw.page + SLOTW_NAME_STUBS + SLOTW_NAME_STUB * i;
}
/* sub rsp,0xb0; the volatile registers; rcx = r13, rdx = r14 (the beginning: 0); call; the registers back;
 * add rsp; r14 = [rbp-0x28] = rax; jmp back. rax and the flags are free at both places. */
static void slotw_name_write(unsigned char *out, unsigned i) {
    static const unsigned char head[] = {
            0x48, 0x81, 0xec, 0xb0, 0,    0,    0,                               /* sub rsp,0xb0 */
            0x48, 0x89, 0x4c, 0x24, 0x20, 0x48, 0x89, 0x54, 0x24, 0x28,          /* rcx, rdx */
            0x4c, 0x89, 0x44, 0x24, 0x30, 0x4c, 0x89, 0x4c, 0x24, 0x38,          /* r8, r9 */
            0x4c, 0x89, 0x54, 0x24, 0x40, 0x4c, 0x89, 0x5c, 0x24, 0x48,          /* r10, r11 */
            0x0f, 0x29, 0x44, 0x24, 0x50, 0x0f, 0x29, 0x4c, 0x24, 0x60,          /* xmm0, xmm1 */
            0x0f, 0x29, 0x54, 0x24, 0x70, 0x0f, 0x29, 0x9c, 0x24, 0x80, 0, 0, 0, /* xmm2, xmm3 */
            0x0f, 0x29, 0xa4, 0x24, 0x90, 0,    0,    0,                         /* xmm4 */
            0x0f, 0x29, 0xac, 0x24, 0xa0, 0,    0,    0,                         /* xmm5 */
            0x4c, 0x89, 0xe9};                                                   /* mov rcx,r13 */
    static const unsigned char group[SLOTW_NAME_PLACES][3] = {{0x31, 0xd2, 0x90},  /* xor edx,edx; nop */
                                                              {0x4c, 0x89, 0xf2}}; /* mov rdx,r14 */
    static const unsigned char tail[] = {
            0x48, 0x8b, 0x4c, 0x24, 0x20, 0x48, 0x8b, 0x54, 0x24, 0x28,          /* rcx, rdx */
            0x4c, 0x8b, 0x44, 0x24, 0x30, 0x4c, 0x8b, 0x4c, 0x24, 0x38,          /* r8, r9 */
            0x4c, 0x8b, 0x54, 0x24, 0x40, 0x4c, 0x8b, 0x5c, 0x24, 0x48,          /* r10, r11 */
            0x0f, 0x28, 0x44, 0x24, 0x50, 0x0f, 0x28, 0x4c, 0x24, 0x60,          /* xmm0, xmm1 */
            0x0f, 0x28, 0x54, 0x24, 0x70, 0x0f, 0x28, 0x9c, 0x24, 0x80, 0, 0, 0, /* xmm2, xmm3 */
            0x0f, 0x28, 0xa4, 0x24, 0x90, 0,    0,    0,                         /* xmm4 */
            0x0f, 0x28, 0xac, 0x24, 0xa0, 0,    0,    0,                         /* xmm5 */
            0x48, 0x81, 0xc4, 0xb0, 0,    0,    0,                               /* add rsp,0xb0 */
            0x49, 0x89, 0xc6, 0x48, 0x89, 0x45, 0xd8};                           /* r14, [rbp-0x28] = rax */
    const void *to[2] = {(const void *)slotw_next_by_name, X4P(slotw_name_places[i].back)};
    unsigned at = sizeof(head) + sizeof(group[0]);
    memset(out, 0xcc, SLOTW_NAME_STUB);
    memcpy(out, head, sizeof(head));
    memcpy(out + sizeof(head), group[i], sizeof(group[0]));
    for (unsigned k = 0; k < 2; k++) {
        const int32_t d = (int32_t)(SLOTW_NAME_CALL + 8 * k - (at + 6));
        out[at] = 0xff; /* call [rip+d], then jmp [rip+d] */
        out[at + 1] = k ? 0x25 : 0x15;
        memcpy(out + at + 2, &d, 4);
        at += 6;
        if (!k) {
            memcpy(out + at, tail, sizeof(tail));
            at += sizeof(tail);
        }
    }
    memcpy(out + SLOTW_NAME_CALL, to, sizeof(to));
}
static void slotw_name_jump(unsigned i, unsigned char out[5]) {
    const intptr_t from = (intptr_t)(X4P(slotw_name_places[i].site) + 5);
    const int32_t d = (int32_t)((intptr_t)slotw_name_stub(i) - from);
    out[0] = 0xe9;
    memcpy(out + 1, &d, 4);
}
/* 0 X4's bytes, 1 our jump, -1 anything else; the bytes the jump leaves and those it comes back to are looked
 * at as well. */
static int slotw_name_state(unsigned i) {
    const slotw_name_place *p = &slotw_name_places[i];
    unsigned char now[8], behind[3], jump[5];
    if (!read_local(X4P(p->site), now, 8) || !read_local(X4P(p->back), behind, 3) ||
        memcmp(behind, p->behind, 3) || memcmp(now + 5, p->native + 5, 3)) {
        return -1;
    }
    if (!memcmp(now, p->native, 5)) {
        return 0;
    }
    if (!slotw.page) {
        return -1;
    }
    slotw_name_jump(i, jump);
    return memcmp(now, jump, 5) ? -1 : 1;
}
static int slotw_name_put(unsigned i, int ours) {
    unsigned char jump[5];
    slotw_name_jump(i, jump);
    return view_cas_bytes(slotw_name_places[i].site, ours ? slotw_name_places[i].native : jump,
                          ours ? jump : slotw_name_places[i].native, 5);
}
static int slotw_name_owned(void) {
    for (unsigned i = 0; i < SLOTW_NAME_PLACES; i++) {
        unsigned char want[SLOTW_NAME_STUB];
        slotw_name_write(want, i);
        if (slotw_name_state(i) != 1 || memcmp(slotw_name_stub(i), want, SLOTW_NAME_STUB)) {
            return 0;
        }
    }
    return 1;
}
/* A stack walk from inside slotw_next_by_name goes on through the stub to the walk's caller. */
static int slotw_name_unwind(void) {
    static const unwind_op_t frame[1] = {UNWIND_ALLOC(7, SLOTW_NAME_FRAME)};
    for (unsigned i = 0; i < SLOTW_NAME_PLACES; i++) {
        if (!unwind_stub_add("slot_walk names", slotw_name_stub(i), SLOTW_NAME_STUB,
                             slotw_name_places[i].site, frame, 1)) {
            return 0;
        }
    }
    return 1;
}
