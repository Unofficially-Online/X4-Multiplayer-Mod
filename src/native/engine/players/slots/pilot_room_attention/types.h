/* players/slots/pilot_room_attention: X4's room compute, SetAttention and the room vtables, their pins, the
 * levels and offsets (both builds: the tests and the kept C part read them). */

#define PRAT_ROOM_COMPUTE X4_RVA_ROOM_COMPUTE_ATTENTION /* U::Room::vfunc703: a room's attention */
#define PRAT_ROOM_COMPUTE_SIZE 0x180u
#define PRAT_ROOM_COMPUTE_SHA "61ccd72154b8d25d246bb3832ae056b500c6c40ed942ed9e44db05b8841df146"
/* SetAttention(component, level): level 1 recomputes (slot 703) when +0xd1 is set */
#define PRAT_SET_ATTENTION X4_RVA_COMPONENT_SET_ATTENTION
/* its first chunk, as view_points.h pins it (the join swaps its two posts) */
#define PRAT_SET_ATTENTION_SIZE 0x64u
#define PRAT_SET_ATTENTION_SHA "8e948a0788bbacca91415cb51e228e73bc416c608d2398b07f05312fb19b56eb"
#define PRAT_SLOT 703u
#define PRAT_INROOM 11
#define PRAT_ATTENTION X4_OFF_COMPONENT_ATTENTION /* Component: its attention level */
#define PRAT_LIVE X4_OFF_COMPONENT_IN_UNIVERSE /* Component: X4 recomputes its attention (3d5671) */
#define PRAT_PARENT X4_OFF_COMPONENT_PARENT
#define PRAT_DEPTH 32u
/* Slot 702 reports whether the child computes its own attention. */
#define PPAT_OWN (702u * 8u)
#define PPAT_STACK 0x320u /* Entity's AI call stack */
#define PPAT_STACK_TOP X4_OFF_AI_CALL_STACK_CONTEXT_OWNER
#define PPAT_CONTEXT_LEVEL 0x128u /* level that selected the running script block */
#define PPAT_CONTEXT_WAKE X4_OFF_AI_SCRIPT_CONTEXT_WAKE_MASK
typedef int32_t (*prat_compute_fn)(void *room);
/* determinism/attention/view_points/view_points.h: [rva, rva+size) at base with its own patched sites read as
 * X4's; 0 a site holds anything else. */
static int view_as_original(const unsigned char *base, unsigned rva, unsigned size, unsigned char *copy);
typedef void (*prat_set_fn)(void *component, int level);
/* U::Room, U::Cockpit, U::ControlRoom, U::DockingBay: every room class whose slot 703 is 0x76e520. A
 * landing pad is a room too: the transporter puts a player into the booth at its edge, and below inroom
 * that booth has no floor (docs/native/history/pilot_room_attention.md, 25 Dec). */
static const uint32_t prat_vtables[] = {0x2b26a78u, 0x2aa0628u, 0x2a8adf8u, 0x2ad9ca0u};
#define PRAT_VTABLES (sizeof(prat_vtables) / sizeof(*prat_vtables))
#define PRAT_BAY 3u /* the landing pad's place in the list */
