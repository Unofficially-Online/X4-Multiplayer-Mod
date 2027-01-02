/* far_drive_check.exe LIBRARY: makes a view and a folder on "the other drive" below %TEMP%, lays the library and its list
 * beside a copy of itself, and runs that copy, which asks for files the ways X4 does. Exit 0 is green. */
#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include <stdio.h>
#include <string.h>
#include <wchar.h>

static int bad;
#define CHECK(x) ((x) ? (void)0 : (void)(bad++, printf("RED line %d: %s (error %lu)\n", __LINE__, #x, GetLastError())))

static void put(const wchar_t *folder, const wchar_t *name, const char *text) {
    wchar_t path[1024];
    swprintf(path, 1024, L"%ls\\%ls", folder, name);
    HANDLE file = CreateFileW(path, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    DWORD wrote;
    WriteFile(file, text, (DWORD)strlen(text), &wrote, NULL);
    CloseHandle(file);
}

static int holds(const wchar_t *path, const char *text) {
    char got[64] = {0};
    DWORD n = 0;
    HANDLE file = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, FILE_FLAG_OVERLAPPED * 0, NULL);
    if (file == INVALID_HANDLE_VALUE) {
        return 0;
    }
    ReadFile(file, got, sizeof got - 1, &n, NULL);
    CloseHandle(file);
    return !strcmp(got, text);
}

static int inside(const wchar_t *view, int listed) { /* the copy, started in the view as X4 is */
    wchar_t path[1024];
    HMODULE ours = LoadLibraryW(L"XINPUT1_3.dll"); /* X4 imports it; here it comes by hand, and looks for the same imports */
    CHECK(ours != NULL);
    CHECK(GetFileAttributesW(L"01.cat") != INVALID_FILE_ATTRIBUTES ? listed : !listed);
    if (!listed) {
        CHECK(!holds(L"01.cat", "far cat"));
        CHECK(holds(L"here.txt", "here"));
        return bad;
    }
    WIN32_FILE_ATTRIBUTE_DATA data;
    CHECK(holds(L"01.cat", "far cat"));
    CHECK(holds(L"01.DAT", "far dat"));
    CHECK(holds(L".\\01.dat", "far dat"));
    CHECK(holds(L"./01.dat", "far dat"));
    swprintf(path, 1024, L"%ls\\01.dat", view);
    CHECK(holds(path, "far dat"));
    _wcsupr(path);
    for (wchar_t *c = path; *c; c++) {
        *c = *c == L'\\' ? L'/' : *c;
    }
    CHECK(holds(path, "far dat"));
    CHECK(GetFileAttributesExW(L"01.dat", GetFileExInfoStandard, &data) && data.nFileSizeLow == 7);
    CHECK(holds(L"\x00fcml.dat", "far umlaut"));
    CHECK(holds(L"here.txt", "here")); /* not on the list: the view's own */
    CHECK(!holds(L"02.cat", ""));      /* nobody's: X4 stops counting here */
    CHECK(GetLastError() == ERROR_FILE_NOT_FOUND);
    CHECK(!holds(L"sub\\01.dat", "far dat")); /* another folder's file of that name */
    CHECK(holds(L"sub\\other.dat", "sub"));
    CHECK(CreateFileW(L"01.dat", GENERIC_READ | GENERIC_WRITE, 0, NULL, OPEN_EXISTING, 0, NULL) == INVALID_HANDLE_VALUE);
    HANDLE made = CreateFileW(L"01.dat", GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_FLAG_DELETE_ON_CLOSE, NULL);
    CHECK(made != INVALID_HANDLE_VALUE); /* what is written goes into the view, never to the other drive */
    CloseHandle(made);
    CHECK(holds(L"01.dat", "far dat"));
    CHECK(!holds(L"gone.dat", "")); /* on the list, but the drive is gone */
    unsigned (*mark)(void) = (void *)GetProcAddress(ours, "x4mp_far_drive");
    CHECK(mark && mark() == 4);
    DWORD(WINAPI *state)(DWORD, void *) = (void *)GetProcAddress(ours, (LPCSTR)2), (WINAPI *shake)(DWORD, void *) = (void *)GetProcAddress(ours, (LPCSTR)3);
    char room[64] = {0};
    CHECK(state && shake);
    DWORD pad = state ? state(3, room) : 1;
    CHECK(pad == ERROR_SUCCESS || pad == ERROR_DEVICE_NOT_CONNECTED);
    CHECK(holds(L"x4mp-files.log", "files 4, calls 3 of 3\r\n"));
    return bad;
}

