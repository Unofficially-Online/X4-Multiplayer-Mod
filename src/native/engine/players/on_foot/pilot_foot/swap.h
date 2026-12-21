/* Pilot foot, part: the swap of the context vector entries. */

/* ---- The swap of the context vector entries ---- */

/* X4 pushes its FIRST_PERSON callback once at start and once per FirstPersonController it builds, so a client
 * holds two or more entries. Every entry is swapped; a later one at the next pass. */
static unsigned pnat_vector_find(unsigned char *input, void *value, void ***where);
static int pnat_swap8(void *slot, void *expected, void *value, int protect);
static unsigned pfoot_entries; /* the entries swapped (this client's own number) */
static volatile LONG64
        pfoot_entries_late; /* swapped at a later pass: an FPC constructed during the session */
/* Every entry holding `from` becomes `to`: the number swapped, -1 if one could not be. */
static int pfoot_swap_all(unsigned char *input, void *from, void *to) {
    void **begin = NULL, **end = NULL;
    int n = 0;
    if (!input || !read_local(input + 0x10, &begin, 8) || !read_local(input + 0x18, &end, 8) || !begin ||
        end < begin || end - begin > 256) {
        return -1;
    }
    for (void **p = begin; p < end; p++) {
        void *entry = NULL;
        if (!read_local(p, &entry, 8) || entry != from) {
            continue;
        }
        if (!pnat_swap8(p, from, to, 0)) {
            return -1;
        }
        ++n;
    }
    return n;
}
static int pfoot_look_install(void);
static int pfoot_look_uninstall(void);
static int pfoot_look_intact(void); /* K3, below */
/* Every entry swapped and the look patch on: 1, or 0 with nothing changed. */
static int pfoot_install(void) {
    unsigned char *input = pfoot_input();
    if (pfoot_installed) {
        return 1;
    }
    if (!input || !pfoot_context_original || !pnat_vector_find(input, (void *)pfoot_context_original, NULL) ||
        pnat_vector_find(input, (void *)pfoot_context, NULL)) {
        return 0;
    }
    int n = pfoot_swap_all(input, (void *)pfoot_context_original, (void *)pfoot_context);
    if (n < 1 || !pfoot_look_install()) {
        (void)pfoot_swap_all(input, (void *)pfoot_context, (void *)pfoot_context_original);
        return 0;
    }
    pfoot_entries = (unsigned)n;
    pfoot_installed = 1;
    pfoot_restored = 0;
    pfoot_canonicalize_bank(pfoot_on ? 1u : 0u);
    pfoot_local_fp = input[PFOOT_INPUT_FLAG] ? 1 : 0;
    if (pfoot_local_fp && !pfoot_on && pfoot_state == PFOOT_WALKING && pstk_capturing &&
        pstk_capture_slot == 1 && pstk_record_event(PSTK_SPACE, PFOOT_CONTEXT, 1u)) {
        InterlockedIncrement64(&pfoot_edges_recorded);
    }
    return 1;
}
/* Every pass: an entry pushed since is swapped too; then none of X4's is left and at least one is ours. */
static int pfoot_intact(void) {
    unsigned char *input = pfoot_input();
    if (!pfoot_installed || !input) {
        return 0;
    }
    int more = pfoot_swap_all(input, (void *)pfoot_context_original, (void *)pfoot_context);
    if (more < 0) {
        return 0;
    }
    if (more) {
        pfoot_entries += (unsigned)more;
        InterlockedExchangeAdd64(&pfoot_entries_late, more);
    }
    return pnat_vector_find(input, (void *)pfoot_context, NULL) >= 1 &&
           !pnat_vector_find(input, (void *)pfoot_context_original, NULL) && pfoot_look_intact();
}
static void pfoot_restore_fp_sensitivities(void);
/* At the stop: X4's entries and the look site back. */
static void pfoot_uninstall(void) {
    pfoot_restore_fp_sensitivities();
    unsigned char *input = pfoot_input();
    if (!pfoot_installed) {
        pfoot_restored = 1;
        return;
    }
    const int look = pfoot_look_uninstall();
    if (input && pfoot_swap_all(input, (void *)pfoot_context, (void *)pfoot_context_original) >= 0 &&
        !pnat_vector_find(input, (void *)pfoot_context, NULL) && look) {
        pfoot_installed = 0;
        pfoot_restored = 1;
    } else {
        pfoot_restored = 0;
    }
}
