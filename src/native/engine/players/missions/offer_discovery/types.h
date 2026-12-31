/* Offer discovery, part: X4's code it uses (9.00: the routine, its two predicates, the memory add, the
 * layouts), its own offsets and the entry's head (C in both builds: the tests read them). */

#define OFD_FN 0x114f180u              /* (offer entry) -> listed; changes the player's offer memory */
#define OFD_FN_SIZE 0x132u
#define OFD_FN_SHA "a6cb301e3c1dd47e84de7c38795189f1a13177f129ee1c26827623a11114fac9"
#define OFD_ANCESTOR 0x114f0f0u /* (entry): one of the offer's spaces is an ancestor of X4's player */
#define OFD_ANCESTOR_SIZE 0x5eu
#define OFD_ANCESTOR_SHA "e666373e7cb4fae278c5f2e46f3854210593dd6735cf51411e4aee46b0e8ef0c"
#define OFD_SEEN 0x114efd0u /* (entry): no place or radius, or X4's player within the radius in its sector */
#define OFD_SEEN_SIZE 0x11fu
#define OFD_SEEN_SHA "aa2a2bd787aa70bc7134854430e357d89ec942adcbfde1c759894961ae51826a"
#define OFD_ADD 0x72b060u /* (player, entry, 1): into the memory, PlayerDiscoveredMissionOfferEvent posted */
#define OFD_ADD_SIZE 0xe6u
#define OFD_ADD_SHA "75c9e33ce11733528de1fc70c1e00c0da49756de4ed28535f0d98876c342953d"
/* the universe record and its player (players/slots/virtual_players.h VPS_SINGLETON) */
#define OFD_UNIVERSE 0x3d198f8u
#define OFD_PLAYER 0x230u
#define OFD_MEMORY 0x890a0u /* the player's offer memory */
#define OFD_MEMORY_HAS 0x30u /* the memory's vtable slot: has(memory, offer ID) */
#define OFD_IS_CLASS 0x11e8u /* a component's vtable: IsClass(component, class) */
#define OFD_PLACE_CLASS 0x5fu
#define OFD_FLAG 0x2e0u /* the place's flag (the routine) and the entry's (the exports skip such entries) */
#define OFD_ENTRY_VALID 0x08u
#define OFD_ENTRY_PLACE 0x10u
#define OFD_HEAD 6u /* the entry's first two instructions, moved to the trampoline */
#define OFD_STUB 0x00u /* on the page: the jump to ofd_entry */
#define OFD_TRAMPOLINE 0x20u /* on the page: the entry's first instructions, then the jump back into X4 */
/* UniverseMapBehavior's accepted-mission cache builder (9.00: 0xdd9be0): the loop over MissionManager->missions.
 * 0xdd9e7e..0xdd9ec8 (0x4a bytes) has no RIP-relative refs, so its SHA-256 matches both 9.00 and later builds. */
#define OFD_MAP_LOOP 0xdd9e7eu
#define OFD_MAP_LOOP_SIZE 0x4au
#define OFD_MAP_LOOP_SHA "599a807cb249a8f3c85307e9868ab0a627dd9d9b23b9192a7b5091032a0e23c2"
#define OFD_MAP_SITE 0xdd9eb4u /* lea r15,[rdi+r8]; test r15,r15 (7 bytes, right before je +0x309) */
#define OFD_MAP_PATCH 7u
#define OFD_MAP_STUB 0x60u /* on the page: called from OFD_MAP_SITE -> ofd_map_mission(entry) */
#define OFD_MAP_STUB_SIZE 31u
#define OFD_OFFERS_MAX 4096u
#define OFD_PERIOD 30u /* ticks between two passes (one second) */
#define OFD_PHASE 13u
typedef unsigned char (*ofd_fn)(void *entry);
typedef unsigned char (*ofd_add_fn)(void *player, const void *offer, unsigned char says); /* 1: it was new */
typedef unsigned char (*ofd_has_fn)(void *memory, uint64_t id);
typedef unsigned char (*ofd_class_fn)(void *component, unsigned klass);
static const unsigned char ofd_head[OFD_HEAD] = {0x48, 0x89, 0x5c, 0x24, 0x08, 0x57};
static const unsigned char ofd_map_head[OFD_MAP_PATCH] = {0x4e, 0x8d, 0x3c, 0x07, 0x4d, 0x85, 0xff};
