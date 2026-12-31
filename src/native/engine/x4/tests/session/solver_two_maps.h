/* X4 of two shops: the two programs lay X4's tables at other places, so each side has a map of its own.
 * The tables are those every solver names, the same thirteen at the same 34 places in 162 solvers of a
 * played session. Every accepted build must know them both ways, else its players' solvers are refused.
 * The record holds 9.00 numbers, the joiner's block the places of the joiner's own program. A place one
 * of the two maps does not know, or another table than the joiner's own block has there: that solver is
 * refused, nothing of it written. Included by session/join/tests/test_join.h, behind tpcsv_ctl. */
static const uint32_t two_maps_table[] = {0x2a23060u, 0x2a236a8u, 0x2a24338u, 0x2c1f0f8u, 0x2c1f180u,
                                          0x2c1fdb0u, 0x2c203c8u, 0x2c209e0u, 0x2c44cd0u, 0x2c44d40u,
                                          0x2c44dc8u, 0x2c45178u, 0x2c451e8u};
enum {
    TWO_MAPS_TABLES = sizeof(two_maps_table) / sizeof(*two_maps_table),
    TWO_MAPS_AT = 0x200 /* the first of them in the block */
};
static struct {
    size_t at[TWO_MAPS_TABLES]; /* where the sender's program has them */
    unsigned moved, unknown;    /* unknown: solvers the joiner refused */
} two_maps;
static unsigned char *two_maps_block(unsigned side) {
    return tpcsv_ctl[side] + JOIN_PCSV_AT;
}
/* The tables in the sender's block, and the record made of it. */
static void two_maps_send(join_tables *c, unsigned from) {
    unsigned char *a = two_maps_block(0);
    memset(c, 0, sizeof(*c));
    join_pcsv_capn = 0;
    x4_build = from;
    *(uintptr_t *)(a + 0x48) = (uintptr_t)X4P(0x2c1f0f8);
    for (unsigned i = 0; i < TWO_MAPS_TABLES; i++) {
        assert(x4_rva900(x4_rva(two_maps_table[i])) == two_maps_table[i]);
        two_maps.at[i] = x4_rva(two_maps_table[i]);
        *(uintptr_t *)(a + TWO_MAPS_AT + 8u * i) = (uintptr_t)X4P(two_maps_table[i]);
    }
    assert(join_capture_pcsv(c, tpcsv_ctl[0], 0x2082ull) && c->npcsv == 1 && !c->pcsv[0].flags &&
           c->pcsv[0].pointers == 2u + TWO_MAPS_TABLES && join_solver_shape(c->pcsv, 1));
    for (unsigned i = 0; i < TWO_MAPS_TABLES; i++) {
        uint64_t q;
        memcpy(&q, c->pcsv[0].data + TWO_MAPS_AT + 8u * i, 8);
        assert(q == two_maps_table[i]);
    }
}
/* The joiner's block has its tables, as X4 makes a solver. */
static void two_maps_own(void) {
    unsigned char *b = two_maps_block(1);
    *(uintptr_t *)tpcsv_ctl[1] = (uintptr_t)X4P(PSLOT_VTABLE);
    *(uintptr_t *)(b + 0x48) = (uintptr_t)X4P(0x2c1f0f8);
    for (unsigned i = 0; i < TWO_MAPS_TABLES; i++) {
        *(uintptr_t *)(b + TWO_MAPS_AT + 8u * i) = (uintptr_t)X4P(two_maps_table[i]);
    }
}
/* The record into the joiner's block, twice: written, then equal. */
static void two_maps_take(join_tables *s, const join_tables *mine, unsigned to) {
    unsigned char *b = two_maps_block(1);
    x4_build = to;
    two_maps_own();
    b[0x10] = (unsigned char)(s->pcsv[0].data[0x10] ^ 1u);
    join_admit_pcsv(s, mine);
    assert(join_pcsv_written == 1 && !join_pcsv_missing && !join_pcsv_shape);
    for (unsigned i = 0; i < TWO_MAPS_TABLES; i++) {
        assert(*(uintptr_t *)(b + TWO_MAPS_AT + 8u * i) == (uintptr_t)X4P(two_maps_table[i]));
        two_maps.moved += x4_rva(two_maps_table[i]) != two_maps.at[i];
    }
    join_admit_pcsv(s, mine);
    assert(join_pcsv_equal == 1 && !join_pcsv_written);
}
/* The joiner's map (build `to`, the running one) does not know one number: nothing of the solver is
 * written. */
static void two_maps_hole(join_tables *s, const join_tables *mine, unsigned to) {
    const unsigned char *a = two_maps_block(0), *b = two_maps_block(1);
    uint64_t hole = 0x1000;
    while (to && hole < JOIN_FLIGHT_IMAGE && x4_rva900(x4_rva(hole)) == hole) {
        hole += 8;
    }
    if (!to || hole >= JOIN_FLIGHT_IMAGE) {
        return;
    }
    memcpy(s->pcsv[0].data + TWO_MAPS_AT, &hole, 8);
    s->pcsv[0].data[0x10] ^= 1;
    assert(join_solver_shape(s->pcsv, 1));
    join_admit_pcsv(s, mine);
    assert(join_pcsv_shape == 1 && !join_pcsv_written && !join_pcsv_equal);
    assert(join_rx.solver_unknown == ++two_maps.unknown && b[0x10] == a[0x10]);
    assert(*(const uintptr_t *)(b + TWO_MAPS_AT) == (uintptr_t)X4P(two_maps_table[0]));
}
/* The number of another program's table lies in X4's code, which the joiner's map knows; or it names another
 * thing's table, or the one of the next place: refused, too, nothing written. So is a record that names a place
 * more or less than the joiner's block. Behind them the record as it was is taken. */
