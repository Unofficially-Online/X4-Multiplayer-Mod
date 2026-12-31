/* Highway players, part: the X4 facts, the fifteen sites and the function pins, the kinds, the record and
 * the function table types (included first by highway_players.h, and by rust.h when the module is Rust). */

/* ---- X4 facts and the fifteen sites ---- */

#define HWP_STOP_REASON 237u
#define HWP_HIGHWAY_VT X4_RVA_HIGHWAY_VTABLE /* U::Highway */
#define HWP_SCENE X4_OFF_HIGHWAY_SCENE /* Highway: its HighwayScene */
#define HWP_CAMERA_CTRL 0x9f9da0u /* the camera anchor's controllable (rcx unused, rdx out) */
#define HWP_PLAYER_SHIP X4_RVA_UNIVERSE_PLAYER_OUTERMOST_SHIP /* X4's player's ship (rdx out) */
#define HWP_PLAYER_ID 0x9f9800u /* X4's player's controllable's runtime ID (returned) */
/* A ship out of the scene's traffic (rcx the scene, rdx the ship). Not pinned here: the pinned blocks end before
 * X4's calls of it; its address comes from the table of builds. */
#define HWP_LEAVE_SCENE X4_RVA_HIGHWAY_SCENE_REMOVE_TRAFFIC
/* A ship into the scene's traffic (rcx the scene, rdx the ship), and the one call of it in X4's change of a player's
 * parent (0x702f40, pinned by players/on_foot/pilot_foot_body): the ship that player has left. */
#define HWP_ADD_SCENE X4_RVA_HIGHWAY_SCENE_ADD_TRAFFIC
#define HWP_HAND_SITE 0x7034efu
#define HWP_PAGE 0x1000u
#define HWP_TRAMP 32u /* bytes per trampoline */
#define HWP_DEPTH 12u
#define HWP_RECORDS 16u
/* The site at which HighwayScene slot 684 asks who rides, and X4's level of a highway from which on it has a scene. */
#define HWP_SITE_IN_SCENE 1u
#define HWP_SCENE_LEVEL 8
enum {
    HWP_KIND_CAMERA = 0,
    HWP_KIND_SHIP = 1,
    HWP_KIND_ID = 2
};
enum {
    HWP_CTX_OBJECT = 0,
    HWP_CTX_CONTROLLER = 1,
    HWP_CTX_ADD = 2,
    HWP_CTX_REMOVE = 3,
    HWP_CTX_ID = 4
};
/* mov: the context into r8 (camera, ship kinds) or rdx (the ID kind); mov2: the highway into r9 (add,
 * remove), else none. */
typedef struct {
    unsigned site, target;
    unsigned char kind, ctx, mov[3], mov2[3];
    unsigned block, block_size;
    const char *block_sha;
} hwp_site;
/* The sites in order: 0 HighwayScene slot 674: rsi the scene; 1 HighwayScene slot 684: rdi the scene; 2
 * HighwayBooster slot 870: rbp the booster; 3 0x5ef2c0, the speed scale: rbp the scene; 4 0x5f1110, the
 * boosters: r13 the scene; 5 HighwaySceneController slot 6: rbx; 6 HighwaySceneController slot 7: rbx; 7
 * HighwayShipController slot 6: rsi; 8 HighwayShipController slot 7: rdi; 9 the traffic density 0x5ef820:
 * r15 the scene; 10 Highway slot 129: rbx the ship, rsi the highway; 11 Highway slot 130: rbx the ship,
 * rsi the highway; 12 Highway slot 701: rdi each ship, rsi the highway; 13 the flight model's start: rdi
 * the ship's ID; 14 the flight model's step: rbx the ship's ID. */
