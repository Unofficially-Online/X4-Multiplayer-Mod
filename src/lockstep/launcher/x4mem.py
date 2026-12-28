"""The X4 a launcher started itself (x4ls lobby's, in a disposable profile) told a session's seed while it runs, so that
it takes a session of another seed in place instead of starting again with another -seed: (netlobby.LobbyGame.take).

reports/INPLACE-STUDY-20261126.txt section 3 (X4-Multiplayer-inplace): -seed:<v> is parsed once into GameClient+0x218
(the number) and +0x220 (its text, a std::string); GameClass::Load and NewGame read them at every load and new game,
before the databases are seeded (GodDB, JobDB), and Load does not take the seed from the save. Written before the
session's load they give exactly what -seed: gives (measured there: g_SessionSeed 276944566 after such a write).

Only a known X4 build is written to (SEED_BUILDS: 9.00 and its hotfix, by the PE TimeDateStamp): the running image's
TimeDateStamp and SizeOfImage are the X4.exe file's, and the code that reads the fields (GameClass::Load's forced-seed
test, GetForcedOrRandomSessionSeed) is, at that build's own addresses, byte for byte the file's AND the bytes this table
names (SHA-256). Until 9 Dec the ranges were the 9.00 RVAs compared with the running file only, which every unpatched
build passes: on the hotfix they are other code (its seed reader is 0x120 further on). Anything else, and every failed
read back, refuses (the caller starts X4 again instead). Never used on an X4 the launcher did not start (the player's
own)."""
import ctypes
import hashlib
import sys
from pathlib import Path

