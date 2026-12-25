/* Pilot native, part: the pinned X4 functions of both modes, and X4's functions taken from the image (C only:
 * Rust pins_verify.rs, image_use.rs; the two variables are in c_kept_pins.h). */

/* ---- The pins of both modes ---- */

/* Whole-function pins, SHA-256 of the 9.00 bytes: the patched entries, the re-stated and skipped bodies,
 * their callers and the routed vtable functions. */
static const struct {
    unsigned rva, size;
    const char *sha;
} pnat_pin_table[] = {{0xd8dd50, 81, "d819afff6cb97c4b41d44bfb9a52a6290cf93cc53659d34ac994e1428cbc0600"},
                      {0xd88a10, 1476, "96b47ad180d1d361a92e06b9a81baac8eb69f7ce61da8b6f2a9e004baaa43c33"},
                      {0xd88710, 759, "e9600674841db99135a2509e27eca8147552ad5b6b9b383508e43c4c21613890"},
                      {0x1255cd0, 249, "dd68eff14ac7f102e961be6d0a2664b7919e333de8477cf6e83279e45199db5f"},
                      {0x1255dd0, 259, "21c54fb4bc0b12b0da42f5ba984f0c6f952621748e3d9a2491671dd90c4d2c0b"},
                      {0x1255ee0, 257, "aed9220ab8c1fd3b5ab649b587d579661a4f879e40b9e68f57877ac56c4c17c3"},
                      {0x1251fe0, 823, "bc6db3411bd918f6a3839f3b41b8def54544c4b53e390ef5e825fbe52768109b"},
                      {0x1252320, 823, "1c648d2881f5769cb3f3af586072818deb29ad174a60f2fe23efa3d3c35b9eed"},
                      {0x1250170, 1531, "6e5b37c6a65e7ea7dad86edc214cbea96184fa87f92d35fd1dbc368de4f18ab6"},
                      {0xd870b0, 2678, "8969d883e70ae2a200c26920930a32bc12828c1cec13ff60f71cdc8d76c8d48e"},
                      {0xd87f70, 2224, "93622b2cb9a655baf7be620258715f6261fff210e06d9c0af87fcb14d3fb2fce"},
                      {0xd86c80, 1058, "1fb85a66fe1f2d78992805a4c5226901e47242a26476de1258214dc88393a3a6"},
                      {0xd88fe0, 1371, "d30e434ac0bf2d4c61a5a06581240bf18a7560759775b206c42d690d611d8355"},
                      {0xd97b50, 118, "93bd60ff6d99194488dcb262ef08259c55751ef1565e912d155e1ef1fbc68800"},
                      {0x1265960, 334, "7cde4c286b0764bfc93dde6a8ca3eca2be8061b7e674b8bedec0732f3216d490"},
                      {0xdd030, 73, "ef27179544a73e5ce72198b6f02879370c283c7711e0669a90238bf0b6cbf1ce"},
                      {0xdd080, 114, "f57d25b8bacb6b6347102c18bd52c8c8ff74202408c85b92e9f1895b8e62a8eb"},
                      {0xddb60, 657, "743d435181b28145c49675ac223471429a37bd8aa5134e7d7d9a6035d6f81662"},
                      {0xd898c0, 1115, "53766ee9ce21098b21408c31564e9f7269968034675e837994b3c6bf758f580c"},
                      {0xd95180, 7221, "c55c35cea23632e2ab86e60c68f3222b7cab0160a788e662d67cde1309e63d33"},
                      {0xd93440, 4657, "b6342c28509fe6964c27cea83c31e82867b38b5e20634afafb93d0d38bb4e5af"},
                      {0xd8a680, 3416, "b0b97f49d47dc07a8093fce44c74184f39020b66a00b67ea8c26953db9a32f6d"},
                      {0xd8b3e0, 932, "1263a86c343dcf94c13414cd826c3772db6f1623d886d4f8a23626473900e25b"},
                      {0xd8b790, 536, "00d51884aa385b3e085f78e78c754d7de98a664281fd0f7276932cc3481f0792"},
                      {0xd9bf70, 163, "b8c0b8b83decfbed296f7de7dc147d4d8e81e16a9ee811f4be000a88cd36b4c8"},
                      {0xd9c020, 43, "b4e8add47540eeaeff0a325d5cb821aeceae4bc8c9d11b37e30d71e065ed4654"},
                      {0xea5a70, 25, "11a6d2c6519e9c4b3763d2e36fd123b4d831564236675cf5165a1b7acf159c08"},
                      {0xea5a90, 2025, "1d90a6295a8658de5d2ba9cf75b16d37cb74bfcc5f9a517eec08202c3f4dcfd4"},
                      {0xea6280, 16, "143b55e46279245a9ebd64c4d06aaaddb4d9c17be6de135b2c62327c9f15750b"},
                      {0xea6290, 1065, "de93c2c309e8cf5260428962447feffdb5873c08992b8fbbc322a814f5c133bf"},
                      {0xea66c0, 102, "2750f7c7998f61e698dfbc98c71f0e0596ca99f1514bc13eac4f124a4d202326"},
                      {0xd9c590, 902, "5986110543f3a5e70fb3fc671e121375b6f136cb633922e616b234afd8c67cd0"},
                      {0xd9c250, 831, "3b8bc7c183957b354e5b52bd2a47754504e24a396081aeb586fe4af1a2372e81"},
                      {0xd97e80, 3926, "2b297f805f6795a221c5c4ab139615e396380a46d000085902f41cca2aa50724"}};
