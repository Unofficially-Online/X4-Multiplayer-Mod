#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
uint32_t x4perf_camera_guard_image_test(void);
/* The camera guard goes in on X4's own bytes, every pin holds with its jumps in place, and they come out again. */
static void test_camera_guard_image(void) {
    const uint32_t failed = x4perf_camera_guard_image_test();
    if (failed) {
        printf("camera guard on the image: check %u FAILED\n", failed);
    }
    assert(!failed);
    puts("camera guard on the image: 4 jumps in, 5 pins held, 4 jumps out PASS");
}
uint32_t x4perf_pose_guard_image_test(void);
/* The lock on a player's two lists goes in on X4's own bytes, which still read as X4's, a fault inside gives it back, and
 * the jumps come out again. */
static void test_pose_guard_image(void) {
    const uint32_t failed = x4perf_pose_guard_image_test();
    if (failed) {
        printf("pose guard on the image: check %u FAILED\n", failed);
    }
    assert(!failed);
    puts("pose guard on the image: 4 jumps in and hidden, a fault inside, 4 jumps out PASS");
}
uint32_t x4sown_starts_image_test(void);
/* The answer for a script that has not run yet stays in X4 behind a session's end, and the next session takes it anew. */
static void test_starts_image(void) {
    const uint32_t failed = x4sown_starts_image_test();
    if (failed) {
        printf("script starts on the image: check %u FAILED\n", failed);
    }
    assert(!failed);
    puts("script starts on the image: 2 calls in, 1 stays behind the end, 2 in again, 2 out PASS");
}
uint32_t x4sown_stopped_image_test(void);
/* X4's one call of its script director leads to ours behind a session's end, and is X4's again afterwards. */
static void test_stopped_image(void) {
    const uint32_t failed = x4sown_stopped_image_test();
    if (failed) {
        printf("scripts behind the end on the image: check %u FAILED\n", failed);
    }
    assert(!failed);
    puts("scripts behind the end on the image: the call in, out, in again, out PASS");
}
#endif
/* Run the shared page, unwind and clock checks on a private copy of the selected image.
 * Keep the original section bytes. The individual checks manage any executable permissions. */
static void test_shared_native_image(const char *path) {
    FILE *file = fopen(path, "rb");
    assert(file);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), file) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE &&
           dos.e_lfanew > 0 && dos.e_lfanew < 4096);
    assert(!fseek(file, dos.e_lfanew, SEEK_SET) && fread(&nt, 1, sizeof(nt), file) == sizeof(nt));
    assert(nt.Signature == IMAGE_NT_SIGNATURE && nt.FileHeader.Machine == IMAGE_FILE_MACHINE_AMD64 &&
           x4_select_timestamp(nt.FileHeader.TimeDateStamp) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000) &&
           nt.FileHeader.SizeOfOptionalHeader == sizeof(IMAGE_OPTIONAL_HEADER64));
    unsigned char *prior_image = image;
    image = VirtualAlloc(NULL, nt.OptionalHeader.SizeOfImage, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    assert(image);
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), file) == sizeof(section));
        long next = ftell(file);
        assert(section.VirtualAddress <= nt.OptionalHeader.SizeOfImage &&
               section.SizeOfRawData <= nt.OptionalHeader.SizeOfImage - section.VirtualAddress);
        if (section.SizeOfRawData) {
            assert(!fseek(file, section.PointerToRawData, SEEK_SET));
            assert(fread((image + section.VirtualAddress), 1, section.SizeOfRawData, file) ==
                   section.SizeOfRawData);
        }
        assert(!fseek(file, next, SEEK_SET));
    }
    fclose(file);
    assert(!ai_installed && !interrupt_installed);
    test_thunk_native_image();
    test_tu_native_image();
    test_portable_clock_image();
    test_foreign_patches_image();
#if defined(X4_RUST_BRIDGE) && defined(_WIN32)
    test_camera_guard_image();
    test_pose_guard_image();
    test_starts_image();
    test_stopped_image();
#endif
    assert(VirtualFree(image, 0, MEM_RELEASE));
    image = prior_image;
}
