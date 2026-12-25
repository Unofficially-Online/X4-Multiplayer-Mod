"""Unit tests for the Native Linux ELF64 packager, installer scripts, and build-table readiness.

Synthetic only: runs on both Windows and Linux without Steam or X4.
On POSIX/Linux it also exercises install-native.sh, x4-online-native, and uninstall-native.sh end to end."""
import hashlib
import io
import json
import os
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools'))
sys.path.insert(0, str(ROOT / 'tools/dev'))
import make_native_linux_package as pkg  # noqa: E402
import make_release_kit as release_kit  # noqa: E402

POSIX = os.name == 'posix'
BUILD_ID_611726 = '77cf7ac0ff32d88ffd3db7eb6ea2e025aecb711d'
BUILD_ID_634655 = '74509410c996918796e0c57d629a517553f09c3e'


def make_elf64_bytes(e_type=pkg.ET_DYN, e_machine=pkg.EM_X86_64, payload=b'test-so'):
    """Minimal valid 64-byte ELF64 header + payload."""
    hdr = bytearray(64)
    hdr[0:7] = pkg.ELF64_LE_MAGIC
    struct.pack_into('<HH', hdr, 16, e_type, e_machine)
    struct.pack_into('<I', hdr, 20, 1)  # EV_CURRENT
    struct.pack_into('<H', hdr, 52, 64)  # e_ehsize
    return bytes(hdr) + payload


def make_elf64_exec_with_build_id(build_id_hex):
    """Minimal ELF64 x86-64 ET_EXEC with a single PT_NOTE carrying NT_GNU_BUILD_ID."""
    desc = bytes.fromhex(build_id_hex)
    name = b'GNU\x00'
    note = struct.pack('<III', len(name), len(desc), 3) + name + desc
    if len(note) % 4:
        note += b'\x00' * (4 - (len(note) % 4))
    phoff = 64
    phentsize = 56
    note_off = phoff + phentsize
    hdr = bytearray(64)
    hdr[0:7] = pkg.ELF64_LE_MAGIC
    struct.pack_into('<HHI', hdr, 16, 2, pkg.EM_X86_64, 1)  # ET_EXEC, EM_X86_64
    struct.pack_into('<Q', hdr, 32, phoff)
    struct.pack_into('<HHH', hdr, 52, 64, phentsize, 1)
    phdr = struct.pack('<IIQQQQQQ', 4, 4, note_off, 0x400000 + note_off, 0x400000 + note_off,
                       len(note), len(note), 4)
    return bytes(hdr) + phdr + note


def make_fake_kit(root_dir, release_id='abcdef012345-6789abcdef01'):
    """Create a synthetic verified release kit containing the real native Linux scripts & docs."""
    kit = Path(root_dir) / 'kit'
    kit.mkdir(parents=True, exist_ok=True)
    files = {}

    def put(rel, data):
        p = kit / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(data)
        files[rel] = hashlib.sha256(data).hexdigest()

    for name in pkg.SCRIPTS:
        put(f'repo/tools/linux/{name}', (ROOT / 'tools/linux' / name).read_bytes())
    put('repo/docs/LINUX-NATIVE.md', (ROOT / 'docs/LINUX-NATIVE.md').read_bytes())
    put('repo/src/lockstep/__init__.py', b'# synthetic\n')
    put('native/x4lan_gate_64.dll', b'MZ' + b'\x00' * 126)
    put('python/python.exe', b'MZ' + b'\x00' * 62)
    put('VERIFY.cmd', b'@echo off\r\n')

    release = {
        'schema': release_kit.SCHEMA,
        'release': release_id,
        'built': '2026-12-20T18:00:00Z',
    }
    put('release.json', (json.dumps(release, indent=2) + '\n').encode('utf-8'))

    manifest = {'schema': release_kit.SCHEMA, 'files': files}
    (kit / release_kit.MANIFEST).write_text(json.dumps(manifest, indent=2) + '\n', encoding='utf-8')
    return kit


