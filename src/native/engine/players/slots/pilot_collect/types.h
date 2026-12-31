/* players/slots/pilot_collect: X4's handlers, their pins, sound calls and vtable entries; the kinds
 * (both builds: the tests and the kept C part read them). */

#define PKUP_SOUND 0x14e8ec0u /* the sound start (players/slots/pilot_present.h PRES_SOURCE) */
#define PKUP_OCCUPIED 0x55b150u /* (player, out): the player's occupied ship */
#define PKUP_OCCUPIED_SIZE 0x111u
#define PKUP_OCCUPIED_SHA "dd70be4494461ad9d35c55a1a413f1cdfc5c7bdd348974df2928f4853a1d2522"
#define PKUP_SHIP_DATA 0x328f30u /* (macro): a ship macro's data */
#define PKUP_SHIP_DATA_SIZE 0xc1u
#define PKUP_SHIP_DATA_SHA "a8ab768cb684798727ee8e517fce83e2ca8b06e0bde227fea205309d2568afa9"
#define PKUP_SHIP_KIND 0x1410u /* the data's kind: 6 a deployable ship (Ship::vfunc539 at 0x7ce818) */
#define PKUP_SHIP_DEPLOYABLE 6
#define PKUP_MACRO 0x60u /* a component's macro */
#define PKUP_PARENT 0x70u
#define PKUP_DEPTH 8u
#define PKUP_ENTRIES 6u
#define PKUP_FLAG 0x410u /* a deployable's byte X4's handler asks first (+0x1560 returns it): set, no take */
#define PKUP_OWNER 0x1620u /* vtable: the owner faction */
#define PKUP_PLAYER_FACTION 0x38f4bd0u /* the player faction */
typedef void (*pkup_touch_fn)(void *self, void *other, double time, void *toucher, uint64_t a5, uint64_t a6,
                              uint64_t a7, uint64_t a8, uint64_t a9, uint64_t a10, uint64_t a11,
                              uint64_t a12);
typedef uint64_t (*pkup_sound_fn)(void *, void *, void *, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t,
                                  uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t, uint64_t);
enum {
    PKUP_NAV = 0,
    PKUP_PROBE,
    PKUP_SAT,
    PKUP_TOWER,
    PKUP_WARES,
    PKUP_LEARN, /* blueprints and data: what is in them goes to a player, not into a hold */
    PKUP_KINDS
};
typedef struct {
    const char *name;
    unsigned target; /* X4's slot 539 handler of these classes */
    unsigned pin, pin_size;
    const char *pin_sha; /* the bytes of it this module relies on */
    unsigned sound; /* its "collect_drop" call (0: presentation/ui/local_audio.h's) */
    unsigned entries[PKUP_ENTRIES]; /* slot 539 of each vtable that holds it (0: none) */
    int ship; /* 1: only a touched ship of the deployable kind */
} pkup_kind;
static const pkup_kind pkup_kinds[PKUP_KINDS] = {
        [PKUP_NAV] = {"nav",
                      0x6b6600u,
                      0x6b6600u,
                      0x33eu,
                      "4cacd4f096df372ebc3d9a6f0749478f57fef018abaae1d9650cdaf288cbf52c",
                      0x6b67f0u,
                      {0x2b3e020u},
                      0}, /* U::NavBeacon */
        [PKUP_PROBE] = {"probe",
                        0x76b3e0u,
                        0x76b3e0u,
                        0x33eu,
                        "674560425de9f4628b4497b16d2ceda897d2254be1e8ba6bf1d6a04ab252be9e",
                        0x76b5d0u,
                        {0x2b29988u},
                        0}, /* U::ResourceProbe */
        [PKUP_SAT] = {"sat",
                      0x778580u,
                      0x778580u,
                      0x33eu,
                      "2d05f093579bcb9da9c0128727db1558daeb304676e2241d0e111c8af6d70909",
                      0x778770u,
                      {0x2b23958u},
                      0}, /* U::Satellite */
        /* Ship::vfunc539: the kind test and the deployable branch 0x7ce80f..0x7ce9d0 (the sound's call after it) */
        [PKUP_TOWER] = {"tower",
                        0x7ce490u,
                        0x7ce80fu,
                        0x1c1u,
                        "201d7c033f1aa7aeec6bb7b070fd6e1eb3fb1b8c8c88cdebca69d899f145ab1c",
                        0x7ce9d0u,
                        {0x2b85b70u, 0x2b7e810u, 0x2b80f90u, 0x2b83518u, 0x2b9d0d0u, 0x2b9ab60u},
                        1}, /* U::Ship, XS, S, M, L, XL */
        /* Collectable::vfunc539 up to its collect sound 0x3cbdc3 (presentation/ui/local_audio.h's two sites follow) */
        [PKUP_WARES] = {"wares",
                        0x3cbba0u,
                        0x3cbba0u,
                        0x223u,
                        "106f2f32e03c5860af84967793e4b26dbe65cd830023d69e0ab56a0ead00e2d2",
                        0u,
                        {0x2a96600u},
                        0}, /* U::CollectableWares */
        /* the same handler; the takes 0x3cf6c0 and 0x3d0800 ask for X4's player: its company, its list of blueprints */
        [PKUP_LEARN] = {"learn",
                        0x3cbba0u,
                        0x3cbba0u,
                        0x223u,
                        "106f2f32e03c5860af84967793e4b26dbe65cd830023d69e0ab56a0ead00e2d2",
                        0u,
                        {0x2a989e0u, 0x2a94390u},
                        0}, /* U::CollectableBlueprints, U::CollectableData */
};
