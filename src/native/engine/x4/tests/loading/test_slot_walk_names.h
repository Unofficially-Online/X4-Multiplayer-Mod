/* native_gate_slot_walk's groups by name (x4/ui/slot_walk/names.h): two PCs whose string tables were filled
 * in another order walk one module's groups alike; the stubs run and keep every volatile register; the two
 * places are put, watched and restored. */
typedef struct {
    uint64_t links[4]; /* parent, left, right, X4's colour word */
    uint64_t number;
    uint64_t mounts[2];
} test_slotw_group;
typedef struct {
    uint64_t entries[16][4], header[5], table[16];
    test_slotw_group groups[12];
    char longest[80];
    unsigned count;
} test_slotw_pc;
static const char *const test_slotw_names[] = {"left_01",  "right_01", "back_01",  "front_01", "front_02",
                                               "back_02",  "right_02", "left_02",  "back",
                                               "group_front_right_down_middle_01"};
#define TEST_SLOTW_NAMES 10u
/* A string table with "" as X4's "no name" first, then the names in this PC's order. */
static void test_slotw_table(test_slotw_pc *pc, const unsigned char *order) {
    memset(pc, 0, sizeof(*pc));
    pc->entries[0][3] = 15;
    for (unsigned i = 0; i < TEST_SLOTW_NAMES; i++) {
        const char *name = test_slotw_names[order[i]];
        uint64_t *entry = pc->entries[i + 1];
        entry[2] = strlen(name);
        entry[3] = entry[2] > 15 ? 47 : 15;
        if (entry[2] > 15) {
            strcpy(pc->longest, name);
            entry[0] = (uint64_t)(uintptr_t)pc->longest;
        } else {
            memcpy(entry, name, (size_t)entry[2]);
        }
    }
    pc->table[8] = (uint64_t)(uintptr_t)pc->entries;
    pc->table[9] = (uint64_t)(uintptr_t)(pc->entries + TEST_SLOTW_NAMES + 1);
    pc->header[1] = pc->header[4] = (uint64_t)(uintptr_t)pc->header;
}
/* X4's tree: a plain insert by number (its balance does not matter to a walk). */
static void test_slotw_insert(test_slotw_pc *pc, uint32_t number) {
    test_slotw_group *g = &pc->groups[pc->count++];
    const uint64_t me = (uint64_t)(uintptr_t)g, header = (uint64_t)(uintptr_t)pc->header;
    g->number = 0xabcd000000000000ull | number; /* the upper half is not the number's */
    if (pc->count == 1) {
        g->links[0] = header;
        pc->header[1] = pc->header[4] = me;
        return;
    }
    test_slotw_group *at = (test_slotw_group *)(uintptr_t)pc->header[1];
    for (;;) {
        const unsigned side = number < (uint32_t)at->number ? 1 : 2;
        if (!at->links[side]) {
            at->links[side] = me;
            g->links[0] = (uint64_t)(uintptr_t)at;
            break;
        }
        at = (test_slotw_group *)(uintptr_t)at->links[side];
    }
    if (number < (uint32_t)((test_slotw_group *)(uintptr_t)pc->header[4])->number) {
        pc->header[4] = me;
    }
}
static void test_slotw_use(test_slotw_pc *pc) {
    const uint64_t table = (uint64_t)(uintptr_t)pc->table;
    memcpy(X4P(SLOTW_STRINGS), &table, 8);
    memset(X4P(SLOTW_NO_NAME), 0, 4);
}
/* The walk as X4 makes it with our two places: the names, one after the other. */
static unsigned test_slotw_walk_names(test_slotw_pc *pc, int by_number, char *out) {
    const uint64_t header = (uint64_t)(uintptr_t)pc->header;
    unsigned n = 0;
    out[0] = 0;
    test_slotw_use(pc);
    for (uint64_t at = by_number ? pc->header[4] : slotw_next_by_name(header, 0); at != header;
         at = by_number ? slotw_next_by_number(at) : slotw_next_by_name(header, at)) {
        const uint64_t *entry = pc->entries[(uint32_t)((test_slotw_group *)(uintptr_t)at)->number];
        assert(++n <= 12);
        strcat(out, entry[3] > 15 ? (const char *)(uintptr_t)entry[0] : (const char *)entry);
        strcat(out, " ");
    }
    return n;
}
static void test_slotw_two_tables(test_slotw_pc *a, test_slotw_pc *b) {
    /* PC 2's player has a saved station module that names left_02 before X4's own plans name right_02. */
    static const unsigned char x4[TEST_SLOTW_NAMES] = {3, 2, 0, 1, 4, 5, 6, 7, 8, 9},
                               own[TEST_SLOTW_NAMES] = {0, 1, 7, 3, 2, 4, 5, 6, 9, 8};
    static const unsigned char tree[7] = {5, 1, 8, 3, 2, 7, 4};
    char one[256], two[256];
    test_slotw_table(a, x4);
    test_slotw_table(b, own);
    for (unsigned i = 0; i < 7; i++) { /* the same seven groups, each under its PC's own number */
        const char *name = test_slotw_names[x4[tree[i] - 1]];
        unsigned at = 0;
        while (strcmp(test_slotw_names[own[at]], name)) {
            at++;
        }
        test_slotw_insert(a, tree[i]);
        test_slotw_insert(b, at + 1);
    }
    assert(test_slotw_walk_names(a, 1, one) == 7 && test_slotw_walk_names(b, 1, two) == 7 && strcmp(one, two));
    LONG64 named = slotw.named, moved = slotw.moved, numbers = slotw.numbers;
    assert(test_slotw_walk_names(a, 0, one) == 7 && slotw.named == named + 1 && slotw.moved == moved + 1);
    const LONG64 of_a = slotw.numbers - numbers;
    assert(test_slotw_walk_names(b, 0, two) == 7 && slotw.named == named + 2);
    assert(!strcmp(one, two) && of_a && slotw.numbers - numbers != 2 * of_a && !slotw.unnamed);
    assert(!strcmp(one, "back_01 front_01 front_02 left_01 left_02 right_01 right_02 "));
    numbers = slotw.numbers; /* a menu's walk: the same order, not in the simulation's sum */
    slotw.menu = 1;
    assert(test_slotw_walk_names(b, 0, two) == 7 && !strcmp(one, two) && slotw.numbers == numbers);
    slotw.menu = 0;
}
/* A late join's package names a shield group: every name has one key on both PCs, whatever its number. */
static void test_slotw_keys(test_slotw_pc *a, test_slotw_pc *b) {
    uint32_t of_a[TEST_SLOTW_NAMES + 1], key = 0;
    test_slotw_use(a);
    for (uint32_t i = 0; i <= TEST_SLOTW_NAMES; i++) {
        assert(slotw_number_key(i, &of_a[i]));
        for (uint32_t j = 0; j < i; j++) {
            assert(of_a[i] != of_a[j]);
        }
    }
    assert(!slotw_number_key(TEST_SLOTW_NAMES + 1, &key) && !key);
    test_slotw_use(b);
    unsigned moved = 0;
    for (uint32_t i = 0, j; i <= TEST_SLOTW_NAMES; i++) {
        for (j = 0; slotw_number_key(j, &key) && key != of_a[i]; j++) {
        }
        assert(j <= TEST_SLOTW_NAMES);
        moved += i != j;
    }
    assert(moved > 3);
    memset(X4P(SLOTW_STRINGS), 0, 8);
    assert(!slotw_number_key(1, &key));
}
static void test_slotw_name_edges(test_slotw_pc *a) {
    static const unsigned char x4[TEST_SLOTW_NAMES] = {3, 2, 0, 1, 4, 5, 6, 7, 8, 9};
    char out[256];
    /* no group at all; X4's "no name"; a name that begins as another; a name on the heap */
    test_slotw_table(a, x4);
    LONG64 named = slotw.named;
    assert(!test_slotw_walk_names(a, 0, out) && slotw.named == named);
    test_slotw_insert(a, 2);
    test_slotw_insert(a, 0);
    test_slotw_insert(a, 10);
    test_slotw_insert(a, 9);
    assert(test_slotw_walk_names(a, 0, out) == 4 &&
           !strcmp(out, " back back_01 group_front_right_down_middle_01 "));
    /* a number the table does not have, a table that is not there: the whole tree by number, and counted */
    a->groups[2].number = 999;
    test_slotw_use(a);
    const uint64_t header = (uint64_t)(uintptr_t)a->header;
    uint64_t at = slotw_next_by_name(header, 0);
    unsigned n = 0;
    for (; at != header; at = slotw_next_by_name(header, at)) {
        assert(++n <= 4);
    }
    assert(n == 4 && slotw.unnamed == 5);
    a->groups[2].number = 10;
    memset(X4P(SLOTW_STRINGS), 0, 8);
    assert(slotw_next_by_name(header, 0) == a->header[4] && slotw.unnamed == 6);
    slotw.unnamed = 0;
}

