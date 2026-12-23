/* Player settings, part kept in C in both builds: the tables and the pin seams the tests read and set
 * (presentation/ui/menus/tests/test_player_settings.h, x4/tests/test_unwind_image.h); C owns them while the
 * module is in Rust too. */

/* The canonical player's fields a slot owns: where on U::Player, how many bytes, where in a slot's block. */
static const struct {
    unsigned offset, size, at;
    const char *name;
} pss_regions[PSS_REGIONS] = {
        {0x6bb8u, 0x20u, 0x00u, "themes"}, /* paint, its last valid, clothing, its last valid */
        {0x8a6a8u, 0x04u, 0x20u,
         "loadout_level"}, /* not quantity +0x8a6ac, quality +0x8a6b0 (above: no one's, X4's own) */
        {0x8a6b4u, 0x02u, 0x2cu, "waits"}, /* ships wait, taxi waits */
        {0x8a6d0u, 0x30u, 0x30u, "illegal_wares"},
        {0x8a720u, 0x01u, 0x60u, "loop_reserve"}};
/* The four getters by faction ID whose "player" a menu of slot k means as slot k's faction: the argument
 * rewritten, then the entry's first instructions (copied, no RIP-relative operand) and a jump behind them. */
static const struct {
    unsigned rva;
    unsigned char arg, prologue;
    unsigned char bytes[8];
    const char *name;
} pss_args[PSS_ARGS] = {
        {0x18c7e0u, 1, 5, {0x48, 0x89, 0x6c, 0x24, 0x20}, "GetDefaultResponseToSignalForFaction2"},
        {0x1b0b50u, 1, 7, {0x40, 0x53, 0x55, 0x48, 0x83, 0xec, 0x28}, "HasDefaultResponseToSignalForFaction"},
        {0x186cd0u, 1, 6, {0x40, 0x57, 0x48, 0x83, 0xec, 0x20}, "GetAskToSignalForFaction"},
        {0x18e9d0u, 0, 7, {0x48, 0x83, 0xec, 0x28, 0x4c, 0x8b, 0xc9}, "GetFactionDefaultWeaponMode"}};
/* Every patched entry: its first bytes as pinned. */
static const unsigned char pss_paint_orig[5] = {0x48, 0x83, 0xec, 0x28, 0x48},
                           pss_mov_rbx[5] = {0x48, 0x89, 0x5c, 0x24, 0x08},
                           pss_theme_mod_orig[7] = {0x48, 0x83, 0xec, 0x28, 0x4c, 0x8b, 0xd1},
                           pss_avail_themes_orig[10] = {0x40, 0x57, 0x41, 0x54, 0x41,
                                                        0x55, 0x48, 0x83, 0xec, 0x50};
/* What the readers and the scopes rely on: the readers' bodies, the setters and getters whose fields the
 * scopes exchange, the vector's push_back, the owner function. */