SEED_NUMBER, SEED_TEXT = 0x218, 0x220
FILEIO_PERSONAL = 0x28          # FileIO+0x28: personal folder std::string (UTF-8, trailing backslash)
STRING_SIZE, STRING_CAPACITY = 0x10, 0x18   # MSVC std::string: 16 bytes of buffer or pointer, then size, capacity
PACKAGE_ORIGINAL = b'\x74\x1f'  # je +0x1f past lua_pushnil / lua_setglobal("package") when uisafemode is off
PACKAGE_UNLOCKED = b'\xeb\x1f'  # jmp +0x1f: keep `package` in newly created UI states (restored after session load)
PAGE_READWRITE = 0x04
PAGE_EXECUTE_READWRITE = 0x40
MEM_COMMIT = 0x1000
MEM_RESERVE = 0x2000
PROFILE_ALLOC_BYTES = 256       # allocated buffer size in X4 when FileIO+0x28 capacity < target path length
# {PE TimeDateStamp: (build name, the GameClient* global's RVA, ((code RVA, length, SHA-256 of those bytes), ...))}: the
# pins are GameClass::Load's forced-seed test before ImportDatabases and GetForcedOrRandomSessionSeed (both read
# GameClient+0x218/+0x220) of each build. The hotfix (lockstep.launcher.x4_builds 'environment_zone') moves that code by
# 0x120 and keeps the global (its data map's delta there is 0, src/native/engine/x4/build_table.h).
SEED_BUILDS = {
    0x6a1eaded: ('9.00', 0x6cf1520, (
        (0x9ee850, 0x60, '67184f59ab509d39c32ba5716c884b9cfe5d6ecaf23a02cd8d5cda3ff1bc0299'),
        (0x975c20, 0x55, '06de048730e20faa91e9cca5e9c83d5c61794f5eeb4abaf3c9b0460a01a76ad1'))),
    0x6b0ef151: ('environment_zone', 0x6cf1520, (
        (0x9ee970, 0x60, '0ff291da0fabe6b5a2b7013dbc580dc1a079850cca9f2a34fcf8559c8dcfca6e'),
        (0x975d40, 0x55, '06de048730e20faa91e9cca5e9c83d5c61794f5eeb4abaf3c9b0460a01a76ad1'))),
    0x6b0eef6c: ('gog', 0x6ce4f48, (   # GOG's X4.exe of build 634655: the same functions, other places
        (0x9e67c0, 0x60, '5f9c1382a080aa835e10f2439bc8858a109135d4fc88170d6e699d6707ad7532'),
        (0x96db90, 0x55, '06de048730e20faa91e9cca5e9c83d5c61794f5eeb4abaf3c9b0460a01a76ad1'))),
}
# {PE TimeDateStamp: (build name, FileIO* global's RVA, ((code RVA, length, SHA-256), ...))}:
# pins are GetSaveFolderPath (reads [FileIO]+0x28 + "save\\") and XLib::RemoveFile (base[personal] = FileIO+8+0x20*p).
# Both 9.00 (611726) and hotfix 634655 keep g_FileIO at 0x6cf1558; code shifts +0x30 / +0x170 respectively.
PROFILE_BUILDS = {
    0x6a1eaded: ('9.00', 0x6cf1558, (
        (0x23e290, 0x9a, '3b98a004113189f045c98ffae287e3cd665459639b95a04f0949ea91efc24db6'),
        (0x14cc360, 0x60, 'f3f9f7154ca270edab9f5e83314cac79637afbc5645b49563d0c7ec70b074165'))),
    0x6b0ef151: ('environment_zone', 0x6cf1558, (
        (0x23e2c0, 0x9a, '431f0316b204b8d9b5242afd12929e0f22a61f02b4ac13df666d1551f903a1fb'),
        (0x14cc4d0, 0x60, '7bf3e0c25707d2b5d4f1ee94a837d6e426b82d534e5395f97f2d3c7feb1d35ed'))),
    0x6b0eef6c: ('gog', 0x6ce4f80, (
        (0x2365b0, 0x9a, '6d38e60bfdacedb5edf51dc4be575fcbda8c5fcb1e17ee612ee978aa1c24ba0e'),
        (0x14c3eb0, 0x60, 'e5eed65389e2f7ab2572b20e116b4e9d65133424f97ba4b643432cd1c1e7b66e'))),
}
# {PE TimeDateStamp: (build name, branch RVA of `74 1f`, ((code RVA, length, SHA-256), ...))}:
# pins the 0x50-byte uisafemode check in UI Lua state init (`test al, al; je +0x1f` at +0x29).
PACKAGE_BUILDS = {
    0x6a1eaded: ('9.00', 0xaf8089, (
        (0xaf8060, 0x50, 'ff20eecdaed38d17ed5f6c96f4ed7ca6c1681678ec3e064cd537889331bc777d'),)),
    0x6b0ef151: ('environment_zone', 0xaf81a9, (
        (0xaf8180, 0x50, '25fcb31cac3f9ea6d16aae1d676b4a46e92ba0354e491057b3c422ed983581bb'),)),
    0x6b0eef6c: ('gog', 0xaf1259, (
        (0xaf1230, 0x50, '2665ae0dbe9ae4d2f1b17f8fce7a3f0d58a7ef58c4d860a3211454da3760eef8'),)),
}
PROCESS_ACCESS = 0x0008 | 0x0010 | 0x0020 | 0x0400   # VM_OPERATION, VM_READ, VM_WRITE, QUERY_INFORMATION


class Refused(Exception):
    """The seed was not written: the text says why."""


def pe_layout(data):
    """(TimeDateStamp, SizeOfImage, [(virtual address, virtual size, raw offset, raw size)]) of a PE file's bytes."""
    if data[:2] != b'MZ':
        raise Refused('not a PE file')
    nt = int.from_bytes(data[0x3c:0x40], 'little')
    if data[nt:nt + 4] != b'PE\0\0':
        raise Refused('no PE header')
    sections = int.from_bytes(data[nt + 6:nt + 8], 'little')
    stamp = int.from_bytes(data[nt + 8:nt + 12], 'little')
    optional_size = int.from_bytes(data[nt + 20:nt + 22], 'little')
    size = int.from_bytes(data[nt + 24 + 56:nt + 24 + 60], 'little')
    table = nt + 24 + optional_size
    rows = []
    for index in range(sections):
        row = data[table + 40 * index:table + 40 * index + 40]
        rows.append((int.from_bytes(row[12:16], 'little'), int.from_bytes(row[8:12], 'little'),
                     int.from_bytes(row[20:24], 'little'), int.from_bytes(row[16:20], 'little')))
    return stamp, size, rows


