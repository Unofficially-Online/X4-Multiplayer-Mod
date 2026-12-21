/* Conversation owner, part: the module's constants and its function types; it defines no variable and no
 * function. Included first by conversation_owner.h. */

/* ---- Constants and X4 code: the four conversation events ---- */

#define CVO_EVENTS 4u
#define CVO_DISPATCH_SLOT 2u
/* ticks a start holds the conversation while the manager stays idle */
#define CVO_GRACE 150u
/* ticks an answer holds the conversation while nothing starts (about a second) */
#define CVO_ANSWER_GRACE 30u
#define CVO_IDLE 1
#define CVO_FINISHED 3u /* cvo_events' finished event */
#define CVO_ENDED 2u /* ticks after the release in which a finished event is the ended owner's */
typedef uint64_t (*cvo_dispatch_fn)(void *, void *, void *, double); /* (event, listener, source, time) */

/* ---- X4 code: the dialog listener and the conversation menu's call site ---- */

#define CVO_DIALOG_VTABLE 0x2bd2cd0u
#define CVO_DIALOG_SLOT 322u
#define CVO_DIALOG_FN 0xaf5270u
#define CVO_MENU_HOLDER 0x38f52b0u
#define CVO_MENU_SLOT 59u
#define CVO_MENU_CALL 0xbf4569u
#define CVO_MENU_RET 0xbf456fu
#define CVO_IMAGE_SIZE 0x6fa9000u
typedef void (*cvo_dialog_fn)(void *, void *, double);
typedef uint64_t (*cvo_menu_fn)(void *, void *, void *, void *);

#define CVO_MD_PENDING 30u

/* ---- U::Player GetUpEvent vtable hook (slot 537 = 0x706cc0) ---- */

#define CVO_PLAYER_VTABLE 0x2b329a8u
#define CVO_GET_UP_SLOT 537u
#define CVO_GET_UP_FN 0x706cc0u
#define CVO_MAY_STAND_FN 0x716d80u
#define CVO_STAND_UP_FN 0x716e20u
typedef void (*cvo_get_up_fn)(void *, void *);
typedef unsigned char (*cvo_may_stand_fn)(void *);
typedef void (*cvo_stand_up_fn)(void *, unsigned char, unsigned char);