static const pss_pin pss_pin_table[] = {
        {0x6d83b0u, 0x7c,
         "1a6ecb8b7edebf2ba4032ca0c64931eb964e03cf84bfe59d7a02629fca7534e0"}, /* paint theme of (object, faction): replaced */
        {0x6d82e0u, 0xcc,
         "cbabc90ccda22f383959619467025fdaa5e09108d5898868c1c95e3e98e1a96c"}, /* Object::Repaint(object, faction): replaced */
        {0xe44360u, 0xa2,
         "b099174753b846e23594c01b97b55aef290ae4b95353c4422864bff996d13b2a"}, /* Theme::GetPaintMod(theme, faction): rdx aliased */
        {0xe444c0u, 0x1e9,
         "20e06b834c70b9f5bd8b089dffdbc52abbeea0d518335da7abc2d8980672093b"}, /* Theme::IsAvailable(theme, bp, faction, permit): r8 aliased */
        {0x187490u, 0x21f,
         "ce380b1dd3da8587312afb4676ac05708a0ff99fa63aab576ef1da688bbcae2c"}, /* GetAvailablePaintThemes: icon ware aliased */
        {0x1a2ec0u, 0x212,
         "220760b190219b52f36af6671db028e4d5e824695e33fa57c53067d88648acbc"}, /* GetPaintThemeMod: icon lookup */
        {0xcb170u, 0x7e,
         "15bdf418895812f828a0e1ccec525e68d5afa9bf0edda94ebf87978ae79062af"}, /* TagSet::HasTag: hidden tag check */
        {0x8fa710u, 0xfd,
         "7007c8989d0fcbcbfbc68a9d066c3131bca9246dcd82fa063c998ef0cf0b577d"}, /* illegal to (ware, faction, holder): replaced */
        {0x6bf530u, 0x155,
         "d3596379a67be143097c2f915e32bc4fe719221bfaaab0f4be95ef411be4ecbf"}, /* clothing theme of (NPC, faction): continued */
        {0x18c7e0u, 0x20,
         "7e7bbc579113a80e96696e53ba411fa388c15b1d360ff6755362a68ee1807a95"}, /* GetDefaultResponseToSignalForFaction2 */
        {0x1b0b50u, 0x20,
         "2373cae1092ce8f98ddd27548ad3b2b9f152955c03fb715bba0e55504a35b061"}, /* HasDefaultResponseToSignalForFaction */
        {0x186cd0u, 0x20,
         "ccf1aefb20c0a8f85a038dd7143ce846d40a476bb4ca97be66b5f0c0ec0b3fa4"}, /* GetAskToSignalForFaction */
        {0x18e9d0u, 0x20,
         "5097373f06dce5315f8b786e0ba6db67ad14fedb3a1096b266f84b9e365bbcd7"}, /* GetFactionDefaultWeaponMode */
        {0x1b9810u, 0x16a,
         "3cfa4c70e50def5ec12dbb9b0b022671194f2987fe89a3002f112573b866ec75"}, /* SetPlayerPaintTheme -> 0x70a720 */
        {0x1b9280u, 0x16a,
         "d0d89c38e896606255da6244955123f3bf53dd2a3f4c455e3be5cd1a803a1cc4"}, /* SetPlayerClothingTheme -> 0x70a910 */
        {0x1b95c0u, 0x102,
         "952aee02827ce1ccbdd992b2260f50d2bdc395672d56e2e6e6a6261c141765c2"}, /* SetPlayerIllegalWare: +0x8a6d0 */
        {0x1b96d0u, 0x13c,
         "145d67c07aab361cd12f80975bc3ab515c03f58b1f3f2e741445f2e355b401ed"}, /* SetPlayerLogo: vfunc 706's faction */
        {0x70a720u, 0x1ec,
         "8748021ae3010f3e111d7f428958964ccdfbb520f5144754ed524d10d3513375"}, /* +0x6bb8/+0x6bc0, repaints g_PlayerFaction's */
        {0x70a910u, 0xe2,
         "4e37877b880661c560241a28be4c1d979ab9426ea673815436d04dab13f5104c"}, /* +0x6bc8/+0x6bd0, re-dresses g_PlayerFaction's */
        {0x154900u, 0x5b,
         "6bca745d461be47da4b1922cec94666cfcc9ef36e7ee3a15a7a1a19f4b81deaf"}, /* the player's illegal ware test */
        {0x1a48c0u, 0x46,
         "8142664caffa55e2bf0c153695134f76fddafb37264ea78b4aaed587493f6ddf"}, /* GetPlayerPaintTheme: +0x6bb8, ID at +0x10 */
        {0x1a4200u, 0x46,
         "30b7eb613cae4984ad0532d7643767f454f1ef367daa895a97560c43276a8bb3"}, /* GetPlayerClothingTheme: +0x6bc8 */
        {0x18bda0u, 0xfa,
         "ab919154dd467c7e34ab1ebdc9bca944e5c236869eec0e438600bf0a92147620"}, /* GetCurrentPlayerLogo: vfunc 706, +0x280 +0x578 */
        {0xcb8c0u, 0x65,
         "b2f9352e8770022e5f4f53684e661cddb5b653ecf1ef4987d5d94d27acc1dee9"}, /* the vector's push_back */
        {0x4b7680u, 0x14,
         "c90162d308a995551c3a6fbf4039d0df51ff24b81e7e4328eecf56d012db4dbd"}, /* vfunc 706: +0x2c8 else +0x2c0 */
        {0x1dcf70u, 0x2c,
         "ebd09cdec7a3756b9f3682384c472394c3ecf870c48aa544e960b486047799c4"}, /* SetPlayerGlobalLoadoutQuantity: +0x8a6ac */
        {0x1d7910u, 0x30,
         "d068b2b20aae7887d9dff7b24a4aa9e39a475e70b8993382a8357865d5878d02"}}; /* GetPlayerGlobalLoadoutQuantity: +0x8a6ac */

/* Test seams: the pin table, none in tests. */
static const pss_pin *pss_pin_tab = pss_pin_table; /* tests: none */
static unsigned pss_pin_count = PSS_PIN_COUNT;
