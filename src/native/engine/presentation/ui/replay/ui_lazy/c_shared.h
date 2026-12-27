/* UI lazy, C data in both builds: the lazy updates (rva, stolen bytes, pin). */
static const struct {
    uint32_t rva, stolen, pin_size;
    const char *sha, *name;
} ul_targets[UL_TARGETS] = {
        {0x41a910u, 7u, 0x70u, "5b94da94f107e9c097551381a91e1ff9868ace79480c4cbaf7958292f77f666a", "cargo"},
        {0x4079e0u, 7u, 0x60u, "ed89bcfb65a436f4e90ab33fea2493352ab953f8c6df8ec3d3fa6c07815b45e7", "trade"},
        {0x4d8110u, 5u, 0x40u, "43aa700d29d4015a81690be9b8847b50f6db872c42dd133e7029fc69430027b4", "units"},
        {0x4280e0u, 7u, 0x60u, "28158cae28c0e6a97f4b43565063d3cd89b8825a3ffa6444ea0f9f59bba6fbcd", "build"},
        {0xdcaa00u, 5u, 0x8au, "08d888bafa3fa417939add8ff0ad7c4611cba9f19590235c1bbb61ba648fb58c", "map"},
        {0x3ad660u, 5u, 0x31u, "d9d611ac1e07891b1d03dc17ea064cc7f3495cf705ace65045925963fea97690", "note"},
        {0x420aa0u, 5u, 0xa6u, "d9adda9b0ad0720f4a9c52d65d4241f0125234b695247f151a84af4ba288c3b6", "need"},
        {0x425260u, 5u, 0x31u, "b6dc6ff2203e3d0d927ab062bb52b72dd4015bbfea4f7cd8b943675883c6213d", "money"},
        {0x1080770u, 5u, 0x60u, "d324f38c3082d347c8923095b2c1baf258fdb23c6ce14b74779e7ff090f41318", "orders"},
};
