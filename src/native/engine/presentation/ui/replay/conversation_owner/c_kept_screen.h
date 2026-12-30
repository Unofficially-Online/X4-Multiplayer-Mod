/* Conversation owner, part kept in C in both builds: the owner's screen. cvo_menu_open reads its own
 * return address with four register arguments (CORE-REQUESTS.md: return_address_hook! has no N=4), so
 * the menu slot's verdict, the dialog listener, the slot swap, the screen pins and the menu slot's search
 * stay with it. */

/* The menu slot's verdict for one call: 1 hold it back, a foreign conversation's call from its branch. */
static int cvo_menu_hide(uintptr_t return_address) {
    return return_address == (uintptr_t)X4P(CVO_MENU_RET) && cvo_foreign();
}
static void cvo_dialog_start(void *listener, void *source, double time) {
    if (cvo_foreign()) {
        InterlockedIncrement64(&cvo_dialogs_hidden);
        return;
    }
    InterlockedIncrement64(&cvo_dialogs_shown);
    cvo_dialog_original(listener, source, time);
}
/* The menu slot lets a call through: the talk's own page is counted, and the end rule is told that it comes. */
static void cvo_menu_pass(uintptr_t return_address) {
    if (return_address == (uintptr_t)X4P(CVO_MENU_RET)) {
        InterlockedIncrement64(&cvo_menus_shown);
        cvc_page_asked();
    }
}
static uint64_t cvo_menu_open(void *ui, void *name, void *c, void *d) {
    const uintptr_t from = (uintptr_t)__builtin_return_address(0);
    if (cvo_menu_hide(from)) {
        InterlockedIncrement64(&cvo_menus_hidden);
        return 0;
    }
    cvo_menu_pass(from);
    return cvo_menu_original(ui, name, c, d);
}

/* ---- The owner's screen: pins, install, check, restore ---- */

static int cvo_slot_swap(void **p, void *expected, void *value) {
    DWORD old, ignored;
    if (!VirtualProtect(p, 8, PAGE_READWRITE, &old)) {
        return 0;
    }
    void *actual = InterlockedCompareExchangePointer((void *volatile *)p, value, expected);
    VirtualProtect(p, 8, old, &ignored);
    return actual == expected;
}
/* The call site of the conversation branch as we believe it: mov rcx,[rip->0x38f52b0] at 0xbf454f and
 * call [rax+0x1d8] at 0xbf4569; the dialog listener's slot (base: where the image's pointers point). */
static int cvo_screen_pins(const unsigned char *at, uintptr_t base) {
    static const unsigned char call[6] = {0xff, 0x90, 0xd8, 0x01, 0x00, 0x00};
    int32_t rel;
    memcpy(&rel, X4B(at, 0xbf4552u), 4);
    uintptr_t slot;
    memcpy(&slot, X4B(at, CVO_DIALOG_VTABLE) + 8u * CVO_DIALOG_SLOT, 8);
    return !memcmp(X4B(at, CVO_MENU_CALL), call, 6) && X4B(at, 0xbf454fu)[0] == 0x48 &&
           X4B(at, 0xbf4550u)[0] == 0x8b && X4B(at, 0xbf4551u)[0] == 0x0d &&
           X4REL(0xbf4556u, rel) == CVO_MENU_HOLDER && slot == X4B(base, CVO_DIALOG_FN);
}
/* The menu interface of now: [[holder]] and its vtable inside the image, or NULL. */
static void **cvo_menu_slot_find(void) {
    void *holder = NULL, *ui = NULL, *vtable = NULL;
    if (!read_local(X4P(CVO_MENU_HOLDER), &holder, 8) || !holder || !read_local(holder, &ui, 8) || !ui ||
        !read_local(ui, &vtable, 8)) {
        return NULL;
    }
    if ((uintptr_t)vtable < (uintptr_t)image || (uintptr_t)vtable >= (uintptr_t)X4P(CVO_IMAGE_SIZE)) {
        return NULL;
    }
    void *fn = NULL;
    void **slot = (void **)vtable + CVO_MENU_SLOT;
    if (!read_local(slot, &fn, 8) || (uintptr_t)fn < (uintptr_t)image ||
        (uintptr_t)fn >= (uintptr_t)X4P(CVO_IMAGE_SIZE)) {
        return NULL;
    }
    cvo_menu_vtable_rva = X4R((uintptr_t)vtable);
    return slot;
}
