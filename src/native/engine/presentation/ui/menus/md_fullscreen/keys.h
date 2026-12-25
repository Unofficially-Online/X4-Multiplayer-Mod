/* MD full screen, part: the scene's keys, through the stock record.
 * A key runs X4's handler on every client at the record's tick. A stop never takes another slot's
 * scene, and another slot's key raises no UI event on this client. */

/* ---- The scene's keys, through the stock record (players/input/pilot_stock.h) ---- */

/* One of the handler's ids while the module runs: the same answer on every client, the record's verdict. */
static int mfs_key_replayed(unsigned kind, int id) {
    if (!mfs_armed || kind != PSTK_ACTION) {
        return 0;
    }
    for (unsigned i = 0; i < sizeof(mfs_key_ids) / sizeof(*mfs_key_ids); i++) {
        if (mfs_key_ids[i] == id) {
            return 1;
        }
    }
    return 0;
}
/* 0x163 (lock target) and 0x169 (switch channel) are registered permanently at boot on GameClient::OnInputAction
 * (0x122c070) rather than by MFS_ENTER on MFS_KEY (0x10f2180), and both signal player.entity in the simulation. */
static int mfs_key_is_client(int id) {
    return id == MFS_KEY_LOCK_TARGET || id == MFS_KEY_SWITCH_CHANNEL;
}
/* 1 when this client presents a full-screen cutscene: MFS_ENTER unconditionally registers MFS_KEY under
 * MFS_KEY_LETTERBOX (0x164) and MFS_LEAVE removes it. */
static int mfs_key_presented(unsigned char *map) {
    if (!map || !mfs_fn.key) {
        return 0;
    }
    pnat_node *upper = NULL, *n = pnat_first((pnat_node *)map, MFS_KEY_LETTERBOX, &upper);
    while (n && n != upper) {
        if (n->handler == (void *)mfs_fn.key) {
            return 1;
        }
        n = pnat_next(n);
    }
    return 0;
}
/* This client's dispatch of the id (map: the actions' multimap): the other handlers run here, as a
 * presentation id's. X4's handler is the record's when this client presents the scene (for MFS_KEY ids,
 * MFS_KEY is registered under the id; for client-handler ids 0x163 and 0x169, GameClient::OnInputAction is
 * registered permanently and MFS_KEY under 0x164 shows presentation). 1: handled. */
static int mfs_key_local(unsigned char *map, int id, int scripted) {
    pnat_node *upper = NULL, *n = map ? pnat_first((pnat_node *)map, id, &upper) : NULL;
    const int is_client = mfs_key_is_client(id);
    int ours = 0, client_seen = 0;
    if (!scripted && !pstk_takes(PSTK_ACTION)) {
        InterlockedIncrement64(&mfs_key_unfocused);
        return 1;
    } /* the focus rule: an action engages */
    pstk_local_note(PSTK_ACTION, id, scripted);
    if (pres_slot && pilot_slots[pres_slot - 1].dead && !pres_has_seat()) {
        InterlockedIncrement64(&mfs_key_dropped);
        return 1;
    }
    const int presented = pres_local_enter();
    InterlockedIncrement(&uirep_dispatch_depth);
    while (n && n != upper) {
        pnat_node *next = pnat_next(n);
        if (is_client ? (mfs_fn.client_key && n->handler == (void *)mfs_fn.client_key)
                      : (mfs_fn.key && n->handler == (void *)mfs_fn.key)) {
            if (is_client) {
                client_seen = 1;
            } else {
                ours = 1;
            }
        } else {
            pstk_call(n->handler, PSTK_ACTION, id, 0);
        }
        n = next;
    }
    InterlockedDecrement(&uirep_dispatch_depth);
    pres_local_leave(presented);
    if (is_client && client_seen) {
        ours = mfs_key_presented(map);
    }
    if (!ours) {
        InterlockedIncrement64(&mfs_key_unpresented);
        return 1;
    } /* no scene of this client's takes it */
    if (!pstk_capturing) {
        InterlockedIncrement64(&mfs_key_dropped);
        return 1;
    }
    if (pstk_record_event(PSTK_ACTION, (unsigned)id, 0)) {
        InterlockedIncrement64(&mfs_key_recorded);
    }
    return 1;
}
/* The record's id, applied on every client in its slot's replay; pstk_scope_slot is 0 in the canonical one,
 * slot 1's. */
static void mfs_key_apply(int id) {
    const unsigned slot = pstk_scope_slot ? pstk_scope_slot : 1u;
    unsigned char *masked[MFS_MAX], *const manager = mfs_manager();
    unsigned n = 0;
    mfs_key_fn const fn = mfs_key_is_client(id) ? mfs_fn.client_key : mfs_fn.key;
    if (!fn) {
        return;
    }
    /* A stop takes the first abortable scene: not another slot's. A live stream's shot (X4's cinematic mode) is never
     * masked: a client that joined during the stream does not know who started it, and what a stop ends is every
     * client's alike. */
    if (id == MFS_KEY_STOP || id == MFS_KEY_MAP) {
        for (unsigned i = 0; i < MFS_MAX; i++) {
            unsigned char *const c = mfs[i].cutscene;
            unsigned char abortable = 0, cinematic = 0;
            if (!mfs[i].used || !mfs[i].owner || mfs[i].owner == slot ||
                !mfs_listed(manager, MFS_LIST, c, mfs[i].id) ||
                !read_local(c + MFS_CINEMATIC, &cinematic, 1) || cinematic ||
                !read_local(c + MFS_ABORTABLE, &abortable, 1) || !abortable) {
                continue;
            }
            c[MFS_ABORTABLE] = 0;
            masked[n++] = c;
        }
    }
    const int foreign = slot != stats.slot;
    mfs_key_foreign_now = foreign;
    fn(id);
    mfs_key_foreign_now = 0;
    for (unsigned i = 0; i < n; i++) {
        masked[i][MFS_ABORTABLE] = 1;
    }
    InterlockedIncrement64(&mfs_key_applied);
    if (foreign) {
        InterlockedIncrement64(&mfs_key_foreign);
    }
    if (n) {
        InterlockedExchangeAdd64(&mfs_key_masked, (LONG64)n);
    }
}
/* deactivate_cinematic_camera's call of the UI's event, through its stub: not raised here for another slot's
 * key. */
__attribute__((noinline)) static void mfs_raise(void *sink, void *name) {
    if (mfs_key_foreign_now && GetCurrentThreadId() == ui_thread) {
        InterlockedIncrement64(&mfs_key_raises);
        return;
    }
    mfs_fn.raise(sink, name);
}