class ElfValidationTests(unittest.TestCase):
    def test_accepts_valid_x86_64_shared_object(self):
        pkg.validate_elf64_so(make_elf64_bytes(), 'valid.so')

    def test_rejects_windows_pe_dll(self):
        with self.assertRaises(SystemExit) as ctx:
            pkg.validate_elf64_so(b'MZ' + b'\x00' * 128, 'gate.dll')
        self.assertIn('not a 64-bit little-endian ELF', str(ctx.exception))

    def test_rejects_wrong_elf_type_and_machine(self):
        with self.assertRaises(SystemExit):
            pkg.validate_elf64_so(make_elf64_bytes(e_type=2), 'exec-not-so')
        with self.assertRaises(SystemExit):
            pkg.validate_elf64_so(make_elf64_bytes(e_machine=183), 'aarch64.so')
        with self.assertRaises(SystemExit):
            pkg.validate_elf64_so(b'\x7fELF\x02\x01\x01', 'short.so')


class PackageBuildAndCheckTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.release_id = '112233445566-aabbccddeeff'
        self.kit = make_fake_kit(self.tmp, self.release_id)
        self.gate_so = self.tmp / 'libx4lan_gate_64.so'
        self.math_so = self.tmp / 'libx4mp_portable_math.so'
        self.crypto_so = self.tmp / 'libx4mp_wire_crypto.so'
        self.gate_so.write_bytes(make_elf64_bytes(payload=b'gate-payload-v1'))
        self.math_so.write_bytes(make_elf64_bytes(payload=b'math-payload-v1'))
        self.crypto_so.write_bytes(make_elf64_bytes(payload=b'crypto-payload-v1'))

    def test_build_reproducible_tar_and_run_and_check(self):
        out1 = self.tmp / 'out1'
        out2 = self.tmp / 'out2'
        argv = [
            '--kit', str(self.kit),
            '--gate-so', str(self.gate_so),
            '--portable-math-so', str(self.math_so),
            '--wire-crypto-so', str(self.crypto_so),
            '--version', '0.28.7-pre1',
            '--expect-release', self.release_id,
            '--run',
        ]
        self.assertEqual(pkg.main(argv + ['--out', str(out1)]), 0)
        self.assertEqual(pkg.main(argv + ['--out', str(out2)]), 0)

        tar1 = out1 / 'X4-Online-0.28.7-pre1-linux-native.tar.gz'
        tar2 = out2 / 'X4-Online-0.28.7-pre1-linux-native.tar.gz'
        run1 = out1 / 'X4-Online-0.28.7-pre1-linux-native.run'
        self.assertEqual(tar1.read_bytes(), tar2.read_bytes(), 'native Linux .tar.gz must be reproducible')

        rel_tar = pkg.check_package(tar1, expect_release=self.release_id)
        rel_run = pkg.check_package(run1, expect_release=self.release_id)
        self.assertEqual(rel_tar['platform'], 'linux-native')
        self.assertEqual(rel_run['platform'], 'linux-native')
        self.assertEqual(set(rel_tar['native'].keys()), {
            pkg.GATE_SO, pkg.PORTABLE_MATH_SO, pkg.WIRE_CRYPTO_SO
        })

        # Ensure Windows-only artifacts (DLL, python/, .cmd) were stripped from native kit.
        with tarfile.open(tar1, 'r:gz') as tf:
            names = set(tf.getnames())
        self.assertFalse(any(n.endswith('.dll') for n in names))
        self.assertFalse(any('/kit/python/' in n for n in names))
        self.assertFalse(any(n.endswith('.cmd') for n in names))
        self.assertIn('X4-Online-0.28.7-pre1-linux-native/kit/native/libx4lan_gate_64.so', names)
        self.assertIn('X4-Online-0.28.7-pre1-linux-native/kit/native/libx4mp_portable_math.so', names)

    def test_check_rejects_wrong_release_and_tampered_binary(self):
        out = self.tmp / 'out'
        self.assertEqual(pkg.main([
            '--kit', str(self.kit),
            '--gate-so', str(self.gate_so),
            '--portable-math-so', str(self.math_so),
            '--version', '0.28.7',
            '--out', str(out),
        ]), 0)
        tar_path = out / 'X4-Online-0.28.7-linux-native.tar.gz'

        with self.assertRaises(SystemExit) as ctx:
            pkg.check_package(tar_path, expect_release='000000000000-000000000000')
        self.assertIn('not 000000000000-000000000000', str(ctx.exception))

        # Tamper with libx4lan_gate_64.so inside the archive without updating kit-manifest.json.
        tampered = self.tmp / 'tampered.tar.gz'
        with tarfile.open(tar_path, 'r:gz') as src, tarfile.open(tampered, 'w:gz') as dst:
            for m in src.getmembers():
                data = src.extractfile(m).read() if m.isfile() else b''
                if m.name.endswith('libx4lan_gate_64.so'):
                    data = make_elf64_bytes(payload=b'tampered-payload')
                    m.size = len(data)
                dst.addfile(m, io.BytesIO(data) if m.isfile() else None)

        with self.assertRaises(SystemExit) as ctx:
            pkg.check_package(tampered)
        self.assertIn('changed', str(ctx.exception))

    def test_scripts_lf_and_required_parity_env(self):
        for name in pkg.SCRIPTS:
            raw = (ROOT / 'tools/linux' / name).read_bytes()
            self.assertNotIn(b'\r', raw, f'{name} must use LF line endings')
            text = raw.decode('utf-8')
            self.assertTrue(text.startswith('#!/bin/sh\n'), f'{name} must start with #!/bin/sh')
            self.assertIn('set -eu', text)

        launcher = (ROOT / 'tools/linux/x4-online-native').read_text(encoding='utf-8')
        for token in (
            'X4ONLINE_PLATFORM=linux-native',
            'libx4mp_portable_math.so',
            'LD_PRELOAD=',
            'X4MP_PORTABLE_DECIMAL=1',
            'X4MP_EXACT_RECIPROCAL=1',
            'X4MP_SPLINE_MEAN=1',
            'X4MP_CONTACT_BIAS=1',
            'X4MP_SAMPLE_RECIP=1',
        ):
            self.assertIn(token, launcher)

        installer = (ROOT / 'tools/linux/install-native.sh').read_text(encoding='utf-8')
        self.assertIn(BUILD_ID_611726, installer)
        self.assertIn(BUILD_ID_634655, installer)


