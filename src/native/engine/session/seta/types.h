/* SETA, part: X4's numbers and sites, the test seams' types, the rule and cause numbers; it defines no
 * variable and no function apart from the sites table. Included first by seta.h, and by seta/rust.h when the
 * module is Rust. */

#define SETA_STOP_REASON 243u
#define SETA_ACTIVITY 0x6ab4u /* U::Player: the activity (4 SETA) */
#define SETA_ACT 4
#define SETA_FACTOR 6.0 /* X4 9.00's own SETA speed (the ramp's target written at 0x72d45b) */
#define SETA_UP_S 2.5 /* X4's ramp up (0x72d43b) */
#define SETA_DOWN_S 0.5 /* X4's ramp down (0x72d7fd) */
#define SETA_REDUCED_ON 0x6b60e58u /* TimerBase: reduced speed mode on (then "normal" is not 1) */
#define SETA_COND 0x72ced0u /* (player, unused, check) -> reason, 0 = may run */
#define SETA_COND_SIZE 0x368u
#define SETA_COND_SHA "2698e016ce86a0f7f82c29bac0bc95e0579898445544c94b3f2cf8ff8f13b130"
/* (player, reason, unused, flag): speed to normal, TimeWarpCancelledEvent, the stop */
#define SETA_CANCEL 0x72d870u
#define SETA_CANCEL_SIZE 0x246u
#define SETA_CANCEL_SHA "be7af8ed45c41757b6e01c7b498c2cd6307f6ee3976349f654750bc6b10ccc41"
#define SETA_ADVANCE 0xfa332au /* FrameTick: game += dt * speed */
#define SETA_ADVANCE_SIZE 0x1fu
#define SETA_ADVANCE_SHA "635df6f09e6dc159a21265666adfacc1dde7a891bde989bdd181040651c552bb"
/* (unused, activity): 'activitycharged' to player.entity when its activity is that one */
#define SETA_CHARGED 0x9fd530u
#define SETA_CHARGED_SIZE 0x18du
#define SETA_CHARGED_SHA "1a55e8df7619b0e055287eee72b20f1f465d898dfc2d55da7f130d874ea4d819"
/* the notification manager: +0x50 the ID the UI says it shows (reason 6 reads it) */
#define SETA_NOTES 0x6cf1798u
#define SETA_NOTES_SHOWN 0x50u
#define SETA_REASON_NONE 1 /* X4's conditions: no SETA; the player's own state, the same on every PC */
#define SETA_REASON_SEAT 4 /* not at the controls; the same */
#define SETA_ASK_AGAIN 90u /* sector loading on: ticks after which an unanswered interruption is told again */
/* sector loading on, beside X4's reasons (1 to 13) in the player's record: its vote is on, off */
#define SETA_TELL_ON 30
#define SETA_TELL_OFF 31
#define SETA_SITES 6u
#define SETA_STUB 0x20u /* one stub per site on the page: mov rax,fn; jmp rax */
enum {
    SETA_SITE_FRAME,
    SETA_SITE_ENTER,
    SETA_SITE_LEAVE,
    SETA_SITE_GAME_OVER,
    SETA_SITE_STOP_KEY,
    SETA_SITE_MD
};
static const struct {
    unsigned call, target;
    const char *name;
} seta_sites[SETA_SITES] = {
        {0x711445u, 0x72dac0u, "frame"}, /* U::Player Move: the step */
        {0x7111d1u, 0x72d240u, "enter"}, /* the activity setter, entering SETA: the start */
        {0x710f48u, 0x72d5f0u, "leave"}, /* the activity setter, leaving SETA: the ramp down */
        {0x5c36bcu, 0x72d870u, "game_over"}, /* the game over: cancel, reason 2 */
        {0xd86fb4u, 0x72d870u, "stop_key"}, /* the stock handler's STOP (0x7b): cancel, reason 9 */
        {0xcdb132u, 0x72ced0u,
         "md_available"}}; /* MD's player.timewarp.available: the conditions (check=1) == 0 */

typedef int (*seta_cond_fn)(void *player, void *unused, unsigned char check);
typedef void (*seta_cancel_fn)(void *player, int reason, void *unused, unsigned char flag);
typedef void (*seta_charged_fn)(void *unused, int activity);

enum {
    SETA_RULE_ALL = 1,
    SETA_RULE_MAJORITY = 2,
    SETA_RULE_HOST = 3,
    SETA_RULE_OFF = 4
};
enum {
    SETA_CAUSE_NONE,
    SETA_CAUSE_INTERRUPT,
    SETA_CAUSE_WITHDREW,
    SETA_CAUSE_JOINED,
    SETA_CAUSE_LEFT,
    SETA_CAUSE_STALL,
    SETA_CAUSE_START
};