static const hwp_site hwp_sites[] = {{0x5edf47u,
                                      HWP_CAMERA_CTRL,
                                      HWP_KIND_CAMERA,
                                      HWP_CTX_OBJECT,
                                      {0x4c, 0x8b, 0xc6},
                                      {0},
                                      0x5edf24u,
                                      0x28u,
                                      "baec322ba8ad3475203b364ccfef48ed2c012f745bfe984b1ba88b80aa5111c4"},
                                     {0x5ee8ceu,
                                      HWP_CAMERA_CTRL,
                                      HWP_KIND_CAMERA,
                                      HWP_CTX_OBJECT,
                                      {0x4c, 0x8b, 0xc7},
                                      {0},
                                      0x5ee8c0u,
                                      0x20u,
                                      "d719c5b990a56ff998c1652b3ca08655710c485a736a5cc7d189ec34378224c0"},
                                     {0x5ec5ccu,
                                      HWP_CAMERA_CTRL,
                                      HWP_KIND_CAMERA,
                                      HWP_CTX_OBJECT,
                                      {0x4c, 0x8b, 0xc5},
                                      {0},
                                      0x5ec4a0u,
                                      0x131u,
                                      "9c56bd87488ce07eaa859b7eeba7a97f8dcb5ba6d97788e2dace949c5b053c96"},
                                     {0x5ef31du,
                                      HWP_CAMERA_CTRL,
                                      HWP_KIND_CAMERA,
                                      HWP_CTX_OBJECT,
                                      {0x4c, 0x8b, 0xc5},
                                      {0},
                                      0x5ef2f9u,
                                      0x29u,
                                      "80c1a7b986e4a5649f07e2833289fabeb9ec393204d47c8cc294f8938eb6f7f4"},
                                     {0x5f155fu,
                                      HWP_CAMERA_CTRL,
                                      HWP_KIND_CAMERA,
                                      HWP_CTX_OBJECT,
                                      {0x4d, 0x8b, 0xc5},
                                      {0},
                                      0x5f1549u,
                                      0x1bu,
                                      "8ba3c932742b78fcf6eb74e9c05b10cfae84d0542c3505eca09946f8a06afc51"},
                                     {0xda0a6du,
                                      HWP_CAMERA_CTRL,
                                      HWP_KIND_CAMERA,
                                      HWP_CTX_CONTROLLER,
                                      {0x4c, 0x8b, 0xc3},
                                      {0},
                                      0xda0a38u,
                                      0x3au,
                                      "7f953016e07d8be767b24d46947856aa8182bfb6a737a970da108256469dfdf3"},
                                     {0xda0cf6u,
                                      HWP_CAMERA_CTRL,
                                      HWP_KIND_CAMERA,
                                      HWP_CTX_CONTROLLER,
                                      {0x4c, 0x8b, 0xc3},
                                      {0},
                                      0xda0cdcu,
                                      0x1fu,
                                      "138b539588ea94661ec8c4c98df5a106163682ad007438e289a9f5463e139c42"},
                                     {0xda0ff1u,
                                      HWP_CAMERA_CTRL,
                                      HWP_KIND_CAMERA,
                                      HWP_CTX_CONTROLLER,
                                      {0x4c, 0x8b, 0xc6},
                                      {0},
                                      0xda0fe5u,
                                      0x11u,
                                      "13d564ae30505f9787f6f760c974938281beb4361ec5c01028c0216e869cb38d"},
                                     {0xda161bu,
                                      HWP_CAMERA_CTRL,
                                      HWP_KIND_CAMERA,
                                      HWP_CTX_CONTROLLER,
                                      {0x4c, 0x8b, 0xc7},
                                      {0},
                                      0xda1618u,
                                      0x08u,
                                      "03a2c15e5008bfada9ba69a491b900c809a2b7be22b25b2b5f931eb4980143f2"},
                                     {0x5efab4u,
                                      HWP_PLAYER_SHIP,
                                      HWP_KIND_SHIP,
                                      HWP_CTX_OBJECT,
                                      {0x4d, 0x8b, 0xc7},
                                      {0},
                                      0x5efaadu,
                                      0x13u,
                                      "a0aca229d01c07ae66356c79d7fe6332ab276669a3df6e3df21532fe4dcc7da8"},
                                     {0x5ff984u,
                                      HWP_PLAYER_SHIP,
                                      HWP_KIND_SHIP,
                                      HWP_CTX_ADD,
                                      {0x4c, 0x8b, 0xc3},
                                      {0x4c, 0x8b, 0xce},
                                      0x5ff979u,
                                      0x16u,
                                      "e177551f3cf991412849a193fa21f3ec754644635fd5fd2b29d4730da7d8b1ef"},
                                     {0x5ffa49u,
                                      HWP_PLAYER_SHIP,
                                      HWP_KIND_SHIP,
                                      HWP_CTX_REMOVE,
                                      {0x4c, 0x8b, 0xc3},
                                      {0x4c, 0x8b, 0xce},
                                      0x5ffa44u,
                                      0x10u,
                                      "f7c6361fc4e45f71554323a7931a44d7427503bc2f41ce8fa9e280be7a798fa0"},
                                     {0x5ffc70u,
                                      HWP_PLAYER_SHIP,
                                      HWP_KIND_SHIP,
                                      HWP_CTX_ADD,
                                      {0x4c, 0x8b, 0xc7},
                                      {0x4c, 0x8b, 0xce},
                                      0x5ffc6cu,
                                      0x16u,
                                      "8dd4294c73231a3b9c091aa7b52d25af1974be1e90f2715325eac516f51d01bc"},
                                     {0xeb09a4u,
                                      HWP_PLAYER_ID,
                                      HWP_KIND_ID,
                                      HWP_CTX_ID,
                                      {0x48, 0x8b, 0xd7},
                                      {0},
                                      0xeb0995u,
                                      0x1eu,
                                      "594e043c3a45521793bd8cdd2033c7202dab10a7e7515d47ff15d3d7d79d6a29"},
                                     {0xeb1048u,
                                      HWP_PLAYER_ID,
                                      HWP_KIND_ID,
                                      HWP_CTX_ID,
                                      {0x48, 0x8b, 0xd3},
                                      {0},
                                      0xeb1039u,
                                      0x1du,
                                      "b66fa04e14632869d5330bf1c9b91e4fe31e4e1838f640d3820b209b9f4d7105"}};
#define HWP_SITES (sizeof(hwp_sites) / sizeof(*hwp_sites))
static const struct {
    unsigned rva, size;
    const char *sha;
} hwp_fn_pins[] = {
        {HWP_CAMERA_CTRL, 0x10bu, "ed4a7c81450163592f2afd81d87ac3735f1da93b476f23a91baf0e1b53c04023"},
        {HWP_PLAYER_SHIP, 0xd0u, "abfeb77ed86db4c268b0bbcb5d08c0a55e74652b87ecd88f7761bdd3791526ff"},
        {HWP_PLAYER_ID, 0x150u, "3c5bd05017da5469bc73bfd7cd4a5e1571f0fffb8db98bb6e6d80eef958a5650"}};
typedef void **(*hwp_out_fn)(void *, void **);
typedef uint64_t (*hwp_id_fn)(void *);
typedef void (*hwp_leave_fn)(void *, void *);

typedef struct {
    unsigned char *highway, *ship;
    uint64_t id;
} hwp_record;
/* X4's functions the rules call and the highway vtable they compare, or a test's (filled at the pins). */
typedef struct {
    hwp_out_fn camera, ship;
    hwp_id_fn id;
    const unsigned char *highway_vt;
    hwp_leave_fn leave_scene;
} hwp_fns;
