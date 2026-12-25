/* MD media, part: a picture starts here, after PlayCutsceneAction's execute or a conversation's add. */

/* ---- Start ---- */

/* A cutscene of the manager's ends as the next notification ends it (stop by ID, then reason 3). */
static void mdv_end_replaced(unsigned char *manager, unsigned char *cutscene, int cid) {
    mdv_fn.stop(manager, cid);
    if (cutscene[0x200]) {
        const int reason = 3;
        memcpy(cutscene + 0x204, &reason, 4);
    } /* ended by the next notification */
    InterlockedIncrement64(&mdv_replaced);
}
/* X4's start of the picture beside those that run. It refuses a key that is playing, and nearly every call
 * has the key ShowCharacter: X4 has one monitor, here is one per player. A cutscene is a copy of the key's
 * template with its own shots, so two of a key share nothing. The running ones' keys are empty while X4
 * looks. */
static unsigned char *mdv_start_beside(unsigned char *manager, unsigned char *desc, int id, uint64_t target,
                                       int mode) {
    unsigned char *hidden[MDV_SAME_KEY_MAX], *running = NULL;
    uint64_t held[MDV_SAME_KEY_MAX];
    const uint64_t none = 0;
    unsigned count = 0, ours = 0, others = 0;
    while (count < MDV_SAME_KEY_MAX && (running = mdv_find_key(manager, desc)) != NULL) {
        int rid = 0, own = 0;
        hidden[count] = running + X4_OFF_CUTSCENE_KEY + X4_OFF_STD_STRING_SIZE;
        memcpy(&held[count], hidden[count], 8);
        memcpy(hidden[count], &none, 8);
        ++count;
        memcpy(&rid, running + 8, 4);
        for (unsigned i = 0; i < MDV_MAX && !own; i++) {
            own = mdv[i].used && mdv[i].cutscene == rid;
        }
        ours |= own != 0;
        others |= !own;
    }
    unsigned char *const cutscene = mdv_fn.start(manager, desc, 2, id, desc + 0x20, desc + 0x60, 0,
                                                 (uintptr_t)(unsigned)mode, (uintptr_t)target, 1, 0, 0, 0);
    for (unsigned i = 0; i < count; i++) {
        memcpy(hidden[i], &held[i], 8);
    }
    if (ours) {
        InterlockedIncrement64(&mdv_same_key);
    }
    if (others) {
        InterlockedIncrement64(&mdv_same_key_menu);
    }
    return cutscene;
}
/* After the action or a conversation's add: its notification's cutscene starts here, as the UI's
 * StartCutscene would start it. show selects the client, while owner governs replacement.
 * Every client starts every picture and keeps the same table and the same current cutscene: those are the
 * simulation's. Only the render target differs: another player's picture goes to a texture no monitor shows.
 * That needs the gate's ready events (cutscene_ready): X4's own wait for a rendered target would differ. */
