/* MD presentation, kept C part: the menu state's call site, its pin (tests replace it) and the five-byte code
 * write (VirtualProtect, memcpy into X4's code); it stays C until the core offers that site kind (RESHAPE
 * CORE-REQUESTS.md, lane ui-b, md_presentation). The C module includes it at its old spot, the Rust module's
 * shell at its end. */

/* The property evaluator's call of "is a full-screen menu displayed" for player.isinfullscreenmenu. */
#define MDM_SITE 0xcdaa75u
#define MDM_PIN 0xcdaa55u /* 64 bytes around the site: this property's and its neighbours' evaluation */
#define MDM_PIN_SHA "6bff3d2b92c3f1b4ee546d2eae00c355e212004eb0a5f0196d4b9e2e749c5215"
static const unsigned char mdm_stock[5] = {0xe8, 0x96, 0x2c, 0xbf, 0xff}; /* call 0x8cd710 */
#define mdm_stock X4EXPECT(MDM_SITE, mdm_stock, 5)
static const unsigned char mdm_patched[5] = {0x31, 0xc0, 0x90, 0x90, 0x90}; /* xor eax,eax; nop x3 */
static int mdm_pin_image(void) {
    return hash_ok(X4P(MDM_PIN), 64, MDM_PIN_SHA);
}
static int (*mdm_pin)(void) = mdm_pin_image; /* tests replace it */
/* Five bytes of the site from expected to value; 0 when the site holds something else. */
static int mdm_write(const unsigned char *expected, const unsigned char *value) {
    unsigned char *at = X4P(MDM_SITE);
    DWORD old, ignored;
    if (memcmp(at, expected, 5) || !VirtualProtect(at, 5, PAGE_EXECUTE_READWRITE, &old)) {
        return 0;
    }
    memcpy(at, value, 5);
    VirtualProtect(at, 5, old, &ignored);
    FlushInstructionCache(GetCurrentProcess(), at, 5);
    return 1;
}
