/* Pilot foot body, part: the module's types and constants (no variable, no function). */

/* ---- The connect: X4's facts and the state (UI thread; counters interlocked) ---- */

#define PFBODY_CONNECT 0x3d8420u /* 3d8420(component, filter, target, 0) */
#define PFBODY_HOLD 0xd4u /* Component: X4's hold count (3d7851 reads it before the 'removed' kill) */
#define PFBODY_LIFECYCLE 0xd3u /* Component: 1 dying, 2 dead */
#define PFBODY_CAMERA 0x4e8u /* Player: its camera (702f40 makes one at 71a560 when NULL) */
#define PFBODY_CAMERAS 0x3c8u /* Universe: +0x3c8 and +0x3d0, the cameras 71a560/97df60 set to the new one */
#define PFBODY_CAMERA_SIZE 0x920u /* a camera's allocation in 71a560 */
#define PFBODY_FILTER 0x2f60e70u /* the filter object 716670 passes (lea rdx at 71673b) */
#define PFBODY_FILTER_VTABLE 0x2b9ec18u /* U::TemplateConnectionFilterByIsPlayerSlot */
typedef void (*pfbody_connect_fn)(void *, const void *, void *, void *);
#define PFBODY_SETTLE 24u /* ticks everyone sits before the bodies come back */

/* ---- The kill guard's site ---- */

#define PFBODY_KILL_RVA 0x3e5240u /* U::Component::KillRecursive */
#define PFBODY_KILL_SITE 0x3e525bu /* its first call: call [rax+0x1408], spare this one (1: return at once) */
#define PFBODY_KILL_SLOT (0x1408u / 8u)
#define PFBODY_KILL_STUB 0xc0u /* on the slots' near page, after the foot update's (0xa0) */

/* ---- The "in the universe" mark ---- */

#define PFBODY_PLACED 0xd1u /* Component: in the universe (3d9620 reads it, 3d9460 sets it) */
#define PFBODY_MARK 0x3d9460u /* (component, flag): the byte, down its children */
typedef void (*pfbody_mark_fn)(void *, unsigned char);
/* An event delivered inside the body guard (pfbody_guarded): (player, context). */
typedef void (*pfbody_delivery_fn)(void *player, void *context);

/* ---- A parked player's attention ---- */

#define PFBODY_ATTENTION_FN 0x3d5660u
typedef void (*pfbody_attention_fn)(void *, int);

/* ---- A walking slot's controller step and its room ---- */

#define PFBODY_FPC_STEP 0xd81340u
#define PFBODY_FPC_STEP_SLOT 33u
#define PFBODY_ROOM_ENTRY 0x2b32a68u /* U::Player vtable 0x2b329a8 slot 24 */
#define PFBODY_ROOM_HANDLER 0x55d2a0u
#define PFBODY_ROOM_SIZE 0x26bu
#define PFBODY_ROOM_SHA "5a8c319516da4770543b273560bebaf077560c4b5899a7a5f359f87ae4515234"
/* its first 0x40 bytes */
#define PFBODY_FPC_STEP_SHA "8bff03d7d9524cb6dd80ac624dcb5f56f9319c9de1ef70af008f3b4d32892cc7"
#define PFBODY_FPC_REBASE 0xd81b00u /* FirstPersonController vfunc 34: (controller, old parent, new parent) */
#define PFBODY_FPC_REBASE_SLOT 34u
#define PFBODY_FPC_REBASE_SIZE 0x1dbu
#define PFBODY_FPC_REBASE_SHA "36dc0103859be5aa034359b49f0d406acdb9c32044f9d0ebdede9e29e97e66e8"
typedef void (*pfbody_room_fn)(void *self, void *target, double time, void *room, void *extra,
                               unsigned char a, unsigned char b);
typedef void (*pfbody_rebase_fn)(void *controller, void *from, void *to);

/* ---- Player::ChangeParent (vfunc 0x1380) camera guard ---- */

#define PFBODY_PARENT_SLOT_OFFSET 0x1380u /* U::Player vtable slot 624: Player::ChangeParent */
#define PFBODY_PARENT_ENTRY (X4_RVA_PLAYER_VTABLE + PFBODY_PARENT_SLOT_OFFSET) /* 0x2b33d28u on 9.00 */
#define PFBODY_PARENT_HANDLER X4_RVA_PLAYER_CHANGE_PARENT /* 0x702f40u */
typedef void (*pfbody_parent_change_fn)(void *self, void *old_parent, void *old_conn, void *new_parent,
                                        void *new_conn, unsigned char flag);
typedef void (*pfbody_set_camera_fn)(void *camera);

/* A lift press latches the ship room. Enter it before the next drive and remember the floor afterwards. */
static int pflift_room_hold(unsigned k, unsigned char *old, unsigned char *room);
static void pflift_drive_before(unsigned k);
static void pflift_drive_after(unsigned k, unsigned char *fpc);
