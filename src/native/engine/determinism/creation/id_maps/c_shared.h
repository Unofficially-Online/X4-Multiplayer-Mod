/* A single copy of the hook state, including the test maps and the two last load results. */
static struct {
    idm_result_t result[IDM_MAPS];
    idm_outlived_t outlived[IDM_MAPS];
    unsigned char *map_test[IDM_MAPS];
    idm_reset_fn original;
    unsigned char *page;
    int installed;
    volatile LONG armed;
    volatile LONG64 loads, resets, refusals;
    const char *stage;
} idm_state = {.stage = "idle"};
#define idm_result idm_state.result
#define idm_outlived idm_state.outlived
#define idm_map_test idm_state.map_test
#define idm_original idm_state.original
#define idm_page idm_state.page
#define idm_installed idm_state.installed
#define idm_armed idm_state.armed
#define idm_loads idm_state.loads
#define idm_resets idm_state.resets
#define idm_refusals idm_state.refusals
#define idm_stage idm_state.stage
