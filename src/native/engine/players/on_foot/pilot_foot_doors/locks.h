/* Collect the canonical player's per-connection locks before updating a guest. */
typedef struct {
    unsigned char *component, *connection, locked;
} pflock_record;
static struct {
    pflock_record records[PFLOCK_TABLE];
    unsigned count;
} pflock_cache;
#define pflock_table pflock_cache.records
#define pflock_table_count pflock_cache.count

/* The caller guards each native access against a fault. */
static unsigned char *pflock_ptr(unsigned char *base, size_t offset) {
    return *(unsigned char *const volatile *)(base + offset);
}
static volatile unsigned char *pflock_bit(unsigned char *record) {
    return record + PFLOCK_LOCKED;
}
typedef void (*pflock_record_fn)(long long *context, unsigned char *component, unsigned char *record);
static int pflock_walk(unsigned char *player, pflock_record_fn f, long long *context) {
    unsigned char *const head = pflock_ptr(player, PFLOCK_MEMORY);
    unsigned nodes = 0, records = 0;
    if (!head) {
        return 0;
    }
    for (unsigned char *node = pflock_ptr(head, 0); node && node != head; node = pflock_ptr(node, 0)) {
        if (++nodes > PFLOCK_NODES) {
            return -1;
        }
        unsigned char *const key = pflock_ptr(node, 16), *const vector = pflock_ptr(node, 32);
        if (!key || !vector) {
            continue;
        }
        unsigned char *const end = pflock_ptr(vector, 8);
        for (unsigned char *e = pflock_ptr(vector, 0); e && e < end; e += PFLOCK_ENTRY_BYTES) {
            unsigned char *const component = pflock_ptr(e, 0), *const last = pflock_ptr(e, 16);
            if (!component) {
                continue;
            }
            for (unsigned char *r = pflock_ptr(e, 8); r && r < last; r += PFLOCK_RECORD_BYTES) {
                if (++records > PFLOCK_RECORDS) {
                    return -1;
                }
                f(context, component, r);
            }
        }
    }
    return (int)records;
}
static void pflock_keep(long long *context, unsigned char *component, unsigned char *record) {
    (void)context;
    if (pflock_table_count >= PFLOCK_TABLE) {
        return;
    }
    pflock_record *const kept = &pflock_table[pflock_table_count++];
    kept->component = component;
    kept->connection = pflock_ptr(record, 0);
    kept->locked = *pflock_bit(record);
}
static void pflock_follow(long long *context, unsigned char *component, unsigned char *record) {
    long long *const changed = context;
    unsigned char *const connection = pflock_ptr(record, 0);
    const unsigned char mine = *pflock_bit(record);
    if (!connection) {
        return;
    }
    for (unsigned i = 0; i < pflock_table_count; i++) {
        if (pflock_table[i].component != component || pflock_table[i].connection != connection) {
            continue;
        }
        if (pflock_table[i].locked != mine) {
            *pflock_bit(record) = pflock_table[i].locked;
            ++*changed;
        }
        return;
    }
}
/* A slot's player's records: 'locked' as X4's own player's record of the same component and
 * connection. */
static long long pflock_mirror(unsigned char *player, unsigned char *truth) {
    long long changed = 0;
    int fault = 0;
    AcquireSRWLockExclusive(&pflock_lock);
    pflock_table_count = 0;
    __try {
        if (pflock_walk(truth, pflock_keep, NULL) > 0) {
            (void)pflock_walk(player, pflock_follow, &changed);
        }
    } __except (GetExceptionCode() == EXCEPTION_ACCESS_VIOLATION ? EXCEPTION_EXECUTE_HANDLER
                                                                 : EXCEPTION_CONTINUE_SEARCH) {
        fault = 1;
    }
    ReleaseSRWLockExclusive(&pflock_lock);
    if (fault) {
        InterlockedIncrement64(
                &pflock_faults);   /* a memory changed under the walk: as X4 has it, next update again */
    }
    return changed;
}
/* X4LS_DOOR_TRACE's record walk of player k's own trigger memory (c_kept_why.h pfentry_sample, under its
 * fault guard): the records walked, -1 cut. */
typedef struct {
    unsigned k;
    unsigned char *player;
    void *room;
    double now;
} pfentry_context;
static void pfentry_visit_record(long long *context, unsigned char *component, unsigned char *record) {
    const pfentry_context *c = (const pfentry_context *)(void *)context;
    pfentry_record(c->k, c->player, c->room, c->now, component, record);
}
static int pfentry_walk(unsigned k, unsigned char *player, void *room, double now) {
    pfentry_context c = {k, player, room, now};
    return pflock_walk(player, pfentry_visit_record, (long long *)(void *)&c);
}
/* presentation/ui/menus/ui_compslot/groups_settle.h (included later in core/gate.c): settle guest
 * interactables after lock mirroring and before the doors pass. */
static inline unsigned uics_memory_rest(unsigned char *player);

/* The call in U::Player's update (header): X4's refresh, then a slot 2..N player's locks as
 * X4's own player's, then guest interactable rest/reconciliation before the doors pass. */
static void pflock_refresh(void *player) {
    pflock_native(player);
    unsigned char *const truth = pflock_installed ? pflock_truth_of() : NULL;
    if (!truth || !player) {
        return;
    }
    if ((unsigned char *)player == truth) {
        if (pfentry_on && pfoot_state == PFOOT_WALKING) {
            pfentry_sample(1, player); /* X4LS_DOOR_TRACE (c_kept_why.h) */
        }
        return;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (pslots[k].player == (unsigned char *)player) {
            InterlockedIncrement64(&pflock_updates);
            const long long changed = pflock_mirror(player, truth);
            if (changed) {
                InterlockedExchangeAdd64(&pflock_changed, changed);
            }
            (void)uics_memory_rest(player);
            if (pfentry_on && pfdoor_walker_of(k) == (unsigned char *)player) {
                pfentry_sample(k, player);
            }
            return;
        }
    }
}
