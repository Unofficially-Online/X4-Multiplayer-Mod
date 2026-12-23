/* Player settings, part: X4's addresses and offsets, our sizes, the indices of the fields,
 * getters and hooks, and the module's types; it defines no variable and no function. */

/* ---- X4 code this module needs ---- */

#define PSS_COVER 0x2c8u /* Entity: the cover faction (vfunc 705 HasCover, 706 GetOwner, 707 GetCover) */
#define PSS_PLAYER_VTABLE 0x2b329a8u /* U::Player */
#define PSS_OWNER_SLOT 706u
#define PSS_OWNER_FN 0x4b7680u
#define PSS_PAINT_FN 0x6d83b0u
#define PSS_REPAINT_FN 0x6d82e0u /* Object::Repaint(object, faction) -> applies default paintmod */
#define PSS_THEME_MOD_FN 0xe44360u /* Theme::GetPaintMod(theme, faction) */
#define PSS_THEME_AVAIL_FN 0xe444c0u /* Theme::IsAvailable(theme, blueprints, faction, is_permit) */
#define PSS_AVAIL_THEMES_FN 0x187490u /* GetAvailablePaintThemes(UIPaintTheme*, uint32_t) */
#define PSS_PAINT_THEME_MOD_FN 0x1a2ec0u /* GetPaintThemeMod(themeid, factionid, UIPaintMod*) */
#define PSS_HAS_TAG_FN 0xcb170u /* TagSet::HasTag(tags, &tag) */
#define PSS_TAG_HIDDEN 0x3d6a3fcu /* int32 hidden tag checked by Theme::IsAvailable */
#define PSS_OBJECT_PAINT 0x3a0u /* Object: installed PaintMod pointer */
#define PSS_OBJECT_PAINT_DEFAULT 0x3a8u /* Object: 1 when paint mod is default (not locked) */
#define PSS_THEME_TAGS 0x148u /* Theme: tag set checked for hidden/permit */
#define PSS_CLOTHING_FN 0x6bf530u
#define PSS_CLOTHING_GO 0x6bf5adu /* r9 = the theme, rbx the faction, rdi the NPC, the frame set up */
#define PSS_CLOTHING_DEFAULT 0x6bf59du /* the NPC macro's default theme */
#define PSS_CLOTHING_STOCK 0x6bf535u /* behind the first instruction */
#define PSS_ILLEGAL_FN 0x8fa710u
#define PSS_MACRO_PROPS 0x7a93f0u /* (macro) -> its properties, +0x7c0 the default paint theme */
#define PSS_HAS_LICENCE 0x9dd220u /* U::FactionClass::HasLicence(holder, type, faction) */
#define PSS_PUSH_BACK 0xcb8c0u /* the ware vector's push_back(vector, &ware) */
#define PSS_THEME_ID 0x10u /* a theme: its ID (std::string) */
#define PSS_FACTION_DATA 0x280u
#define PSS_LOGO_FILE 0x578u /* faction data: the logo file (std::string), +0x598 personal */
#define PSS_LOGO_PERSONAL 0x598u
/* A ware: the factions it is illegal to (a vector: 2 inline, capacity +0x10, size +0x18), flags, licence. */
#define PSS_WARE_LIST 0x148u
#define PSS_WARE_FLAGS 0x140u
#define PSS_WARE_LICENCE 0x168u
/* Ours: a stub's room on the page, the page, the depth of nested scopes, the longest faction ID. */
#define PSS_STUB 0x80u
#define PSS_PAGE 0x1000u
#define PSS_DEPTH 4u
#define PSS_ID_MAX 64u
/* The fields a slot owns: the indices of pss_regions. */
enum {
    PSS_R_THEMES = 0,
    PSS_R_LEVEL,
    PSS_R_WAITS,
    PSS_R_WARES,
    PSS_R_RESERVE,
    PSS_REGIONS
};
/* Where each region sits in a slot's block. */
#define PSS_BLOCK 0x70u
#define PSS_AT_PAINT 0x00u
#define PSS_AT_CLOTHING 0x10u
#define PSS_AT_LEVEL 0x20u
#define PSS_AT_WAITS 0x2cu
#define PSS_AT_WARES 0x30u
#define PSS_AT_RESERVE 0x60u
/* The four getters by faction ID whose argument is rewritten: the size of pss_args. */
#define PSS_ARGS 4u
/* The patched entries: the three readers, the four paint theme hooks, then the four getters. */
enum {
    PSS_H_PAINT = 0,
    PSS_H_CLOTHING,
    PSS_H_ILLEGAL,
    PSS_H_REPAINT,
    PSS_H_THEME_MOD,
    PSS_H_THEME_AVAIL,
    PSS_H_AVAIL_THEMES,
    PSS_H_ARG0,
    PSS_HOOKS = PSS_H_ARG0 + PSS_ARGS
};
/* The trampoline of GetAvailablePaintThemes sits behind the hook stubs on the same page. */
#define PSS_AVAIL_TRAMP_AT (PSS_STUB * PSS_HOOKS)
#define PSS_AVAIL_TRAMP_LEN 0x18u
/* A pinned function: its RVA, its size and the hash of its bytes. */
typedef struct {
    unsigned rva, size;
    const char *sha;
} pss_pin;
#define PSS_PIN_COUNT (sizeof(pss_pin_table) / sizeof(*pss_pin_table))
/* X4's functions this module calls, in one table so tests can set their own. */
typedef struct {
    unsigned char *(*macro_props)(void *); /* 0x7a93f0 */
    unsigned char (*has_licence)(void *, uint32_t, void *); /* 0x9dd220 */
    void (*push_back)(void *, void *const *); /* 0xcb8c0 */
    void *(*theme_paint_mod)(void *, void *); /* 0xe44360 */
    unsigned char (*has_tag)(void *, void *); /* 0xcb170 */
    unsigned char (*paint_theme_mod)(const char *, const char *, void *); /* 0x1a2ec0 */
    uint32_t (*avail_themes_orig)(unsigned char *, uint32_t); /* NULL -> page trampoline; tests set fake */
} pss_fns;
/* A slot's faction and table (pss_slots). */
typedef struct {
    __attribute__((aligned(16))) unsigned char values[PSS_BLOCK];
    void *volatile faction; /* the owner of the slot's ship (the pass, every client the same); NULL none */
    volatile int used; /* its faction is known and not the player faction: readers answer the table */
    int filled; /* its table holds values */
} pss_slot_t;
/* The kinds of a swap scope: an apply, client k's view, client k's presentation. */
enum {
    PSS_K_APPLY = 1,
    PSS_K_VIEW = 2,
    PSS_K_PRESENT = 3
};
