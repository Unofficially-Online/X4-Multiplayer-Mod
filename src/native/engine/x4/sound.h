/* The volume of all X4's sound: OpenAL's listener gain. X4 itself writes it in one case only: its window is not the active
 * one and the player wants quiet there (SOUND_MUTE; the way back stands in OnAppActivate): the gain goes into the sound
 * manager, 0 to OpenAL. The player's own volumes are other numbers (one a class of sounds) and are never touched here. */
#define SOUND_MUTE 0x14e9750u /* X4's mute; its two calls name the imports */
#define SOUND_MANAGER 0x6cf15b8u /* X4's sound manager, a pointer */
#define SOUND_MANAGER_ON 0x78u /* 1: there is sound */
#define SOUND_MANAGER_MUTED 0x7au /* 1: X4 has muted the listener */
#define SOUND_MANAGER_KEPT 0x7cu /* the gain X4 gives back then (a float) */
#define SOUND_GAIN 0x100a /* AL_GAIN */
typedef void (*sound_get_fn)(int, float *);
typedef void (*sound_set_fn)(int, float);

/* The function an import call at `at` goes through; 0: no such call. */
static void *sound_import(const unsigned char *at) {
    int32_t away;
    void *import = 0;
    memcpy(&away, at + 2, 4);
    return !memcmp(at, "\xff\x15", 2) && read_local(at + 6 + away, &import, 8) ? import : 0;
}
static int sound_pins(sound_get_fn *get, sound_set_fn *set) {
    const unsigned char *mute = X4P(SOUND_MUTE);
    if (memcmp(mute + 6, "\x80\x79\x78\x00", 4) || memcmp(mute + 15, "\x80\x79\x7a\x00", 4) ||
        memcmp(mute + 43, "\xb9\x0a\x10\x00\x00", 5) || memcmp(mute + 68, "\xf3\x0f\x11\x43\x7c", 5) ||
        memcmp(mute + 81, "\xc6\x43\x7a\x01", 4)) {
        return 0;
    }
    *get = (sound_get_fn)sound_import(mute + 48);
    *set = (sound_set_fn)sound_import(mute + 73);
    return *get && *set;
}
/* What one guarded read of the manager says. */
typedef struct {
    int muted; /* X4 has muted the listener */
    float kept; /* the gain it gives back then */
} sound_state;
/* X4's sound manager in the running game and its state; 0: none, or no sound. */
static unsigned char *sound_manager(sound_state *state) {
    unsigned char *at = 0, seen[8];
    if (!read_local(X4P(SOUND_MANAGER), &at, 8) || !at || !read_local(at + SOUND_MANAGER_ON, seen, sizeof(seen)) || !seen[0]) {
        return 0;
    }
    state->muted = seen[SOUND_MANAGER_MUTED - SOUND_MANAGER_ON] != 0;
    memcpy(&state->kept, seen + SOUND_MANAGER_KEPT - SOUND_MANAGER_ON, 4);
    return at;
}