static void two_maps_foreign(join_tables *s, const join_tables *mine, unsigned to) {
    static const uint32_t foreign[] = {0x1000u, PSLOT_VTABLE, 0x2a236a8u};
    unsigned char *b = two_maps_block(1);
    x4_build = to;
    two_maps_own();
    for (unsigned i = 0; i < sizeof(foreign) / sizeof(*foreign); i++) {
        const uint64_t q = foreign[i];
        const unsigned char was = (unsigned char)(s->pcsv[0].data[0x10] ^ 1u);
        assert(x4_rva900(x4_rva(foreign[i])) == foreign[i]); /* the map alone lets it pass */
        b[0x10] = was;
        memcpy(s->pcsv[0].data + TWO_MAPS_AT, &q, 8);
        assert(join_solver_shape(s->pcsv, 1));
        join_admit_pcsv(s, mine);
        assert(join_pcsv_shape == 1 && !join_pcsv_written && !join_pcsv_equal);
        assert(join_rx.solver_unknown == ++two_maps.unknown && b[0x10] == was);
        assert(*(const uintptr_t *)(b + TWO_MAPS_AT) == (uintptr_t)X4P(two_maps_table[0]));
    }
    const uint64_t own = two_maps_table[0];
    memcpy(s->pcsv[0].data + TWO_MAPS_AT, &own, 8);
    for (unsigned more = 0; more < 2; more++) {
        uintptr_t *const word = (uintptr_t *)(b + TWO_MAPS_AT + (more ? 8u * TWO_MAPS_TABLES : 0u));
        const uintptr_t was = *word, other = more ? (uintptr_t)X4P(two_maps_table[0]) : 0;
        *word = other;
        join_admit_pcsv(s, mine);
        assert(join_pcsv_shape == 1 && !join_pcsv_written && !join_pcsv_equal);
        assert(join_rx.solver_unknown == ++two_maps.unknown && *word == other);
        *word = was;
    }
    join_admit_pcsv(s, mine);
    assert(join_pcsv_written == 1 && !join_pcsv_shape);
}
/* The sender's map (build `from`) does not know one place: flagged, no list, refused by every joiner. */
static void two_maps_place(join_tables *s, const join_tables *mine, unsigned from) {
    unsigned char *a = two_maps_block(0), *b = two_maps_block(1);
    const uint32_t sent = join_cap.solver_unknown;
    size_t place = 0x1000;
    join_tables c;
    x4_build = from;
    *(uintptr_t *)tpcsv_ctl[1] = (uintptr_t)X4P(PSLOT_VTABLE); /* the last joiner ran another build */
    while (from && place < x4_builds[from].image_size && x4_rva900(place) != X4_NO_RVA) {
        place += 8;
    }
    if (!from || place >= x4_builds[from].image_size || image + place >= X4P(JOIN_FLIGHT_IMAGE)) {
        return;
    }
    memset(&c, 0, sizeof(c));
    join_pcsv_capn = 0;
    *(uintptr_t *)(a + TWO_MAPS_AT) = (uintptr_t)image + place;
    assert(join_capture_pcsv(&c, tpcsv_ctl[0], 0x2082ull) && c.npcsv == 1);
    assert(c.pcsv[0].flags == JOIN_SOLVER_UNKNOWN && !c.pcsv[0].pointers && !c.pcsv[0].pointer[0]);
    assert(join_solver_shape(c.pcsv, 1) && join_cap.solver_unknown == sent + 1u);
    s->pcsv = c.pcsv;
    b[0x10] ^= 1;
    join_admit_pcsv(s, mine);
    assert(join_pcsv_shape == 1 && !join_pcsv_written);
    assert(join_rx.solver_unknown == ++two_maps.unknown && b[0x10] != a[0x10]);
    b[0x10] ^= 1;
    c.pcsv[0].pointers = 1;
    assert(!join_solver_shape(c.pcsv, 1)); /* a list beside the flag */
    free(c.pcsv);
}
static void tpcsv_two_maps(join_tables *s, const join_tables *mine) {
    const unsigned was = x4_build;
    const LONG unmapped = x4_unmapped, unmapped_back = x4_unmapped_back;
    const uint32_t first = x4_unmapped_first, first_back = x4_unmapped_back_first;
    char status[8192], want[48];
    memset(&two_maps, 0, sizeof(two_maps));
    join_rx.solver_unknown = 0;
    join_cap.solver_unknown = 0;
    s->npcsv = 1;
    for (unsigned from = 0; from < X4_BUILDS; from++) {
        for (unsigned to = 0; to < X4_BUILDS; to++) {
            join_tables c;
            two_maps_send(&c, from);
            s->pcsv = c.pcsv;
            two_maps_take(s, mine, to);
            two_maps_foreign(s, mine, to);
            two_maps_hole(s, mine, to);
            free(c.pcsv);
        }
        two_maps_place(s, mine, from);
    }
    /* the maps differ, and both refusals were seen */
    assert(X4_BUILDS == 1 || (two_maps.moved && two_maps.unknown >= X4_BUILDS));
    snprintf(want, sizeof(want), " solver_unknown=%u/%u ", join_cap.solver_unknown, two_maps.unknown);
    assert(join_status(status, sizeof(status)) && strstr(status, want));
    x4_build = was;
    x4_unmapped = unmapped;
    x4_unmapped_back = unmapped_back;
    x4_unmapped_first = first;
    x4_unmapped_back_first = first_back;
    join_rx.solver_unknown = 0;
    join_cap.solver_unknown = 0;
    printf("join PCSV: a solver goes from one X4 to another by 9.00 numbers (%u places moved), "
           "a place unknown to a map is refused (%u) PASS\n",
           two_maps.moved, two_maps.unknown);
}
