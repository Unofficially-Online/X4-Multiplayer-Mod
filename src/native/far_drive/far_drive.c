/* XINPUT1_3.dll beside X4.exe in a game view, for a player whose X4 lies on a drive that holds no links (exFAT;
 * src/lockstep/launcher/fardrive.py, docs/LAUNCHER.md "X4 on a drive without links").
 *
 * X4 opens its catalogues (01.cat, 01.dat ..) from its working folder, the view, before anything of ours could be loaded by
 * it. In such a view they are not there, for they cannot be linked: x4mp-files.txt beside X4.exe names each with the place
 * where it lies. This library is one that X4.exe itself imports (two functions, by number), so Windows loads it from the view
 * before X4's first instruction. It points three of X4.exe's own imports at the functions below, which open a file of that list
 * where it lies, for reading. Every other name goes on as it came. Nothing of X4's code is changed, and no other program is
 * touched. The two functions of the pads are handed on to Windows' own XINPUT1_3.dll.
 *
 * x4mp-files.log beside it says in one line what it found; the launcher puts that into its own log. */
#define WIN32_LEAN_AND_MEAN
#include <windows.h>

#include <stdint.h>
#include <string.h>

__asm__(".section .drectve,\"yn\"\n"
        ".ascii \" -export:XInputGetState,@2 -export:XInputSetState,@3 -export:x4mp_far_drive,@4\"\n"
        ".text\n");

#define NAMES_MAX 256
#define LIST_MAX (256 * 1024)
#define PATH_MAX_W 1024

static wchar_t home[PATH_MAX_W]; /* the folder of X4.exe, without a last separator */
static size_t home_n;
static wchar_t *list; /* the whole list; the rows point into it */
static struct {
    const wchar_t *name, *real;
} row[NAMES_MAX];
static unsigned rows;

static int separator(wchar_t c) {
    return c == L'\\' || c == L'/';
}

static int same(const wchar_t *a, const wchar_t *b, size_t n) {
    for (size_t i = 0; i < n; i++) {
        if (separator(a[i]) && separator(b[i])) {
            continue;
        }
        if (!a[i] || !b[i] || CompareStringOrdinal(a + i, 1, b + i, 1, TRUE) != CSTR_EQUAL) {
            return 0;
        }
    }
    return 1;
}

/* Where the file X4 means lies, or NULL: a name of the list, alone, behind ".\" or behind the view's own folder. */
static const wchar_t *real_of(const wchar_t *path) {
    if (!path || !rows) {
        return NULL;
    }
    if (!wcsncmp(path, L"\\\\?\\", 4)) {
        path += 4;
    }
    if (same(path, home, home_n) && separator(path[home_n])) {
        path += home_n + 1;
    }
    while (path[0] == L'.' && separator(path[1])) {
        path += 2;
    }
    for (const wchar_t *c = path; *c; c++) {
        if (separator(*c) || *c == L':') {
            return NULL;
        }
    }
    for (unsigned i = 0; i < rows; i++) {
        if (CompareStringOrdinal(row[i].name, -1, path, -1, TRUE) == CSTR_EQUAL) {
            return row[i].real;
        }
    }
    return NULL;
}

#define WRITES                                                                                                        \
    (GENERIC_WRITE | GENERIC_ALL | DELETE | WRITE_DAC | WRITE_OWNER | FILE_WRITE_DATA | FILE_APPEND_DATA |              \
     FILE_WRITE_EA | FILE_WRITE_ATTRIBUTES)

static HANDLE WINAPI open_file(LPCWSTR path, DWORD access, DWORD share, LPSECURITY_ATTRIBUTES security, DWORD how,
                               DWORD flags, HANDLE like) {
    const wchar_t *real = how == OPEN_EXISTING && !(access & WRITES) ? real_of(path) : NULL;
    return CreateFileW(real ? real : path, access, share, security, how, flags, like);
}

static DWORD WINAPI attributes(LPCWSTR path) {
    const wchar_t *real = real_of(path);
    return GetFileAttributesW(real ? real : path);
}

static BOOL WINAPI attributes_ex(LPCWSTR path, GET_FILEEX_INFO_LEVELS level, LPVOID out) {
    const wchar_t *real = real_of(path);
    return GetFileAttributesExW(real ? real : path, level, out);
}

/* One of the program's own imports from KERNEL32.dll pointed at `ours`. */
static int point(unsigned char *exe, const char *name, void *ours) {
    const IMAGE_NT_HEADERS64 *nt = (const IMAGE_NT_HEADERS64 *)(exe + ((const IMAGE_DOS_HEADER *)exe)->e_lfanew);
    const IMAGE_DATA_DIRECTORY *where = &nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    if (!where->VirtualAddress) {
        return 0;
    }
    for (const IMAGE_IMPORT_DESCRIPTOR *dll = (const IMAGE_IMPORT_DESCRIPTOR *)(exe + where->VirtualAddress); dll->Name; dll++) {
        if (lstrcmpiA((const char *)(exe + dll->Name), "KERNEL32.dll") || !dll->OriginalFirstThunk) {
            continue;
        }
        const IMAGE_THUNK_DATA64 *names = (const IMAGE_THUNK_DATA64 *)(exe + dll->OriginalFirstThunk);
        IMAGE_THUNK_DATA64 *slots = (IMAGE_THUNK_DATA64 *)(exe + dll->FirstThunk);
        for (size_t i = 0; names[i].u1.AddressOfData; i++) {
            if (IMAGE_SNAP_BY_ORDINAL64(names[i].u1.Ordinal) ||
                strcmp(((const IMAGE_IMPORT_BY_NAME *)(exe + names[i].u1.AddressOfData))->Name, name)) {
                continue;
            }
            DWORD before;
            if (!VirtualProtect(&slots[i], sizeof slots[i], PAGE_READWRITE, &before)) {
                return 0;
            }
            slots[i].u1.Function = (ULONGLONG)(uintptr_t)ours;
            VirtualProtect(&slots[i], sizeof slots[i], before, &before);
            return 1;
        }
    }
    return 0;
}

