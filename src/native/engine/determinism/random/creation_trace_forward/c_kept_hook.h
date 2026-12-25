/* The Rust hooks receive the return address of the ship, station and god generators. */
uintptr_t x4ctf_creation_generate(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d, unsigned char e,
                                  uintptr_t f, uintptr_t g, unsigned h, unsigned char i, unsigned char j);
uintptr_t x4ctf_creation_station_generate(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d, uintptr_t e,
                                          uintptr_t f, uintptr_t g, uintptr_t h, uintptr_t i, unsigned j);
uintptr_t x4ctf_creation_station_loadout(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d, uintptr_t e);
uintptr_t x4ctf_creation_god_prod_spawn(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d, uintptr_t e);
uintptr_t x4ctf_creation_god_station_spawn(uintptr_t a, uintptr_t b, uintptr_t c, uintptr_t d, uintptr_t e);
#define creation_generate x4ctf_creation_generate
#define creation_station_generate x4ctf_creation_station_generate
#define creation_station_loadout x4ctf_creation_station_loadout
#define creation_god_prod_spawn x4ctf_creation_god_prod_spawn
#define creation_god_station_spawn x4ctf_creation_god_station_spawn
