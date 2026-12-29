/* A due event from a slot's player runs inside the scope returned by enter.
 * pilot_death.h sets all four callbacks together. A zero result opens no scope. */
static struct {
    int (*enter)(void *source);
    void (*leave)(int scope);
    void (*forward)(int scope, void *event, double time);
    void (*after)(void *source, void *event, double time);
} event_order_delivery;
#define event_order_scope_enter event_order_delivery.enter
#define event_order_scope_leave event_order_delivery.leave
#define event_order_scope_forward event_order_delivery.forward
#define event_order_scope_after event_order_delivery.after
/* Around X4's delivery of one event: `begin` says 1 when it is a word player 1 said to a mod's scripts, then
 * `end` follows (x4/mission_owners/mods.h sets both). */
static struct {
    int (*begin)(void *source, void *event);
    void (*end)(void);
} event_order_word;
/* Before a delivery, outside every scope (presentation/render/anim_clock.h: the owner's units). */
static void (*event_order_catch_up)(void *source, void *event);
/* Preserve an outer event while a listener delivers a nested event. */
static unsigned char *event_order_now_source, *event_order_now_event;
