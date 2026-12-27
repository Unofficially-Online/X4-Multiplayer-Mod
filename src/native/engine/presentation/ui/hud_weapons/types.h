/* HUD weapons, part: X4's numbers, the nine call sites, the pins and the test function table the module
 * and its tests share. */

#define HUDW_STOP_REASON 248u
/* the weapon's primary active test: controller class 5, or class 6 with +0xa1 */
#define HUDW_PRIMARY 0x81d530u
#define HUDW_SECONDARY 0x81d590u /* the secondary one: class 6 with +0xa2 */
#define HUDW_REFILL 0x81db10u    /* the lazy refill (gun, now): fills a clip that is due, writes the last shot */
#define HUDW_CONTROLLER 0x318u /* the weapon's shoot controller */
#define HUDW_PLAYER_VTABLE 0x2b7d1a8u /* U::PlayerShootController: its flags are X4's own answer */
#define HUDW_ID 0x08u /* a component's UniverseID */
#define HUDW_GROUPS 0x638u /* the ship's primary groups (vectors of UniverseIDs, 0x18 each) */
#define HUDW_ACTIVE 0x668u /* ... the active one (int32, < 0 none) */
#define HUDW_GROUPS2 0x650u /* the secondary groups */
#define HUDW_ACTIVE2 0x66cu
#define HUDW_UNIVERSE 0x3d198f8u /* g_Universe: +0x230 X4's player */
#define HUDW_PLAYER 0x230u
#define HUDW_PARENT 0x70u
#define HUDW_IS_CLASS 0x11e8u /* component vtable: of class? (this, class) */
#define HUDW_SHIP_CLASS 0x75u /* the readers' occupied ship: the player's first parent of this class */
#define HUDW_DEPTH 16u
#define HUDW_PAGE 0x1000u
#define HUDW_SITES 9u
static const struct {
    unsigned rva, target;
    const char *reader;
} hudw_sites[HUDW_SITES] = {
        {0xb0607fu, HUDW_PRIMARY, "GetPrimaryWeapon"},    {0xb06c9fu, HUDW_SECONDARY, "GetSecondaryWeapon"},
        {0xb07fd9u, HUDW_SECONDARY, "GetWeaponDetails"},  {0xb07fe0u, HUDW_PRIMARY, "GetWeaponDetails"},
        {0xb08479u, HUDW_SECONDARY, "GetWeaponDetails2"}, {0xb08480u, HUDW_PRIMARY, "GetWeaponDetails2"},
        {0xb08949u, HUDW_SECONDARY, "GetWeaponDetails3"}, {0xb08950u, HUDW_PRIMARY, "GetWeaponDetails3"},
        {0x81ddadu, HUDW_REFILL, "reload percent"}}; /* 0x81dd70: the five readers are its only callers */
static const struct {
    unsigned rva, size;
    const char *sha;
} hudw_pins_list[] = {
        {HUDW_PRIMARY, 0x5fu, "369b33693045fe9914da4c91804955073a2725acb7ae048b952e685803fb9e8d"},
        {HUDW_SECONDARY, 0x44u, "d47bf016074ff9fb79ca3549380b57e2c6a02f19d0f2d5d04ccbe245b716e7dd"},
        {0xb087c4u, 0x5du,
         "274caa843980f5b1508d3f9faa78f2ea81f1d7d25962ccf73d2ff63b0a3bbcdb"}, /* GetWeaponDetails3: the ship walk */
        {0x4e4800u, 0x49u,
         "65fe5f9eeae964f687317af978ed99b3cf38d0d012abdfe1f213513b5f7a3e1c"}, /* the active primary group */
        {0x4e4850u, 0x49u,
         "32ca6f8c65b4f8e6b63335ef6847647e672a4689d4a9872812de0ce0f0cc0338"}}; /* the active secondary group */
#define HUDW_PIN_COUNT (sizeof(hudw_pins_list) / sizeof(*hudw_pins_list))
typedef unsigned char (*hudw_test_fn)(void *);
typedef unsigned char (*hudw_refill_fn)(void *, double);
typedef struct {
    hudw_test_fn primary, secondary;
    hudw_refill_fn refill;
} hudw_functions;
