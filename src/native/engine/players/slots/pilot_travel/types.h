/* Pilot travel, types: the routines, the fifteen call sites with their pinned blocks, the pins, the cruise's
 * numbers; shared by the C module, its kept C parts and its Rust shell (players/slots/pilot_travel.h). */

#define PTRV_STOP_REASON 238u
#define PTRV_START 0x6d8bf0u
#define PTRV_STOP 0x6d9190u
#define PTRV_DISRUPT 0x6d9600u
#define PTRV_PLAYER_SHIP 0x9f7860u
#define PTRV_PAGE 0x1000u
#define PTRV_TRAMP 16u
#define PTRV_ROWS 16u
enum {
    PTRV_KIND_START = 0,
    PTRV_KIND_STOP = 1,
    PTRV_KIND_DISRUPT = 2,
    PTRV_KIND_POST = 3
};
#define PTRV_POST_NOW 0x99a3f0u /* EventSource::PostEvent(source, event, time, immediate) */
#define PTRV_POST_EPSILON 0x2cbe470u /* ...delivers at once what is due before now + this (0.0001 s) */
enum {
    PTRV_OP_CALL = 0,
    PTRV_OP_JMP = 1,
    PTRV_OP_JCC = 2
}; /* e8 rel32, e9 rel32, 0f 84 rel32 */
typedef struct {
    unsigned site, target;
    unsigned char op, kind;
    unsigned block, block_size;
    const char *block_sha;
    unsigned char event_size;
} ptrv_site;
static const ptrv_site ptrv_sites[] = {
        {0x6d0f19u, PTRV_START, PTRV_OP_JCC, PTRV_KIND_START, 0x6d0f00u, 0x20u,
         "42f60e31131c759c6d346f84191549da0286296765cfc95ec5237b1b61a397a8",
         0u}, /* the ship's StartTravelMode event */
        {0xbe4182u, PTRV_START, PTRV_OP_CALL, PTRV_KIND_START, 0xbe4170u, 0x20u,
         "eeb09986ce820f5afd275912af61a74079f8192b7e6c30aac84b6944fa6992fb",
         0u}, /* ForceStartTravelModeAction */
        {0x6d0f36u, PTRV_STOP, PTRV_OP_CALL, PTRV_KIND_STOP, 0x6d0f20u, 0x20u,
         "baafbf833c5a13a4adbb0ec96dfd38d4bdb998609cd956ba124a0f8f1a85a041",
         0u}, /* the ship's StopTravelMode event */
        {0x442b8eu, PTRV_STOP, PTRV_OP_CALL, PTRV_KIND_STOP, 0x442b70u, 0x30u,
         "a405b7d6209f592e4c1eef8cbc9d8bbe2955fd58c580e8e823ac8540222aded9",
         0u}, /* a container's (0x4426b0) */
        {0x7cdf9au, PTRV_STOP, PTRV_OP_CALL, PTRV_KIND_STOP, 0x7cdf80u, 0x20u,
         "70034cba24a285737c1b23a239b4b767cf3679250c12e1638c75c43e21ec55b0", 0u}, /* Ship slot 94 */
        {0x11fc09eu, PTRV_STOP, PTRV_OP_CALL, PTRV_KIND_STOP, 0x11fc080u, 0x30u,
         "decd428968a06a5f20979fd962f9747a255bf189843c84051f3e9ccf36e0caf8",
         0u}, /* a script action (0x11fbfe0) */
        {0x120f924u, PTRV_STOP, PTRV_OP_CALL, PTRV_KIND_STOP, 0x120f910u, 0x20u,
         "6413ee105d73011c5ee3d1b25242d3c9d7efe8841e5188df072db12f6c5fd6c5",
         0u}, /* a script action (0x120bca0) */
        {0x6d0a78u, PTRV_DISRUPT, PTRV_OP_JMP, PTRV_KIND_DISRUPT, 0x6d0a60u, 0x20u,
         "32d4dfc16e9cb314e91c973361974c74d8d21db35c7debf9c53d4d8e286bdbe1",
         0u}, /* Object slot 258: TravelDisabledEvent */
        {0x51fb14u, PTRV_DISRUPT, PTRV_OP_CALL, PTRV_KIND_DISRUPT, 0x51fb00u, 0x20u,
         "cca33ba7684544c5302c60907c00720b9b618c3d73086cdf765b42e488d51d07",
         0u}, /* damage (Destructible 0x51fa70) */
        {0xbe3ebau, PTRV_DISRUPT, PTRV_OP_CALL, PTRV_KIND_DISRUPT, 0xbe3ea0u, 0x20u,
         "7b0880e637cae0202ee22fc807c2e05234ed341f297893a970d46819f35bc6de",
         0u}, /* DisableTravelModeAction */
        {0xd8d570u, PTRV_DISRUPT, PTRV_OP_CALL, PTRV_KIND_DISRUPT, 0xd8d560u, 0x20u,
         "fac9686d3ecc8e53a6fbf44906a20234264b88890e413fe042fb38b46147b55b",
         0u}, /* the player's controller (slot 22) */
        /* the routines' own posts on X4's player (inside slot k's scope: on P_k), handed to the scripts
         * nobody owns after */
        {0x6d8de6u, PTRV_POST_NOW, PTRV_OP_CALL, PTRV_KIND_POST, 0x6d8dd0u, 0x20u,
         "880a782ce813b33046ee7f97ab2fcf2d3668678c7afbf90597d0fec848cc61f7",
         0x18u}, /* the start: TravelModeStarted at once */
        {0x6d8ec7u, PTRV_POST_NOW, PTRV_OP_CALL, PTRV_KIND_POST, 0x6d8eb0u, 0x20u,
         "b9a2cb538c944d3d17374a9345f7c77a21f9b761c5ad8fbc66a67a0ad0979dfe",
         0x20u}, /* the start: TravelModeChargeStarted */
        {0x6d92aeu, PTRV_POST_NOW, PTRV_OP_CALL, PTRV_KIND_POST, 0x6d9290u, 0x30u,
         "bf360aab6cda1bcb0b41627ceea0e630938144d8232c41a26ebfd5e214fd9572",
         0x18u}, /* the stop: TravelModeChargeAborted */
        {0x6d9473u, PTRV_POST_NOW, PTRV_OP_CALL, PTRV_KIND_POST, 0x6d9460u, 0x20u,
         "7e17f89c46afac4eb459bc6e3a7bb4e39dce42a3381dc6b6eab668d7aea70b12",
         0x18u}}; /* the stop: TravelModeStopped */
