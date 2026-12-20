/* Optional test-harness helper: when X4MP_VIRTUAL_DESKTOP is set to a Windows Virtual Desktop GUID
 * (e.g. 9a70e7d7-0012-4909-b202-553bd7aed942) or 1-based desktop index (e.g. 2), move this X4 process's
 * top-level visible windows onto that virtual desktop using the documented IVirtualDesktopManager COM API.
 * Completely inert (0 threads, 0 COM calls) when X4MP_VIRTUAL_DESKTOP is unset. */
#pragma once

#ifdef _WIN32

typedef struct x4mp_vd_vtbl {
    HRESULT(STDMETHODCALLTYPE *QueryInterface)(void *This, const GUID *riid, void **ppv);
    ULONG(STDMETHODCALLTYPE *AddRef)(void *This);
    ULONG(STDMETHODCALLTYPE *Release)(void *This);
    HRESULT(STDMETHODCALLTYPE *IsWindowOnCurrentVirtualDesktop)(void *This, HWND hwnd, BOOL *on_current);
    HRESULT(STDMETHODCALLTYPE *GetWindowDesktopId)(void *This, HWND hwnd, GUID *desktop_id);
    HRESULT(STDMETHODCALLTYPE *MoveWindowToDesktop)(void *This, HWND hwnd, const GUID *desktop_id);
} x4mp_vd_vtbl;

typedef struct x4mp_vd_iface {
    const x4mp_vd_vtbl *lpVtbl;
} x4mp_vd_iface;

typedef struct x4mp_vd_ctx {
    DWORD pid;
    GUID target;
    x4mp_vd_iface *vdm;
    unsigned moved;
} x4mp_vd_ctx;