/* The marks of the whole table: 300 names, two PCs with the names 200 and 201 exchanged, then 90 more. */
static void test_slotw_marks(void) {
    static uint64_t entries[400][4];
    static uint64_t table[16];
    char first[256], other[256];
    const uint64_t at = (uint64_t)(uintptr_t)table;
    for (unsigned i = 0; i < 400; i++) {
        memset(entries[i], 0, sizeof(entries[i]));
        entries[i][2] = (uint64_t)snprintf((char *)entries[i], 16, "name_%u", i);
        entries[i][3] = 15;
    }
    table[8] = (uint64_t)(uintptr_t)entries;
    table[9] = (uint64_t)(uintptr_t)entries[300];
    memcpy(X4P(SLOTW_STRINGS), &at, 8);
    memset(X4P(SLOTW_NO_NAME), 0, 4);
    memset(&slotw_names, 0, sizeof(slotw_names));
    assert(slotw_names_status(first, sizeof(first)) == 45 && !strncmp(first, " names=300/", 11));
    const slotw_table whole = slotw_names;
    assert(slotw_names_status(other, sizeof(other)) && !strcmp(first, other)); /* nothing counted twice */
    memset(&slotw_names, 0, sizeof(slotw_names));
    table[9] = (uint64_t)(uintptr_t)entries[77]; /* read in two pieces: the same marks */
    assert(slotw_names_status(other, sizeof(other)) && !strncmp(other, " names=77/", 10) && !strchr(other, ':'));
    table[9] = (uint64_t)(uintptr_t)entries[300];
    assert(slotw_names_status(other, sizeof(other)) && !strcmp(first, other));
    memset(&slotw_names, 0, sizeof(slotw_names));
    const uint64_t swapped = entries[200][0];
    entries[200][0] = entries[201][0];
    entries[201][0] = swapped;
    slotw_names_look();
    assert(slotw_names.marks[0] == whole.marks[0] && slotw_names.marks[1] != whole.marks[1]);
    assert(slotw_names.sum != whole.sum && slotw_names.count == whole.count);
    table[9] = (uint64_t)(uintptr_t)entries[390];
    slotw_names_look();
    assert(slotw_names.count == 390 && slotw_names.marks[2] && !slotw_names.marks[3]);
    assert(!slotw_names_status(other, 40)); /* no room: no row */
    memset(X4P(SLOTW_STRINGS), 0, 8);
    slotw_names_look();
    assert(slotw_names.count == 390);
    memset(&slotw_names, 0, sizeof(slotw_names));
    assert(slotw_names_status(other, sizeof(other)) && !strcmp(other, " names=0/0000000000000000"));
}
/* The stub as X4 runs it: r13 the header, r14 the group, rbp the frame, all volatile registers full. */
__asm__(".text\n"
        "test_slotw_enter:\n" /* rcx the stub, rdx the header, r8 the group, r9 uint64_t out[20] */
        "  pushq %rbp\n  pushq %rbx\n  pushq %r13\n  pushq %r14\n  subq $0x48,%rsp\n"
        "  leaq 0x40(%rsp),%rbp\n  movq %r9,%rbx\n  movq %rcx,%rax\n  movq %rdx,%r13\n  movq %r8,%r14\n"
        "  movq $0x101,%rcx\n  movq $0x102,%rdx\n  movq $0x103,%r8\n  movq $0x104,%r9\n"
        "  movq $0x105,%r10\n  movq $0x106,%r11\n"
        "  movq %rcx,%xmm0\n  movq %rdx,%xmm1\n  movq %r8,%xmm2\n  movq %r9,%xmm3\n  movq %r10,%xmm4\n"
        "  movq %r11,%xmm5\n  punpcklqdq %xmm0,%xmm0\n  punpcklqdq %xmm1,%xmm1\n  punpcklqdq %xmm2,%xmm2\n"
        "  punpcklqdq %xmm3,%xmm3\n  punpcklqdq %xmm4,%xmm4\n  punpcklqdq %xmm5,%xmm5\n"
        "  jmpq *%rax\n"
        "test_slotw_back:\n"
        "  movq %r14,(%rbx)\n  movq -0x28(%rbp),%rax\n  movq %rax,8(%rbx)\n  movq %rcx,16(%rbx)\n"
        "  movq %rdx,24(%rbx)\n  movq %r8,32(%rbx)\n  movq %r9,40(%rbx)\n  movq %r10,48(%rbx)\n"
        "  movq %r11,56(%rbx)\n  movups %xmm0,64(%rbx)\n  movups %xmm1,80(%rbx)\n  movups %xmm2,96(%rbx)\n"
        "  movups %xmm3,112(%rbx)\n  movups %xmm4,128(%rbx)\n  movups %xmm5,144(%rbx)\n"
        "  addq $0x48,%rsp\n  popq %r14\n  popq %r13\n  popq %rbx\n  popq %rbp\n  retq\n");
