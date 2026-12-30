/* Research owner, part: what the C tests read of it in both builds: the five library notices' getters and
 * types (the Rust module reads them through imports). */

/* The five notice types about a library, each with the X4 getter that returns it (checked at arming). */
static const struct {
    unsigned getter, type;
} rsch_notices[RSCH_NOTICES] = {{0x9745c0u, 0x164u}, /* U::PlayerResearchAddedEvent (research unlocked) */
                                {0x974020u, 0x175u}, /* production started */
                                {0x974030u, 0x172u}, /* production finished */
                                {RSCH_CANCEL_GETTER, 0x171u}, /* production cancelled */
                                {0x9745d0u, 0x151u}}; /* U::PlayerBlueprintAddedEvent */

/* The influence's and the agents' readers (types.h), compared at gate.research_diplomacy(1):
 * mov eax,[rcx+0x8a488]; ret, and mov rsi,[rcx+0x8a790]; mov rdx,rsi; sub rdx,[rcx+0x8a788]. */
static const unsigned char rsch_influence_read_tail[RSCH_INFLUENCE_READ_TAIL_SIZE] = {
        0x8b, 0x81, 0x88, 0xa4, 0x08, 0x00, 0xc3};
static const unsigned char rsch_agents_read_tail[RSCH_AGENTS_READ_TAIL_SIZE] = {
        0x48, 0x8b, 0xb1, 0x90, 0xa7, 0x08, 0x00, 0x48, 0x8b, 0xd6, 0x48, 0x2b, 0x91, 0x88, 0xa7, 0x08, 0x00};

/* The researchables list's reader (RSCH_KNOWN_READ + RSCH_KNOWN_READ_TAIL): its bytes after its one call, compared at
 * gate.research_known(1) (mov r9,rax; test rax,rax; je; lea rdx,[rbx+0x499]; xor r8d,r8d; lea rdx,[rdx+rdx*2];
 * the vector's begin and end at [rdi+rdx*8], +8). */
static const unsigned char rsch_known_read_tail[RSCH_KNOWN_READ_TAIL_SIZE] = {
        0x4c, 0x8b, 0xc8, 0x48, 0x85, 0xc0, 0x74, 0x6f, 0x48, 0x8d, 0x93, 0x99, 0x04, 0x00, 0x00, 0x45,
        0x33, 0xc0, 0x48, 0x8d, 0x14, 0x52, 0x4c, 0x8b, 0x14, 0xd7, 0x4c, 0x8b, 0x5c, 0xd7, 0x08};
