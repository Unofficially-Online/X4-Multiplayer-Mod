/* Conversation cancel, part: the module's constants and its function type; it defines no variable and no
 * function. Included first by conversation_cancel.h. */

/* ---- X4 code: the cancel's entry, its menu-open call sites, its first bytes ---- */

#define CVC_ENTRY 0x1179b10u
#define CVC_HEAD 6u
#define CVC_SITES 8u
#define CVC_PAGE_STEPS 2u         /* so long the menu change for the talk's own page may take */
#define CVC_STUB 0x00u          /* on the page: mov rax,cvc_cancel; jmp rax */
#define CVC_TRAMPOLINE 0x20u    /* the entry's first two instructions, then on at +6 */
typedef unsigned char (*cvc_fn)(void *manager, unsigned char force);

/* Owner-only dialog actions. The handler is used only if the complete function matches its pin. */
#define CVC_DIALOG X4_RVA_UI_DIALOG_ON_INPUT
#define CVC_DIALOG_SIZE 330u
#define CVC_DIALOG_SHA "93858a0dd74cc5a5a43406d9e143d4edfd03a2e09dd36d3b4c9f095a7e3f775f"
#define CVC_ID_BACK 103
#define CVC_ID_CLOSE 104
#define CVC_ID_SKIPLINE 376
#define CVC_PHASES 4u
enum {
    CVC_D_BACK,
    CVC_D_CLOSE,
    CVC_D_SKIP,
    CVC_DIALOG_KEYS
};
enum {
    CVC_O_KEPT,
    CVC_O_SENT,
    CVC_O_REFUSED,
    CVC_O_PASSED,
    CVC_OUTCOMES
};
#define CVC_COUNT(key, outcome) cvc_dialog[(key) * CVC_OUTCOMES + (outcome)]
typedef void (*cvc_dialog_fn)(int);
