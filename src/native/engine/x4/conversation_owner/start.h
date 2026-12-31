/* The Execute slot of the MD start_conversation action and its manager's pending request vector. */
#define CVO_START_VTABLE 0x2c0dd78u
#define CVO_START_SLOT 3u
#define CVO_START_FN 0xbc6fc0u
#define CVO_START_QUEUE 0x1c0u
typedef uint64_t (*cvo_execute_fn)(void *, void *, void *);

static unsigned char *cvo_manager_native(void) {
    unsigned char *manager = NULL;
    return read_local(X4B(image, UIMIS_CONVERSATION_MANAGER), &manager, sizeof(manager)) ? manager : NULL;
}
static uintptr_t cvo_queue_end(const unsigned char *manager) {
    uintptr_t end = 0;
    if (manager) {
        memcpy(&end, manager + CVO_START_QUEUE + sizeof(end), sizeof(end));
    }
    return end;
}
/* A waiting talk in that vector, and the words in it that name the called person. */
#define CVO_WAIT_STRIDE 0x50u
#define CVO_WAIT_PERSON 0x28u
enum { CVO_WAIT_LINE = 64 };
typedef struct {
    uint64_t word[3];
} cvo_person;
typedef struct {
    unsigned count;
    cvo_person person[CVO_WAIT_LINE];
} cvo_line;
/* Who waits now, the next one first. 0: no manager, or a line we do not believe. */
static int cvo_line_read(const unsigned char *manager, cvo_line *line) {
    uintptr_t span[2];
    line->count = 0;
    if (!manager) {
        return 0;
    }
    memcpy(span, manager + CVO_START_QUEUE, sizeof(span));
    if (span[1] < span[0] || (span[1] - span[0]) % CVO_WAIT_STRIDE ||
        span[1] - span[0] > CVO_WAIT_LINE * CVO_WAIT_STRIDE) {
        return 0;
    }
    for (uintptr_t at = span[0]; at < span[1]; at += CVO_WAIT_STRIDE) {
        memcpy(&line->person[line->count++], (const void *)(at + CVO_WAIT_PERSON), sizeof(cvo_person));
    }
    return 1;
}
static void **cvo_start_slot(const unsigned char *at) {
    return (void **)(X4B(at, CVO_START_VTABLE) + sizeof(void *) * CVO_START_SLOT);
}
static int cvo_start_pins(const unsigned char *at, uintptr_t base) {
    uintptr_t fn;
    memcpy(&fn, cvo_start_slot(at), sizeof(fn));
    return fn == X4B(base, CVO_START_FN);
}