static void mdv_begin(unsigned char *note, unsigned owner, unsigned show) {
    unsigned char *desc = NULL, *interaction = NULL, *manager = NULL, *running = NULL, *cutscene = NULL;
    int id = 0, mode = 0, cid = 0;
    float seconds = 0;
    double now = 0;
    uint64_t target = 0;
    unsigned char on = 0;
    mdv_t *e = NULL;
    if (!read_local(note + 8, &id, 4) || !id || !read_local(note + 0x78, &desc, 8) || !desc ||
        !read_local(note + 0x80, &interaction, 8) || !read_local(note + 0x1c, &seconds, 4)) {
        InterlockedIncrement64(&mdv_failed);
        return;
    }
    if (interaction) {
        /* The player may answer it; its picture is the simulation's all the same. */
        InterlockedIncrement64(&mdv_interactive);
    }
    for (unsigned i = 0; i < MDV_MAX; i++) {
        if (mdv[i].used) {
            (void)mdv_valid(&mdv[i]);
        }
    }
    for (unsigned i = 0; i < MDV_MAX && !e; i++) {
        if (!mdv[i].used) {
            e = &mdv[i];
        }
    }
    if (!e) {
        InterlockedIncrement64(&mdv_full);
        return;
    }
    if (!read_local(X4B(mdv_base, MDV_MANAGER), &manager, 8) || !manager ||
        !read_local(manager + 0xa0, &on, 1) || !on) {
        InterlockedIncrement64(&mdv_failed);
        return;
    }
    /* The pictures of ours that share a monitor with this one end; their notifications and lines go on. */
    for (unsigned i = 0; i < MDV_MAX; i++) {
        unsigned char *older = NULL;
        if (!mdv[i].used || !mdv_shares(owner, mdv[i].owner) || !mdv[i].cutscene) {
            continue;
        }
        if ((older = mdv_find_listed(manager, NULL, mdv[i].cutscene)) != NULL) {
            mdv_end_replaced(manager, older, mdv[i].cutscene);
        }
    }
    /* a notification cutscene the UI started itself (none of ours): as before, the next one ends it */
    if (read_local(manager + 0xa8, &running, 8) && running) {
        int rid = 0, ours = 0;
        if (mdv_listed(manager, running) && read_local(running + 8, &rid, 4) && rid) {
            for (unsigned i = 0; i < MDV_MAX && !ours; i++) {
                ours = mdv[i].used && mdv[i].cutscene == rid;
            }
            if (!ours) {
                mdv_end_replaced(manager, running, rid);
            }
        }
    }
    const int shown = mdv_shown_here(show), hidden_target = !shown && cr_armed;
    running = NULL;
    memcpy(manager + 0xa8, &running, 8);
    {
        const mdv_name name = {hidden_target ? mdv_hidden_name : mdv_target_name,
                               hidden_target ? sizeof(mdv_hidden_name) - 1 : sizeof(mdv_target_name) - 1};
        (void)mdv_fn.target(&target, &name, 0);
    }
    memcpy(&mode, manager + 0xc0, 4);
    cutscene = mdv_start_beside(manager, desc, id, target, mode);
    memcpy(manager + 0xa8, &cutscene, 8); /* every client: the simulation reads it (mdv_connected) */
    if (!cutscene) {
        /* A key the manager does not know: X4 says so in its log. The entry stands without a cutscene, so no
         * client's monitor starts it later, at a tick of its own. */
        InterlockedIncrement64(&mdv_failed);
    } else {
        InterlockedIncrement64(&mdv_started);
        if (hidden_target) {
            InterlockedIncrement64(&mdv_hidden_starts);
        }
        memcpy(&cid, cutscene + 8, 4);
        memcpy(desc + 0xa0, &cid, 4);
    }
    memset(e, 0, sizeof(*e));
    e->note = note;
    e->desc = desc;
    e->id = id;
    e->cutscene = cid;
    e->owner = owner;
    e->show = show;
    e->scope = pstk_scope_slot >= 2 && pstk_scope_slot <= PILOT_SLOTS ? (unsigned char)pstk_scope_slot : 0;
    e->seq = ++mdv_seq;
    if (seconds > 0 && mdv_fn.now && mdv_fn.now(&now)) {
        e->end = now + (double)seconds;
    }
    e->used = 1;
}
/* Cutscenes::PlayCutsceneAction's execute (its vtable slot). */
static void mdv_action(void *node, void *exec, void *frame) {
    const mdv_action_fn original = mdv_fn.action;
    if (!mdv_live()) {
        original(node, exec, frame);
        return;
    }
    unsigned char *const outer = mdv_made;
    mdv_made = NULL;
    InterlockedIncrement64(&mdv_actions);
    const int marked = mfs_before();
    original(node, exec, frame);
    const unsigned owner = mpp_show_slot(), show = mdv_present(owner);
    mfs_after(marked, show);
    unsigned char *const made = mdv_made;
    mdv_made = outer;
    if (made) {
        mdv_begin(made, owner, show);
    }
}
/* A conversation's call of the add (header, talk): X4's add, then its picture starts as an action's does. */
__attribute__((noinline)) static void mdv_conv_add(void *note, void *person, void *third, uintptr_t fourth,
                                                   uintptr_t fifth) {
    mdv_fn.add(note, person, third, fourth, fifth);
    if (!mdv_live() || !note) {
        return;
    }
    const unsigned owner = cvo_owner_now();
    InterlockedIncrement64(&mdv_conv_adds);
    const unsigned made_by = owner ? owner : mpp_show_slot();
    mdv_begin((unsigned char *)note, made_by, mdv_present(made_by));
}
/* The action's call of the Notification's constructor. */
__attribute__((noinline)) static void *mdv_make(void *self) {
    void *made = mdv_fn.make(self);
    if (mdv_live()) {
        mdv_made = made;
    }
    return made;
}
