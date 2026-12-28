"""lockstep.launcher.x4mem: a launcher's own X4 told a session's seed while it runs (GameClient+0x218 and its text at
+0x220, as -seed: sets them; reports/INPLACE-STUDY-20261126.txt section 3), on a fake process memory and a small fake
X4.exe: written only for the pinned build (its headers and pinned code equal the file's), read back, refused otherwise.
No X4 runs here (a real X4's write is a live check)."""
import hashlib
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import x4mem  # noqa: E402

BASE = 0x140000000
STAMP, SIZE = 0x6a1eaded, 0x20000
CODE_RVA, CODE = 0x1100, bytes(range(64))       # stands in for the pinned code ranges
CLIENT_RVA = 0x1800                              # stands in for RVA_GAMECLIENT
CLIENT = 0x50000000                              # the GameClient object (heap)


def fake_exe():
    """A PE file: MZ, PE header (stamp, SizeOfImage), one section mapping RVA 0x1000.. to file offset 0x400.."""
    data = bytearray(0x2000)
    data[:2] = b'MZ'
    nt = 0x80
    data[0x3c:0x40] = nt.to_bytes(4, 'little')
    data[nt:nt + 4] = b'PE\0\0'
    data[nt + 6:nt + 8] = (1).to_bytes(2, 'little')
    data[nt + 8:nt + 12] = STAMP.to_bytes(4, 'little')
    data[nt + 20:nt + 22] = (0xF0).to_bytes(2, 'little')
    data[nt + 24 + 56:nt + 24 + 60] = SIZE.to_bytes(4, 'little')
    table = nt + 24 + 0xF0
    section = (b'.text\0\0\0' + (0x1000).to_bytes(4, 'little') + (0x1000).to_bytes(4, 'little')
               + (0x1000).to_bytes(4, 'little') + (0x400).to_bytes(4, 'little'))
    data[table:table + len(section)] = section
    data[0x400 + CODE_RVA - 0x1000:0x400 + CODE_RVA - 0x1000 + len(CODE)] = CODE
    return bytes(data)


class FakeMemory:
    """The running image as the file maps it, and the GameClient on the heap with -seed:276944566's fields."""

    def __init__(self, exe, code=CODE, seed_text=b'276944566', capacity=15):
        self.base = BASE
        self.regions = {}
        image = bytearray(0x2000)
        image[:0x400] = exe[:0x400]
        image[0x1000:0x2000] = exe[0x400:0x1400]
        image[CODE_RVA:CODE_RVA + len(code)] = code
        image[CLIENT_RVA:CLIENT_RVA + 8] = CLIENT.to_bytes(8, 'little')
        self.regions[BASE] = image
        client = bytearray(0x300)
        client[0x218:0x220] = int(seed_text or b'0').to_bytes(8, 'little')
        if capacity <= 15:   # the short string's buffer is in the object
            client[0x220:0x220 + len(seed_text)] = seed_text
        else:
            client[0x220:0x228] = (0x60000000).to_bytes(8, 'little')
            self.regions[0x60000000] = bytearray(seed_text + b'\0' * (capacity + 1 - len(seed_text)))
        client[0x230:0x238] = len(seed_text).to_bytes(8, 'little')
        client[0x238:0x240] = capacity.to_bytes(8, 'little')
        self.regions[CLIENT] = client
        self.writes = []
        self.closed = False

    def find(self, address, length):
        for start, data in self.regions.items():
            if start <= address and address + length <= start + len(data):
                return data, address - start
        raise x4mem.Refused(f'unmapped {address:#x}')

    def read(self, address, length):
        data, offset = self.find(address, length)
        return bytes(data[offset:offset + length])

    def write(self, address, value):
        data, offset = self.find(address, len(value))
        data[offset:offset + len(value)] = value
        self.writes.append(address)

    def close(self):
        self.closed = True