#define PTRV_SITES (sizeof(ptrv_sites) / sizeof(*ptrv_sites))
static const struct {
    unsigned rva, size;
    const char *sha;
} ptrv_fn_pins[] = {
        {PTRV_START, 0x597u, "9fcdd42e034b1b804c859e25622b57a2c69b0531a209fbc321a1a1fb885a6506"},
        {PTRV_STOP, 0x470u, "9524c110c63b958d6e765b2fc2fa9d2722a5854b2ffe118559aaf438bbdc8cb2"},
        {PTRV_DISRUPT, 0x242u, "ab0e8f2c46d983645cd7df31c277138b66b97ceb9303743b5eba311d8ebf486b"},
        {PTRV_PLAYER_SHIP, 0x80u, "96315d9de27d35313ebffdbd4a99dec44c819a850762d8b01b9d720000606718"},
        {PTRV_POST_NOW, 807u,
         "5ca12a5d17041238645af6d6028c718bb3714cc53e9dd6963769d51827087c0d"}, /* the posts' PostEvent */
        {0x6d0f10u, 0x48u,
         "bed221d50ca1413af479eeccca2a0ba5a7bf9b0fce763dd7c25674417627e072"}, /* the two event thunks */
        {0x6d0a70u, 0x0du, "c06b9a134d2de5ffd098e0297fb5b4dfbc22d28cb1aea568af3fa3700913e91e"},
        {0xed0a60u, 0xafu,
         "6e3f62d881e9286fda6c9810fff0e9c6ab3a275bee2ae61d9a9873c3b8423d9c"}, /* the cruise: speed, roll */
        {0xed09f0u, 0x6bu, "53b77c2e6436a1ed471cd13b843597a59f45a2af38717f479acfe9e589650c53"}};

typedef uintptr_t (*ptrv_fn)(void *ship, double duration); /* the disrupt reads xmm1; the others ignore it */
/* The cruise under a menu: two vtable entries of PlayerAutoPilotBehaviour and what they read. */
#define PTRV_CRUISE_SPEED 0xed0a60u /* U::Path::PlayerAutoPilotBehaviour slot 17: (this, float[8]) -> 0 */
#define PTRV_CRUISE_SPEED_ENTRY 0x2c51b20u
#define PTRV_CRUISE_ROLL 0xed09f0u /* slot 5: (this) -> whether the ship rolls level */
#define PTRV_CRUISE_ROLL_ENTRY 0x2c51ac0u
#define PTRV_CRUISE_OWN 0xf79u /* Agent: flown by a player */
#define PTRV_CRUISE_SHIP 0xef0u /* Agent: its ship */
#define PTRV_CRUISE_TOP 0x364u /* Agent: top speed now */
#define PTRV_CRUISE_ROLL_INPUT 0x2f4b758u
#define PTRV_CRUISE_THROTTLE 0x2f4b760u
#define PTRV_CRUISE_FORWARD 0x2f4b790u
#define PTRV_CRUISE_AUTOROLL 0x2f4b9beu /* the user option */
/* The autopilot (U::Path::PlayerAutoPilotBehaviour2): its slot 5 answers the user option, whoever's ship. */
#define PTRV_AUTO_VTABLE 0x2c4d6d0u
#define PTRV_AUTO_ROLL_SLOT 5u
#define PTRV_AUTO_ROLL 0xed8a00u /* movzx eax, byte [the option]; ret */