class LinuxBuildAuditTests(unittest.TestCase):
    def test_gate_sites_and_builds_linux_present(self):
        import check_lockstep_gate_linux_sites as check_sites

        consts, sites = check_sites.parse_sites()
        self.assertEqual(consts['LX_BUILD_ID'], BUILD_ID_611726)
        self.assertGreaterEqual(len(sites), 261)
        builds_linux = (ROOT / 'src/native/engine/x4/builds_linux.h').read_text(encoding='utf-8')
        self.assertIn('#define x4_rva(rva)', builds_linux)
        self.assertIn('build_table_linux.h', builds_linux)
        self.assertIn('x4_linux_select_image', builds_linux)
        builds = check_sites.parse_build_table_linux()
        self.assertIn(BUILD_ID_611726, builds)
        self.assertIn(BUILD_ID_634655, builds)
        self.assertEqual(builds[BUILD_ID_611726]['number'], 611726)
        self.assertEqual(builds[BUILD_ID_634655]['number'], 634655)
        self.assertEqual(len(builds[BUILD_ID_634655]['forward']), 22)
        self.assertGreaterEqual(len(builds[BUILD_ID_634655]['pins']), 180)
        self.assertEqual(builds[BUILD_ID_634655]['dec64'][0], 0x1a3b2a0)
        self.assertEqual(builds[BUILD_ID_634655]['dec32'][0], 0x1a3ad40)
        audit_doc = (ROOT / 'docs/native/linux_634655_audit.md').read_text(encoding='utf-8')
        self.assertIn('634655', audit_doc)
        self.assertIn(BUILD_ID_611726, audit_doc)
        self.assertIn(BUILD_ID_634655, audit_doc)

    def test_rust_bridge_linux_and_builder_helpers(self):
        import build_native_gate_linux as builder

        bridge_h = (ROOT / 'src/native/engine/linux/rust_bridge_linux.h').read_text(encoding='utf-8')
        for sym in (
            'x4c_read', 'x4c_image', 'x4c_rva', 'x4c_rva900', 'x4c_hash_ok',
            'x4c_virtual_alloc', 'x4c_virtual_free', 'x4c_code_protect', 'x4c_code_cas',
            'x4c_lua_tonumber', 'x4c_lua_tolstring', 'x4c_lua_pushnumber', 'x4c_lua_pushlstring',
            'x4c_gate_tick_at', 'x4c_gate_active_at', 'x4c_format_f64', 'x4c_srow_done',
        ):
            self.assertIn(sym, bridge_h)

        gate_c = (ROOT / 'src/native/engine/linux/gate_linux.c').read_text(encoding='utf-8')
        self.assertIn('#include "rust_bridge_linux.h"', gate_c)
        self.assertIn('x4perf_restore_all', gate_c)
        self.assertIn('x4_linux_lua_selftest', gate_c)
        self.assertIn('x4gate_lua_steam_rich_presence', gate_c)
        self.assertIn('x4gate_lua_split_attention_state', gate_c)
        self.assertIn('x4perf_satt_update_player', gate_c)
        self.assertIn('x4perf_satt_in_local_bubble', gate_c)
        self.assertIn('x4perf_affinity_pin_sim_worker_thread', gate_c)
        self.assertIn('METHOD(path_parallel_status)', gate_c)

        with tempfile.TemporaryDirectory() as td:
            vmap = builder.write_version_script(Path(td) / 'test.map', builder.CORE_EXPORTS + builder.RUST_EXPORTS)
            text = vmap.read_text(encoding='utf-8')
            self.assertIn('luaopen_x4lan_gate;', text)
            self.assertIn('x4_linux_selftest;', text)
            self.assertIn('x4perf_restore_all;', text)
            self.assertIn('local:', text)
            with self.assertRaises(SystemExit):
                bad = Path(td) / 'bad.dll'
                bad.write_bytes(b'MZ' + b'\x00' * 128)
                builder.inspect_elf64_so(bad)


