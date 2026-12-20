/* Pilot present, part: a walking slot's on-foot state in the scope (its interactables and the floor of its
 * first-person controller), and the player inventory pointer swapped for every seated or walking guest slot
 * in scope.h. */

/* ---- A walking slot's interactables and floor; guest player inventory state ---- */

/* While this client's slot walks, the scope puts P_k's interactables list on X4's player (independent of
 * whether player 1 is currently on foot or seated) and, when player 1 holds a first-person controller,
 * puts P_k's floor words into it so the actions X4 offers (a transporter terminal, a station's control
 * panel) test slot k's player. P_k's inventory pointer (PRES_FOOT_INVENTORY) is swapped unconditionally in
 * pres_enter/pres_leave for pres_slot >= 2 so seated HUD/UI checks read slot k's inventory too. Slot 1's
 * go back at the exit; a word changed in a scope is counted (foot=scopes/moved) and carried nowhere. */
#define PRES_FOOT_LIST 0x8a698u /* Player: the interactables list (head, count) */
#define PRES_FOOT_INVENTORY 0x398u /* Player: its inventory */
#define PRES_FOOT_LIST_SIZE 16u
#define PRES_FOOT_FLOOR 0x380u /* FirstPersonController: component, part, component id, part */
#define PRES_FOOT_FLOOR_SIZE 0x20u
static unsigned char pres_foot_list_saved[PRES_FOOT_LIST_SIZE], pres_foot_floor_saved[PRES_FOOT_FLOOR_SIZE],
        *pres_foot_ctl;
static unsigned pres_foot_list_at,
        pres_foot_floor_at; /* 0: off; the two offsets with the real image (pres_use_image), a test's own */
static unsigned pres_foot_inventory_at; /* 0: off; PRES_FOOT_INVENTORY with the real image */
static unsigned char *pres_foot_inventory_saved;
static int pres_inventory_open;
static int pres_foot_open; /* bit 0: PRES_FOOT_LIST swapped, bit 1: PRES_FOOT_FLOOR swapped */
static volatile LONG64 pres_foot_scopes, pres_foot_moved;
static void pres_foot_enter(unsigned char *p1, const pslot_slot *s, unsigned k) {
    unsigned char *fpc = s->walking ? pfslot_walking_fpc(k) : NULL, *ctl = NULL;
    void *vt = NULL;
    pres_foot_open = 0;
    pres_foot_ctl = NULL;
    if (!s->walking || !fpc) {
        return;
    }
    if (pres_foot_list_at) {
        memcpy(pres_foot_list_saved, p1 + pres_foot_list_at, PRES_FOOT_LIST_SIZE);
        memcpy(p1 + pres_foot_list_at, s->player + pres_foot_list_at, PRES_FOOT_LIST_SIZE);
        pres_foot_open |= 1;
    }
    if (pres_foot_floor_at && read_local(p1 + PEYE_MOVEMENT, &ctl, 8) && ctl && ctl != fpc &&
        read_local(ctl, &vt, 8) && (vt == (void *)peye_fpc_stock || vt == (void *)&peye_vt[1])) {
        memcpy(pres_foot_floor_saved, ctl + pres_foot_floor_at, PRES_FOOT_FLOOR_SIZE);
        memcpy(ctl + pres_foot_floor_at, fpc + pres_foot_floor_at, PRES_FOOT_FLOOR_SIZE);
        pres_foot_ctl = ctl;
        pres_foot_open |= 2;
    }
    if (pres_foot_open) {
        InterlockedIncrement64(&pres_foot_scopes);
    }
}
static void pres_foot_leave(unsigned char *p1, const pslot_slot *s) {
    const int open = pres_foot_open;
    if (!open) {
        return;
    }
    pres_foot_open = 0;
    if (open & 1) {
        if (memcmp(p1 + pres_foot_list_at, s->player + pres_foot_list_at, PRES_FOOT_LIST_SIZE)) {
            InterlockedIncrement64(&pres_foot_moved);
        }
        memcpy(p1 + pres_foot_list_at, pres_foot_list_saved, PRES_FOOT_LIST_SIZE);
    }
    if (open & 2) {
        memcpy(pres_foot_ctl + pres_foot_floor_at, pres_foot_floor_saved, PRES_FOOT_FLOOR_SIZE);
        pres_foot_ctl = NULL;
    }
}
