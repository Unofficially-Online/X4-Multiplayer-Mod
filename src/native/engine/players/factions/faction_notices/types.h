/* Faction notices, part: the module's types and constants (no variable, no function). */

/* ---- The X4 sites ---- */

#define FNOT_POST_EVENT 0x99a3f0u /* EventSource::PostEvent(source, event, time, immediate) */
#define FNOT_IS_PLAYERS 0xf08b0u  /* U::IsPlayerOwned: the object is the player faction's */
#define FNOT_PAGE 0x1000u
#define FNOT_ATTACKED 19u     /* the attacked object's question */
#define FNOT_ATTACKED_POST 17u /* its post */
#define FNOT_STUB 16u /* jmp [rip]; the target: one stub per site */
/* A question: a call of FNOT_IS_PLAYERS (5 bytes) or inline (6); answer 0 only records. */
typedef struct {
    unsigned rva;
    unsigned char call, answer;
} fnot_question_site;
/* A post: its questions (first, count) and its pin, from the first question to the end of the last post. */
typedef struct {
    unsigned rva;
    unsigned char first, count;
    unsigned pin, pin_size;
    const char *sha;
} fnot_post_site;
/* What a question saw, per question and thread (the records: c_shared.h). */
typedef struct {
    unsigned char *object;
    unsigned company;
    uint32_t seq;
    unsigned char yes;
} fnot_record;
