/* A sector's text on any thread, by X4's own functions, and what has to be done for all sectors before: they
 * are looked up, and the ships that wait to pass through their zones are dealt with. X4's writer hands the
 * text straight to a cutter (text_cut.h) here, without the two jobs X4 puts behind the one of a save.
 * Only while nothing in the world moves: the saver's thread is inside X4's Save. */
#pragma once

/* ---- X4's functions and records (9.00) ---- */

#define SVL_X4_CHILD 0x8e6570u        /* (universe, object, writer): 1, one object with all below it */
#define SVL_X4_CHILDREN 0x314fa0u     /* (container, iterator out) */
#define SVL_X4_PASSING 0x8bd190u      /* (a zone's traffic network): the ships that wait in it */
#define SVL_X4_XML_BUFFER 0x1303da0u  /* libxml2: an output buffer (encoder) */
#define SVL_X4_XML_WRITER 0x12e1fd0u  /* libxml2: a text writer over an output buffer */
#define SVL_X4_XML_FLUSH 0x13054d0u   /* libxml2: flush of an output buffer */
#define SVL_X4_HANDLER 0x1240f60u     /* an element writer's constructor (memory, text writer, 0, 0) */
#define SVL_X4_HANDLER_END 0x1241d40u /* (element writer) */
#define SVL_X4_HANDLER_KIND 0xa51192u /* lea r14: the class of a save's element writer */
enum {
    SVL_OBJECT_CHILDREN = 0xa8, /* two containers; X4's save goes through this one first */
    SVL_OBJECT_CHILDREN_MORE = 0xa0,
    SVL_ZONE_TRAFFIC = 0x4f0,
    SVL_TRAFFIC_LOCK = 0x8, /* behind the count of its readers */
    SVL_TRAFFIC_FREE = 0x30,
    SVL_TRAFFIC_ONE = 0x40, /* a network, and a list of more */
    SVL_TRAFFIC_MORE = 0x48,
    SVL_TRAFFIC_ROOM = 0x368, /* 100: the list stands in the record itself */
    SVL_TRAFFIC_COUNT = 0x370,
    SVL_PASSING_END = 0x270, /* a network's: the end of the list of ships that wait; it moves when one goes */
    SVL_WRITER_HANDLER = 0x78,
    SVL_TLS_CLOCK = 0x300, /* X4's words of a thread: the clock, the view, the random number */
    SVL_TLS_VIEW = 0x314,
    SVL_TLS_RANDOM = 0x318,
};

typedef unsigned char (*svl_child_fn)(void *universe, void *object, void *writer);

static void *svl_pointer(const unsigned char *at) {
    void *p;
    memcpy(&p, at, 8);
    return p;
}

/* ---- An X4 writer over a cutter ---- */

typedef struct {
    __attribute__((aligned(16))) unsigned char handler[0x100];
    __attribute__((aligned(16))) unsigned char writer[0x90];
    unsigned char **text; /* libxml2's writer: its first word is the output buffer */
    svl_cutter *out;      /* of the sector at hand; NULL: the text belongs to none */
    int open;             /* 1 open, -1 no memory */
} svl_writer;

/* libxml2 hands over finished text. */
static int svl_writer_put(void *context, const char *text, int length) {
    svl_cutter *const out = ((svl_writer *)context)->out;
    if (out) {
        svl_cut_feed(out, (const unsigned char *)text, (size_t)length);
    }
    return out && out->failed ? -1 : length;
}
static int svl_writer_shut(void *context) {
    (void)context;
    return 0;
}
static void svl_writer_flush(svl_writer *w) {
    ((int (*)(void *))(X4P(SVL_X4_XML_FLUSH)))(*w->text);
}
/* As X4's save makes one (0xa51170). */
static int svl_writer_open(svl_writer *w) {
    static const uint64_t room = 15; /* an empty std::string's */
    unsigned char *const handler = w->handler, *const kind = (unsigned char *)(X4P(SVL_X4_HANDLER_KIND));
    void **const out = ((void **(*)(void *))(X4P(SVL_X4_XML_BUFFER)))(NULL);
    w->open = -1;
    if (!out) {
        return 0;
    }
    out[0] = w;
    out[1] = (void *)svl_writer_put;
    out[2] = (void *)svl_writer_shut;
    w->text = ((unsigned char **(*)(void *))(X4P(SVL_X4_XML_WRITER)))(out);
    if (!w->text) {
        return 0;
    }
    memset((unsigned char *)w->text + 0x1c, 0, 8);
    ((void *(*)(void *, void *, char, unsigned char))(X4P(SVL_X4_HANDLER)))(handler, w->text, 0, 0);
    int32_t distance;
    memcpy(&distance, kind + 3, 4);
    unsigned char *const table = kind + 7 + distance;
    memcpy(handler, &table, 8);
    memcpy(w->writer + 0x20, &room, 8);
    memcpy(w->writer + 0x40, &room, 8);
    memcpy(w->writer + 0x68, &room, 8);
    w->writer[0x48] = 3;
    memcpy(w->writer + SVL_WRITER_HANDLER, &handler, 8);
    svl_writer_flush(w); /* the document's first line belongs to no sector */
    w->open = 1;
    return 1;
}
static void svl_writer_close(svl_writer *w) {
    if (w->open == 1) {
        ((char (*)(void *))(X4P(SVL_X4_HANDLER_END)))(w->handler);
        CloseHandle(svl_pointer(w->handler + 0xe8));
        CloseHandle(svl_pointer(w->handler + 0xd8));
        DeleteCriticalSection((LPCRITICAL_SECTION)(void *)(w->handler + 0x40));
    }
    w->open = 0;
}
static int svl_writer_sector(svl_writer *w, void *universe, void *sector, svl_cutter *out) {
    w->out = out;
    const int ok = ((svl_child_fn)(X4P(SVL_X4_CHILD)))(universe, sector, w->writer) != 0;
    svl_writer_flush(w);
    w->out = NULL;
    return ok;
}

