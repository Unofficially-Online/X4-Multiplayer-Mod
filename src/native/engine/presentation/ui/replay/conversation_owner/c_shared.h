/* Conversation owner, part kept in C in both builds (tests read it; the Rust reads it through imports): the
 * four conversation events' vtables, type and dispatch functions. */

static const struct {
    unsigned vtable, type, dispatch;
    const char *name;
} cvo_events[CVO_EVENTS] = {{0x2ba7f30u, 0x7c7610u, 0x9c6df0u, "started"},
                            {0x2ba7e18u, 0x7c7ba0u, 0x9c7040u, "next_section"},
                            {0x2ba7e88u, 0x5be920u, 0x9c7410u, "returned"},
                            {0x2ba7e50u, 0x7c8470u, 0x9c7680u, "finished"}};

/* conversation_owner/c_kept_stand.h */
static int cvo_talk_local(void);
static int cvo_talk_keeps(unsigned slot);

#include "x4/conversation_owner/start.h"