static int x4mp_vd_hex(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

static int x4mp_vd_parse_u32(const char *s, unsigned digits, unsigned long *out) {
    unsigned long v = 0;
    for (unsigned i = 0; i < digits; i++) {
        int h = x4mp_vd_hex(s[i]);
        if (h < 0) return 0;
        v = (v << 4) | (unsigned long)h;
    }
    *out = v;
    return 1;
}

static int x4mp_vd_parse_guid(const char *s, GUID *out) {
    if (*s == '{') s++;
    unsigned long d1 = 0, d2 = 0, d3 = 0, b = 0;
    if (!x4mp_vd_parse_u32(s, 8, &d1) || s[8] != '-') return 0;
    if (!x4mp_vd_parse_u32(s + 9, 4, &d2) || s[13] != '-') return 0;
    if (!x4mp_vd_parse_u32(s + 14, 4, &d3) || s[18] != '-') return 0;
    out->Data1 = (unsigned long)d1;
    out->Data2 = (unsigned short)d2;
    out->Data3 = (unsigned short)d3;
    const int off[8] = {19, 21, 24, 26, 28, 30, 32, 34};
    if (s[23] != '-') return 0;
    for (int i = 0; i < 8; i++) {
        if (!x4mp_vd_parse_u32(s + off[i], 2, &b)) return 0;
        out->Data4[i] = (unsigned char)b;
    }
    return 1;
}

static int x4mp_vd_resolve_index(unsigned idx_1based, GUID *out) {
    if (idx_1based == 0 || idx_1based > 32) return 0;
    HMODULE adv = LoadLibraryA("advapi32.dll");
    if (!adv) return 0;
    typedef LONG(WINAPI *reg_open_fn)(HKEY, LPCSTR, DWORD, REGSAM, PHKEY);
    typedef LONG(WINAPI *reg_query_fn)(HKEY, LPCSTR, LPDWORD, LPDWORD, LPBYTE, LPDWORD);
    typedef LONG(WINAPI *reg_close_fn)(HKEY);
    reg_open_fn p_open = (reg_open_fn)(void *)GetProcAddress(adv, "RegOpenKeyExA");
    reg_query_fn p_query = (reg_query_fn)(void *)GetProcAddress(adv, "RegQueryValueExA");
    reg_close_fn p_close = (reg_close_fn)(void *)GetProcAddress(adv, "RegCloseKey");
    int ok = 0;
    if (p_open && p_query && p_close) {
        HKEY hk = NULL;
        if (p_open(HKEY_CURRENT_USER,
                   "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VirtualDesktops",
                   0, KEY_READ, &hk) == ERROR_SUCCESS) {
            unsigned char buf[512];
            DWORD type = 0, sz = sizeof(buf);
            if (p_query(hk, "VirtualDesktopIDs", NULL, &type, buf, &sz) == ERROR_SUCCESS &&
                sz >= idx_1based * 16u) {
                memcpy(out, buf + (idx_1based - 1u) * 16u, 16u);
                ok = 1;
            }
            p_close(hk);
        }
    }
    FreeLibrary(adv);
    return ok;
}

static BOOL CALLBACK x4mp_vd_enum(HWND hwnd, LPARAM lparam) {
    x4mp_vd_ctx *ctx = (x4mp_vd_ctx *)(void *)lparam;
    DWORD pid = 0;
    GetWindowThreadProcessId(hwnd, &pid);
    if (pid != ctx->pid || !IsWindowVisible(hwnd) || GetWindow(hwnd, GW_OWNER) != NULL) {
        return TRUE;
    }
    GUID cur;
    memset(&cur, 0, sizeof(cur));
    if (SUCCEEDED(ctx->vdm->lpVtbl->GetWindowDesktopId(ctx->vdm, hwnd, &cur)) &&
        memcmp(&cur, &ctx->target, sizeof(GUID)) != 0) {
        if (SUCCEEDED(ctx->vdm->lpVtbl->MoveWindowToDesktop(ctx->vdm, hwnd, &ctx->target))) {
            ctx->moved++;
        }
    }
    return TRUE;
}

static DWORD WINAPI x4mp_vd_thread(LPVOID param) {
    GUID target;
    memcpy(&target, param, sizeof(GUID));
    HeapFree(GetProcessHeap(), 0, param);

    HMODULE ole = LoadLibraryA("ole32.dll");
    if (!ole) return 0;
    typedef HRESULT(WINAPI *co_init_fn)(LPVOID, DWORD);
    typedef HRESULT(WINAPI *co_create_fn)(const GUID *, void *, DWORD, const GUID *, void **);
    typedef void(WINAPI *co_uninit_fn)(void);
    co_init_fn p_init = (co_init_fn)(void *)GetProcAddress(ole, "CoInitializeEx");
    co_create_fn p_create = (co_create_fn)(void *)GetProcAddress(ole, "CoCreateInstance");
    co_uninit_fn p_uninit = (co_uninit_fn)(void *)GetProcAddress(ole, "CoUninitialize");
    if (!p_init || !p_create || !p_uninit) {
        FreeLibrary(ole);
        return 0;
    }

    static const GUID clsid_vdm = {
        0xaa509086, 0x5ca9, 0x4c25, {0x8f, 0x95, 0x58, 0x9d, 0x3c, 0x07, 0xb4, 0x8a}};
    static const GUID iid_vdm = {
        0xa5cd92ff, 0x29be, 0x454c, {0x8d, 0x04, 0xd8, 0x28, 0x79, 0xfb, 0x3f, 0x1b}};

    HRESULT hr = p_init(NULL, 0x2 /* COINIT_APARTMENTTHREADED */);
    if (SUCCEEDED(hr) || hr == (HRESULT)0x80010106L /* RPC_E_CHANGED_MODE */) {
        x4mp_vd_iface *vdm = NULL;
        if (SUCCEEDED(p_create(&clsid_vdm, NULL, 0x1 /* CLSCTX_INPROC_SERVER */, &iid_vdm, (void **)&vdm)) &&
            vdm) {
            x4mp_vd_ctx ctx;
            ctx.pid = GetCurrentProcessId();
            ctx.target = target;
            ctx.vdm = vdm;
            ctx.moved = 0;
            for (unsigned i = 0; i < 160; i++) {
                EnumWindows(x4mp_vd_enum, (LPARAM)(void *)&ctx);
                Sleep(i < 80 ? 100 : 500);
            }
            vdm->lpVtbl->Release(vdm);
        }
        if (SUCCEEDED(hr)) p_uninit();
    }
    FreeLibrary(ole);
    return 0;
}

static void x4mp_virtual_desktop_maybe_start(void) {
    static volatile LONG started = 0;
    if (InterlockedCompareExchange(&started, 1, 0) != 0) return;
    char val[64];
    DWORD n = GetEnvironmentVariableA("X4MP_VIRTUAL_DESKTOP", val, (DWORD)sizeof(val));
    if (n == 0 || n >= sizeof(val)) return;
    GUID target;
    memset(&target, 0, sizeof(target));
    int ok = 0;
    if (n >= 36) {
        ok = x4mp_vd_parse_guid(val, &target);
    } else if (n <= 2 && val[0] >= '1' && val[0] <= '9') {
        unsigned idx = (unsigned)(val[0] - '0');
        if (n == 2 && val[1] >= '0' && val[1] <= '9') idx = idx * 10u + (unsigned)(val[1] - '0');
        ok = x4mp_vd_resolve_index(idx, &target);
    }
    if (!ok) return;
    GUID *copy = (GUID *)HeapAlloc(GetProcessHeap(), 0, sizeof(GUID));
    if (!copy) return;
    memcpy(copy, &target, sizeof(GUID));
    HANDLE th = CreateThread(NULL, 0, x4mp_vd_thread, copy, 0, NULL);
    if (th) {
        CloseHandle(th);
    } else {
        HeapFree(GetProcessHeap(), 0, copy);
    }
}

#endif
