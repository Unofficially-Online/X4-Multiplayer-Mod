/* The number a ship has in the line of its way into a dock, or out of it (after dock_path.h).
 * X4 gives each ship on one way of a dock a number, the first free one from the one the time makes; where
 * the ship has to be comes from it. The station's part keeps the numbers taken, a set for each way, and the
 * end of the ship's behaviour gives its number back (READING). Both go by X4's own functions here. The end
 * also marks the behaviour as the plain kind, which is undone; the giver is asked with a speed and a space
 * between ships that make it begin with the wanted number. Used by session/join/join_world/lines.h. */

/* In both behaviours: the station's part, by its runtime ID, which of its ways, the number; none yet: */
#define DLINE_PART 0x18u
#define DLINE_WAY 0x20u
#define DLINE_NUMBER 0x24u
#define DLINE_NONE (-1)
/* So much space that the time makes the number 0, and less than X4 takes for some. */
#define DLINE_FAR 1e30f
#define DLINE_NEAR 1e-3f

/* X4's functions, with the SHA-256 of their first 16 bytes, the same in 9.00 and 634655: the part with this
 * runtime ID; the end of a behaviour; (part, where the ship is or nothing, speed, space, way): the number it
 * gives, or none. */
typedef unsigned char *(*dline_part_fn)(const void *runtime);
typedef void (*dline_end_fn)(unsigned char *behaviour);
typedef int32_t (*dline_next_fn)(unsigned char *part, const void *from, float speed, float space,
                                 uint32_t way);
static const struct {
    uint32_t rva;
    const char *sha;
} dline_code[] = {
        {0x7afd90u, "b24ce1a48be3d7fb015e7cb87608269a40eb72f3722e339811866e609cdfda0d"},
        {0xed2b50u, "38988c497d6eac4467aa6af6ef077d7760a5bf7864b9a6d873f451a0fb8370d5"},
        {0x8111d0u, "45fba6e749d3024167f0a2dc5d71b278400defc00d6b8621fb86ddd427162d76"},
};
/* As they are in the running X4, once they are known, or as a test has them. */
static struct {
    dline_part_fn part;
    dline_end_fn end;
    dline_next_fn next;
    int (*time)(double *now);
} dline_x4;

/* The running X4 has these functions as they are known. */
static int dline_known(void) {
    for (unsigned i = 0; !dline_x4.next && i < sizeof(dline_code) / sizeof(dline_code[0]); i++) {
        if (!hash_ok(X4P(dline_code[i].rva), 16, dline_code[i].sha)) {
            return 0;
        }
    }
    if (!dline_x4.next) {
        dline_x4.part = (dline_part_fn)(void *)X4P(dline_code[0].rva);
        dline_x4.end = (dline_end_fn)(void *)X4P(dline_code[1].rva);
        dline_x4.time = pnat_time_tls;
        dline_x4.next = (dline_next_fn)(void *)X4P(dline_code[2].rva);
    }
    return 1;
}
/* What flies the agent's ship now, when that is a way into a dock (in) or out of one; else NULL. */
static unsigned char *dline_way(const unsigned char *agent, int in) {
    const unsigned char *const model = pdock_model(agent);
    unsigned char *way = NULL;
    uintptr_t kind = 0;
    return model && read_local(model + PDOCK_ACTIVE, &way, 8) && way && read_local(way, &kind, 8) &&
                           kind == (uintptr_t)X4P(pdock_classes[in != 0])
                   ? way
                   : NULL;
}
/* The number `way` has in its line. */
static int32_t dline_number(const unsigned char *way) {
    int32_t number = DLINE_NONE;
    memcpy(&number, way + DLINE_NUMBER, 4);
    return number;
}
/* `way` gives its number back, if it has one. */
static void dline_leave(unsigned char *way) {
    unsigned char kind[8];
    if (dline_number(way) != DLINE_NONE) {
        memcpy(kind, way, 8);
        dline_x4.end(way);
        memcpy(way, kind, 8);
    }
}
/* `way` takes the number it says it has, at the time `now`. 0: another ship has it here, or X4 gives none. */
static int dline_take(unsigned char *way, double now) {
    const int32_t number = dline_number(way);
    unsigned char *const part = dline_x4.part(way + DLINE_PART);
    const float space = number > 0 ? (float)(now / number) : DLINE_FAR;
    uint32_t which = 0;
    memcpy(&which, way + DLINE_WAY, 4);
    /* X4 begins with speed * time / space, to the nearest whole one */
    if (!part || number < 0 || !(space >= DLINE_NEAR) || (int32_t)(now / (double)space + 0.5) != number) {
        return 0;
    }
    const int32_t got = dline_x4.next(part, NULL, 1.0f, space, which);
    if (got != number && got != DLINE_NONE) { /* the next free one: it goes back */
        memcpy(way + DLINE_NUMBER, &got, 4);
        dline_leave(way);
        memcpy(way + DLINE_NUMBER, &number, 4);
    }
    return got == number;
}