static int beside(wchar_t *out, const wchar_t *name) {
    if (home_n + 1 + wcslen(name) >= PATH_MAX_W) {
        return 0;
    }
    memcpy(out, home, home_n * sizeof *out);
    out[home_n] = L'\\';
    wcscpy(out + home_n + 1, name);
    return 1;
}

/* x4mp-files.txt: UTF-8, a row for each file: its name, a tab, the whole path where it lies. 0: no list, or none to go by. */
static int read_list(void) {
    wchar_t path[PATH_MAX_W];
    DWORD n = GetModuleFileNameW(NULL, home, PATH_MAX_W);
    while (n && !separator(home[n - 1])) {
        n--;
    }
    if (n < 2) {
        return 0;
    }
    home[home_n = n - 1] = 0;
    if (!beside(path, L"x4mp-files.txt")) {
        return 0;
    }
    HANDLE file = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file == INVALID_HANDLE_VALUE) {
        return 0;
    }
    HANDLE heap = GetProcessHeap();
    char *text = HeapAlloc(heap, 0, LIST_MAX);
    DWORD got = 0;
    int whole = text && ReadFile(file, text, LIST_MAX, &got, NULL) && got && got < LIST_MAX;
    CloseHandle(file);
    int wide = whole ? MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, text, (int)got, NULL, 0) : 0;
    list = wide ? HeapAlloc(heap, HEAP_ZERO_MEMORY, ((size_t)wide + 1) * sizeof *list) : NULL;
    if (list) {
        MultiByteToWideChar(CP_UTF8, 0, text, (int)got, list, wide);
    }
    if (text) {
        HeapFree(heap, 0, text);
    }
    for (wchar_t *at = list; at && *at && rows < NAMES_MAX;) {
        wchar_t *end = at + wcscspn(at, L"\r\n"), *tab = at + wcscspn(at, L"\t\r\n");
        wchar_t *next = end + wcsspn(end, L"\r\n");
        if (*tab == L'\t' && tab > at && end > tab + 1) {
            *tab = *end = 0;
            row[rows].name = at;
            row[rows++].real = tab + 1;
        }
        at = next;
    }
    return rows != 0;
}

static void tell(unsigned calls) {
    wchar_t path[PATH_MAX_W];
    char line[64];
    DWORD wrote;
    if (!beside(path, L"x4mp-files.log")) {
        return;
    }
    HANDLE file = CreateFileW(path, GENERIC_WRITE, FILE_SHARE_READ, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file != INVALID_HANDLE_VALUE) {
        WriteFile(file, line, (DWORD)wsprintfA(line, "files %u, calls %u of 3\r\n", rows, calls), &wrote, NULL);
        CloseHandle(file);
    }
}

BOOL WINAPI DllMain(HINSTANCE self, DWORD why, LPVOID unused) {
    (void)unused;
    if (why == DLL_PROCESS_ATTACH) {
        DisableThreadLibraryCalls(self);
        if (read_list()) {
            unsigned char *exe = (unsigned char *)GetModuleHandleW(NULL);
            tell((unsigned)(point(exe, "CreateFileW", (void *)open_file) + point(exe, "GetFileAttributesW", (void *)attributes) +
                            point(exe, "GetFileAttributesExW", (void *)attributes_ex)));
        }
    }
    return TRUE;
}

/* Its mark, and how many files it has: our fast loader (perf_engine/src/load_fast) takes the same three imports later on, and
 * goes on through this library where it finds it there. */
unsigned x4mp_far_drive(void) {
    return rows;
}

/* The pads: Windows' own library, looked for at the first question (not while Windows loads this one). */
typedef DWORD(WINAPI *pad_fn)(DWORD, void *);

static DWORD pad(unsigned number, DWORD which, void *state) {
    static pad_fn volatile own[4];
    static volatile LONG looked;
    if (!looked) {
        wchar_t path[MAX_PATH + 32];
        UINT n = GetSystemDirectoryW(path, MAX_PATH);
        HMODULE windows = NULL;
        if (n && n < MAX_PATH) {
            wcscpy(path + n, L"\\XINPUT1_3.dll");
            windows = LoadLibraryW(path);
        }
        for (unsigned i = 2; windows && i <= 3; i++) {
            own[i] = (pad_fn)(void *)GetProcAddress(windows, (LPCSTR)(uintptr_t)i);
        }
        InterlockedExchange(&looked, 1);
    }
    return own[number] ? own[number](which, state) : ERROR_DEVICE_NOT_CONNECTED;
}

DWORD WINAPI XInputGetState(DWORD which, void *state) {
    return pad(2, which, state);
}

DWORD WINAPI XInputSetState(DWORD which, void *shake) {
    return pad(3, which, shake);
}
