/* UI reload hold, part: the frame update's pinned block, the reload branch, X4's reload flag and the branch's
 * two words (the on-foot image test and this module's test use them; both builds). */

#define UIRH_PIN 0x9fe750u
#define UIRH_PIN_SIZE 0x40u
#define UIRH_PIN_SHA "61bf9d8cdac18431880d89e6c9e1328dad2b8090ac047ac1a9b01ae2339517be"
#define UIRH_JUMP 0x9fe761u
#define UIRH_FLAG 0x3d19908u
/* 74 0e | e8 d8 34 0b 00 | c6: je 9fe771; call ab1c40; mov byte ... (the call's distance: 9.00's) */
#define UIRH_ORIGINAL_900 0xc6000b34d8e80e74ULL
#define UIRH_PATCHED_900 0xc6000b34d8e80eebULL /* eb 0e: jmp 9fe771 */
#define UIRH_ORIGINAL uirh_word(UIRH_ORIGINAL_900)
#define UIRH_PATCHED uirh_word(UIRH_PATCHED_900)