extern void test_slotw_enter(const void *stub, uint64_t header, uint64_t group, uint64_t *out);
extern void test_slotw_back(void);
static void test_slotw_stub_runs(test_slotw_pc *a) {
    const uint64_t header = (uint64_t)(uintptr_t)a->header, first = (uint64_t)(uintptr_t)&a->groups[1];
    void *const back = (void *)test_slotw_back;
    DWORD old;
    test_slotw_use(a);
    slotw.page = slotw_alloc_page();
    assert(slotw.page);
    for (unsigned i = 0; i < SLOTW_NAME_PLACES; i++) {
        slotw_name_write(slotw_name_stub(i), i);
        const void *const x4 = X4P(slotw_name_places[i].back);
        assert(!memcmp(slotw_name_stub(i) + SLOTW_NAME_CALL + 8, &x4, 8));
        memcpy(slotw_name_stub(i) + SLOTW_NAME_CALL + 8, &back, 8);
    }
    assert(VirtualProtect(slotw.page, 0x1000, PAGE_EXECUTE_READ, &old));
    for (unsigned i = 0; i < SLOTW_NAME_PLACES; i++) {
        uint64_t out[20];
        const uint64_t want = i ? slotw_next_by_name(header, first) : first;
        test_slotw_enter(slotw_name_stub(i), header, first, out); /* the beginning looks at no group */
        assert(out[0] == want && out[1] == want);
        for (unsigned k = 0; k < 6; k++) {
            assert(out[2 + k] == 0x101 + k && out[8 + 2 * k] == 0x101 + k && out[9 + 2 * k] == 0x101 + k);
        }
    }
    VirtualFree(slotw.page, 0, MEM_RELEASE);
    slotw.page = NULL;
}
static void test_slotw_by_name(void) {
    static test_slotw_pc a, b;
    unsigned char *const page = slotw.page;
    uint64_t strings;
    uint32_t none;
    memcpy(&strings, X4P(SLOTW_STRINGS), 8);
    memcpy(&none, X4P(SLOTW_NO_NAME), 4);
    slotw.named = slotw.moved = slotw.unnamed = slotw.numbers = 0;
    test_slotw_two_tables(&a, &b);
    test_slotw_keys(&a, &b);
    test_slotw_name_edges(&a);
    test_slotw_marks();
    test_slotw_stub_runs(&a);
    slotw.named = slotw.moved = slotw.unnamed = slotw.numbers = 0;
    slotw.page = page;
    memcpy(X4P(SLOTW_STRINGS), &strings, 8);
    memcpy(X4P(SLOTW_NO_NAME), &none, 4);
}