static DWORD run(const wchar_t *view, const wchar_t *words) {
    wchar_t line[2048];
    STARTUPINFOW start = {.cb = sizeof start};
    PROCESS_INFORMATION child;
    DWORD code = 99;
    swprintf(line, 2048, L"\"%ls\\check.exe\" %ls \"%ls\"", view, words, view);
    CHECK(CreateProcessW(NULL, line, NULL, NULL, TRUE, 0, NULL, view, &start, &child));
    WaitForSingleObject(child.hProcess, 60000);
    GetExitCodeProcess(child.hProcess, &code);
    CloseHandle(child.hProcess);
    CloseHandle(child.hThread);
    return code;
}

int wmain(int argc, wchar_t **argv) {
    if (argc == 3 && (!wcscmp(argv[1], L"--listed") || !wcscmp(argv[1], L"--plain"))) {
        return inside(argv[2], !wcscmp(argv[1], L"--listed"));
    }
    wchar_t temp[MAX_PATH], base[MAX_PATH + 64], view[MAX_PATH + 80], far_folder[MAX_PATH + 80], path[1024], self[1024], rows[4096];
    char text[8192];
    if (argc != 2 || !GetTempPathW(MAX_PATH, temp)) {
        puts("far_drive_check.exe LIBRARY");
        return 2;
    }
    swprintf(base, MAX_PATH + 64, L"%lsfar-drive-check-%lu", temp, GetCurrentProcessId());
    swprintf(view, MAX_PATH + 80, L"%ls\\view", base);
    swprintf(far_folder, MAX_PATH + 80, L"%ls\\the other drive", base);
    swprintf(path, 1024, L"%ls\\sub", view);
    CHECK(CreateDirectoryW(base, NULL) && CreateDirectoryW(view, NULL) && CreateDirectoryW(far_folder, NULL) && CreateDirectoryW(path, NULL));
    put(path, L"other.dat", "sub");
    put(view, L"here.txt", "here");
    put(far_folder, L"01.cat", "far cat");
    put(far_folder, L"01.dat", "far dat");
    put(far_folder, L"\x00fcml.dat", "far umlaut");
    GetModuleFileNameW(NULL, self, 1024);
    swprintf(path, 1024, L"%ls\\check.exe", view);
    CHECK(CopyFileW(self, path, FALSE));
    swprintf(path, 1024, L"%ls\\XINPUT1_3.dll", view);
    CHECK(CopyFileW(argv[1], path, FALSE));
    CHECK(run(view, L"--plain") == 0); /* without a list: nothing is changed */
    swprintf(rows, 4096, L"01.cat\t%ls\\01.cat\n01.dat\t%ls\\01.dat\r\nno tab here\n\x00fcml.dat\t%ls\\\x00fcml.dat\ngone.dat\tQ:\\no such drive\\gone.dat\n",
             far_folder, far_folder, far_folder);
    WideCharToMultiByte(CP_UTF8, 0, rows, -1, text, sizeof text, NULL, NULL);
    put(view, L"x4mp-files.txt", text);
    CHECK(run(view, L"--listed") == 0);
    CHECK(holds(L"", "") == 0);
    swprintf(path, 1024, L"%ls\\01.dat", far_folder);
    CHECK(holds(path, "far dat")); /* as it was */
    printf(bad ? "far_drive: %d RED\n" : "far_drive: GREEN\n", bad);
    wchar_t clear[2048];
    swprintf(clear, 2048, L"cmd /c rmdir /s /q \"%ls\"", base);
    _wsystem(clear);
    return bad != 0;
}
