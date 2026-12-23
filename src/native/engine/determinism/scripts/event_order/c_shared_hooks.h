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
/* Before a delivery, outside every scope (presentation/render/anim_clock.h: the owner's units). */
static void (*event_order_catch_up)(void *source);
/* Preserve an outer event while a listener delivers a nested event. */
static unsigned char *event_order_now_source, *event_order_now_event;
