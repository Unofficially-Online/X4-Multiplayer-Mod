/* The preview hold (determinism/navigation/nav_local_hold.h's nlh_step): a move starts on its first Linear step, and
 * its next step uses the previous time as well. */
typedef struct {
    double start, last;
    unsigned calls;
} test_nlh_plan;
static void test_nlh_update(void *model, const void *pose, float dt, double time) {
    test_nlh_plan *plan = model;
    assert(pose == model && dt == 0.03125f);
    if (!plan->calls++) {
        plan->start = time;
    }
    plan->last = time;
}
#ifdef X4_RUST_BRIDGE
extern void x4ppar_flies_on(int on); /* navigation/path_parallel/alone.rs */
#endif
static void test_nlh_preview(void) {
    const uint32_t active = stats.active;
    const uint64_t issued = stats.issued;
    const int phase = boot_phase;
    const LONG on = nlh_on;
    const DWORD thread = ui_thread;
    const nlh_step_fn native = nlh_step_native;
    const uint64_t held = nlh_steps_held, tick = nlh_step_tick;
    const double sub = 10.00390625, step = 10.03125;
    test_nlh_plan control = {0}, preview = {0}, other = {0};
    nlh_step_native = test_nlh_update;
    nlh_steps_held = 0;
    stats.active = 1;
    stats.issued = 7;
    boot_phase = 3;
    ui_thread = GetCurrentThreadId();
    /* An unguarded preview consumes the start before the real step. */
    nlh_on = 0;
    uirep_ui_depth = 1;
    nlh_step(&control, &control, 0.03125f, sub);
    uirep_ui_depth = 0;
    nlh_step(&control, &control, 0.03125f, step);
    assert(control.start == sub && control.last == step && control.calls == 2 && !nlh_steps_held);
    nlh_on = 1;
    uirep_ui_depth = 1;
    nlh_step(&preview, &preview, 0.03125f, sub);
    uirep_ui_depth = 0;
    rf_frame_open = 1;
    nlh_step(&preview, &preview, 0.03125f, sub);
    rf_frame_open = 0;
    assert(!preview.calls && !preview.start && !preview.last && nlh_steps_held == 2 && nlh_step_tick == 7);
    nlh_step(&preview, &preview, 0.03125f, step);
    render_rng_in_slot = 1;
    nlh_step(&preview, &preview, 0.03125f, step + 0.00390625);
    assert(preview.calls == 1 && preview.start == step && preview.last == step && nlh_steps_held == 3);
    /* Simulation, another thread, loading and shutdown always pass. */
    hitn_apply_depth = 1;
    nlh_step(&other, &other, 0.03125f, step);
    hitn_apply_depth = 0;
    ++ui_thread;
    nlh_step(&other, &other, 0.03125f, step);
    --ui_thread;
    boot_phase = 2;
    nlh_step(&other, &other, 0.03125f, step);
    boot_phase = 3;
    stats.active = 0;
    nlh_step(&other, &other, 0.03125f, step);
    render_rng_in_slot = 0;
    assert(other.calls == 4 && nlh_steps_held == 3);
#ifdef X4_RUST_BRIDGE
    /* A ship that is flown on through steps it missed is no preview, though it is done in the UI's phase. */
    test_nlh_plan flown = {0};
    stats.active = 1;
    uirep_ui_depth = 1;
    x4ppar_flies_on(1);
    nlh_step(&flown, &flown, 0.03125f, step);
    x4ppar_flies_on(0);
    nlh_step(&flown, &flown, 0.03125f, step + 0.03125);
    uirep_ui_depth = 0;
    assert(flown.calls == 1 && flown.last == step && nlh_steps_held == 4);
#endif
    nlh_step_native = native;
    nlh_steps_held = held;
    nlh_step_tick = tick;
    stats.active = active;
    stats.issued = issued;
    boot_phase = phase;
    ui_thread = thread;
    nlh_on = on;
    printf("Linear preview hold leaves the start and previous time to the simulation PASS\n");
}
static void test_nav_refresh_predicate(void) {
    _Alignas(16) unsigned char nav[0x100], owner[0x10];
    memset(nav, 0, sizeof(nav));
    memset(owner, 0, sizeof(owner));
    const uint64_t id = 0x0000000000a1b2c3ull;
    memcpy(owner + 8, &id, 8);
    unsigned char *op = owner;
    memcpy(nav + NRW_OWNER, &op, 8);
    double stamp = 38.5;
    uint32_t cursor = 0;
    memcpy(nav + NRW_STAMP, &stamp, 8);
    memcpy(nav + NRW_CURSOR, &cursor, 4);
    nrw_before b;
    nrw_read_before(nav, 1, 1, 38.6, &b);
    assert(b.ok && b.refresh && b.owner == id && b.cursor == 0 && b.stamp == 38.5);
    nrw_read_before(nav, 0, 1, 38.6, &b);
    assert(b.ok && !b.refresh); /* the cursor is current */
    nrw_read_before(nav, 1, 1, 38.5, &b);
    assert(b.ok && !b.refresh); /* not past the stamp */
    {
        const double nan = __builtin_nan("");
        nrw_read_before(nav, 1, 1, nan, &b);
        assert(b.ok && !b.refresh);
    } /* unordered: jbe skips */
    nrw_read_before(nav, 1, 0, 0.0, &b);
    assert(b.ok && !b.refresh && !b.have_now); /* no TLS block yet */
    nrw_read_before(NULL, 1, 1, 38.6, &b);
    assert(!b.ok && !b.refresh);
}
static void test_nav_refresh_predicate_native_image(const char *path) {
    unsigned char *prior = image, *saved = nrw_page;
    image = test_pmath_map(path);
    nrw_page = NULL;
    assert(nrw_pins() && nrw_state() == 0 && !memcmp(X4P(NRW_ENTRY), nrw_original, 5));
    X4P(NRW_ENTRY + 0x80)[0] ^= 1;
    assert(!nrw_pins());
    X4P(NRW_ENTRY + 0x80)[0] ^= 1;
    /* the facts the hook's prediction mirrors: the stamp and cursor compares, the stores, the selector's address */
    assert(!memcmp(X4P(0xea2a5b), "\x66\x0f\x2f\x87\xc0\x00\x00\x00\x0f\x86",
                   10)); /* comisd xmm0,[rdi+0xc0]; jbe */
    {
        int32_t d;
        memcpy(&d, X4P(0xea2a6b), 4);
        assert(X4REL(0xea2a6fu, d) == NRW_SELECTOR && !memcmp(X4P(0xea2a69), "\x8b\x05", 2));
    }
    assert(!memcmp(X4P(0xea2a6f), "\x3b\x87\xc8\x00\x00\x00\x0f\x84", 8)); /* cmp eax,[rdi+0xc8]; je */
    assert(!memcmp(X4P(0xea2aa6), "\xf2\x0f\x11\x87\xc0\x00\x00\x00", 8) &&
           !memcmp(X4P(0xea2ab3), "\x89\x87\xc8\x00\x00\x00", 6));
    const uint32_t sa = stats.active;
    const uint64_t si = stats.issued;
    const DWORD su = ui_thread;
    const int sb = boot_mode;
    stats.active = 1;
    stats.issued = 0;
    ui_thread = GetCurrentThreadId();
    boot_mode = 0;
    stats.issued = 3;
    assert(!nlh_arm() && !strcmp(nlh_stage, "state") && !nrw_installed);
    stats.issued = 0;
    assert(nlh_arm() && nlh_on && nrw_installed && nrw_state() == 1 && nrw_owned() && nrw_check() &&
           !strcmp(nlh_stage, "armed"));
    assert(nrw_selector == (volatile uint32_t *)(X4P(NRW_SELECTOR)));
    assert(nlh_arm() && nrw_state() == 1); /* again: 1, nothing changes */
    /* the view: the hook's pin and the 537-byte pins of the join and the world hash over the function pass */
    assert(nrw_pins() && X4P(NRW_ENTRY)[0] == 0xe9 && hash_ok(X4P(NRW_ENTRY), NRW_SIZE, NRW_SHA));
    {
        unsigned char viewed[8];
        assert(read_local(X4P(NRW_ENTRY) - 1, viewed, 8) && !memcmp(viewed + 1, nrw_original, 5));
    }
    {
        unsigned char ours[5];
        memcpy(ours, X4P(NRW_ENTRY), 5);
        unsigned char other[5] = {0xe9, 1, 0, 0, 0};
        assert(view_cas_bytes(NRW_ENTRY, ours, other, 5) && !nrw_owned() && !nrw_check() &&
               !strcmp(nrw_stage, "site_changed"));
        assert(view_cas_bytes(NRW_ENTRY, other, ours, 5) && nrw_owned() && !nrw_check());
        nrw_failures = 0;
        assert(nrw_check());
    }
    /* The preview hold's entry: off, a changed step, armed (again: still ours), a foreign entry at the restore (not
     * ours, it stays), then X4's step back. */
    {
        unsigned char file_slot[8];
        memcpy(file_slot, X4P(NLH_STEP_SLOT), 8);
        void *fn = X4P(NLH_STEP), *other = (void *)test_nlh_update;
        const nlh_step_fn saved_step = nlh_step_native;
        assert(nlh_step_arm(0) && !nlh_step_installed && nlh_step_owned());
        memcpy(X4P(NLH_STEP_SLOT), &fn, 8);
        X4P(NLH_STEP + 0x80)[0] ^= 1;
        assert(!nlh_step_arm(1) && !nlh_step_installed);
        X4P(NLH_STEP + 0x80)[0] ^= 1;
        assert(nlh_step_arm(1) && nlh_step_installed && nlh_step_native == (nlh_step_fn)fn);
        assert(nlh_step_arm(1) && nlh_step_owned() && nrw_owned() &&
               *(void **)X4P(NLH_STEP_SLOT) == (void *)nlh_step);
        {
            char out[512];
            assert(nlh_status(out, sizeof(out)) > 0 && strstr(out, " pairs=0 preview_step=1 blocked=0 at=0"));
        }
        assert(script_rng_slot_swap(NLH_STEP_SLOT, (void *)nlh_step, other) && !nlh_step_owned() &&
               !nrw_owned());
        nlh_step_restore();
        assert(nlh_step_installed && *(void **)X4P(NLH_STEP_SLOT) == other);
        assert(script_rng_slot_swap(NLH_STEP_SLOT, other, (void *)nlh_step) && nlh_step_owned() &&
               nrw_owned());
        nlh_step_restore();
        assert(!nlh_step_installed && nlh_step_owned() && *(void **)X4P(NLH_STEP_SLOT) == fn);
        memcpy(X4P(NLH_STEP_SLOT), file_slot, 8);
        nlh_step_native = saved_step;
    }
    {
        char out[400];
        assert(nlh_status(out, sizeof(out)) > 0 &&
               strstr(out, "on=1 stage=armed installed=1 held=0 ticks=0 "));
    }
    nrw_restore();
    assert(!nrw_installed && !nlh_on && nrw_state() == 0 && !strcmp(nlh_stage, "restored") && nrw_pins());
    nlh_stage = "idle";
    stats.active = sa;
    stats.issued = si;
    ui_thread = su;
    boot_mode = sb;
    VirtualFree(nrw_page, 0, MEM_RELEASE);
    nrw_page = saved;
    nrw_restored = 0;
    nrw_stage = "idle";
    nrw_failures = 0;
    VirtualFree(image, 0, MEM_RELEASE);
    image = prior;
}

