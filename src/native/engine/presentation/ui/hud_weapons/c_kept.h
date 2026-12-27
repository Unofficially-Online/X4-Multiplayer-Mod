/* HUD weapons, kept C part 2: the near page (VirtualAlloc within rel32 reach of the nine sites,
 * VirtualProtect, the trampolines), the nine call sites by CAS and their restore. It stays C until the
 * core offers near-page code (RESHAPE CORE-REQUESTS.md, lane ui-b, hud_weapons); the C module includes it
 * at this spot, the Rust module's shell at its end. */

static unsigned char *hudw_alloc_page(void) {
    uintptr_t at = (uintptr_t)(X4P(hudw_sites[0].rva)) & ~(uintptr_t)65535;
    for (uintptr_t distance = 65536; distance < 0x70000000; distance += 65536) {
        for (int sign = -1; sign <= 1; sign += 2) {
            unsigned char *p = VirtualAlloc((void *)(sign < 0 ? at - distance : at + distance), HUDW_PAGE,
                                            MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
            if (!p) {
                continue;
            }
            int reach = 1;
            for (unsigned i = 0; i < HUDW_SITES; i++) {
                const intptr_t d = (intptr_t)p - (intptr_t)(X4P(hudw_sites[i].rva) + 5);
                if (!(d > INT32_MIN + 0x10000 && d < INT32_MAX - 0x10000)) {
                    reach = 0;
                }
            }
            if (reach) {
                return p;
            }
            VirtualFree(p, 0, MEM_RELEASE);
        }
    }
    return NULL;
}
static void hudw_uninstall(void);
/* The trampolines and the nine sites (CAS of each call). 0 refused: nothing left written. */
static int hudw_install(void) {
    if (hudw_installed) {
        return 1;
    }
    if (!hudw_page) {
        hudw_page = hudw_alloc_page();
    }
    if (!hudw_page) {
        hudw_why = "page";
        return 0;
    }
    DWORD old, ignored;
    if (!VirtualProtect(hudw_page, HUDW_PAGE, PAGE_READWRITE, &old)) {
        hudw_why = "page";
        return 0;
    }
    memset(hudw_page, 0xcc, 0x60);
    hudw_write_trampolines(hudw_page);
    if (!VirtualProtect(hudw_page, HUDW_PAGE, PAGE_EXECUTE_READ, &ignored)) {
        hudw_why = "page";
        return 0;
    }
    FlushInstructionCache(GetCurrentProcess(), hudw_page, HUDW_PAGE);
    hudw_installed = 1; /* before the sites: a reader that reaches one already answers */
    for (unsigned i = 0; i < HUDW_SITES; i++) {
        unsigned char original[5];
        hudw_call(hudw_sites[i].rva, X4P(hudw_sites[i].target), original);
        hudw_call(hudw_sites[i].rva, hudw_trampoline(hudw_sites[i].target), hudw_patched[i]);
        if (!view_cas_bytes(hudw_sites[i].rva, original, hudw_patched[i], 5)) {
            for (unsigned j = 0; j < i; j++) {
                unsigned char back[5];
                hudw_call(hudw_sites[j].rva, X4P(hudw_sites[j].target), back);
                (void)view_cas_bytes(hudw_sites[j].rva, hudw_patched[j], back, 5);
            }
            hudw_installed = 0;
            hudw_why = "site";
            return 0;
        }
    }
    return 1;
}
static void hudw_uninstall(void) {
    if (!hudw_installed) {
        return;
    }
    hudw_installed = 0; /* the rule answers X4's from here on */
    for (unsigned i = 0; i < HUDW_SITES; i++) {
        unsigned char original[5];
        hudw_call(hudw_sites[i].rva, X4P(hudw_sites[i].target), original);
        if (!view_cas_bytes(hudw_sites[i].rva, hudw_patched[i], original, 5)) {
            hudw_why = "restore";
        }
    }
}
