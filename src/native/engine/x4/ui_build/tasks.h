/* CancelConstruction names a task by its place in the container, across clients with different IDs. */
#define UIBUILD_TASKS 0xa68u
#define UIBUILD_TASK_LISTS 2u
#define UIBUILD_TASK_MAX 4096u
#define UIBUILD_TASK_STRIDE 0x18u
/* The list byte of a record that carries the task's mark (old records: the place alone). */
#define UIBUILD_TASK_MARKED 0x80u

/* A task's ID is this PC's own (a joiner's X4 numbered the queue at its load, the host's long before), so
 * a record also carries the task's MARK: its ship macro and its ordering faction, equal on every PC of a
 * game in sync. X4's GetBuildTaskInfo answers them (its FFI result, 0x40 bytes). */
typedef struct {
    uint64_t id, container, component;
    const char *macro, *faction;
    uint64_t builder;
    int64_t price;
    unsigned char missing;
    uint32_t position;
} uibuild_task_info_t;
typedef uibuild_task_info_t (*uibuild_task_info_fn)(uint64_t id);
static uibuild_task_info_fn uibuild_task_info; /* the tests' own; else X4's export */

static void uibuild_task_hash(uint32_t *h, const char *s) {
    for (unsigned n = 0; s && n < 256 && s[n]; n++) {
        *h = (*h ^ (unsigned char)s[n]) * 16777619u;
    }
    *h = (*h ^ 0xffu) * 16777619u;
}

/* The company a menu names, by the ID the step reads. In the menus of a factions slot 2+ (own: its faction's ID) two
 * companies have changed names: its own is "player", and player 1's bears the ID of its own. */
static const char *uibuild_task_company(const char *shown, const char *own) {
    if (!shown || !own) {
        return shown;
    }
    return !strcmp(shown, "player") ? own : !strcmp(shown, own) ? "player" : shown;
}

/* 0: no mark (no such task here, or no GetBuildTaskInfo). player_as: at the capture of a factions slot 2+ its own
 * faction's ID, else NULL (the step reads the names as they are). */
static uint32_t uibuild_task_mark(uint64_t id, const char *player_as) {
    static uibuild_task_info_fn x4;
    uibuild_task_info_fn f = uibuild_task_info;
    if (!f) {
        if (!x4) {
            x4 = (uibuild_task_info_fn)(void *)GetProcAddress(GetModuleHandleW(NULL), "GetBuildTaskInfo");
        }
        f = x4;
    }
    if (!f || !id) {
        return 0;
    }
    const uibuild_task_info_t t = f(id);
    if (t.id != id) {
        return 0;
    }
    uint32_t h = 2166136261u;
    uibuild_task_hash(&h, t.macro);
    uibuild_task_hash(&h, uibuild_task_company(t.faction, player_as));
    return h ? h : 1u;
}

#ifndef X4MP_RUST_UI_BUILD
static int uibuild_task_list(unsigned char *container, unsigned list, uintptr_t *begin, uint32_t *count) {
    unsigned char *tasks = NULL;
    uintptr_t range[2];
    *begin = 0;
    *count = 0;
    if (!container || list >= UIBUILD_TASK_LISTS || !read_local(container + UIBUILD_TASKS, &tasks, 8)) {
        return 0;
    }
    if (!tasks) {
        return 1;
    }
    if (!read_local(tasks + list * UIBUILD_TASK_STRIDE, range, sizeof(range)) || range[1] < range[0] ||
        (range[1] - range[0]) % 8 || (range[1] - range[0]) / 8 > UIBUILD_TASK_MAX) {
        return 0;
    }
    *begin = range[0];
    *count = (uint32_t)((range[1] - range[0]) / 8);
    return 1;
}

static int uibuild_task_find(unsigned char *container, uint64_t id, unsigned *list, uint32_t *index) {
    for (unsigned l = 0; id && l < UIBUILD_TASK_LISTS; l++) {
        uintptr_t begin;
        uint32_t count;
        if (!uibuild_task_list(container, l, &begin, &count)) {
            return 0;
        }
        for (uint32_t i = 0; i < count; i++) {
            uint64_t value;
            if (read_local((const void *)(begin + 8u * i), &value, 8) && value == id) {
                *list = l;
                *index = i;
                return 1;
            }
        }
    }
    return 0;
}

static uint64_t uibuild_task_at(unsigned char *container, unsigned list, uint32_t index) {
    uintptr_t begin;
    uint32_t count;
    uint64_t value;
    return uibuild_task_list(container, list, &begin, &count) && index < count &&
                           read_local((const void *)(begin + 8u * index), &value, 8)
                   ? value
                   : 0;
}

/* The task a marked record names, from what every PC in sync has alike: the one at its place if it bears
 * the mark, else the nearest one with the mark in the same list (the lower place on a tie); a queued task
 * may have started: then the running list's first with the mark. 0: gone (never a task with another mark:
 * another company's order). */
static uint64_t uibuild_task_pick(unsigned char *container, unsigned list, uint32_t index, uint32_t mark) {
    for (unsigned l = list; mark && l < UIBUILD_TASK_LISTS; l++) {
        uintptr_t begin;
        uint32_t count;
        if (!uibuild_task_list(container, l, &begin, &count)) {
            return 0;
        }
        uint64_t best = 0;
        uint32_t best_d = UINT32_MAX;
        for (uint32_t i = 0; i < count; i++) {
            uint64_t value;
            const uint32_t d = l != list ? i : i > index ? i - index : index - i;
            if (d < best_d && read_local((const void *)(begin + 8u * i), &value, 8) && value &&
                uibuild_task_mark(value, NULL) == mark) {
                best = value;
                best_d = d;
            }
        }
        if (best) {
            return best;
        }
    }
    return 0;
}
#endif