def file_bytes(data, layout, rva, length):
    """The file's bytes at an RVA (a range inside one section's raw data)."""
    for address, virtual, raw, raw_size in layout[2]:
        if address <= rva and rva + length <= address + min(virtual, raw_size):
            offset = raw + rva - address
            return data[offset:offset + length]
    raise Refused(f'RVA {rva:#x} is in no section of the file')


class Memory:
    """Another process's memory (ReadProcessMemory / WriteProcessMemory), its image base the first module's."""

    def __init__(self, pid):
        if sys.platform != 'win32':
            raise Refused('Windows only')
        from ctypes import wintypes
        self.k32 = ctypes.WinDLL('kernel32', use_last_error=True)
        psapi = ctypes.WinDLL('psapi', use_last_error=True)
        self.k32.OpenProcess.restype = wintypes.HANDLE
        self.k32.ReadProcessMemory.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t,
                                               ctypes.POINTER(ctypes.c_size_t)]
        self.k32.WriteProcessMemory.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t,
                                                ctypes.POINTER(ctypes.c_size_t)]
        self.k32.VirtualProtectEx.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_size_t, wintypes.DWORD,
                                              ctypes.POINTER(wintypes.DWORD)]
        self.k32.VirtualAllocEx.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_size_t, wintypes.DWORD,
                                            wintypes.DWORD]
        self.k32.VirtualAllocEx.restype = ctypes.c_void_p
        self.k32.FlushInstructionCache.argtypes = [wintypes.HANDLE, ctypes.c_void_p, ctypes.c_size_t]
        self.k32.CloseHandle.argtypes = [wintypes.HANDLE]
        psapi.EnumProcessModulesEx.argtypes = [wintypes.HANDLE, ctypes.c_void_p, wintypes.DWORD,
                                               ctypes.POINTER(wintypes.DWORD), wintypes.DWORD]
        self.handle = self.k32.OpenProcess(PROCESS_ACCESS, False, int(pid))
        if not self.handle:
            raise Refused(f'X4 pid {pid} cannot be opened ({ctypes.get_last_error()})')
        modules = (ctypes.c_void_p * 8)()
        need = wintypes.DWORD()
        if not psapi.EnumProcessModulesEx(self.handle, modules, ctypes.sizeof(modules), ctypes.byref(need), 3) or not modules[0]:
            self.close()
            raise Refused(f'X4 pid {pid}: its modules cannot be listed ({ctypes.get_last_error()})')
        self.base = modules[0]

    def read(self, address, length):
        buffer = ctypes.create_string_buffer(length)
        got = ctypes.c_size_t()
        if not self.k32.ReadProcessMemory(self.handle, ctypes.c_void_p(address), buffer, length, ctypes.byref(got)) \
                or got.value != length:
            raise Refused(f'X4 memory at {address:#x} cannot be read')
        return buffer.raw

    def write(self, address, data):
        got = ctypes.c_size_t()
        if not self.k32.WriteProcessMemory(self.handle, ctypes.c_void_p(address), data, len(data), ctypes.byref(got)) \
                or got.value != len(data):
            raise Refused(f'X4 memory at {address:#x} cannot be written')

    def alloc(self, size):
        """Allocate `size` bytes of RW memory inside the target X4 process via VirtualAllocEx."""
        address = self.k32.VirtualAllocEx(self.handle, None, int(size), MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE)
        if not address:
            raise Refused(f'VirtualAllocEx({size}) failed ({ctypes.get_last_error()})')
        return int(address)

    def patch_code(self, rva, expected, value):
        """Compare-and-write code bytes at `base + rva` with RWX protect + icache flush + read-back."""
        from ctypes import wintypes
        address = self.base + int(rva)
        current = self.read(address, len(expected))
        if current != expected:
            raise Refused(f'X4 code at {rva:#x} holds {current.hex()}, expected {expected.hex()}')
        old = wintypes.DWORD()
        if not self.k32.VirtualProtectEx(self.handle, ctypes.c_void_p(address), len(value), PAGE_EXECUTE_READWRITE,
                                         ctypes.byref(old)):
            raise Refused(f'VirtualProtectEx failed at {address:#x} ({ctypes.get_last_error()})')
        try:
            self.write(address, value)
        finally:
            ignored = wintypes.DWORD()
            self.k32.VirtualProtectEx(self.handle, ctypes.c_void_p(address), len(value), old.value, ctypes.byref(ignored))
            self.k32.FlushInstructionCache(self.handle, ctypes.c_void_p(address), len(value))
        if self.read(address, len(value)) != value:
            raise Refused(f'X4 code patch at {rva:#x} did not read back as written')

    def close(self):
        if self.handle:
            self.k32.CloseHandle(self.handle)
            self.handle = None


