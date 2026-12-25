/* UI compslot, part: the comm key (kept C in both builds). X4's handler of the key starts the talk with the target's
 * pilot on this PC only. Here X4 is asked whether the player may talk to the target now; the talk itself goes the way
 * of a person clicked on foot: the Lua core's next frame starts it as this player's for everybody (S.talk_click). When
 * X4 says no its handler runs: it starts nothing and makes its 'not possible' sound on this PC.
 * Turn on: with the UI replay's conversation family (session default). Status: comm_keys= in the item_keys part of the
 * PILOT_INPUTS row. History: docs/native/history/ui_compslot.md */

#define UICS_COMM_KEY 0x81
#define UICS_COMM_HANDLER 0x3570d0u /* registered for the key while X4 offers the talk */
#define UICS_COMM_OFFERED 0x38f0710u /* pointer to the offered action */
#define UICS_COMM_TARGET 0x391f440u /* pointer to the player's target */
#define UICS_COMM_MAY 1u /* the action's vtable: (action, target) -> it can be done now */
#define UICS_COMM_PARTNER 0x72b150u /* (out, target): who answers for a target */

typedef unsigned char (*uics_comm_may_fn)(void *action, void *target);
typedef void *(*uics_comm_partner_fn)(void **out, void *target);
static uics_comm_may_fn uics_comm_may_test;
static uics_comm_partner_fn uics_comm_partner_test;
static volatile LONG64 uics_comm_asked, uics_comm_refused, uics_comm_lost;

static int uics_comm_on(void) {
    return uics_armed && (uirep_families & UIREP_FAMILY_CONVERSATION) != 0;
}
/* 1: X4's handler must not run. pilot_stock's local dispatch, the UI thread. */
static int uics_comm_key(const void *handler, int id) {
    void *action = NULL, *target = NULL, *partner = NULL;
    void **vtable = NULL;
    uint64_t person = 0;
    if (id != UICS_COMM_KEY || !uics_comm_on() || !handler ||
        handler != (const void *)X4B(pnat_base, UICS_COMM_HANDLER)) {
        return 0;
    }
    if (!read_local(X4B(pnat_base, UICS_COMM_OFFERED), &action, 8) || !action ||
        !read_local(X4B(pnat_base, UICS_COMM_TARGET), &target, 8) || !target ||
        !read_local(action, &vtable, 8) || !vtable) {
        InterlockedIncrement64(&uics_comm_refused);
        return 0;
    }
    const uics_comm_may_fn may =
            uics_comm_may_test ? uics_comm_may_test : (uics_comm_may_fn)vtable[UICS_COMM_MAY];
    if (!may(action, target)) {
        InterlockedIncrement64(&uics_comm_refused);
        return 0;
    }
    (uics_comm_partner_test
             ? uics_comm_partner_test
             : (uics_comm_partner_fn)(void *)X4B(pnat_base, UICS_COMM_PARTNER))(&partner, target);
    if (!partner || !x4_component_read_runtime_id_at(partner, &person, 8) || !person) {
        InterlockedIncrement64(&uics_comm_lost); /* X4 would talk on this PC alone: nothing */
        return 1;
    }
    uics_talk = person;
    InterlockedIncrement64(&uics_talks);
    InterlockedIncrement64(&uics_comm_asked);
    return 1;
}