class ForceSeed(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.exe = Path(self.tmp.name) / 'X4.exe'
        self.exe.write_bytes(fake_exe())
        table = {STAMP: ('fake', CLIENT_RVA, ((CODE_RVA, len(CODE), hashlib.sha256(CODE).hexdigest()),))}
        patches = [mock.patch.object(x4mem, 'SEED_BUILDS', table)]
        for patch in patches:
            patch.start()
            self.addCleanup(patch.stop)

    def tearDown(self):
        self.tmp.cleanup()

    def test_the_pinned_build_takes_the_seed_as_minus_seed_gives_it(self):
        memory = FakeMemory(self.exe.read_bytes())
        self.assertEqual(x4mem.seed_of(memory, CLIENT_RVA), (276944566, '276944566'))
        logs = []
        x4mem.force_seed(4242, self.exe, 12345, memory=memory, log=logs.append)
        self.assertEqual(x4mem.seed_of(memory, CLIENT_RVA), (12345, '12345'))
        self.assertTrue(memory.closed)
        self.assertIn('takes the seed 12345', logs[0])
        long_string = FakeMemory(self.exe.read_bytes(), seed_text=b'276944566', capacity=31)   # the text on the heap
        x4mem.force_seed(4242, self.exe, 4000000000, memory=long_string)
        self.assertEqual(x4mem.seed_of(long_string, CLIENT_RVA), (4000000000, '4000000000'))

    def test_anything_else_is_refused_before_a_write(self):
        other_code = FakeMemory(self.exe.read_bytes(), code=bytes(64))       # patched or another build's code
        with self.assertRaisesRegex(x4mem.Refused, 'not the pinned build'):
            x4mem.force_seed(1, self.exe, 12345, memory=other_code)
        other_stamp = FakeMemory(self.exe.read_bytes())
        other_stamp.regions[BASE][0x80 + 8] ^= 1
        with self.assertRaisesRegex(x4mem.Refused, 'another X4 build'):
            x4mem.force_seed(1, self.exe, 12345, memory=other_stamp)
        for memory in (other_code, other_stamp):
            self.assertEqual(memory.writes, [])
            self.assertEqual(x4mem.seed_of(memory, CLIENT_RVA)[0], 276944566)
        tight = FakeMemory(self.exe.read_bytes(), seed_text=b'1', capacity=3)
        with self.assertRaisesRegex(x4mem.Refused, 'does not fit'):
            x4mem.force_seed(1, self.exe, 12345, memory=tight)
        for seed in (0, 1 << 32, -5):
            with self.assertRaises(x4mem.Refused):
                x4mem.force_seed(1, self.exe, seed, memory=FakeMemory(self.exe.read_bytes()))

    def test_a_build_is_known_by_its_own_pins_not_by_the_running_file(self):
        """9 Dec: the pins were 9.00 RVAs compared with the running file only, which any unpatched build passes (on the
        hotfix they are other code). Now a build must be in SEED_BUILDS, and its pinned code the bytes named there."""
        unknown = FakeMemory(self.exe.read_bytes())
        with mock.patch.object(x4mem, 'SEED_BUILDS', {}):
            with self.assertRaisesRegex(x4mem.Refused, 'not one whose seed fields are known'):
                x4mem.force_seed(1, self.exe, 12345, memory=unknown)
        other = bytes(64)   # the file and the running image agree, but it is other code than the table names
        exe = bytearray(self.exe.read_bytes())
        exe[0x400 + CODE_RVA - 0x1000:0x400 + CODE_RVA - 0x1000 + 64] = other
        self.exe.write_bytes(bytes(exe))
        same_as_file = FakeMemory(bytes(exe), code=other)
        with self.assertRaisesRegex(x4mem.Refused, 'not the pinned build'):
            x4mem.force_seed(1, self.exe, 12345, memory=same_as_file)
        for memory in (unknown, same_as_file):
            self.assertEqual(memory.writes, [])
        moved = {STAMP: ('moved', CLIENT_RVA, ((CODE_RVA + 0x40, 0x20, hashlib.sha256(bytes(0x20)).hexdigest()),))}
        with mock.patch.object(x4mem, 'SEED_BUILDS', moved):   # another build's own place of the same code
            x4mem.force_seed(1, self.exe, 777, memory=same_as_file)
        self.assertEqual(x4mem.seed_of(same_as_file, CLIENT_RVA), (777, '777'))

    def test_the_pe_layout(self):
        stamp, size, sections = x4mem.pe_layout(self.exe.read_bytes())
        self.assertEqual((stamp, size, sections), (STAMP, SIZE, [(0x1000, 0x1000, 0x400, 0x1000)]))
        self.assertEqual(x4mem.file_bytes(self.exe.read_bytes(), (stamp, size, sections), CODE_RVA, 4), CODE[:4])
        with self.assertRaises(x4mem.Refused):
            x4mem.file_bytes(self.exe.read_bytes(), (stamp, size, sections), 0x9000, 4)
        with self.assertRaises(x4mem.Refused):
            x4mem.pe_layout(b'not a PE file')


class Table(unittest.TestCase):
    def test_the_real_table(self):
        """Every X4.exe x4_builds names (9.00, the hotfix, GOG's) is in SEED_BUILDS, PROFILE_BUILDS, and PACKAGE_BUILDS."""
        from lockstep.launcher import x4_builds
        gog = 0x6b0eef6c   # GOG's X4.exe of build 634655: its .data lies elsewhere
        stamps = sorted({gog, *(build['timestamp'] for build in x4_builds.BUILDS)})
        self.assertEqual(sorted(x4mem.SEED_BUILDS), stamps)
        self.assertEqual(sorted(x4mem.PROFILE_BUILDS), stamps)
        self.assertEqual(sorted(x4mem.PACKAGE_BUILDS), stamps)
        for stamp, (name, gameclient, pins) in x4mem.SEED_BUILDS.items():
            self.assertEqual(gameclient, 0x6ce4f48 if stamp == gog else 0x6cf1520)
            self.assertTrue(all(len(sha) == 64 for _rva, _length, sha in pins))
        for stamp, (name, fileio, pins) in x4mem.PROFILE_BUILDS.items():
            self.assertEqual(fileio, 0x6ce4f80 if stamp == gog else 0x6cf1558)
            self.assertTrue(all(len(sha) == 64 for _rva, _length, sha in pins))
        for name, branch_rva, pins in x4mem.PACKAGE_BUILDS.values():
            self.assertGreater(branch_rva, 0xaf0000)
            self.assertTrue(all(len(sha) == 64 for _rva, _length, sha in pins))

    def test_real_binaries_match_all_pins_when_present(self):
        """When pinned 9.00 and hotfix 634655 X4.exe files exist on disk, verify every table pin byte-for-byte."""
        candidates = (
            (0x6a1eaded, Path(r'C:\x4-900-pinned\X4.exe')),
            (0x6b0ef151, Path(r'C:\x4-hotfix-634655\X4.exe')),
            (0x6b0eef6c, Path(r'C:\x4mp\gog-634655\X4.exe')),
        )
        checked = 0
        for expected_stamp, exe_path in candidates:
            if not exe_path.is_file():
                continue
            checked += 1
            data = exe_path.read_bytes()
            layout = x4mem.pe_layout(data)
            self.assertEqual(layout[0], expected_stamp)
            for table in (x4mem.SEED_BUILDS, x4mem.PROFILE_BUILDS, x4mem.PACKAGE_BUILDS):
                _name, _target, pins = table[expected_stamp]
                for rva, length, sha in pins:
                    code = x4mem.file_bytes(data, layout, rva, length)
                    self.assertEqual(hashlib.sha256(code).hexdigest(), sha, f'{exe_path} RVA {rva:#x}')
            _name, branch_rva, _pins = x4mem.PACKAGE_BUILDS[expected_stamp]
            self.assertEqual(x4mem.file_bytes(data, layout, branch_rva, 2), x4mem.PACKAGE_ORIGINAL)
        if checked == 0:
            self.skipTest('pinned X4.exe images not present on this host')


class ProfileAndPackage(unittest.TestCase):
    """Fail-closed unit tests for redirect_profile() and unlock_package_once()."""

    FILEIO_RVA = 0x1820
    FILEIO = 0x51000000
    PKG_REGION_RVA = 0x1200
    PKG_BRANCH_OFFSET = 0x10
    PKG_BRANCH_RVA = PKG_REGION_RVA + PKG_BRANCH_OFFSET

    def _build_fixture(self, profile_text=b'C:\\Users\\test\\Documents\\Egosoft\\X4\\45857\\', capacity=63):
        exe = bytearray(fake_exe())
        pkg_code = bytearray(b'\x90' * 0x40)
        pkg_code[self.PKG_BRANCH_OFFSET:self.PKG_BRANCH_OFFSET + 2] = x4mem.PACKAGE_ORIGINAL
        off = 0x400 + self.PKG_REGION_RVA - 0x1000
        exe[off:off + len(pkg_code)] = pkg_code
        exe_bytes = bytes(exe)

        mem = FakeMemory(exe_bytes)
        mem.regions[BASE][self.FILEIO_RVA:self.FILEIO_RVA + 8] = self.FILEIO.to_bytes(8, 'little')
        fileio_buf = bytearray(0x100)
        str_heap = 0x62000000
        fileio_buf[x4mem.FILEIO_PERSONAL:x4mem.FILEIO_PERSONAL + 8] = str_heap.to_bytes(8, 'little')
        fileio_buf[x4mem.FILEIO_PERSONAL + x4mem.STRING_SIZE:x4mem.FILEIO_PERSONAL + x4mem.STRING_SIZE + 8] = (
            len(profile_text).to_bytes(8, 'little')
        )
        fileio_buf[x4mem.FILEIO_PERSONAL + x4mem.STRING_CAPACITY:x4mem.FILEIO_PERSONAL + x4mem.STRING_CAPACITY + 8] = (
            capacity.to_bytes(8, 'little')
        )
        mem.regions[self.FILEIO] = fileio_buf
        heap_buf = bytearray(capacity + 1)
        heap_buf[:len(profile_text)] = profile_text
        mem.regions[str_heap] = heap_buf
        return exe_bytes, bytes(pkg_code), mem

    def test_redirect_profile_roundtrip_and_capacity_refusal(self):
        exe_bytes, _pkg_code, mem = self._build_fixture()
        prof_builds = {STAMP: ('fake', self.FILEIO_RVA, ((CODE_RVA, len(CODE), hashlib.sha256(CODE).hexdigest()),))}
        with tempfile.TemporaryDirectory() as tmp:
            exe = Path(tmp) / 'X4.exe'
            exe.write_bytes(exe_bytes)
            logs = []
            old_p, new_p = x4mem.redirect_profile(
                4242, exe, r'C:\Users\test\Documents\Egosoft\X4\45858', memory=mem, log=logs.append, builds=prof_builds
            )
            self.assertEqual(old_p, 'C:\\Users\\test\\Documents\\Egosoft\\X4\\45857\\')
            self.assertEqual(new_p, 'C:\\Users\\test\\Documents\\Egosoft\\X4\\45858\\')
            self.assertEqual(x4mem.profile_of(mem, self.FILEIO_RVA), new_p)
            self.assertTrue(mem.closed)
            self.assertIn('personal folder redirected', logs[0])

            # Capacity overflow fails closed with zero writes when memory lacks alloc().
            _e2, _p2, tight = self._build_fixture(capacity=20)
            with self.assertRaisesRegex(x4mem.Refused, 'exceeds X4 std::string capacity'):
                x4mem.redirect_profile(4242, exe, r'C:\Users\test\Documents\Egosoft\X4\45858', memory=tight, builds=prof_builds)
            self.assertEqual(tight.writes, [])

    def test_redirect_profile_allocates_buffer_when_short_capacity(self):
        # Fix 1E: GOG/non-Steam short profile path (or SSO capacity=15) allocates a 256-byte buffer in X4 and updates
        # (ptr, size, capacity=255) atomically.
        exe_bytes, _pkg_code, mem = self._build_fixture(profile_text=b'C:\\X4\\', capacity=15)
        # Put short string inline for SSO (capacity=15)
        sso = b'C:\\X4\\'
        mem.regions[self.FILEIO][x4mem.FILEIO_PERSONAL:x4mem.FILEIO_PERSONAL + 16] = sso.ljust(16, b'\0')
        allocated = []

        def alloc(size):
            addr = 0x70000000 + len(allocated) * 0x1000
            mem.regions[addr] = bytearray(size)
            allocated.append((addr, size))
            return addr
        mem.alloc = alloc
        prof_builds = {STAMP: ('fake', self.FILEIO_RVA, ((CODE_RVA, len(CODE), hashlib.sha256(CODE).hexdigest()),))}
        with tempfile.TemporaryDirectory() as tmp:
            exe = Path(tmp) / 'X4.exe'
            exe.write_bytes(exe_bytes)
            old_p, new_p = x4mem.redirect_profile(
                4242, exe, r'C:\Users\test\Documents\Egosoft\X4\45858', memory=mem, builds=prof_builds
            )
            self.assertEqual(old_p, 'C:\\X4\\')
            self.assertEqual(new_p, 'C:\\Users\\test\\Documents\\Egosoft\\X4\\45858\\')
            self.assertEqual(allocated, [(0x70000000, x4mem.PROFILE_ALLOC_BYTES)])
            ptr, size, cap, text = x4mem._read_std_string(mem, self.FILEIO + x4mem.FILEIO_PERSONAL)
            self.assertEqual((ptr, size, cap, text), (0x70000000, len(new_p), 255, new_p))

    def test_unlock_package_once_and_restore_fail_closed(self):
        exe_bytes, pkg_code, mem = self._build_fixture()
        pkg_builds = {
            STAMP: ('fake', self.PKG_BRANCH_RVA, ((self.PKG_REGION_RVA, len(pkg_code), hashlib.sha256(pkg_code).hexdigest()),))
        }
        with tempfile.TemporaryDirectory() as tmp:
            exe = Path(tmp) / 'X4.exe'
            exe.write_bytes(exe_bytes)
            logs = []
            # Unlock 74 1f -> eb 1f
            name, rva = x4mem.unlock_package_once(4242, exe, restore=False, memory=mem, log=logs.append, builds=pkg_builds)
            self.assertEqual((name, rva), ('fake', self.PKG_BRANCH_RVA))
            self.assertEqual(mem.read(BASE + self.PKG_BRANCH_RVA, 2), x4mem.PACKAGE_UNLOCKED)
            self.assertIn('unlocked', logs[0])

            # Unlocking again fails closed (already eb 1f, not 74 1f).
            with self.assertRaisesRegex(x4mem.Refused, 'does not match expected pinned state'):
                x4mem.unlock_package_once(4242, exe, restore=False, memory=mem, builds=pkg_builds)

            # Restore eb 1f -> 74 1f
            name2, rva2 = x4mem.unlock_package_once(4242, exe, restore=True, memory=mem, log=logs.append, builds=pkg_builds)
            self.assertEqual((name2, rva2), ('fake', self.PKG_BRANCH_RVA))
            self.assertEqual(mem.read(BASE + self.PKG_BRANCH_RVA, 2), x4mem.PACKAGE_ORIGINAL)
            self.assertIn('restored', logs[1])


if __name__ == '__main__':
    unittest.main()
