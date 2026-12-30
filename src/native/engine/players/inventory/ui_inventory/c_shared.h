/* UI inventory family, part: the recorded exports' table, which stays C while the module is in Rust (tests
 * read it; the Rust reads it through imports). Included at its old place in ui_inventory.h and by rust.h. */
static const struct {
    const char *name, *spec;
} uiinv_calls[UIINV_CALLS] = {{"AddPlayerMoney", "q"},
                              {"LearnBlueprint", "s"},
                              {"StartResearch", "sI"},
                              {"ClearProductionItems", "I"},
                              {"StartTerraformingProject", "Is"},
                              {"AbortActiveTerraformingProject", "I"},
                              {"CancelPlayerInvolvedTradeDeal", "IQb"},
                              {"SetAgentDiplomacyShip", "IIb"},
                              {"AbortActiveDiplomacyActionOperation", "I"},
                              {"SetDiplomacyEventOperationAgent", "QI"},
                              {"SetDiplomacyEventOperationOption", "Is"}};
/* The menu's answer to a recorded call: nothing for the void ones, "done" for the cancelled deal and for an
 * agent's ship. */
static const unsigned char uiinv_call_answer[UIINV_CALLS] = {0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0};
