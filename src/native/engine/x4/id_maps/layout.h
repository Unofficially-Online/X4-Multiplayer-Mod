/* X4 order and account AutoIDMap layout on the supported build. */
/* GameClass::Load: xor r8d,r8d; xor edx,edx; call 0x9ec1d0 (the world's reset) */
#define IDM_LOAD_CALL 0x9ee81bu
#define IDM_WORLD_RESET 0x9ec1d0u
#define IDM_MAPS 2u
#define IDM_BANKS 8u
#define IDM_BANK_SLOTS 0x8000u
#define IDM_BANK_BYTES 0x55560u
#define IDM_F_INSERTS 0x38u
#define IDM_F_LIVE 0x40u
#define IDM_F_FREE 0x44u
#define IDM_F_PEAK 0x48u
#define IDM_F_GENERATION 0x4cu
#define IDM_F_HEAD 0x50u
#define IDM_F_TAIL 0x54u
#define IDM_F_BANKS 0x58u
#define IDM_PAGE 0x1000u
#define IDM_GENERATION 1u   /* of every unused slot of bank 0 after the canon while one is in use, else 0 */
static const uint32_t idm_map_rva[IDM_MAPS] = {0x6cf1750u, 0x6cf1760u};
static const uint32_t idm_vtable_rva[IDM_MAPS] = {0x2c8a908u, 0x2c8aac8u};
static const char *const idm_names[IDM_MAPS] = {"orders", "accounts"};
/* The site as X4 has it: the two argument clears, then the call. */
static const unsigned char idm_site_head[5] = {0x45, 0x33, 0xc0, 0x33, 0xd2};
typedef void (*idm_reset_fn)(uint64_t, uint64_t, uint64_t, uint64_t);
typedef struct {
    uint32_t done, why_bank, used, unused, dropped, live_before, free_before, head_before, tail_before;
    uint64_t next_before, next_after, used_digest;
    const char *why;
} idm_result_t;
/* What still had a number when its world was gone: how many, how many of them were there under it, and the
 * vtable of the first of those (its place in the image). */
typedef struct {
    uint32_t numbers, objects, vtable;
} idm_outlived_t;