def quad(memory, address):
    return int.from_bytes(memory.read(address, 8), 'little')


def pinned(memory, exe_data, builds=None):
    """The running image is the X4.exe file at its headers, the file is a build of SEED_BUILDS (builds: a test's table),
    and every pinned range of that build is, in memory and in the file, the bytes the table names (Refused otherwise).
    Returns the build's (name, GameClient RVA, pins)."""
    layout = pe_layout(exe_data)
    head = memory.read(memory.base, 0x400)
    nt = int.from_bytes(head[0x3c:0x40], 'little')
    stamp = int.from_bytes(head[nt + 8:nt + 12], 'little')
    size = int.from_bytes(head[nt + 24 + 56:nt + 24 + 60], 'little')
    if (stamp, size) != layout[:2]:
        raise Refused(f'another X4 build is running (stamp {stamp:#x}, size {size:#x})')
    build = (SEED_BUILDS if builds is None else builds).get(stamp)
    if build is None:
        raise Refused(f'X4 build {stamp:#x} is not one whose seed fields are known')
    for rva, length, sha in build[2]:
        code = file_bytes(exe_data, layout, rva, length)
        if hashlib.sha256(code).hexdigest() != sha or memory.read(memory.base + rva, length) != code:
            raise Refused(f'X4 code at {rva:#x} is not the pinned build\'s ({build[0]})')
    return build


def seed_of(memory, gameclient):
    """(the forced seed number, its text) of the running X4; gameclient: the RVA of its GameClient* global (pinned)."""
    client = quad(memory, memory.base + gameclient)
    if not client:
        raise Refused('X4 has no GameClient yet')
    number = quad(memory, client + SEED_NUMBER)
    raw = memory.read(client + SEED_TEXT, 0x20)
    size = int.from_bytes(raw[STRING_SIZE:STRING_SIZE + 8], 'little')
    capacity = int.from_bytes(raw[STRING_CAPACITY:STRING_CAPACITY + 8], 'little')
    pointer = int.from_bytes(raw[:8], 'little') if capacity > 15 else client + SEED_TEXT
    text = memory.read(pointer, size).decode('ascii', 'replace') if size else ''
    return number, text


