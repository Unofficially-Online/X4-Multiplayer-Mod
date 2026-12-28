/* Pilot stock view, part: X4's five sites with their original bytes (x4_build_table.py reads them by line),
 * the functions' type and the packed view's tick mask (C in both builds: the tests and pilot_native read
 * them). */

#define PVIEW_SITES 5u
#define PVIEW_PAGE 0x1000u
#define PVIEW_PATCH 5u /* the jump or call written; the rest of a site's first instruction is never reached */
enum {
    PVIEW_JUMP = 0,
    PVIEW_CALL = 1
};
enum {
    PVIEW_FOV = 0,
    PVIEW_ENGINE = 1,
    PVIEW_SHIP = 2,
    PVIEW_WEAPON = 3,
    PVIEW_MISSILE = 4
};
typedef struct {
    unsigned rva, length, kind, resume_a, resume_b;
    unsigned char original[7];
} pview_site;
// clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
/* A site's original bytes as the running build has them (x4/builds.h X4EXPECT). */
#define PVIEW_ORIGINAL(s) ((const unsigned char *)X4EXPECT((s)->rva,(s)->original,(s)->length))
static const pview_site pview_sites[PVIEW_SITES]={
    {0xd93052u,7,PVIEW_JUMP,0xd93087u,0,{0x48,0x8b,0x0d,0x9f,0x68,0xf8,0x02}},       /* mov rcx,[Universe] */
    {0x54efb5u,7,PVIEW_JUMP,0x54efd6u,0x54efdfu,{0x48,0x8b,0x05,0x3c,0xa9,0x7c,0x03}}, /* mov rax,[Universe] */
    {0x7d4d7au,7,PVIEW_JUMP,0x7d4eb5u,0x7d4d93u,{0x48,0x8b,0x88,0xd0,0x03,0x00,0x00}}, /* mov rcx,[rax+0x3d0] */
    {0x81bba3u,5,PVIEW_CALL,0x9fbf50u,0,{0xe8,0xa8,0x03,0x1e,0x00}},                  /* call 9fbf50 */
        // clang-format on
        {0x609440u, 5, PVIEW_CALL, 0x9fbf50u, 0, {0xe8, 0x0b, 0x2b, 0x3f, 0x00}}}; /* call 9fbf50 */
typedef struct {
    float (*fov)(void *); /* X4's FOV factor of a camera */
    unsigned char (*floating)(void); /* X4's floating-view test */
    uint64_t (*portable)(uint64_t); /* world_identity_portable */
} pview_fns;
/* The packed view's tick bits (our packing). */
#define PVIEW_TICK_MASK 0x1fffffffULL