@unittest.skipUnless(POSIX and hasattr(os, 'geteuid') and os.geteuid() != 0,
                     'POSIX non-root shell installer end-to-end test')
class PosixEndToEndInstallTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.home = self.tmp / 'home'
        self.home.mkdir()
        self.kit = make_fake_kit(self.tmp, 'fedcba987654-0123456789ab')
        self.gate_so = self.tmp / 'libx4lan_gate_64.so'
        self.math_so = self.tmp / 'libx4mp_portable_math.so'
        self.gate_so.write_bytes(make_elf64_bytes(payload=b'gate-e2e'))
        self.math_so.write_bytes(make_elf64_bytes(payload=b'math-e2e'))

    def test_run_installer_env_and_uninstall(self):
        out = self.tmp / 'dist'
        self.assertEqual(pkg.main([
            '--kit', str(self.kit),
            '--gate-so', str(self.gate_so),
            '--portable-math-so', str(self.math_so),
            '--version', '0.28.7',
            '--out', str(out),
            '--run',
        ]), 0)
        run_pkg = out / 'X4-Online-0.28.7-linux-native.run'

        for build_id in (BUILD_ID_611726, BUILD_ID_634655):
            fake_game = self.tmp / f'X4 Foundations {build_id[:8]}'
            fake_game.mkdir()
            (fake_game / 'X4').write_bytes(make_elf64_exec_with_build_id(build_id))

            env = os.environ.copy()
            env['HOME'] = str(self.home)
            env.pop('XDG_DATA_HOME', None)
            env.pop('XDG_BIN_HOME', None)

            res = subprocess.run(
                ['/bin/sh', str(run_pkg), '--game-dir', str(fake_game)],
                env=env, capture_output=True, text=True, check=False,
            )
            self.assertEqual(res.returncode, 0, res.stdout + res.stderr)

            cmd = self.home / '.local/bin/x4-online-native'
            self.assertTrue(cmd.is_symlink())
            env_out = subprocess.check_output([str(cmd), 'env'], env=env, text=True)
            self.assertIn('X4ONLINE_PLATFORM=linux-native', env_out)
            self.assertIn('libx4mp_portable_math.so', env_out)
            self.assertIn('X4MP_EXACT_RECIPROCAL=1', env_out)

            un = subprocess.run([str(cmd), 'uninstall', '--purge'], env=env, capture_output=True, text=True, check=False)
            self.assertEqual(un.returncode, 0, un.stdout + un.stderr)
            self.assertFalse(cmd.exists())
            self.assertFalse((self.home / '.local/share/x4-online-native').exists())


