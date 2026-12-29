/* Scan long, part: X4's numbers, the pins, the slot record and X4's two functions' table (C in both builds; the
 * tests fill the table with stand-ins and read the slot records by name). */

/* ---- Pins and X4's tests ---- */

#define SCL_ACTIVITY 0x6ab4u
#define SCL_SCAN 2
#define SCL_RESOURCE 0x8a648u
#define SCL_CHARGING 0x8a660u
#define SCL_POWER 0x8a678u
#define SCL_CAN 0x731830u
#define SCL_CAN_ARG 0x38f0870u
#define SCL_SEND 0x731bc0u
#define SCL_VOICE 0x8a640u /* int32 in the player: the charge's sound while it plays */
#define SCL_DEFAULTS 0x6cf17b8u /* its +0x18f0: the scanner macro of a ship that carries none */
#define SCL_DEFAULT_SCANNER 0x18f0u
#define SCL_SOUND 0x140u /* the charge's sound in a scanner's defaults */
#define SCL_START 0x2f4b6c0u /* double, -1 while no charge runs */
#define SCL_DURATION 0x2f4b6acu /* float */
#define SCL_SETTINGS 0x6cf1538u /* +0x4d34 / +0x4d38: the duration's bounds */
#define SCL_DURATION_MIN 0x4d34u
#define SCL_DURATION_MAX 0x4d38u
/* The pinned code: the can test's and the send's heads, the charge's start (as read) and the per-frame power. */
#define SCL_CAN_PIN 0x90u
#define SCL_CAN_SHA "2eb08d5cc47cdc29ad342933f5c47ab21605ab6b31fc2e0c5d9f2248667715ae"
#define SCL_SEND_PIN 0x93u
#define SCL_SEND_SHA "56e1ad500a4beba957d79395ec95dcbaa831def1660062760d16aa367a52936a"
#define SCL_CHARGE 0x731a50u
#define SCL_CHARGE_PIN 0x16du
#define SCL_CHARGE_SHA "045954fd1375cab1b5cfcef9dd0596db36d3ec1e1a3575ad3d7da8f2475189d7"
#define SCL_POWER_SITE 0x712f19u
#define SCL_POWER_SITE_PIN 0x106u
#define SCL_POWER_SITE_SHA "2675997c6a8f5bc14e0209df55657a00eacb1894fbd23048de5a5ab0c50e6d7d"
#define SCL_FULL_GLOBAL 0x2cbe750u /* the double SCL_FULL is checked equal to */
/* seconds at full power before the charge is lost (0x2cbe750); here plus the input delay */
#define SCL_FULL 0.2
typedef struct {
    unsigned char charging, held;
    double start;
    float duration;
} scl_slot_t;
typedef struct {
    unsigned char (*can)(void *, void *);
    void (*send)(void *);
    void *(*scanner)(void *);
    void *(*equipment_macro)(void *);
    void *(*defaults)(void *);
    void (*sound_start)(void *, void *);
    void (*sound_stop)(void *);
} scl_fns;
