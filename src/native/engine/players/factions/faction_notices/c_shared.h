/* Faction notices, part: what the C tests read of it in both builds: the sites' tables, the inline question's
 * bytes, the per-thread records (the Rust module reads them through imports). */

static const fnot_question_site fnot_questions[] = {
        {0x38f6e9u, 1, 1}, /* 0   BuildStartedEvent: the build's container */
        {0x38f6feu, 1, 1}, /* 1   BuildStartedEvent: its builder */
        {0x3920f3u, 0, 1}, /* 2   StationBuiltEvent */
        {0x3977d7u, 0, 1}, /* 3   BuildFinishedComponentsEvent */
        {0x40da5du, 0, 1}, /* 4   TradeCompletedEvent: one party */
        {0x40da72u, 0, 1}, /* 5   TradeCompletedEvent: the other */
        {0x5251ceu, 0, 1}, /* 6   PlayerOwnedObjectDroppedObjectEvent: the dropping object */
        {0x6cf616u, 0, 1}, /* 7   PlayerOwnedObjectKilledObjectEvent: the killer */
        {0x6cf6afu, 0, 1}, /* 8   PlayerOwnedObjectKilledEvent: the victim */
        {0x7fe070u, 0, 1}, /* 9   BuildPlotChangedEvent */
        {0x7fe721u, 0, 1}, /* 10  BuildPlotChangedEvent */
        {0x7fead9u, 0, 0}, /* 11  PaidBuildPlotChangedEvent: a help hint follows, so no answer */
        {0x847b70u, 0, 1}, /* 12  BombAttachedEvent: the bomb */
        {0xbbcdf1u, 0, 1}, /* 13  PlayerOwnedObjectCollectedResourceEvent: the collector */
        {0xe0344au, 0, 1}, /* 14  BuildPlotChangedEvent, two posts */
        {0xe03548u, 0, 1}, /* 15  PaidBuildPlotChangedEvent */
        {0x11f9471u, 0, 1}, /* 16  TradeCompletedEvent: one party */
        {0x11f9486u, 0, 1}, /* 17  TradeCompletedEvent: the other */
        {0x11fcc7bu, 0, 1}, /* 18  PlayerOwnedObjectCollectedResourceEvent */
        {0x6d0a94u, 0, 1}}; /* 19  PlayerOwnedAttackedEvent: the attacked object (FNOT_ATTACKED) */
#define FNOT_QUESTIONS (sizeof(fnot_questions) / sizeof(*fnot_questions))
static const fnot_post_site fnot_posts[] = {
        {0x38f766u, 0, 2, 0x38f6e9u, 0x82u,
         "d7f8de2e0eb9fc66302593fb025f74a34cdec9de7573f7222f294f04afbe9a48"},
        {0x392187u, 2, 1, 0x3920f3u, 0x99u,
         "33e05dabcf5b424c97f68752499fdeb1b1734d0f8cddf6c4e9173bdfd49a159c"},
        {0x397866u, 3, 1, 0x3977d7u, 0x94u,
         "ca9843cad2507c716bbf3c776c558f201a830256b175a7bb6226b2084f50d145"},
        {0x40daccu, 4, 2, 0x40da5du, 0x74u,
         "9bcbf220ed4e7ba760224cec7dd7202b9cce60180ce426e240855f7f724f5f93"},
        {0x5252f8u, 6, 1, 0x5251ceu, 0x12fu,
         "e3a063e37b515b95e20117cd3fa5cc0212ffbc8b4f3f2b01057128d9331bb8de"},
        {0x6cf6a4u, 7, 1, 0x6cf616u, 0x93u,
         "3fc90474303e20a7c7a7fe88d4ac3fff5531bd9c0a90151f5c684509d4191680"},
        {0x6cf730u, 8, 1, 0x6cf6afu, 0x86u,
         "40d734e73f13c81dba4074639aa455de558736ac7cffb140533e2f6b881b7aa5"},
        {0x7fe143u, 9, 1, 0x7fe070u, 0xd8u,
         "0d551a55f3fc9601547693d7c7efad1acd9bf23eb77272b07d0a2cb1ebec401d"},
        {0x7fe7f9u, 10, 1, 0x7fe721u, 0xddu,
         "7cfbe612db258949045bbc6345e71a78978462b4c30fabcae9254bf59e532ca1"},
        {0x7feb8fu, 11, 1, 0x7fead9u, 0xbbu,
         "41e95ebdbfb3acc94f43d1440f6dc98a939acc4f104ee3dfc5b8c95d52cf6a2a"},
        {0x847bfcu, 12, 1, 0x847b70u, 0x91u,
         "e8433d768c200164dfa05512cebe98854c32f5d708bde28acdee52029d4b4b91"},
        {0xbbce8du, 13, 1, 0xbbcdf1u, 0xa1u,
         "ad8d3780cd98870227803ea45b781fdcc4e47dde2d7a428058263e19f3291e9e"},
        {0xe034f6u, 14, 1, 0xe0344au, 0xc4u,
         "7bc3b9b237c9ab854b6a32f1ea5830bbe8307977c87e581537653db3331fb208"},
        {0xe03509u, 14, 1, 0xe0344au, 0xc4u,
         "7bc3b9b237c9ab854b6a32f1ea5830bbe8307977c87e581537653db3331fb208"},
        {0xe035e4u, 15, 1, 0xe03548u, 0xa1u,
         "fd5dce2772a951de91818b0d34206b523da9e1550372b279863868c408c3c972"},
        {0x11f94e8u, 16, 2, 0x11f9471u, 0x7cu,
         "446fac334c0c72fae8283c9259cdc0948b31cf41e6f620577063e93ed4637f21"},
        // clang-format off: tools/dev/x4_build_table.py reads the numbers near these bytes by line
    {0x11fcd15u,18,1,0x11fcc7bu,0x9fu,"362280c06ca535228da1dcc646cead4c0c1042b161edcec19a5529ce4c36054b"},
    {0x6d0b5eu,19,1,0x6d0a94u,0xcfu,"beb16d9c634a58d99feb27d8e8a9e71e55cc501bb7e7e6c27463279c56091340"}};
#define FNOT_POSTS (sizeof(fnot_posts)/sizeof(*fnot_posts))
#define FNOT_SITES (FNOT_QUESTIONS+FNOT_POSTS)
static const unsigned char fnot_inline_original[6]={0xff,0x90,0x20,0x16,0x00,0x00};   /* call qword ptr [rax+0x1620] */
static int view_cas_bytes(unsigned rva,const unsigned char *expected,const unsigned char *value,unsigned n);   /* determinism/attention/view_points/view_points.h */
// clang-format on

/* The post takes the latest record that said yes and clears its own. */
#ifndef X4MP_RUST_FACTION_NOTICES /* with the module in Rust the shell defines them (#[thread_own]) */
static _Thread_local fnot_record fnot_records[FNOT_QUESTIONS];
static _Thread_local uint32_t fnot_seq;
#endif
