/* Pilot stock, part: X4's handlers a replayed id may reach (kept C: pnat_use_image fills the pointers). */

/* ---- The handlers a replayed id may reach ---- */

/* The stock handlers a replayed id may reach; anything else under a replay id fails closed. The last, weapon
 * groups, for the UI replay only. pnat_use_image makes the pointers (image + RVA). */
static const unsigned pstk_handlers[] = {0xd86c80, 0xd870b0, 0xd87f70, 0x71bac0, 0x71c640, 0xaf1db0};
#define PSTK_WGROUP_HANDLER 5u
_Static_assert(PSTK_COUNT(pstk_handlers) == PSTK_HANDLERS, "PSTK_HANDLERS: the handler count");
_Static_assert(PSTK_WGROUP_HANDLER < PSTK_HANDLERS, "PSTK_WGROUP_HANDLER: weapon groups handler index");
static const void *pstk_handler_ptrs[PSTK_HANDLERS];
static int pstk_handler_ok(const void *handler) {
    for (unsigned i = 0; i < PSTK_HANDLERS; i++) {
        if (handler && handler == pstk_handler_ptrs[i]) {
            return 1;
        }
    }
    return 0;
}