/* native_gate_nav_local_hold (determinism/navigation/nav_local_hold.h): which phases are this client's own, the hold's
 * decision (the original's test, counts, rows), and the 19800 split replayed on synthetic controllers: the path
 * determinism walk's stamp hash of a client whose view reads a ship between the bank swap and the walk, with the hold off
 * and on (determinism/navigation/tests/test_path_determinism.h's batch and stamp rule). No native code is executed. */
static void
tnlh_entry(void *controller) { /* the hooked entry: the hold's question, then the original's stamp rule */
    const unsigned scope = nlh_on ? nlh_scope() : NLH_NONE;
    if (scope) {
        double now;
        memcpy(&now, test_pd_tls + 0x300, 8);
        nrw_before b;
        if (nlh_hold((const unsigned char *)controller, scope, test_pd_bank, 1, now, stats.issued, 0x3df540,
                     &b)) {
            return;
        }
    }
    test_pd_refresh(controller);
}
/* One client: the walk (bank 1, time 6.0), the swap (bank 0), then the view's reader of ship `read` at reader_time in
 * slot 6 (local) or in the step (not local), then the next walk (6.5): its stamp hash, and how many it found current. */
static uint64_t tnlh_client(test_pd_ship *ships, unsigned n, unsigned char *manager, unsigned char *tls,
                            int read, double reader_time, int local, int damage, uint64_t *current) {
    for (unsigned i = 0; i < n; i++) {
        double loaded = 1.0;
        memcpy(ships[i].controller + 0xc0, &loaded, 8);
        *(uint32_t *)(ships[i].controller + 0xc8) = 0;
    }
    path_det_seq_valid = 0;
    path_det_items_valid = 0;
    test_pd_tls = tls;
    double before = 5.0;
    memcpy(tls + 0x300, &before, 8);
    test_pd_now = 6.0;
    test_pd_bank = 1;
    test_pd_calls = 0;
    assert(path_det_refresh_frame(tnlh_entry, test_pd_sync, manager, tls, X4P(PATH_DET_NAV_VTABLE),
                                  &test_pd_bank));
    test_pd_bank = 0; /* WaitAndSwapBuffers in slot 3 */
    if (read >= 0) {
        memcpy(tls + 0x300, &reader_time, 8);
        test_pd_calls = 0;
        if (local) {
            uirep_ui_depth = 1;
        }
        if (damage) {
            hitn_apply_depth = 1;
        }
        tnlh_entry(ships[read].controller);
        uirep_ui_depth = 0;
        hitn_apply_depth = 0;
    }
    test_pd_now = 6.5;
    test_pd_calls = 0;
    const uint64_t current_before = path_det_current;
    assert(path_det_refresh_frame(tnlh_entry, test_pd_sync, manager, tls, X4P(PATH_DET_NAV_VTABLE),
                                  &test_pd_bank));
    *current = path_det_current - current_before;
    return path_det_stamp_hash;
}
static void test_nav_local_hold(void) {
    test_nlh_preview();
    const DWORD su = ui_thread, me = GetCurrentThreadId();
    const uint64_t si = stats.issued;
    /* the phases: uirep_local_phase's set and a client-only view call, on the UI thread only, the claims' damage excepted */
    ui_thread = me;
    assert(nlh_scope() == NLH_NONE);
    uirep_ui_depth = 1;
    assert(nlh_scope() == NLH_UI);
    pres_open = 1;
    assert(nlh_scope() == NLH_PRESENT);
    pres_open = 0;
    render_rng_in_slot = 1;
    assert(nlh_scope() == NLH_RENDER);
    render_rng_in_slot = 0;
    uirep_dispatch_depth = 1;
    assert(nlh_scope() == NLH_DISPATCH);
    uirep_dispatch_depth = 0;
    rid_scope_thread = me;
    assert(nlh_scope() == NLH_VIEW);
    rid_scope_thread = me + 1;
    assert(nlh_scope() == NLH_UI);
    rid_scope_thread = 0;
    hitn_apply_depth = 1;
    assert(nlh_scope() == NLH_NONE);
    hitn_apply_depth = 0;
    ui_thread = me + 1;
    assert(nlh_scope() == NLH_NONE);
    ui_thread = me; /* any other thread: the simulation's workers */
    uirep_ui_depth = 0;
    assert(nlh_scope() == NLH_NONE);
    /* the decision: only a call that would refresh is held; counted by tick and phase; a row per new (owner, caller) */
    _Alignas(16) unsigned char nav[0x100], owner[0x10];
    memset(nav, 0, sizeof(nav));
    memset(owner, 0, sizeof(owner));
    const uint64_t id = 0x16663bull;
    memcpy(owner + 8, &id, 8);
    unsigned char *op = owner;
    memcpy(nav + NRW_OWNER, &op, 8);
    double stamp = 1050.6;
    uint32_t cursor = 1;
    memcpy(nav + NRW_STAMP, &stamp, 8);
    memcpy(nav + NRW_CURSOR, &cursor, 4);
    nlh_held = nlh_ticks = nlh_tick_last = nlh_first_tick = nlh_first_owner = nlh_last_owner = 0;
    nlh_pairs = 0;
    memset(nlh_scopes, 0, sizeof(nlh_scopes));
    nrw_before b;
    assert(!nlh_hold(nav, NLH_NONE, 0, 1, 1050.7, 18440, 0x3df540, &b) && !nlh_held); /* not a local phase */
    assert(!nlh_hold(nav, NLH_UI, 1, 1, 1050.7, 18440, 0x3df540, &b) &&
           !nlh_held); /* the cursor is current */
    assert(!nlh_hold(nav, NLH_UI, 0, 1, 1050.6, 18440, 0x3df540, &b) && !nlh_held); /* not past the stamp */
    assert(!nlh_hold(nav, NLH_UI, 0, 0, 0.0, 18440, 0x3df540, &b) && !nlh_held); /* no TLS block */
    assert(!nlh_hold(nav, 6, 0, 1, 1050.7, 18440, 0x3df540, &b) && !nlh_held); /* no such phase */
    nlh_text_used = 0;
    assert(nlh_hold(nav, NLH_UI, 0, 1, 1050.7, 18440, 0x3df540, &b) && nlh_held == 1 && nlh_ticks == 1 &&
           nlh_first_tick == 18440 && nlh_first_owner == id && nlh_scopes[NLH_UI - 1] == 1 &&
           nlh_pairs == 1 && nlh_text_used);
    {
        double t;
        uint32_t c;
        memcpy(&t, nav + NRW_STAMP, 8);
        memcpy(&c, nav + NRW_CURSOR, 4);
        assert(t == 1050.6 && c == 1);
    } /* nothing written */
    const size_t one = nlh_text_used;
    assert(nlh_hold(nav, NLH_UI, 0, 1, 1050.7, 18440, 0x3df540, &b) && nlh_held == 2 && nlh_ticks == 1 &&
           nlh_pairs == 1 && nlh_text_used == one); /* same reader */
    assert(nlh_hold(nav, NLH_RENDER, 0, 1, 1050.74, 18441, 0x4a1c22, &b) && nlh_held == 3 && nlh_ticks == 2 &&
           nlh_tick_last == 18441 && nlh_scopes[NLH_RENDER - 1] == 1 && nlh_pairs == 2 &&
           nlh_text_used > one); /* another reader */
    { /* the probe's rows: one a line, without the log prefix (the probe's log adds it), taken once */
        static char rows[sizeof(nlh_text) + 1];
        const size_t n = nlh_take_rows(rows, sizeof(rows) - 1);
        rows[n] = 0;
        assert(n && !nlh_text_used && !nlh_take_rows(rows, sizeof(rows) - 1));
        assert(!strncmp(rows, "NAV_LOCAL_HOLD tick=18440 thread=", 33) &&
               strstr(rows, " caller=3df540 nav=000000000016663b sel=0 cursor_before=1 ") &&
               strstr(rows, " won=0 held=1 scope=ui") && strstr(rows, "\nNAV_LOCAL_HOLD tick=18441 ") &&
               strstr(rows, " held=1 scope=render") && rows[n - 1] == '\n' && !strchr(rows, '\r') &&
               !strstr(rows, "[X4LAN]"));
    }
    assert(nlh_hold(nav, NLH_PRESENT, 0, 1, 1050.77, 18442, 0x4a1c22, &b) && nlh_pairs == 2);
    {
        char out[400];
        assert(nlh_status(out, sizeof(out)) > 0 &&
               strstr(out,
                      "held=4 ticks=3 first=18440:16663b last=18442:16663b ui=2 dispatch=0 present=1 render=1 view=0 pairs=2"));
    }
    /* the pairs are bounded: NLH_ROWS rows at most */
    for (unsigned i = 0; i < NLH_ROWS + 4; i++) {
        assert(nlh_hold(nav, NLH_UI, 0, 1, 1050.8, 18443, 0x500000 + i, &b));
    }
    {
        unsigned lines = 0;
        for (size_t i = 0; i < nlh_text_used; i++) {
            lines += nlh_text[i] == '\n';
        }
        assert(nlh_pairs == NLH_ROWS && lines == NLH_ROWS - 2);
    }
    nlh_text_used = 0;
    /* The 19800 split, synthetic: three batched ships (saved IDs 990, 980, 970); the view of client B reads ship 1 between the
     * swap and the walk at its own time (6.25). Hold off: one more current, the stamp hash parts (as client 2 from 18440).
     * Hold on: B equals A. A reader in the step (not a local phase) or in the claims' damage still refreshes: that is the
     * simulation's, the same on every client. */
    static test_pd_ship ships[3];
    static unsigned char manager[0x220], batch[0x20], sentinel[0x18], tls[0x400];
    memset(manager, 0, sizeof(manager));
    memset(batch, 0, sizeof(batch));
    memset(sentinel, 0, sizeof(sentinel));
    memset(tls, 0, sizeof(tls));
    *(uint64_t *)(batch + 8) = 3;
    *(unsigned char **)(batch + 0x10) = sentinel;
    *(unsigned char **)(sentinel + 8) = ships[0].node;
    const uint64_t ids[3] = {10, 20, 30};
    for (unsigned i = 0; i < 3; i++) {
        test_pd_link(&ships[i], ids[i], sentinel, i + 1 < 3 ? ships[i + 1].node : sentinel);
    }
    *(unsigned char **)(manager + 0x180) = batch;
    *(unsigned char **)(manager + 0x188) = batch + 0x20;
    world_identity_entry *identities = calloc(WORLD_IDENTITY_CAPACITY, sizeof(*identities));
    assert(identities);
    world_identity_entry *prior = world_identities;
    LONG64 prior_count = world_identity_count;
    world_identities = identities;
    world_identity_count = 0;
    for (unsigned i = 0; i < 3; i++) {
        assert(world_identity_record(ids[i], 1000 - ids[i]));
    }
    stats.issued = 18440;
    nlh_held = 0;
    nlh_pairs = 0;
    uint64_t current = 0;
    nlh_on = 0;
    const uint64_t a = tnlh_client(ships, 3, manager, tls, -1, 0.0, 0, 0, &current);
    assert(current == 0);
    const uint64_t b_off = tnlh_client(ships, 3, manager, tls, 1, 6.25, 1, 0, &current);
    assert(current == 1 && b_off != a);
    nlh_on = 1;
    const uint64_t b_on = tnlh_client(ships, 3, manager, tls, 1, 6.25, 1, 0, &current);
    assert(current == 0 && b_on == a && nlh_held == 1);
    {
        double t;
        memcpy(&t, ships[1].controller + 0xc0, 8);
        assert(t == 6.5 && *(uint32_t *)(ships[1].controller + 0xc8) == 0);
    } /* the walk's stamp */
    const uint64_t a_on = tnlh_client(ships, 3, manager, tls, -1, 0.0, 0, 0, &current);
    assert(current == 0 && a_on == a); /* the walk itself passes */
    const uint64_t step = tnlh_client(ships, 3, manager, tls, 1, 6.25, 0, 0, &current);
    assert(current == 1 && step == b_off && nlh_held == 1);
    const uint64_t damage = tnlh_client(ships, 3, manager, tls, 1, 6.25, 1, 1, &current);
    assert(current == 1 && damage == b_off && nlh_held == 1);
    nlh_on = 0;
    nlh_held = 0;
    nlh_pairs = 0;
    nlh_ticks = nlh_tick_last = nlh_first_tick = nlh_first_owner = nlh_last_owner = 0;
    memset(nlh_scopes, 0, sizeof(nlh_scopes));
    nlh_text_used = 0;
    world_identities = prior;
    world_identity_count = prior_count;
    free(identities);
    path_det_seq_valid = 0;
    path_det_items_valid = 0;
    stats.issued = si;
    ui_thread = su;
    printf("nav local hold: the client's own phases (slot 6, the dispatch, a presentation scope, the render, a view call; not the claims' damage, "
           "not another thread), only a refreshing call held and nothing written, counts and bounded reader rows, a watch row held=1; "
           "the 19800 split on synthetic controllers: a view reader between the swap and the walk parts the stamp hash with the hold off, "
           "equals the clean client's with it on, a step reader still refreshes PASS\n");
}