def force_seed(pid, exe, seed, memory=None, log=None):
    """The running X4 (pid; exe: the X4.exe file it was started from) loads the next game with this seed, as if it had
    been started with -seed:<seed>. Raises Refused (nothing written, or the write undone where it can be) unless the
    build is a known one (pinned) and the fields read back as written."""
    seed = int(seed)
    if not 0 < seed < (1 << 32):
        raise Refused(f'{seed} is not a seed X4 takes')
    text = str(seed).encode('ascii')
    memory = memory or Memory(pid)
    try:
        _name, gameclient, _pins = pinned(memory, Path(exe).read_bytes())
        client = quad(memory, memory.base + gameclient)
        if not client:
            raise Refused('X4 has no GameClient yet')
        raw = memory.read(client + SEED_TEXT, 0x20)
        capacity = int.from_bytes(raw[STRING_CAPACITY:STRING_CAPACITY + 8], 'little')
        if capacity < len(text):
            raise Refused('the seed text does not fit X4\'s string')
        pointer = int.from_bytes(raw[:8], 'little') if capacity > 15 else client + SEED_TEXT
        memory.write(client + SEED_NUMBER, seed.to_bytes(8, 'little'))
        memory.write(pointer, text + b'\0')
        memory.write(client + SEED_TEXT + STRING_SIZE, len(text).to_bytes(8, 'little'))
        if seed_of(memory, gameclient) != (seed, text.decode()):
            raise Refused('the seed did not read back as written')
        if log:
            log(f'X4 pid {pid}: its next load takes the seed {seed} (GameClient+{SEED_NUMBER:#x}, as -seed: gives)')
    finally:
        if hasattr(memory, 'close'):
            memory.close()


def _read_std_string(memory, address):
    """Read an MSVC std::string at `address` -> (buffer_ptr, size, capacity, decoded_utf8)."""
    raw = memory.read(address, 0x20)
    size = int.from_bytes(raw[STRING_SIZE:STRING_SIZE + 8], 'little')
    capacity = int.from_bytes(raw[STRING_CAPACITY:STRING_CAPACITY + 8], 'little')
    pointer = int.from_bytes(raw[:8], 'little') if capacity > 15 else address
    text = memory.read(pointer, size).decode('utf-8', 'replace') if size else ''
    return pointer, size, capacity, text


def profile_of(memory, fileio_rva):
    """Read the running X4's personal folder string from `[FileIO]+0x28` (UTF-8, trailing backslash)."""
    fileio = quad(memory, memory.base + fileio_rva)
    if not fileio:
        raise Refused('X4 has no FileIO yet')
    return _read_std_string(memory, fileio + FILEIO_PERSONAL)[3]


def redirect_profile(pid, exe, target_path, memory=None, log=None, builds=None):
    """Redirect a running X4's personal folder (`[FileIO]+0x28`) to `target_path` before a session LoadGame.

    Fail-closed on unpinned builds, missing FileIO, insufficient std::string capacity, or failed read-back.
    Returns `(old_path, new_path)` as decoded UTF-8 strings.
    """
    normalized = str(target_path).replace('/', '\\').rstrip('\\') + '\\'
    encoded = normalized.encode('utf-8')
    if len(encoded) < 4:
        raise Refused(f'{target_path!r} is not a valid personal folder path')
    memory = memory or Memory(pid)
    try:
        name, fileio_rva, _pins = pinned(memory, Path(exe).read_bytes(), builds=PROFILE_BUILDS if builds is None else builds)
        fileio = quad(memory, memory.base + fileio_rva)
        if not fileio:
            raise Refused('X4 has no FileIO yet')
        pointer, _old_size, capacity, old_text = _read_std_string(memory, fileio + FILEIO_PERSONAL)
        if capacity < len(encoded):
            if not hasattr(memory, 'alloc'):
                raise Refused(f'personal folder path ({len(encoded)} B) exceeds X4 std::string capacity ({capacity} B)')
            alloc_size = max(PROFILE_ALLOC_BYTES, len(encoded) + 1)
            new_ptr = memory.alloc(alloc_size)
            new_capacity = alloc_size - 1
            memory.write(new_ptr, encoded + b'\0')
            # Atomically update MSVC std::string (ptr, padding, size, capacity) in one 32-byte write.
            triad = (new_ptr.to_bytes(8, 'little') + bytes(8)
                     + len(encoded).to_bytes(8, 'little') + new_capacity.to_bytes(8, 'little'))
            memory.write(fileio + FILEIO_PERSONAL, triad)
        else:
            memory.write(pointer, encoded + b'\0')
            memory.write(fileio + FILEIO_PERSONAL + STRING_SIZE, len(encoded).to_bytes(8, 'little'))
        actual = profile_of(memory, fileio_rva)
        if actual != normalized:
            raise Refused(f'personal folder did not read back as written ({actual!r} != {normalized!r})')
        if log:
            log(f'X4 pid {pid} ({name}): personal folder redirected {old_text!r} -> {actual!r} (FileIO+{FILEIO_PERSONAL:#x})')
        return old_text, actual
    finally:
        if hasattr(memory, 'close'):
            memory.close()