static int pnat_pins(void) {
    if (!pnat_pins_checked) {
        int ok = !memcmp((const void *)pnat_cursor_trampoline, X4P(PNAT_CURSOR_RVA),
                         sizeof(pnat_cursor_prologue)) &&
                 !memcmp(pnat_cursor_prologue, X4P(PNAT_CURSOR_RVA), sizeof(pnat_cursor_prologue));
        if (!ok) {
            pin_failed_rva = PNAT_CURSOR_RVA;
        }
        for (unsigned i = 0; ok && i < sizeof(pnat_pin_table) / sizeof(*pnat_pin_table); i++) {
            if (!(ok = hash_ok(X4P(pnat_pin_table[i].rva), pnat_pin_table[i].size, pnat_pin_table[i].sha))) {
                pin_failed_rva = pnat_pin_table[i].rva;
            }
        }
        pnat_pins_checked = ok ? 1 : -1;
    }
    return pnat_pins_checked == 1;
}

/* ---- X4's functions from the image ---- */

/* Production: the loaded image and its functions. Tests replace both. */
static void pnat_use_image(void) {
    pnat_base = image;
    pnat_fn.refresh = (void (*)(char))(X4P(0xd9cc30));
    pnat_fn.controller = (void *(*)(void *))(X4P(0x9fc550));
    pnat_fn.option = (unsigned char (*)(void *, const char *, unsigned char))(X4P(0x1265960));
    pnat_fn.steer_mode = (void (*)(void *, char))(X4P(0xdd030));
    pnat_fn.steer_direct = (void (*)(void *, char))(X4P(0xdd080));
    pnat_fn.steer_reset = (void (*)(void *, char))(X4P(0xddb60));
    pnat_fn.throttle = (void (*)(float, char, char, char))(X4P(0xd88fe0));
    pnat_fn.match_reset = (void (*)(void))(X4P(0xd97b50));
    pnat_fn.state_handler = (void (*)(int, unsigned char))(X4P(PNAT_STATE_HANDLER));
    pnat_fn.range_handler = (void (*)(int, float))(X4P(PNAT_RANGE_HANDLER));
    pnat_fn.space_original = (void (*)(int, unsigned char))(X4P(PNAT_SPACE_RVA));
    pnat_fn.cursor_original = (void (*)(void *))pnat_cursor_trampoline;
    pnat_fn.time = pnat_time_tls;
    pstk_fn.handoff = (pstk_handoff_fn)(X4P(0xd9c590));
    pstk_fn.release = (pstk_release_fn)(X4P(0xd9c250));
    pstk_fn.started = (pstk_event_fn)(X4P(0x70eb10));
    pstk_fn.stopped = (pstk_event_fn)(X4P(0x70ec00));
    pstk_fn.curve = (pstk_curve_fn)(X4P(0x14e0180));
    pstk_fn.authority = (unsigned char (*)(void *))(X4P(PNAT_AUTHORITY_RVA));
    pstk_fn.aim = (pstk_aim_fn)(X4P(PSTK_AIM_RVA));
    pstk_fn.transform = (pstk_transform_fn)(X4P(0x3dde10));
    pstk_fn.ship = (pstk_ship_fn)(X4P(0x55aeb0));
    pstk_fn.ray = (pstk_ray_fn)(X4P(0x719750));
    pstk_fn.zone = pstk_zone_native;
    pkey_use_image();
    pview_fn.fov = (float (*)(void *))(X4P(0x97c140));
    pview_fn.floating = (unsigned char (*)(void))(X4P(0x9fbf50));
    pview_fn.portable = world_identity_portable;
    for (unsigned i = 0; i < PSTK_HANDLERS; i++) {
        pstk_handler_ptrs[i] = X4P(pstk_handlers[i]);
    }
}