/* ---- The sectors and their zones ---- */

typedef void (*svl_child)(void *context, unsigned char *child);
static void svl_children(const unsigned char *object, svl_child each, void *context) {
    static const unsigned places[2] = {SVL_OBJECT_CHILDREN, SVL_OBJECT_CHILDREN_MORE};
    for (unsigned p = 0; p < 2; p++) {
        void *const container = svl_pointer(object + places[p]);
        struct {
            uintptr_t *block, *last;
            uint64_t index, spare[4];
        } it = {NULL, NULL, 0, {0}};
        if (container) {
            ((void *(*)(void *, void *))(X4P(SVL_X4_CHILDREN)))(container, &it);
        }
        uint64_t index = (uint32_t)it.index;
        for (uintptr_t *block = it.block; block; block = block < it.last ? block + 4 : NULL) {
            for (; index < (block[1] - block[0]) / 8u; index++) {
                unsigned char *const child = ((unsigned char **)block[0])[index];
                if (child) {
                    each(context, child);
                }
            }
            index = 0;
        }
    }
}
static int svl_is(unsigned char *object, int kind) {
    const x4_bool is = x4_component_is_class((x4_component){(uintptr_t)object}, kind);
    return is.ok && is.value;
}
typedef struct {
    unsigned char *object[SVL_SECTORS];
    unsigned count;
    int more; /* than there is room for */
} svl_sectors;
static void svl_sector_found(void *context, unsigned char *child) {
    svl_sectors *const s = context;
    if (svl_is(child, X4_CLASS_SECTOR)) {
        s->more |= s->count == SVL_SECTORS;
        if (!s->more) {
            s->object[s->count++] = child;
        }
    }
}
static void svl_cluster_found(void *context, unsigned char *child) {
    if (svl_is(child, X4_CLASS_SECTOR)) {
        svl_sector_found(context, child);
    } else {
        svl_children(child, svl_sector_found, context);
    }
}
/* Every sector of the galaxy; none when they are more than a mark can name. */
static void svl_sectors_find(svl_sectors *s, const unsigned char *galaxy) {
    s->count = 0;
    s->more = 0;
    svl_children(galaxy, svl_cluster_found, s);
    if (s->more) {
        s->count = 0;
    }
}

/* X4's save of a zone first deals with the ships that wait to pass through it; that is the main thread's
 * work. Done for all zones beforehand, the helpers find nothing left to do. */
static void svl_zone_passing(unsigned char *traffic) {
    volatile LONG *const readers = (volatile LONG *)(void *)traffic;
    CRITICAL_SECTION *const lock = (CRITICAL_SECTION *)(void *)(traffic + SVL_TRAFFIC_LOCK);
    void (*const pass)(void *) = (void (*)(void *))(X4P(SVL_X4_PASSING));
    uint64_t room, count;
    EnterCriticalSection(lock); /* X4's own way in: nobody writes the list while a reader is counted */
    InterlockedIncrement(readers);
    LeaveCriticalSection(lock);
    if (svl_pointer(traffic + SVL_TRAFFIC_ONE)) {
        pass(svl_pointer(traffic + SVL_TRAFFIC_ONE));
    }
    memcpy(&room, traffic + SVL_TRAFFIC_ROOM, 8);
    memcpy(&count, traffic + SVL_TRAFFIC_COUNT, 8);
    const unsigned char *const list = traffic + SVL_TRAFFIC_MORE;
    void *const *const more = room == 100 ? (void *const *)(const void *)list : svl_pointer(list);
    for (uint64_t i = 0; i < count; i++) {
        pass(more[i]);
    }
    if (!InterlockedDecrement(readers)) {
        SetEvent(svl_pointer(traffic + SVL_TRAFFIC_FREE));
    }
}
static void svl_zone_found(void *context, unsigned char *child) {
    (void)context;
    if (svl_is(child, X4_CLASS_ZONE) && svl_pointer(child + SVL_ZONE_TRAFFIC)) {
        svl_zone_passing(svl_pointer(child + SVL_ZONE_TRAFFIC));
    }
}
