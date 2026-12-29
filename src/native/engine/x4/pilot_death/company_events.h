/* What a company is told, not one player: a finished trade, and the library's five notices (research
 * unlocked, production started, finished and cancelled, blueprint added; players/factions/research_owner's
 * rsch_notices). X4 tells its player, player 1: in a shared company every other seated player's own steps
 * hear it as well, each as its player. */
#define PVEHK_COMPANY_TYPES 6u
static const unsigned pvehk_company_types[PVEHK_COMPANY_TYPES] = {0x1f2u, 0x164u, 0x175u,
                                                                  0x172u, 0x171u, 0x151u};
static int pvehk_company_event(unsigned type) {
    for (unsigned i = 0; i < PVEHK_COMPANY_TYPES; i++) {
        if (pvehk_company_types[i] == type) {
            return 1;
        }
    }
    return 0;
}