def _patch_code(memory, rva, expected, value):
    """Apply a verified code-byte compare-and-write via `memory.patch_code` (or FakeMemory read/write)."""
    if hasattr(memory, 'patch_code'):
        memory.patch_code(rva, expected, value)
        return
    address = memory.base + int(rva)
    current = memory.read(address, len(expected))
    if current != expected:
        raise Refused(f'X4 code at {rva:#x} holds {current.hex()}, expected {expected.hex()}')
    memory.write(address, value)
    if memory.read(address, len(value)) != value:
        raise Refused(f'X4 code patch at {rva:#x} did not read back as written')


def unlock_package_once(pid, exe, restore=False, memory=None, log=None, builds=None):
    """Toggle X4's 2-byte `uisafemode` package-removal branch (`74 1f` <-> `eb 1f`) for pinned 9.00 & 634655 builds.

    With `restore=False`: verifies every pinned byte against the file & table SHA-256 and patches `74 1f -> eb 1f`
    so the next UI state keeps `package` (for `package.loadlib` of `x4lan_gate_64.dll`).
    With `restore=True`: verifies the surrounding pinned bytes match the file and restores `eb 1f -> 74 1f`.
    Fail-closed with read-back verification. Returns `(build_name, branch_rva)`.
    """
    exe_data = Path(exe).read_bytes()
    layout = pe_layout(exe_data)
    table = PACKAGE_BUILDS if builds is None else builds
    memory = memory or Memory(pid)
    try:
        head = memory.read(memory.base, 0x400)
        nt = int.from_bytes(head[0x3c:0x40], 'little')
        stamp = int.from_bytes(head[nt + 8:nt + 12], 'little')
        size = int.from_bytes(head[nt + 24 + 56:nt + 24 + 60], 'little')
        if (stamp, size) != layout[:2]:
            raise Refused(f'another X4 build is running (stamp {stamp:#x}, size {size:#x})')
        build = table.get(stamp)
        if build is None:
            raise Refused(f'X4 build {stamp:#x} is not one whose uisafemode package branch is known')
        name, branch_rva, pins = build
        expected_live = PACKAGE_UNLOCKED if restore else PACKAGE_ORIGINAL
        target_live = PACKAGE_ORIGINAL if restore else PACKAGE_UNLOCKED
        for rva, length, sha in pins:
            code = file_bytes(exe_data, layout, rva, length)
            if hashlib.sha256(code).hexdigest() != sha:
                raise Refused(f'X4.exe file code at {rva:#x} is not the pinned build\'s ({name})')
            expected_region = bytearray(code)
            if rva <= branch_rva and branch_rva + len(expected_live) <= rva + length:
                rel = branch_rva - rva
                if bytes(expected_region[rel:rel + len(PACKAGE_ORIGINAL)]) != PACKAGE_ORIGINAL:
                    raise Refused(f'X4.exe file at branch {branch_rva:#x} does not hold {PACKAGE_ORIGINAL.hex()}')
                expected_region[rel:rel + len(expected_live)] = expected_live
            if memory.read(memory.base + rva, length) != bytes(expected_region):
                raise Refused(f'X4 live code at {rva:#x} does not match expected pinned state ({name})')
        _patch_code(memory, branch_rva, expected_live, target_live)
        if log:
            action = 'restored' if restore else 'unlocked'
            log(f'X4 pid {pid} ({name}): uisafemode package branch {action} at {branch_rva:#x} '
                f'({expected_live.hex()} -> {target_live.hex()})')
        return name, branch_rva
    finally:
        if hasattr(memory, 'close'):
            memory.close()
