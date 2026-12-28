/* Request entry test (diagnostics/traces/request.h, against the pinned image): the entry's pinned prefix, the
 * tests' emitter of its trampoline and dispatch, and the continuation. (The request observer's tests went with it.) */
static unsigned char test_request_prefix[10] = {0x48, 0x89, 0x5c, 0x24, 0x08, 0x48, 0x89, 0x74, 0x24, 0x10};
static void test_request_native_image(const char *path) {
    FILE *f = fopen(path, "rb");
    assert(f);
    IMAGE_DOS_HEADER dos;
    IMAGE_NT_HEADERS64 nt;
    assert(fread(&dos, 1, sizeof(dos), f) == sizeof(dos) && dos.e_magic == IMAGE_DOS_SIGNATURE);
    assert(dos.e_lfanew > 0 && dos.e_lfanew < 4096 && !fseek(f, dos.e_lfanew, SEEK_SET));
    assert(fread(&nt, 1, sizeof(nt), f) == sizeof(nt) && nt.Signature == IMAGE_NT_SIGNATURE &&
           nt.FileHeader.Machine == IMAGE_FILE_MACHINE_AMD64 &&
           x4_select_timestamp(nt.FileHeader.TimeDateStamp) &&
           nt.OptionalHeader.SizeOfImage == x4_rva(0x6fa9000) &&
           nt.FileHeader.SizeOfOptionalHeader == sizeof(IMAGE_OPTIONAL_HEADER64));
    unsigned offset = 0;
    for (unsigned i = 0; i < nt.FileHeader.NumberOfSections; i++) {
        IMAGE_SECTION_HEADER section;
        assert(fread(&section, 1, sizeof(section), f) == sizeof(section));
        if (x4_rva(REQUEST_RVA) >= section.VirtualAddress &&
            x4_rva(REQUEST_RVA) + 214 <= section.VirtualAddress + section.SizeOfRawData) {
            offset = section.PointerToRawData + x4_rva(REQUEST_RVA) - section.VirtualAddress;
        }
    }
    unsigned char actual[214];
    assert(offset && !fseek(f, (long)offset, SEEK_SET) && fread(actual, 1, 214, f) == 214);
    fclose(f);
    assert(hash_ok(actual, 214, "ef39acf755eaecacd63bb4b33fe48ad93094952929135412787ef0efe0b3b4b4"));
    unsigned char trampoline[32], dispatch[32];
    void *continuation = NULL;
    assert(request_emit_thunks(trampoline, dispatch, actual, (void *)test_request_native_image));
    memcpy(&continuation, trampoline + 11, 8);
    assert(continuation == actual + 5 && !memcmp(trampoline, actual, 5));
    assert(!memcmp(actual, test_request_prefix, 10));
    memcpy(test_request_prefix, actual, 10);
    puts("pinned native image request prefix/emitter/continuation verified (5 bytes)");
}
