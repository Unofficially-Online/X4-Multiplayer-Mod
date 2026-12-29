/* The number a ship has in the line of its way out of a dock (x4/navigation/dock_line.h), with stand-ins for
 * X4's three functions: a guest whose ship has 7 and is told 9 gives 7 back and takes 9, so the next ship on
 * that way gets the number it gets at the host. */
enum { TJL_WAY = 3, TJL_NUMBERS = 16, TJL_OTHER = 5 };
static struct {
    _Alignas(16) unsigned char object[0x300];
    _Alignas(16) unsigned char controller[0x80];
    _Alignas(16) unsigned char agent[0x1000];
    _Alignas(16) unsigned char model[0x100];
    _Alignas(16) unsigned char way[0xe0];
    unsigned char part[1], taken[TJL_NUMBERS];
    unsigned ends;
} tjl;
static void *tjl_object(void *map, uint64_t runtime, unsigned mode) {
    (void)map;
    (void)mode;
    return runtime == 0x81u ? tjl.object : NULL;
}
static int tjl_time(double *now) {
    *now = 1234.5;
    return 1;
}
static unsigned char *tjl_part(const void *runtime) {
    assert(runtime == tjl.way + DLINE_PART);
    return tjl.part;
}
/* as X4's: the number is free again, and the behaviour says that it is the plain kind */
static void tjl_end(unsigned char *behaviour) {
    const uintptr_t plain = (uintptr_t)X4P(0x2c4d790u);
    const int32_t number = dline_number(tjl.way);
    assert(behaviour == tjl.way && number >= 0 && number < TJL_NUMBERS);
    tjl.taken[number] = 0;
    memcpy(behaviour, &plain, 8);
    tjl.ends++;
}
/* as X4's: the first free one from the one the time makes */
static int32_t tjl_next(unsigned char *part, const void *from, float speed, float space, uint32_t way) {
    assert(part == tjl.part && !from && speed == 1.0f && space >= 0.0001f && way == TJL_WAY);
    int32_t number = (int32_t)((double)speed * 1234.5 / (double)space + 0.5);
    while (tjl.taken[number]) {
        number++;
    }
    tjl.taken[number] = 1;
    return number;
}
/* The ship has `here` in the line and is told `told`; how many are taken behind it. */
static unsigned tjl_told(join_undk_rec *told, int32_t here, int32_t there) {
    const uint32_t which = TJL_WAY;
    join_id_rec id = {0x81u, 0x100081u, 0, 0};
    join_tables s, mine;
    unsigned taken = 0;
    uintptr_t kind = 0;
    memset(&s, 0, sizeof(s));
    memset(&mine, 0, sizeof(mine));
    mine.ids = &id;
    mine.nids = 1;
    s.undk = told;
    s.nundk = 1;
    memcpy(tjl.way + DLINE_WAY, &which, 4);
    memcpy(tjl.way + DLINE_NUMBER, &here, 4);
    memcpy(told->state + DLINE_WAY - JOIN_UNDK_FROM, &which, 4);
    memcpy(told->state + DLINE_NUMBER - JOIN_UNDK_FROM, &there, 4);
    join_admit_undk_in_line(&s, &mine);
    for (unsigned i = 0; i < TJL_NUMBERS; i++) {
        taken += tjl.taken[i];
    }
    memcpy(&kind, tjl.way, 8);
    assert(kind == (uintptr_t)X4P(JOIN_UNDK_VTABLE)); /* it is what it was */
    return taken;
}
static void tjl_world(void) {
    const uintptr_t steers = (uintptr_t)X4P(JOIN_STEER_VTABLE), leaves = (uintptr_t)X4P(JOIN_UNDK_VTABLE),
                    flies = (uintptr_t)X4P(JOIN_NAV_VTABLE);
    unsigned char *const controller = tjl.controller, *const agent = tjl.agent, *const model = tjl.model,
                         *const way = tjl.way;
    const uint64_t runtime = 0x81u;
    memset(&tjl, 0, sizeof(tjl));
    memcpy(tjl.object + 8, &runtime, 8); /* the join asks the object itself who it is */
    memcpy(tjl.object + JOIN_CONTROLLER, &controller, 8);
    memcpy(tjl.controller, &flies, 8);
    memcpy(tjl.controller + 0x40, &agent, 8);
    memcpy(tjl.agent + JOIN_AGENT_MODEL, &model, 8);
    memcpy(tjl.model, &steers, 8);
    memcpy(tjl.model + JOIN_STEER_BEHAVIOURS, &way, 8);
    memcpy(tjl.way, &leaves, 8);
    dline_x4.part = tjl_part;
    dline_x4.end = tjl_end;
    dline_x4.time = tjl_time;
    dline_x4.next = tjl_next;
}
static void tjl_numbers(void) {
    join_undk_rec told;
    memset(&told, 0, sizeof(told));
    told.portable = 0x100081u;
    tjl.taken[TJL_OTHER] = tjl.taken[7] = 1;
    /* THE FAULT: 7 stayed taken for good and 9 was free for the next ship */
    assert(tjl_told(&told, 7, 9) == 2 && dline_number(tjl.way) == 9 && tjl.taken[9] && !tjl.taken[7]);
    assert(join_lines_taken == 1 && !join_lines_else && tjl.ends == 1);
    /* the same once more, the first of all numbers, and one that has none yet, here and there */
    assert(tjl_told(&told, 9, 9) == 2 && tjl.taken[9]);
    assert(tjl_told(&told, 9, 0) == 2 && tjl.taken[0] && !join_lines_else);
    assert(tjl_told(&told, 0, -1) == 1 && tjl.ends == 4 && !join_lines_taken && !join_lines_else);
    assert(tjl_told(&told, -1, 6) == 2 && tjl.taken[6] && tjl.ends == 4 && join_lines_taken == 1);
    /* the state could not go in: it has the number it had */
    told.flags = 1;
    assert(tjl_told(&told, 6, 11) == 2 && dline_number(tjl.way) == 6 && tjl.taken[6] && !tjl.taken[11]);
    told.flags = 0;
    /* another ship has that number here: it keeps it, no other one stays taken, and it is said */
    assert(tjl_told(&told, 6, TJL_OTHER) == 1 && dline_number(tjl.way) == TJL_OTHER);
    assert(tjl.taken[TJL_OTHER] && !join_lines_taken && join_lines_else == 1);
}
static void test_join_lines(void) {
    join_find_fn find = join_world_find;
    void *map = join_world_map;
    const int undk_on = join_undk_on;
    tjl_world();
    join_world_find = tjl_object;
    join_world_map = &tjl;
    join_undk_on = 1;
    tjl_numbers();
    memset(&dline_x4, 0, sizeof(dline_x4));
    join_lines_taken = join_lines_else = 0;
    join_undk_on = undk_on;
    join_undk_written = join_undk_equal = join_undk_missing = join_undk_unmapped = 0;
    join_world_find = find;
    join_world_map = map;
    puts("join lines: a guest's ship gives its number in a dock's line back and takes the one it is told");
}
