/* Foot figure, part: the module's types and constants (no variable, no function). */

/* ---- X4 code we hook: the draw ---- */

#define FFIG_NPC_VTABLE 0x2b38a48u
#define FFIG_DRAW_SLOT 693u
#define FFIG_DRAW 0x6bec90u
/* its first 0x40 bytes */
#define FFIG_DRAW_SHA "81786975fb288cff97eaf4bdf0ea0795867bf0d5bf4e2d0d664c5c6a6c470e82"
#define FFIG_BODY 0x382a70u
#define FFIG_BODY_SITE 0x6bf405u /* the NPC routine's call of it */
#define FFIG_BODY_STUB 0xf60u /* on the slots' near page, after the transporter's (0xf40) */
typedef void (*ffig_draw_fn)(void *, void *, unsigned char, float, uint32_t, void *); /* the fourth in xmm3 */
typedef void (*ffig_body_fn)(void *, void *, unsigned char, float, uint64_t, uint64_t, uint64_t, uint64_t);

/* ---- X4 code we hook: the crosshair's picks ---- */

#define FFIG_PICK_SITES 4u
#define FFIG_PICK_STUB 0x80u /* bytes of one site's stub on the figure's page (108 used) */
