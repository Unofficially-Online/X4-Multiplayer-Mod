/* Pilot slots, part: the pins' table and the update call's bytes (C in both builds: the tests read them by
 * name; x4_needs.h checks them). */

/* Pins (build 9.00): the call site with its neighbourhood, the routed and wrapped vfuncs, take and release
 * control with their controller factory, and the getters the scope satisfies. Other modules patch their own
 * calls inside UniverseFrameUpdate, so this pins the call site's neighbourhood only; the image test hashes
 * the whole function. */
static const struct {
    unsigned rva, size;
    const char *sha;
} pslot_pin_table[] = {
        {0x9fe2a9, 0x33,
         "7ce653dcf89011d22010f2ceb315c853d46ef170a4ea6339590ffde18658bd67"}, /* 9fc550 -> rdi, game time -> xmm1, the call */
        {0xd8a680, 141, "732be0557cfb5103282ab7743d0949f8f43e334df6c2aaaeba5a4d3a4cbf64e9"}, /* vfunc6 head */
        {0xd8b3e0, 135, "7c6fd539b01b174e2a6f5a06dbeebae2b2be8d3cbbdbb808167cdb3551cf9f22"}, /* vfunc7 head */
        {0xd8b790, 536, "00d51884aa385b3e085f78e78c754d7de98a664281fd0f7276932cc3481f0792"}, /* vfunc10 */
        {0xd97e80, 3926, "2b297f805f6795a221c5c4ab139615e396380a46d000085902f41cca2aa50724"}, /* vfunc33 */
        {0xd98e50, 4959, "09d2e0bb638b687d15713ed8042d918622493c75a217c1d753c244ec488fb384"}, /* vfunc34 */
        {0xd9cdb0, 202, "4bf36ee839d2c6e13cd05f73a203a795dfd818ffb6c9c541df1d5a7d1219b573"}, /* vfunc35 */
        {0xd98de0, 111, "e1e9e6b015b5270829cb2a4f981cbf0d6682d8211d42528c3e928ffb58f9f478"}, /* vfunc36 */
        {0x4ed040, 144,
         "86e4c032c48f7b681dd7c2d189723e6ab6d700591f03293e12b895d831ac65bd"}, /* take control */
        {0x4500a0, 730,
         "9c05b270f67d60de38a00713724c8e6cce9e2934692151be662e878d62b883d9"}, /* Controllable take */
        {0x7e1f10, 100,
         "d82afe88fdea028b34c229f6c44cb3903cdf909d3257bd803318b4b7f9321cb6"}, /* release control */
        {0x450380, 1110,
         "8682c85c8ad6cc9040517c50831418a3ed43fb11b80c5d599fb8169baa5ac60e"}, /* Controllable release */
        {0xd83ae0, 761,
         "8dc02f6d8f93ead6ba5f019efcebfcc668721cfb63bf05de76f6c1b44616cd93"}, /* PlayerController from the Agent's */
        {0xd83550, 787,
         "e97ff648019827beca69d4b62e3411c90d59f846d6eae31a1c4209477c1a70df"}, /* PlayerController, new */
        {0xd84c20, 1244, "be54c529ecbce01377450ef1c583fe747c80399bac1b226fd9d58ce41f973a17"}, /* bank reset */
        {0xd8dfe0, 1022,
         "c860534e68204c9e8309d38549afbd3a00c6372f8c564d96ef88893497f57e9c"}, /* environment */
        {0xd9bf70, 163,
         "b8c0b8b83decfbed296f7de7dc147d4d8e81e16a9ee811f4be000a88cd36b4c8"}, /* vfunc49 assist */
        {0x55b150, 273,
         "dd70be4494461ad9d35c55a1a413f1cdfc5c7bdd348974df2928f4853a1d2522"}, /* the player's occupied ship */
        {0x9f7860, 233,
         "2a2c6ea4ca48d79475c17527433f4941bfb567f34bd091958eee92f1832a573b"}, /* the player's ship (class 0x49) */
        {0x70e580, 28,
         "be9be51346175f6fa098fc794543d8e021870885cebf0f76e3c1b518ff8a1dc1"}, /* Player::vfunc906 */
        {0xea5a70, 25,
         "11a6d2c6519e9c4b3763d2e36fd123b4d831564236675cf5165a1b7acf159c08"}}; /* Agent transform */
#define PSLOT_PIN_COUNT (sizeof(pslot_pin_table) / sizeof(*pslot_pin_table))
static const unsigned char pslot_call_bytes[5] = {0xe8, 0xa4, 0x6e, 0x39, 0x00}; /* call d95180 from 9fe2dc */
#define pslot_call_bytes X4EXPECT(PSLOT_CALL_SITE, pslot_call_bytes, 5)
