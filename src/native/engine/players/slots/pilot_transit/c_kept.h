/* players/slots/pilot_transit, kept C part: the page, the trampoline to ptran_gate_test (its C name), the
 * site by CAS, the uninstall and the tick check. */

/* ---- The site ---- */

/* mov r8, rdi; jmp [rip]; abs64 ptran_gate_test */
static void ptran_write_trampoline(unsigned char *p) {
    static const unsigned char code[9] = {0x4c, 0x8b, 0xc7, 0xff, 0x25, 0, 0, 0, 0};
    void *t = (void *)ptran_gate_test;
    memcpy(p, code, 9);
    memcpy(p + 9, &t, 8);
}
static unsigned char *ptran_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4B(pnat_base, PTRAN_GATE_SITE)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            uintptr_t candidate = sign < 0 ? at - distance : at + distance;
            unsigned char *p =
                    VirtualAlloc((void *)candidate, PTRAN_PAGE, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            intptr_t d = (intptr_t)p - (intptr_t)(X4B(pnat_base, PTRAN_GATE_SITE) + 5);
            if (d > INT32_MIN + 0x1000 && d < INT32_MAX - 0x1000) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static void ptran_original(unsigned char out[5]) {
    int32_t rel = (int32_t)((intptr_t)(X4B(pnat_base, PTRAN_PLAYER_SHIP)) -
                            (intptr_t)(X4B(pnat_base, PTRAN_GATE_SITE) + 5));
    out[0] = 0xe8;
    memcpy(out + 1, &rel, 4);
}
/* At the start of presenting (pres_start, frame thread): the site, once. 0 = refused (the caller fails
 * presenting). */
static int ptran_install(void) {
    if (!ptran_on || ptran_installed) {
        return 1;
    }
    unsigned char original[5];
    ptran_original(original);
    if (!ptran_page) {
        ptran_page = ptran_alloc_page();
    }
    if (!ptran_page) {
        ptran_why = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(ptran_page, PTRAN_PAGE, PAGE_READWRITE, &old)) {
        ptran_why = "page";
        return 0;
    }
    memset(ptran_page, 0xcc, 64);
    ptran_write_trampoline(ptran_page);
    ptran_field_write(ptran_page);
    if (!VirtualProtect(ptran_page, PTRAN_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        ptran_why = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), ptran_page, PTRAN_PAGE);
    int32_t rel = (int32_t)((intptr_t)ptran_page - (intptr_t)(X4B(pnat_base, PTRAN_GATE_SITE) + 5));
    ptran_patched[0] = 0xe8;
    memcpy(ptran_patched + 1, &rel, 4);
    InterlockedExchange64(&ptran_pending, 0);
    ptran_installed = 1; /* before the site: a pass that reaches it already notes */
    if (!pview_cas(PTRAN_GATE_SITE, original, ptran_patched, 5)) {
        ptran_installed = 0;
        ptran_why = "site";
        return 0;
    }
    ptran_field_install();
    return 1;
}
static void ptran_uninstall(void) {
    if (!ptran_installed) {
        return;
    }
    ptran_field_uninstall();
    unsigned char original[5];
    ptran_original(original);
    if (pview_cas(PTRAN_GATE_SITE, ptran_patched, original, 5)) {
        ptran_installed = 0; /* not ours: the tick check names it */
    }
    InterlockedExchange64(&ptran_pending, 0);
}
static int ptran_intact(void) {
    if (!ptran_installed) {
        return 1;
    }
    unsigned char now[5];
    return read_local(X4B(pnat_base, PTRAN_GATE_SITE), now, 5) && !memcmp(now, ptran_patched, 5);
}
/* The tick check (core/gate.c, stop 236). */
static const char *ptran_check_why = "-";
static int ptran_check(void) {
    const int gate = ptran_intact();
    if (gate && ptran_field_intact()) {
        return 1;
    }
    if (!strcmp(ptran_check_why, "-")) {
        ptran_check_why = gate ? "field_site_lost" : "gate_site_lost";
    }
    return 0;
}
