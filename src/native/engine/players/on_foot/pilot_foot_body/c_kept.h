/* Pilot foot body, part: the kill guard (the C module's; with the module in Rust it is kill_install.rs,
 * kill_restore.rs and kill_verify.rs, the naked entry by the core's virtual_call_shim). */

/* ---- The kill guard ---- */

/* KillRecursive's question about one component, before anything of the kill (any thread X4 kills on): 1
 * spares it. A slot's seat ship or cockpit room: that slot's body off the room now, where its scope can open;
 * otherwise the body is spared when the walk reaches it, and the death pass takes it off. */
static void pfbody_walk_home(unsigned k, int rebase);
__attribute__((used, noinline)) static int pfbody_kill_query(unsigned char *component) {
    if (component && pdeath_kill_guard(component)) {
        return 1;
    }
    unsigned mask = pfbody_mask;
    /* A walking slot: another ship than its own that dies around it throws it out (asked for the ship
     * itself, before its rooms); the room it went to is being killed: its pointer home (no pose change). */
    for (unsigned k = 2; component && k <= PILOT_SLOTS; k++) {
        if (pslots[k].walk_room == component) {
            pfbody_walk_home(k, 0);
        } else if (pslots[k].walk_room) {
            pvehk_thrown_out(k, component);
        }
    }
    if (!mask || !component) {
        return 0;
    }
    for (unsigned k = 2; k <= PILOT_SLOTS; k++) {
        if (!(mask >> (k - 1) & 1u)) {
            continue;
        }
        pslot_slot *s = &pslots[k];
        if (component == s->player) {
            InterlockedIncrement64(&pfbody_kill_spared);
            return 1;
        }
        if (component != s->ship && component != s->room) {
            continue;
        }
        if (!pfbody_failed && pslot_can_enter(k)) {
            if (pfbody_disconnect_slot(k)) {
                InterlockedIncrement64(&pfbody_kill_off);
            } else {
                pnat_async_fail(pfbody_why); /* X4 kept the body: spared below, the next pass stops (185) */
            }
        }
    }
    return 0;
}
__attribute__((used)) static int (*pfbody_kill_query_ptr)(unsigned char *) = pfbody_kill_query;
/* X4's call was 6 bytes, ours 5: the return goes one byte further. Then the query, X4's argument registers
 * kept: 0 continues as X4's own call would, 1 answers it here. Entered as X4 calls (rsp 8 mod 16). */
__attribute__((naked)) static void pfbody_kill_entry(void) {
    __asm__ volatile("incq (%rsp)\n\t"
                     "pushq %rcx\n\tpushq %rdx\n\tpushq %r8\n\tpushq %r9\n\tsubq $0x28, %rsp\n\t"
                     "callq *pfbody_kill_query_ptr(%rip)\n\t"
                     "addq $0x28, %rsp\n\tpopq %r9\n\tpopq %r8\n\tpopq %rdx\n\tpopq %rcx\n\t"
                     "testl %eax, %eax\n\tjnz 1f\n\t"
                     "movq (%rcx), %rax\n\tjmpq *0x1408(%rax)\n"
                     "1:\n\tmovb $1, %al\n\tretq\n\t");
}
/* The site's call to our stub on the slots' near page; take-1, before the first body is in a room. */
static int pfbody_kill_install(void) {
    if (pfbody_kill_installed) {
        return 1;
    }
    if (!pslot_page ||
        memcmp(X4B(pnat_base, PFBODY_KILL_SITE), pfbody_kill_bytes, sizeof(pfbody_kill_bytes))) {
        return 0;
    }
    unsigned char *stub = pslot_page + PFBODY_KILL_STUB;
    DWORD old, ignored;
    intptr_t rel = (intptr_t)stub - (intptr_t)(X4B(pnat_base, PFBODY_KILL_SITE) + 5);
    if (rel <= INT32_MIN || rel >= INT32_MAX) {
        return 0;
    }
    if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_READWRITE, &old)) {
        return 0;
    }
    pview_abs_jump(stub, (void *)pfbody_kill_entry);
    if (!VirtualProtect(pslot_page, PVIEW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), pslot_page, PVIEW_PAGE);
    int32_t r = (int32_t)rel;
    pfbody_kill_patched[0] = 0xe8;
    memcpy(pfbody_kill_patched + 1, &r, 4);
    if (!pview_cas(PFBODY_KILL_SITE, pfbody_kill_bytes, pfbody_kill_patched, 5)) {
        return 0;
    }
    pfbody_kill_installed = 1;
    return 1;
}
static int pfbody_kill_uninstall(void) {
    if (!pfbody_kill_installed) {
        return 1;
    }
    if (!pview_cas(PFBODY_KILL_SITE, pfbody_kill_patched, pfbody_kill_bytes, 5)) {
        return 0;
    }
    pfbody_kill_installed = 0;
    return 1;
}
/* Every live pass: the site and the stub as installed. */
static int pfbody_kill_intact(void) {
    unsigned char jump[14];
    if (!pfbody_kill_installed || !pslot_page ||
        memcmp(X4B(pnat_base, PFBODY_KILL_SITE), pfbody_kill_patched, 5) ||
        memcmp(X4B(pnat_base, PFBODY_KILL_SITE) + 5, pfbody_kill_bytes + 5, 3)) {
        return 0;
    }
    pview_abs_jump(jump, (void *)pfbody_kill_entry);
    return !memcmp(pslot_page + PFBODY_KILL_STUB, jump, 14);
}