def find_posix_sh():
    """Return (sh_path, extra_path_dir) for running tools/linux/*-native.sh on Linux and Windows Git Bash."""
    if POSIX:
        sh = shutil.which('sh')
        return (sh, None) if sh else (None, None)
    for candidate in (
        Path(r'C:\Program Files\Git\usr\bin\sh.exe'),
        Path(r'C:\Program Files (x86)\Git\usr\bin\sh.exe'),
    ):
        if candidate.is_file():
            return str(candidate), str(candidate.parent)
    return None, None


def to_sh_path(path):
    p = str(Path(path).resolve())
    if POSIX:
        return p
    if len(p) >= 2 and p[1] == ':':
        return '/' + p[0].lower() + p[2:].replace('\\', '/')
    return p.replace('\\', '/')


class NativeUninstallKeepSavesTests(unittest.TestCase):
    """End-to-end tests for install-native.sh / uninstall-native.sh save preservation (Linux + Windows Git Bash)."""

    def setUp(self):
        self.sh, self.sh_bin = find_posix_sh()
        if not self.sh:
            self.skipTest('no POSIX sh or Git Bash available')
        if POSIX and hasattr(os, 'geteuid') and os.geteuid() == 0:
            self.skipTest('install-native.sh refuses root')
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.home = self.tmp / 'home'
        self.home.mkdir()
        self.kit = make_fake_kit(self.tmp, 'fedcba987654-0123456789ab')
        self.gate_so = self.tmp / 'libx4lan_gate_64.so'
        self.math_so = self.tmp / 'libx4mp_portable_math.so'
        self.gate_so.write_bytes(make_elf64_bytes(payload=b'gate-keep'))
        self.math_so.write_bytes(make_elf64_bytes(payload=b'math-keep'))
        self.data = self.tmp / 'x4-online-native-data'

    def unpack_version(self, version):
        out_dir = self.tmp / f'dist-{version}'
        self.assertEqual(pkg.main([
            '--kit', str(self.kit),
            '--gate-so', str(self.gate_so),
            '--portable-math-so', str(self.math_so),
            '--version', version,
            '--out', str(out_dir),
        ]), 0)
        tar_path = out_dir / f'X4-Online-{version}-linux-native.tar.gz'
        dest = self.tmp / f'unpacked-{version}'
        with tarfile.open(tar_path, 'r:gz') as tf:
            tf.extractall(dest, filter='tar') if hasattr(tarfile, 'data_filter') else tf.extractall(dest)
        return dest / f'X4-Online-{version}-linux-native'

    def make_env(self, extra_path=None):
        env = os.environ.copy()
        path_parts = []
        if extra_path:
            path_parts.append(str(extra_path))
        if self.sh_bin:
            path_parts.append(self.sh_bin)
        if env.get('PATH'):
            path_parts.append(env['PATH'])
        env['PATH'] = os.pathsep.join(path_parts)
        env['HOME'] = to_sh_path(self.home)
        env['USERPROFILE'] = str(self.home)
        env['XDG_DATA_HOME'] = to_sh_path(self.home / '.local/share')
        env['XDG_BIN_HOME'] = to_sh_path(self.home / '.local/bin')
        env['X4ONLINE_PYTHON'] = to_sh_path(sys.executable)
        if not POSIX:
            env['MSYS'] = 'winsymlinks:lnk'
        return env

    def run_sh(self, script, *args, env=None, check=None):
        out = subprocess.run([self.sh, to_sh_path(script), *args], capture_output=True, text=True,
                             env=env or self.make_env(), cwd=self.tmp)
        if check is not None:
            self.assertEqual(out.returncode, check, out.stdout + out.stderr)
        return out

    def seed_saves(self, version, save_bytes=b'\x1f\x8bNATIVE-SAVE\x00\xfe', settings='{"native":true}\n'):
        local = self.data / version / 'kit/repo/.local'
        save = local / 'runs/native-run-1/save_001.xml.gz'
        save.parent.mkdir(parents=True, exist_ok=True)
        save.write_bytes(save_bytes)
        (local / 'launcher-settings.json').write_text(settings, encoding='utf-8')
        return save_bytes, settings

    def test_saves_survive_uninstall_and_reinstall_native(self):
        pkg_old = self.unpack_version('0.29.0')
        self.run_sh(pkg_old / 'install-native.sh', '--skip-game-check', '--data', to_sh_path(self.data), check=0)
        save_bytes, settings = self.seed_saves('0.29.0')

        out = self.run_sh(self.data / 'uninstall-native.sh', '--data', to_sh_path(self.data), check=0)
        self.assertIn('Multiplayer saves and settings kept in:', out.stdout)
        self.assertIn('kept-saves/0.29.0', out.stdout)
        self.assertFalse((self.data / '0.29.0').exists())
        self.assertEqual((self.data / 'kept-saves/0.29.0/runs/native-run-1/save_001.xml.gz').read_bytes(), save_bytes)
        self.assertEqual((self.data / 'kept-saves/0.29.0/launcher-settings.json').read_text(encoding='utf-8'), settings)

        # Reinstall newer version restores saves byte-for-byte
        pkg_new = self.unpack_version('0.30.0')
        out_re = self.run_sh(pkg_new / 'install-native.sh', '--skip-game-check', '--data', to_sh_path(self.data), check=0)
        self.assertIn('Restored multiplayer saves and settings from:', out_re.stdout)
        restored = self.data / '0.30.0/kit/repo/.local'
        self.assertEqual((restored / 'runs/native-run-1/save_001.xml.gz').read_bytes(), save_bytes)
        self.assertEqual((restored / 'launcher-settings.json').read_text(encoding='utf-8'), settings)
        self.assertFalse((self.data / 'kept-saves').exists())

    def test_purge_removes_versions_and_kept_saves_native(self):
        pkg = self.unpack_version('0.30.0')
        self.run_sh(pkg / 'install-native.sh', '--skip-game-check', '--data', to_sh_path(self.data), check=0)
        self.seed_saves('0.30.0')
        older = self.data / 'kept-saves/0.28.0'
        older.mkdir(parents=True, exist_ok=True)
        (older / 'launcher-settings.json').write_text('{"old":1}\n', encoding='utf-8')

        out = self.run_sh(self.data / 'uninstall-native.sh', '--data', to_sh_path(self.data), '--purge', check=0)
        self.assertIn('--purge', out.stdout)
        self.assertIn('kept-saves', out.stdout)
        self.assertFalse(self.data.exists())

    def test_move_failure_aborts_and_deletes_nothing_native(self):
        pkg = self.unpack_version('0.30.0')
        self.run_sh(pkg / 'install-native.sh', '--skip-game-check', '--data', to_sh_path(self.data), check=0)
        save_bytes, settings = self.seed_saves('0.30.0')
        desktop = self.home / '.local/share/applications/x4-online-native.desktop'
        self.assertTrue(desktop.is_file())

        fake_bin = self.tmp / 'fake-bin'
        fake_bin.mkdir()
        mv_shim = fake_bin / 'mv'
        mv_shim.write_text('#!/bin/sh\necho "simulated mv failure" >&2\nexit 1\n', encoding='utf-8')
        mv_shim.chmod(0o755)
        out = self.run_sh(self.data / 'uninstall-native.sh', '--data', to_sh_path(self.data),
                          env=self.make_env(extra_path=fake_bin))
        self.assertNotEqual(out.returncode, 0, out.stdout + out.stderr)
        self.assertIn('nothing was deleted', out.stderr)
        self.assertEqual((self.data / '0.30.0/kit/repo/.local/runs/native-run-1/save_001.xml.gz').read_bytes(), save_bytes)
        self.assertEqual((self.data / '0.30.0/kit/repo/.local/launcher-settings.json').read_text(encoding='utf-8'), settings)
        self.assertTrue((self.data / '0.30.0/kit/release.json').is_file())
        self.assertTrue((self.data / 'installed.txt').is_file())
        self.assertTrue((self.data / 'uninstall-native.sh').is_file())
        self.assertTrue(desktop.is_file())

    def test_syntax_check_sh_native(self):
        for name in pkg.SCRIPTS:
            out = subprocess.run([self.sh, '-n', to_sh_path(ROOT / 'tools/linux' / name)],
                                 capture_output=True, text=True, env=self.make_env())
            self.assertEqual(out.returncode, 0, f'{name}: {out.stderr}')


if __name__ == '__main__':
    unittest.main()
