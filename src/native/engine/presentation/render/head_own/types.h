/* Head own, part: X4's numbers (the head maker, the head drop, the unlink, the walk), the near page's layout,
 * the modes, the function types and the two entries' first bytes. Included first by the umbrella. */

/* ---- X4 sites and the near page ---- */

#define HOWN_STOP_REASON 263u
#define HOWN_MAKE 0xd895a0u /* (controller): a cockpit head on the camera for it, when the camera has none */
#define HOWN_MAKE_PIN 0x40u /* its first bytes (0x40 of 0x29a; a pinned allocation site lies further in) */
#define HOWN_MAKE_SHA "0b59be90a0c73c5ec6bcd16ab2a59764159136aebb00c2b8b4f9bb8eca581509"
#define HOWN_DROP 0xd89840u /* (): the camera's first class 7 link off (a PlayerController's end, 0xd849e3) */
#define HOWN_DROP_SIZE 0x7fu
#define HOWN_DROP_SHA "468d2289030d02b2d7eab8859fc95d1da1540840de540623458f6eee266d4f07"
#define HOWN_UNLINK 0x9828a0u /* (camera, link): a link off the chain and freed (0x675f50) */
#define HOWN_UNLINK_SIZE 0x70u
#define HOWN_UNLINK_SHA "651d156fc90ec1c2f7ca9880b980ef0f3406571dc7f4de6a023d20c9d0632272"
#define HOWN_CAMERA 0x3d0u /* Universe: this client's player camera */
#define HOWN_CHAIN 0x20u /* Camera: the chain's first link */
#define HOWN_OWNER 0x90u /* a CockpitHead link: the PlayerController it sways with */
#define HOWN_CONTROLLER_STATE 0x30u /* a PlayerController: its pathing state, 0 from its end on (0xea5230) */
#define HOWN_CONTROLLER_VTABLE 0x2c39488u /* U::PlayerController */
#define HOWN_ISA_SLOT 3u /* vtable +0x18: IsOfClass(link, class) */
#define HOWN_NEXT_SLOT 20u /* vtable +0xa0: the next link (0xd89840's walk) */
#define HOWN_HEAD_CLASS 7
#define HOWN_LINKS 0x10000u /* the walks' bound: a guard against a loop only (X4's walks have none) */
/* Component: its movement controller (a seated player's ship: its PlayerController) */
#define HOWN_SHIP_CONTROLLER 0x200u
#define HOWN_MAKE_STUB 0x00u /* on this module's own near page */
#define HOWN_MAKE_TRAMPOLINE 0x20u /* d895a0's first instruction, then on at +5 */
#define HOWN_DROP_STUB 0x40u
#include "x4/head_own/sites.h"
enum {
    HOWN_OFF = 0,
    HOWN_ON = 1,
    HOWN_OBSERVE = 2
};
typedef void (*hown_make_fn)(void *controller);
typedef void *(*hown_unlink_fn)(void *camera, void *link);
typedef unsigned char (*hown_isa_fn)(void *link, int cls);
typedef void *(*hown_next_fn)(void *link);
static const unsigned char hown_make_head[5] = {0x48, 0x89, 0x5c, 0x24, 0x08}; /* mov [rsp+8],rbx */
static const unsigned char hown_drop_head[5] = {0x48, 0x83, 0xec, 0x28,
                                                0x48}; /* sub rsp,0x28; the first byte of the load */
