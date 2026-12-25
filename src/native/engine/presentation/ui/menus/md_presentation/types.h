/* MD presentation, part: the 16 actions' table, its rows the rules name, the conversation menu's node type
 * (the module, its kept C parts and its tests share them). */

typedef void (*mdp_fn)(void *, void *, void *);
#define MDP_SIGNALS 16u
#define MDP_SIGNAL_TICKS 2u
#define MDP_ACTIONS 16u
#define MDP_SLOT 0x18u /* vtable slot 3: the action's execute */
static const struct {
    const char *name;
    uint32_t vtable, execute;
} mdp_actions[MDP_ACTIONS] = {{"show_help", 0x2c0f760u, 0xb7a1b0u},
                              {"show_help_multi", 0x2c0f6e8u, 0xb7b1e0u},
                              {"show_help_overlay", 0x2c0f710u, 0xb7bfb0u},
                              {"remove_help_overlay", 0x2c0f7d8u, 0xb7c290u},
                              {"remove_help", 0x2c0f7b0u, 0xb7dfe0u},
                              {"show_notification", 0x2c0e0c0u, 0xbb9ab0u},
                              {"open_menu", 0x2c0c550u, 0xbf4320u},
                              {"set_cockpit_tint", 0x2c0b5e0u, 0xc08b80u},
                              {"unlock_achievement", 0x2c0aaf8u, 0xc1e8d0u},
                              {"fade_screen", 0x2c0a458u, 0xc32f10u},
                              {"music", 0x2c0abe8u, 0xc1db30u},
                              {"play_sound", 0x2c0abc0u, 0xc1d8e0u},
                              {"set_ambient_sound_state", 0x2c0ac60u, 0xc1e530u},
                              /* The live stream's (md/cinematiccamera.xml): its banner of sector, channel and
                               * target, the banner's end, and the scene change's muffled sound. */
                              {"show_overlay_text", X4_RVA_SHOW_OVERLAY_TEXT_ACTION_VTABLE,
                               X4_RVA_SHOW_OVERLAY_TEXT_ACTION_EXECUTE},
                              {"remove_overlay_text", X4_RVA_REMOVE_OVERLAY_TEXT_ACTION_VTABLE,
                               X4_RVA_REMOVE_OVERLAY_TEXT_ACTION_EXECUTE},
                              {"muffle_sound", X4_RVA_MUFFLE_SOUND_ACTION_VTABLE,
                               X4_RVA_MUFFLE_SOUND_ACTION_EXECUTE}};
/* Rows of the table the rules below name. */
#define MDP_SHOW_NOTIFICATION 5u
#define MDP_OPEN_MENU 6u
#define MDP_HELP_LAST 4u
#define MDP_FADE 9u
/* The node type of the conversation's own menu. */
#define MDP_CONV_MENU 0x7f0u
/* open_menu's conversation branch (the menu-by-name test and the cancel call), pinned for its rule. */
#define MDP_MENU_PIN 0xbf4500u
#define MDP_MENU_PIN_SIZE 0xa5u
#define MDP_MENU_PIN_SHA "50719254f93854ed58cc683d48d1b6d107daaec95d89d8c4cd797cf6434c5184"
