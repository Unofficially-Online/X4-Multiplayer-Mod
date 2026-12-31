/* gate.body_parts_rows (determinism/physics/body_parts.h), on owned memory: a static body has no row, a ship's
 * shape is read through the one that sets its mass, the rows come in the same order whatever the body table's,
 * and a centre of mass or one part's place that is another changes that body's row and no other's. */
typedef struct {
    unsigned char owner[0x420], record[0x80], body[0x80], outer[0x40], shape[0x80], parts[3 * 0x28];
    unsigned char properties[0x80];
} test_bpart_ship;

static void test_bpart_ship_make(test_bpart_ship *s, uint64_t runtime, unsigned char motion, float centre) {
    unsigned char *p;
    const uint64_t count = 3;
    memset(s, 0, sizeof(*s));
    memcpy(s->owner + 8, &runtime, 8);
    p = s->record;
    memcpy(s->owner + 0x260, &p, 8);
    memcpy(s->body + 0x50, &p, 8);
    p = s->owner;
    memcpy(s->record, &p, 8);
    p = s->outer;
    memcpy(s->body + 0x40, &p, 8);
    p = s->properties;
    memcpy(s->body + 0x48, &p, 8);
    s->body[0x78] = motion;
    s->outer[0x18] = 2;
    s->outer[0x19] = 0x11;
    p = s->shape;
    memcpy(s->outer + 0x20, &p, 8);
    s->shape[0x18] = 1;
    s->shape[0x19] = 8;
    memcpy(s->shape + 0x28, &centre, 4);
    memcpy(s->shape + 0x50, &count, 8);
    p = s->parts;
    memcpy(s->shape + 0x60, &p, 8);
    for (unsigned i = 0; i < 3; i++) {
        const float at = (float)i;
        memcpy(s->parts + i * 0x28 + 8, &at, 4);
    }
}
static const char *test_bpart_line(const char *text, uint64_t runtime, char *out, size_t capacity) {
    char id[24];
    snprintf(id, sizeof(id), " id=%llx/", (unsigned long long)runtime);
    const char *at = strstr(text, id);
    assert(at);
    while (at > text && at[-1] != '\n') {
        at--;
    }
    const size_t n = strcspn(at, "\n");
    assert(n < capacity);
    memcpy(out, at, n);
    out[n] = 0;
    return out;
}
static void test_body_parts(void) {
    static test_bpart_ship one, two, still;
    static unsigned char scene[0x48], system_[0x1c0], iface[0x10], manager[0x18];
    static unsigned char *bodies[5];
    static char first[16384], again[16384], a[BPART_ROW], b[BPART_ROW];
    unsigned char *p, *scenes[1] = {scene};
    const uint64_t count = 5;
    test_bpart_ship_make(&one, 0x51, 2, 1.0f);
    test_bpart_ship_make(&two, 0x92, 1, -0.5f);
    test_bpart_ship_make(&still, 0x33, 0, 0.0f);
    p = system_;
    memcpy(scene + 0x20, &p, 8);
    p = iface;
    memcpy(system_ + 0x1b8, &p, 8);
    p = manager;
    memcpy(iface + 8, &p, 8);
    memcpy(manager, &count, 8);
    p = (unsigned char *)bodies;
    memcpy(manager + 0x10, &p, 8);
    bodies[0] = two.body;
    bodies[1] = (unsigned char *)(uintptr_t)0x11; /* a free slot */
    bodies[2] = still.body;
    bodies[4] = one.body;
    size_t n = bpart_text(scenes, "A", 1, first, sizeof(first));
    assert(n && n < sizeof(first));
    first[n] = 0;
    assert(strstr(first, "BODY_PARTS_END scenes=1 moving=2 written=2\n") && !strstr(first, " id=33/"));
    test_bpart_line(first, 0x51, a, sizeof(a));
    assert(strstr(a, " rec=0 scene=A m=2 ") &&
           strstr(a, " shape=1/8 com=00000000000000003f800000 parts=3 sum="));
    assert(strstr(a, ",3f8000000000000000000000000000000000000000000000,"));
    assert(strstr(first, " id=51/") < strstr(first, " id=92/"));
    /* another place in the table: the same text */
    bodies[0] = one.body;
    bodies[4] = NULL;
    bodies[3] = two.body;
    n = bpart_text(scenes, "A", 1, again, sizeof(again));
    again[n] = 0;
    assert(!strcmp(first, again));
    /* the centre of mass 1.6 cm further: this body's row alone */
    const float further = 1.016f;
    memcpy(one.shape + 0x28, &further, 4);
    n = bpart_text(scenes, "A", 1, again, sizeof(again));
    again[n] = 0;
    assert(strcmp(a, test_bpart_line(again, 0x51, b, sizeof(b))));
    test_bpart_line(first, 0x92, a, sizeof(a));
    assert(!strcmp(a, test_bpart_line(again, 0x92, b, sizeof(b))));
    /* one part's place: the sum shows it */
    memcpy(two.parts + 2 * 0x28 + 8, &further, 4);
    n = bpart_text(scenes, "A", 1, again, sizeof(again));
    again[n] = 0;
    const char *sum_a = strstr(a, " sum="),
               *sum_b = strstr(test_bpart_line(again, 0x92, b, sizeof(b)), " sum=");
    assert(sum_a && sum_b && strncmp(sum_a, sum_b, 21));
    /* a shape that is one piece has no parts; no shape says so */
    two.shape[0x18] = 0;
    two.shape[0x19] = 6;
    memset(one.body + 0x40, 0, 8);
    n = bpart_text(scenes, "A", 1, again, sizeof(again));
    again[n] = 0;
    assert(strstr(test_bpart_line(again, 0x92, b, sizeof(b)), " shape=0/6"));
    assert(strstr(test_bpart_line(again, 0x51, b, sizeof(b)), " shape=none"));
    printf("body parts: the moving bodies' shapes in the order of their keys, a centre of mass or part apart in its own row PASS\n");
}