/* ---- Stock mode's own pins ---- */

/* The Flight Started and Stopped posts, the response curve, the player handlers a replayed id may reach and
 * the controller getter; the rest is in pnat_pin_table. They sit here: pnat_use_image fills pstk_fn. */
static const struct {
    unsigned rva, size;
    const char *sha;
} pstk_pin_table[] = {
        {0x70eb10, 230, "1a4d39658051fd2b3ad9856415fd425850f0f5093798fe1f4cba798dfba84a6e"},
        {0x70ec00, 230, "2865ebcc782e41edae8e5a8f87ab1ce21656f4bde4236f33849a4c70ead0c82c"},
        {0x14e0180, 188, "4da5ae6c797fe2ad25f6d3abaccf33ac1e2d0d97a92036b173660554da0e969b"},
        {0x71bac0, 2935, "a491b89effdc2077f03828adaa8efa6aad734413f50f833d5b0bbef6c1063698"},
        {0x71c640, 727, "73d5dc691616f3479bb21e38bb9aff2dbb8e03b1c3b1cc213ecf3f7f1a238815"},
        {0x9fc550, 277, "fca3a29a2c0ca40fafa27dac44da67e9b8bd0aa52b3d812c72b72f4ed212ca67"},
        {PSTK_AIM_RVA, 1379,
         "f20d8c3f389550961e8198ce56ee827dd4c612acdfd13ce6c5dbfd52f73893dd"}, /* PlayerShootController::vfunc21 */
        {0x7e8e60, 40,
         "f98e25330df0d4fd58bc9216ee921abea58906f1d77f560b7231e580dadb7f2f"}, /* vfunc15: manual aim (+0x9053) */
        {0x719750, 286,
         "291c0efe3d419fb4640c464a7528a070e2903e76a9c4588c9cce2603fe796ab7"}, /* camera cursor ray point */
        {0x55aeb0, 142,
         "b95c394b389e23c19cd668e9d15d5210cafde0810e5ebe1d3d957a73757b2a51"}, /* the player's ship */
        {0x3dde10, 2065,
         "3b757e4ac925248a081c1a675a3491b28a368289fb7434ced473c75dd073d0eb"}, /* transform relative to */
        {0xd924d0, 3221,
         "63cf643f55130eb8c05098e93155fd88b2d42a36a1cbba73c96ce6fd27343403"}, /* coefficients (view block d93052) */
        {0x54ee80, 443,
         "d796f5c9c0109cb7da0d3b56876b2fec9ba2a121ed6c37586b048243dc2b853f"}, /* Engine cockpit factor (54efb5) */
        {0x7d4d40, 383,
         "be9dd487351f9d994c463aabb7e42c88fabd5e710ead1b547330a8a55b7c72da"}, /* Ship::vfunc836 (7d4d7a) */
        {0x81bb50, 108,
         "82bf6a4b51b01ca86081f1d577f2f5e28b432434305316f6fe1229e7724def36"}, /* Weapon::vfunc1041 (81bba3) */
        {0x6093e0, 121,
         "d1e8da6a6ed527239f63ac04dcdffeb102038d50da905c4754c0740639e29c42"}, /* MissileLauncher::vfunc1041 (609440) */
        {0x9fbf50, 327,
         "4d1a9d4f7ef426b13b73a81b627af6091350cc16bcd0dc77338b959d0eee8dce"}, /* floating view */
        {0x97c140, 64,
         "77e5a7025cc9214fb24212fd50f05f2f158e159ab000d24ae649826227b5e11b"}}; /* camera FOV factor (entry) */
static int pstk_pins(void) {
    if (!pstk_pins_checked) {
        int ok = pkey_pins();
        for (unsigned i = 0; ok && i < sizeof(pstk_pin_table) / sizeof(*pstk_pin_table); i++) {
            if (!(ok = hash_ok(X4P(pstk_pin_table[i].rva), pstk_pin_table[i].size, pstk_pin_table[i].sha))) {
                pin_failed_rva = pstk_pin_table[i].rva;
            }
        }
        pstk_pins_checked = ok ? 1 : -1;
    }
    return pstk_pins_checked == 1;
}
