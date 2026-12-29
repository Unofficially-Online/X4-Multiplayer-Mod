"""Unit tests for X4ONLINE_PLATFORM=linux-native end-to-end launcher, ELF64 discovery,
native ~/.config/EgoSoft/X4 profiles, direct ELF64 launch with LD_PRELOAD + Threadripper NUMA pinning,
overlay .so staging, and native_gate_probe.lua Linux .so loading.

Synthetic (runs on both Windows and POSIX/WSL Linux without Steam or running X4)."""
import hashlib
import json
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools'))
sys.path.insert(0, str(ROOT / 'tools/dev'))

from lockstep.launcher import extension, game, inplace, linuxplat, netkit, netlobby, profile, session  # noqa: E402
import build_play_overlay  # noqa: E402

POSIX = os.name == 'posix'
BUILD_ID_611726 = '77cf7ac0ff32d88ffd3db7eb6ea2e025aecb711d'
BUILD_ID_634655 = '74509410c996918796e0c57d629a517553f09c3e'


def make_elf64(e_type=linuxplat.ELF_ET_EXEC, e_machine=linuxplat.ELF_EM_X86_64, payload=b'x4-elf64'):
    hdr = bytearray(64)
    hdr[0:7] = linuxplat.ELF64_LE_MAGIC
    struct.pack_into('<HHI', hdr, 16, e_type, e_machine, 1)
    struct.pack_into('<H', hdr, 52, 64)
    return bytes(hdr) + payload


def make_elf64_with_build_id(build_id_hex):
    desc = bytes.fromhex(build_id_hex)
    name = b'GNU\x00'
    note = struct.pack('<III', len(name), len(desc), 3) + name + desc
    if len(note) % 4:
        note += b'\x00' * (4 - (len(note) % 4))
    phoff = 64
    phentsize = 56
    note_off = phoff + phentsize
    hdr = bytearray(64)
    hdr[0:7] = linuxplat.ELF64_LE_MAGIC
    struct.pack_into('<HHI', hdr, 16, linuxplat.ELF_ET_EXEC, linuxplat.ELF_EM_X86_64, 1)
    struct.pack_into('<Q', hdr, 32, phoff)
    struct.pack_into('<HHH', hdr, 52, 64, phentsize, 1)
    phdr = struct.pack('<IIQQQQQQ', 4, 4, note_off, 0x400000 + note_off, 0x400000 + note_off,
                       len(note), len(note), 4)
    return bytes(hdr) + phdr + note


def write_text(path, text):
    p = Path(path)
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(text, encoding='utf-8')
    return p


def make_fake_native_steam(home, build_id=BUILD_ID_611726, with_windows_exe=False):
    root = Path(home) / '.local/share/Steam'
    write_text(root / 'steamapps/libraryfolders.vdf',
               '"libraryfolders"\n{\n\t"0"\n\t{\n\t\t"path"\t\t"' + str(root) + '"\n\t}\n}\n')
    write_text(root / 'steamapps/appmanifest_392160.acf',
               '"AppState"\n{\n\t"appid"\t\t"392160"\n\t"installdir"\t\t"X4 Foundations"\n}\n')
    game_dir = root / 'steamapps/common/X4 Foundations'
    game_dir.mkdir(parents=True, exist_ok=True)
    (game_dir / 'X4').write_bytes(make_elf64_with_build_id(build_id))
    (game_dir / 'testandlaunch').write_text('#!/bin/sh\n', encoding='utf-8')
    (game_dir / 'lib').mkdir(exist_ok=True)
    if with_windows_exe:
        (game_dir / 'X4.exe').write_bytes(b'MZ' + b'\x00' * 126)
    write_text(game_dir / 'extensions/ego_dlc_split/content.xml', '<content id="ego_dlc_split" version="900"/>')
    return root, game_dir


class PlatformDetectionAndElfTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def test_is_native_linux_env_values(self):
        self.assertTrue(linuxplat.is_native_linux({'X4ONLINE_PLATFORM': 'linux-native'}))
        self.assertTrue(linuxplat.is_native_linux({'X4ONLINE_PLATFORM': '  Linux-Native  '}))
        self.assertFalse(linuxplat.is_native_linux({'X4ONLINE_PLATFORM': 'linux-proton'}))
        self.assertFalse(linuxplat.is_native_linux({'X4ONLINE_PLATFORM': 'wine'}))
        self.assertFalse(linuxplat.is_native_linux({}))

    def test_elf64_validation_and_build_id(self):
        elf_exec = self.tmp / 'X4'
        elf_exec.write_bytes(make_elf64_with_build_id(BUILD_ID_634655))
        self.assertTrue(linuxplat.is_elf64_x86_64(elf_exec))
        self.assertEqual(linuxplat.read_elf64_build_id(elf_exec), BUILD_ID_634655)

        elf_so = self.tmp / 'libx4lan_gate_64.so'
        elf_so.write_bytes(make_elf64(e_type=linuxplat.ELF_ET_DYN))
        self.assertTrue(linuxplat.is_elf64_x86_64(elf_so))

        win_pe = self.tmp / 'X4.exe'
        win_pe.write_bytes(b'MZ' + b'\x00' * 128)
        self.assertFalse(linuxplat.is_elf64_x86_64(win_pe))
        self.assertIsNone(linuxplat.read_elf64_build_id(win_pe))

        arm_elf = self.tmp / 'X4-arm64'
        arm_elf.write_bytes(make_elf64(e_machine=183))
        self.assertFalse(linuxplat.is_elf64_x86_64(arm_elf))

        text_file = self.tmp / 'script'
        text_file.write_text('#!/bin/sh\necho hi\n', encoding='utf-8')
        self.assertFalse(linuxplat.is_elf64_x86_64(text_file))

    def test_cached_real_611726_elf64_if_present(self):
        cached = ROOT / '.local/x4-linux-611726/X4'
        if not cached.is_file():
            self.skipTest('cached 611726 ELF64 X4 binary not present')
        self.assertTrue(linuxplat.is_elf64_x86_64(cached))
        self.assertEqual(linuxplat.read_elf64_build_id(cached), BUILD_ID_611726)
        row = linuxplat.native_exe_build(cached)
        self.assertIsNotNone(row)
        self.assertEqual(row['number'], 611726)
        self.assertEqual(row['steam'], 23660954)


class NativeDiscoveryAndProfilesTests(unittest.TestCase):
    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home, True)

    def test_discover_native_steam_and_egosoft_config_paths(self):
        root, game_dir = make_fake_native_steam(self.home)
        env = {'X4ONLINE_PLATFORM': 'linux-native'}
        found = linuxplat.discover(self.home, env)
        self.assertEqual(found.platform, 'linux-native')
        self.assertEqual(found.steam, root.resolve())
        self.assertEqual(found.game, game_dir.resolve())
        self.assertIsNone(found.compatdata)
        self.assertIsNone(found.proton)
        self.assertIsNone(found.runtime)
        self.assertEqual(found.documents, self.home / '.config')
        self.assertEqual(found.x4_profiles, self.home / '.config/EgoSoft/X4')
        self.assertEqual(found.as_json()['x4_profiles'], str(self.home / '.config/EgoSoft/X4'))
        self.assertEqual(linuxplat.data_home(found, self.home, env), self.home / '.local/share/x4-online-native')

    def test_discover_native_respects_xdg_config_home(self):
        make_fake_native_steam(self.home)
        xdg = self.home / 'custom-cfg'
        found = linuxplat.discover(self.home, {'X4ONLINE_PLATFORM': 'linux-native', 'XDG_CONFIG_HOME': str(xdg)})
        self.assertEqual(found.documents, xdg)
        self.assertEqual(found.x4_profiles, xdg / 'EgoSoft/X4')

    def test_discover_native_via_x4online_game_without_steam(self):
        standalone = self.home / 'opt/X4 Foundations'
        standalone.mkdir(parents=True)
        (standalone / 'X4').write_bytes(make_elf64_with_build_id(BUILD_ID_611726))
        found = linuxplat.discover(self.home, {'X4ONLINE_PLATFORM': 'linux-native', 'X4ONLINE_GAME': str(standalone)})
        self.assertIsNone(found.steam)
        self.assertEqual(found.game, standalone)
        self.assertEqual(found.x4_profiles, self.home / '.config/EgoSoft/X4')

    def test_discover_native_rejects_windows_only_and_non_elf(self):
        win_dir = self.home / 'win-x4'
        win_dir.mkdir()
        (win_dir / 'X4.exe').write_bytes(b'MZ' + b'\x00' * 126)
        with self.assertRaises(linuxplat.Problem) as ctx:
            linuxplat.discover(self.home, {'X4ONLINE_PLATFORM': 'linux-native', 'X4ONLINE_GAME': str(win_dir)})
        self.assertEqual(ctx.exception.kind, 'windows-build')

        bad_dir = self.home / 'bad-x4'
        bad_dir.mkdir()
        (bad_dir / 'X4').write_text('#!/bin/sh\n', encoding='utf-8')
        with self.assertRaises(linuxplat.Problem) as ctx:
            linuxplat.discover(self.home, {'X4ONLINE_PLATFORM': 'linux-native', 'X4ONLINE_GAME': str(bad_dir)})
        self.assertEqual(ctx.exception.kind, 'invalid-elf')


class NativeLaunchAndNumaTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def _make_nodes(self, spec):
        root = self.tmp / 'node'
        for nid, (cpus, mem_kb) in spec.items():
            d = root / f'node{nid}'
            d.mkdir(parents=True, exist_ok=True)
            (d / 'cpulist').write_text(cpus + '\n', encoding='utf-8')
            (d / 'meminfo').write_text(f'Node {nid} MemTotal:       {mem_kb} kB\n', encoding='utf-8')
        return root

    def test_direct_elf64_command_no_proton_and_numa_pinning(self):
        _, game_dir = make_fake_native_steam(self.tmp)
        setup = linuxplat.discover(self.tmp, {'X4ONLINE_PLATFORM': 'linux-native'})
        view = self.tmp / 'lanes/c1'
        exe = view / 'X4'

        # Symmetric CPU: direct launch of ELF64 X4, zero proton/runtime wrapper
        sym_nodes = self._make_nodes({0: ('0-15', 32000000), 1: ('16-31', 32000000)})
        cmd_sym = linuxplat.native_command(setup, exe, ['-personalfolderid', 45850, '-skipintro'],
                                           environ={'X4ONLINE_PLATFORM': 'linux-native'},
                                           sys_node=sym_nodes, which=lambda n: f'/usr/bin/{n}')
        self.assertEqual(cmd_sym, [str(exe), '-personalfolderid', '45850', '-skipintro'])
        self.assertFalse(any('proton' in w.lower() or '_v2-entry-point' in w for w in cmd_sym))

        # Asymmetric Threadripper 2970WX / 2990WX: nodes 0 & 2 have DRAM, nodes 1 & 3 have 0 kB
        wx_nodes = self._make_nodes({
            0: ('0-7,32-39', 65536000),
            1: ('8-15,40-47', 0),
            2: ('16-23,48-55', 65536000),
            3: ('24-31,56-63', 0),
        })
        cmd_numa = linuxplat.native_command(setup, exe, ['-skipintro'],
                                            environ={'X4ONLINE_PLATFORM': 'linux-native'},
                                            sys_node=wx_nodes, which=lambda n: '/usr/bin/numactl' if n == 'numactl' else None)
        self.assertEqual(cmd_numa[:3], ['/usr/bin/numactl', '--cpunodebind=0,2', '--membind=0,2'])
        self.assertEqual(cmd_numa[3:], [str(exe), '-skipintro'])

        # Fallback to taskset when numactl is missing
        cmd_ts = linuxplat.native_command(setup, exe, ['-skipintro'],
                                          environ={'X4ONLINE_PLATFORM': 'linux-native'},
                                          sys_node=wx_nodes, which=lambda n: '/usr/bin/taskset' if n == 'taskset' else None)
        self.assertEqual(cmd_ts[:3], ['/usr/bin/taskset', '-c', '0-7,32-39,16-23,48-55'])
        self.assertEqual(cmd_ts[3:], [str(exe), '-skipintro'])

        # Opt-out via X4LS_NUMA_PIN=0
        cmd_off = linuxplat.native_command(setup, exe, ['-skipintro'],
                                           environ={'X4ONLINE_PLATFORM': 'linux-native', 'X4LS_NUMA_PIN': '0'},
                                           sys_node=wx_nodes, which=lambda n: '/usr/bin/numactl' if n == 'numactl' else None)
        self.assertEqual(cmd_off, [str(exe), '-skipintro'])

    def test_native_environment_strips_wine_sets_ld_preload_and_gate_so(self):
        _, game_dir = make_fake_native_steam(self.tmp)
        setup = linuxplat.discover(self.tmp, {'X4ONLINE_PLATFORM': 'linux-native'})
        math_so = self.tmp / 'kit/native/libx4mp_portable_math.so'
        gate_so = self.tmp / 'kit/native/libx4lan_gate_64.so'
        math_so.parent.mkdir(parents=True)
        math_so.write_bytes(make_elf64(e_type=linuxplat.ELF_ET_DYN))
        gate_so.write_bytes(make_elf64(e_type=linuxplat.ELF_ET_DYN))

        base_env = {
            'PATH': '/usr/bin',
            'LD_PRELOAD': '/usr/lib/libgamemodeauto.so.0',
            'WINEPREFIX': '/tmp/should-be-stripped',
            'WINEDLLOVERRIDES': 'd3d11=n',
            'STEAM_COMPAT_DATA_PATH': '/tmp/compatdata',
            'PROTON_LOG': '1',
        }
        caller_env = {
            'X4ONLINE_PLATFORM': 'linux-native',
            'X4ONLINE_PORTABLE_MATH_SO': str(math_so),
            'X4ONLINE_NATIVE_GATE_SO': str(gate_so),
        }
        env = linuxplat.native_environment(setup, base=base_env, environ=caller_env)
        self.assertEqual(env['X4ONLINE_PLATFORM'], 'linux-native')
        self.assertEqual(env['SteamAppId'], '392160')
        self.assertEqual(env['SteamGameId'], '392160')
        self.assertEqual(env['LD_PRELOAD'], f'{math_so}:/usr/lib/libgamemodeauto.so.0')
        self.assertEqual(env['X4MP_GATE_SO'], str(gate_so))
        self.assertEqual(env['X4ONLINE_NATIVE_GATE_SO'], str(gate_so))
        self.assertIn(f'{gate_so.parent}/?.so', env['LUA_CPATH'])
        self.assertIn(str(game_dir.resolve() / 'lib'), env['LD_LIBRARY_PATH'])
        for key in ('X4MP_PORTABLE_DECIMAL', 'X4MP_EXACT_RECIPROCAL', 'X4MP_SPLINE_MEAN',
                    'X4MP_CONTACT_BIAS', 'X4MP_SAMPLE_RECIP'):
            self.assertEqual(env[key], '1')
        for forbidden in ('WINEPREFIX', 'WINEDLLOVERRIDES', 'STEAM_COMPAT_DATA_PATH', 'PROTON_LOG'):
            self.assertNotIn(forbidden, env)

        # Calling again with math_so already in LD_PRELOAD does not duplicate it
        env2 = linuxplat.native_environment(setup, base=env, environ=caller_env)
        self.assertEqual(env2['LD_PRELOAD'], env['LD_PRELOAD'])

        # X4MP_BIG_PAGES=1 puts its library in front of the others
        big = self.tmp / 'kit/native/libx4mp_big_pages.so'
        big.write_bytes(make_elf64(e_type=linuxplat.ELF_ET_DYN))
        asked = {'X4MP_BIG_PAGES': '1', 'X4ONLINE_BIG_PAGES_SO': str(big)}
        env3 = linuxplat.native_environment(setup, base=base_env | asked, environ=caller_env)
        front = '' if ':' in str(big) else f'{big}:'   # a Windows drive's colon: the launcher leaves such a path out
        self.assertEqual(env3['LD_PRELOAD'], f'{front}{math_so}:/usr/lib/libgamemodeauto.so.0')

    def test_session_client_command_uses_elf64_name_in_native_mode(self):
        view = self.tmp / 'view'
        with mock.patch.dict(os.environ, {'X4ONLINE_PLATFORM': 'linux-native'}):
            cmd = session.client_command(view, 45850, 1, 12345)
        self.assertEqual(cmd[0], str(view / 'X4'))
        self.assertIn('-personalfolderid', cmd)

        with mock.patch.dict(os.environ, {'X4ONLINE_PLATFORM': 'linux-proton'}):
            cmd_p = session.client_command(view, 45850, 1, 12345)
        self.assertEqual(cmd_p[0], str(view / 'X4.exe'))

    def test_x4_rows_detects_native_elf64_processes(self):
        proc = self.tmp / 'proc'
        for pid, words in (
            (100, ['/lanes/c1/X4', '-personalfolderid', '45850', '-skipintro']),
            (101, ['/usr/bin/python3', '/opt/x4ls.py', 'play']),
            (102, ['/home/u/.local/bin/x4-online-native', 'play']),
        ):
            d = proc / str(pid)
            d.mkdir(parents=True)
            (d / 'cmdline').write_bytes(('\0'.join(words) + '\0').encode('utf-8'))
        rows = linuxplat.x4_rows(proc=proc, environ={'X4ONLINE_PLATFORM': 'linux-native'})
        self.assertEqual(rows, [(100, '/lanes/c1/X4', '/lanes/c1/X4 -personalfolderid 45850 -skipintro')])

    def test_install_in_isolated_subprocess_native_mode(self):
        home = self.tmp / 'home'
        home.mkdir()
        make_fake_native_steam(home)
        (home / '.config/EgoSoft/X4').mkdir(parents=True)
        math_so = self.tmp / 'libx4mp_portable_math.so'
        gate_so = self.tmp / 'libx4lan_gate_64.so'
        math_so.write_bytes(make_elf64(e_type=linuxplat.ELF_ET_DYN))
        gate_so.write_bytes(make_elf64(e_type=linuxplat.ELF_ET_DYN))

        script = (
            'import json, os\n'
            'from pathlib import Path\n'
            'from lockstep.launcher import linuxplat as m\n'
            f'm._SETUP = m.discover(Path({str(home)!r}), os.environ)\n'
            'm.install()\n'
            'from lockstep.launcher import game, ownsettings, profile, session, steam\n'
            "cmd = session.client_command(Path('/v'), 45850, 1, 99)\n"
            'env = steam.client_environment()\n'
            'print(json.dumps({\n'
            '  "cmd": cmd,\n'
            '  "docs": str(profile.documents()),\n'
            '  "own_roots": [str(p) for p in ownsettings.roots()],\n'
            '  "located": str(game.find_install()),\n'
            '  "platform": env.get("X4ONLINE_PLATFORM"),\n'
            '  "ld_preload": env.get("LD_PRELOAD"),\n'
            '  "gate_so": env.get("X4MP_GATE_SO"),\n'
            '  "has_wine": "WINEPREFIX" in env or "WINEDLLOVERRIDES" in env,\n'
            '}))\n'
        )
        env = dict(os.environ,
                   PYTHONPATH=str(ROOT / 'src'),
                   X4ONLINE_PLATFORM='linux-native',
                   X4ONLINE_HOME=str(home / 'data-native'),
                   X4ONLINE_PORTABLE_MATH_SO=str(math_so),
                   X4ONLINE_NATIVE_GATE_SO=str(gate_so),
                   WINEPREFIX='/bad/wine')
        out = subprocess.run([sys.executable, '-B', '-c', script], capture_output=True, text=True, env=env, check=True)
        data = json.loads(out.stdout)
        self.assertEqual(data['cmd'][-1], 'x4ls-c1.log')
        self.assertIn(str(Path('/v') / 'X4'), data['cmd'])
        self.assertFalse(any('proton' in w.lower() for w in data['cmd']))
        self.assertEqual(Path(data['docs']), home / '.config/EgoSoft/X4')
        self.assertEqual([Path(p) for p in data['own_roots']], [home / '.config/EgoSoft/X4'])
        self.assertEqual(data['platform'], 'linux-native')
        self.assertIn(str(math_so), data['ld_preload'])
        self.assertEqual(data['gate_so'], str(gate_so))
        self.assertFalse(data['has_wine'])


class OverlaySoStagingAndNetkitTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def test_netkit_gate_dll_resolves_so_on_linux_native(self):
        kit_dir = self.tmp / 'kit'
        (kit_dir / 'native').mkdir(parents=True)
        so = kit_dir / 'native/libx4lan_gate_64.so'
        so.write_bytes(make_elf64(e_type=linuxplat.ELF_ET_DYN, payload=b'kit-so'))
        dll = kit_dir / 'native/x4lan_gate_64.dll'
        dll.write_bytes(b'MZ' + b'\x00' * 126)

        kit = netkit.Kit(root=kit_dir)
        with mock.patch.dict(os.environ, {'X4ONLINE_PLATFORM': 'linux-native'}, clear=False):
            os.environ.pop('X4ONLINE_NATIVE_GATE_SO', None)
            self.assertEqual(kit.gate_dll, so.resolve())

        env_so = self.tmp / 'override/libx4lan_gate_64.so'
        env_so.parent.mkdir()
        env_so.write_bytes(make_elf64(e_type=linuxplat.ELF_ET_DYN, payload=b'override-so'))
        with mock.patch.dict(os.environ, {'X4ONLINE_PLATFORM': 'linux-native', 'X4ONLINE_NATIVE_GATE_SO': str(env_so)}):
            self.assertEqual(kit.gate_dll, env_so)

        with mock.patch.dict(os.environ, {'X4ONLINE_PLATFORM': 'linux-proton'}):
            self.assertEqual(kit.gate_dll, dll.resolve())

    def test_extension_compose_stages_native_gate_so_and_inplace_copies(self):
        overlay = self.tmp / 'overlay'
        (overlay / 'ui').mkdir(parents=True)
        (overlay / 'native').mkdir(parents=True)
        (overlay / 'ui/native_gate_probe.lua').write_text('-- probe\n', encoding='utf-8')
        (overlay / 'ui.xml.files').write_text('ui/native_gate_probe.lua\n', encoding='utf-8')
        (overlay / 'ui/config.lua.append').write_text(
            'X4LAN_CONFIG.port = @X4LANE_PORT@\nX4LAN_CONFIG.token = "@X4LANE_TOKEN@"\n'
            'X4LAN_CONFIG.slot = "@X4LANE_SLOT@"\nX4LAN_CONFIG.native_gate_clients = @X4LANE_CLIENTS@\n',
            encoding='utf-8',
        )
        manifest = {
            str(p.relative_to(overlay)).replace('\\', '/'): hashlib.sha256(p.read_bytes()).hexdigest()
            for p in overlay.rglob('*') if p.is_file()
        }
        (overlay / 'x4lane-manifest.json').write_text(json.dumps(manifest), encoding='utf-8')

        so_src = self.tmp / 'libx4lan_gate_64.so'
        so_bytes = make_elf64(e_type=linuxplat.ELF_ET_DYN, payload=b'staged-so')
        so_src.write_bytes(so_bytes)

        exts = self.tmp / 'view/extensions'
        exts.mkdir(parents=True)
        with mock.patch.dict(os.environ, {'X4ONLINE_PLATFORM': 'linux-native', 'X4ONLINE_NATIVE_GATE_SO': str(so_src)}):
            target = extension.compose(overlay, exts, 1, 47000, 'a' * 32, 2, profile_id=45850)
            staged = target / 'native/libx4lan_gate_64.so'
            self.assertTrue(staged.is_file())
            self.assertEqual(staged.read_bytes(), so_bytes)
            self.assertTrue(netlobby.make_copies(target, log=lambda *_: None))
            self.assertEqual(len(inplace.copies(target)), 2)
            self.assertTrue((target / 'native/libx4lan_gate_64_2.so').is_file())
            self.assertTrue((target / 'native/libx4lan_gate_64_3.so').is_file())

    def test_build_play_overlay_stages_gate_so_and_records_sha(self):
        snap = self.tmp / 'save_009.xml.gz'
        snap.write_bytes(b'fake-save')
        gate_so = self.tmp / 'libx4lan_gate_64.so'
        so_bytes = make_elf64(e_type=linuxplat.ELF_ET_DYN, payload=b'play-overlay-so')
        gate_so.write_bytes(so_bytes)
        out = self.tmp / 'ov'

        calls = []

        def fake_step(name, cmd):
            calls.append((name, [str(x) for x in cmd]))
            if name == 'players':
                (out / 'ui').mkdir(parents=True, exist_ok=True)
                (out / 'native').mkdir(parents=True, exist_ok=True)
                (out / 'ui/config.lua.append').write_text('X4LAN_CONFIG.native_gate_test = true\n', encoding='utf-8')
                shutil.copy2(gate_so, out / 'native/libx4lan_gate_64.so')
            return 'ok\n'

        with mock.patch.object(build_play_overlay, 'step', fake_step):
            rc = build_play_overlay.main(['--snapshot', str(snap), '--gate-so', str(gate_so), '--out', str(out)])
        self.assertEqual(rc, 0)
        self.assertTrue((out / 'native/libx4lan_gate_64.so').is_file())
        recipe = build_play_overlay.read_recipe(out)
        want_sha = hashlib.sha256(so_bytes).hexdigest()
        self.assertEqual(recipe['gate_dll_sha'], want_sha)
        self.assertEqual(recipe['gate_so_sha'], want_sha)
        self.assertTrue(recipe['mixed_platform'])
        self.assertEqual(recipe['seta'], 'off')
        manifest = json.loads((out / 'x4lane-manifest.json').read_text(encoding='utf-8'))
        self.assertEqual(manifest['native/libx4lan_gate_64.so'], want_sha)


class ProbeLuaSoLoaderTests(unittest.TestCase):
    """Verify native_gate_probe.lua's loader selects libx4lan_gate_64.so on Linux and x4lan_gate_64.dll on Windows."""

    def _extract_loader_chunk(self):
        source = (ROOT / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
        start = source.index('local gate=(function()')
        end = source.index('end)()', start) + len('end)()')
        return source[start:end]

    def test_loader_source_has_linux_so_and_windows_dll_paths(self):
        chunk = self._extract_loader_chunk()
        self.assertIn("x4lan_gate_64.dll", chunk)
        self.assertIn("libx4lan_gate_64.so", chunk)
        self.assertIn("x4lan_gate.so", chunk)
        self.assertIn("X4MP_GATE_SO", chunk)
        self.assertIn("X4ONLINE_NATIVE_GATE_SO", chunk)

    def test_loader_luajit_behavior_linux_and_windows(self):
        try:
            from lupa.luajit21 import LuaRuntime
        except ImportError:
            self.skipTest('lupa.luajit21 not installed in this Python')
        chunk = self._extract_loader_chunk()

        def run_loader(pkg_sep, jit_os, available, env_map=None):
            lua = LuaRuntime(unpack_returned_tuples=True)
            lua.execute('''
              cfg = {}
              tried = {}
              _ENV_MAP = {}
              _AVAIL = {}
            ''')
            for k, v in (env_map or {}).items():
                lua.globals()._ENV_MAP[k] = v
            for p in available:
                lua.globals()._AVAIL[p] = True
            lua.globals()._SEP = pkg_sep
            lua.globals()._JIT_OS = jit_os
            lua.execute('''
              package.config = _SEP .. '\\n;\\n?\\n!\\n-\\n'
              _G.jit = { os = _JIT_OS }
              _G.os = { getenv = function(k) return _ENV_MAP[k] end }
              package.loadlib = function(path, sym)
                tried[#tried + 1] = path .. ':' .. sym
                if _AVAIL[path] then
                  return function() return { loaded_from = path } end
                end
                return nil, 'cannot open ' .. path
              end
            ''')
            loaded = lua.execute(chunk + '\nreturn gate.loaded_from\n')
            tried = list(lua.globals().tried.values())
            return loaded, tried

        # 1. Windows/Proton: ONLY x4lan_gate_64.dll is loaded
        loaded, tried = run_loader('\\', 'Windows', ['./extensions/x4_lan_lab/native/x4lan_gate_64.dll'])
        self.assertEqual(loaded, './extensions/x4_lan_lab/native/x4lan_gate_64.dll')
        self.assertEqual(tried, ['./extensions/x4_lan_lab/native/x4lan_gate_64.dll:luaopen_x4lan_gate'])

        # 2. Native Linux: libx4lan_gate_64.so wins first
        loaded, tried = run_loader('/', 'Linux', [
            './extensions/x4_lan_lab/native/libx4lan_gate_64.so',
            './extensions/x4_lan_lab/native/x4lan_gate.so',
        ])
        self.assertEqual(loaded, './extensions/x4_lan_lab/native/libx4lan_gate_64.so')
        self.assertEqual(tried, ['./extensions/x4_lan_lab/native/libx4lan_gate_64.so:luaopen_x4lan_gate'])

        # 3. Native Linux fallback: legacy x4lan_gate.so when libx4lan_gate_64.so is absent
        loaded, tried = run_loader('/', 'Linux', ['./extensions/x4_lan_lab/native/x4lan_gate.so'])
        self.assertEqual(loaded, './extensions/x4_lan_lab/native/x4lan_gate.so')
        self.assertEqual(tried, [
            './extensions/x4_lan_lab/native/libx4lan_gate_64.so:luaopen_x4lan_gate',
            './extensions/x4_lan_lab/native/x4lan_gate.so:luaopen_x4lan_gate',
        ])

        # 4. Native Linux env fallback: X4MP_GATE_SO
        loaded, tried = run_loader('/', 'Linux', ['/opt/kit/native/libx4lan_gate_64.so'],
                                   env_map={'X4MP_GATE_SO': '/opt/kit/native/libx4lan_gate_64.so'})
        self.assertEqual(loaded, '/opt/kit/native/libx4lan_gate_64.so')
        self.assertEqual(tried[-1], '/opt/kit/native/libx4lan_gate_64.so:luaopen_x4lan_gate')


@unittest.skipUnless(POSIX, 'POSIX x4-online-native shell wrapper test')
class PosixNativeWrapperTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def test_wrapper_env_check_paths_and_x4ls_help(self):
        home = self.tmp / 'home'
        home.mkdir()
        _, game_dir = make_fake_native_steam(home)
        data = self.tmp / 'data'
        kit = data / 'current/kit'
        (kit / 'native').mkdir(parents=True)
        (kit / 'repo').mkdir(parents=True)
        (kit / 'native/libx4lan_gate_64.so').write_bytes(make_elf64(e_type=linuxplat.ELF_ET_DYN))
        (kit / 'native/libx4mp_portable_math.so').write_bytes(make_elf64(e_type=linuxplat.ELF_ET_DYN))
        os.symlink(str(ROOT / 'src'), str(kit / 'repo/src'))
        wrapper = data / 'x4-online-native'
        shutil.copy2(ROOT / 'tools/linux/x4-online-native', wrapper)
        wrapper.chmod(0o755)

        env = {
            'PATH': os.environ.get('PATH', '/usr/bin:/bin'),
            'HOME': str(home),
            'X4ONLINE_PYTHON': sys.executable,
        }
        env_out = subprocess.check_output([str(wrapper), 'env'], env=env, text=True)
        self.assertIn('X4ONLINE_PLATFORM=linux-native', env_out)
        self.assertIn('X4MP_GATE_SO=', env_out)
        self.assertIn('libx4mp_portable_math.so', env_out)

        check_out = subprocess.check_output([str(wrapper), 'check'], env=env, text=True)
        self.assertIn('gate_so:', check_out)
        self.assertIn('portable_math_so:', check_out)

        paths_out = subprocess.check_output([str(wrapper), 'paths'], env=env, text=True)
        parsed = json.loads(paths_out)
        self.assertTrue(parsed['ok'])
        self.assertEqual(parsed['platform'], 'linux-native')
        self.assertEqual(Path(parsed['game']), game_dir.resolve())
        self.assertEqual(Path(parsed['x4_profiles']), home / '.config/EgoSoft/X4')
        self.assertEqual(Path(parsed['gate_so']), (kit / 'native/libx4lan_gate_64.so').resolve())

        help_out = subprocess.check_output([str(wrapper), 'x4ls', '--help'], env=env, text=True)
        self.assertIn('doctor', help_out)


class HeadlessServerLinuxNativeTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def test_native_headless_env_and_xvfb_command(self):
        vklayer = self.tmp / 'vklayer'
        vklayer.mkdir()
        (vklayer / linuxplat.VK_DISCARD_SO).write_bytes(make_elf64(e_type=linuxplat.ELF_ET_DYN))
        (vklayer / linuxplat.VK_DISCARD_JSON).write_text('{"layer":{"name":"VK_LAYER_X4MP_discard"}}', encoding='utf-8')
        lvp = self.tmp / 'lvp_icd.json'
        lvp.write_text('{}', encoding='utf-8')

        base_env = {
            'X4ONLINE_PLATFORM': 'linux-native',
            'X4LS_HEADLESS': '1',
            'X4LS_PARKED': '1:0',
            'X4ONLINE_VK_DISCARD_DIR': str(vklayer),
        }
        with mock.patch.object(linuxplat, 'lavapipe_icd', return_value=lvp):
            env = linuxplat.native_environment(base=base_env, environ=base_env)
        self.assertIn(str(vklayer), env['VK_LAYER_PATH'])
        self.assertIn(linuxplat.VK_DISCARD_LAYER, env['VK_INSTANCE_LAYERS'])
        self.assertEqual(env['X4MP_VK_DISCARD'], '1')
        self.assertEqual(env['X4MP_GRAVIDAR_OVERLAP'], 'shadow')
        self.assertEqual(env['VK_ICD_FILENAMES'], str(lvp))
        self.assertEqual(env['SDL_AUDIODRIVER'], 'dummy')
        self.assertEqual(env['ALSOFT_DRIVERS'], 'null')
        self.assertTrue(Path(env['ALSOFT_CONF']).is_file())
        self.assertIn('resampler = point', Path(env['ALSOFT_CONF']).read_text(encoding='utf-8'))

        # X4MP_VK_DISCARD=0 opts out of VK_LAYER_X4MP_discard; X4MP_GRAVIDAR_OVERLAP=0 opts out of shadow overlap
        optout_env = dict(base_env, X4MP_VK_DISCARD='0', X4MP_GRAVIDAR_OVERLAP='0', X4MP_HEADLESS_AUDIO_LOW='0')
        with mock.patch.object(linuxplat, 'lavapipe_icd', return_value=lvp):
            env2 = linuxplat.native_environment(base=optout_env, environ=optout_env)
        self.assertNotIn('VK_INSTANCE_LAYERS', env2)
        self.assertEqual(env2['X4MP_GRAVIDAR_OVERLAP'], '0')
        self.assertNotIn('ALSOFT_CONF', env2)

        # Missing DISPLAY + headless wraps with xvfb-run and scopes LD_PRELOAD inside `env` so /bin/sh never loads it
        math_so = self.tmp / 'libx4mp_portable_math.so'
        math_so.write_bytes(make_elf64(e_type=linuxplat.ELF_ET_DYN))
        base_with_math = dict(base_env, X4ONLINE_PORTABLE_MATH_SO=str(math_so))
        fake_which = lambda name: '/usr/bin/xvfb-run' if name == 'xvfb-run' else None
        with mock.patch.object(linuxplat, 'lavapipe_icd', return_value=lvp):
            env_xvfb = linuxplat.native_environment(base=base_with_math, environ=base_with_math, which=fake_which)
        self.assertNotIn('LD_PRELOAD', env_xvfb)

        cmd_headless = linuxplat.native_command(
            None, Path('/opt/x4/X4'), ('-logfile', 'x.log'),
            environ=base_with_math, sys_node=self.tmp / 'nonuma',
            which=fake_which,
        )
        self.assertEqual(cmd_headless[0], '/usr/bin/xvfb-run')
        self.assertIn('env', cmd_headless)
        self.assertIn(f'LD_PRELOAD={math_so}', cmd_headless)
        self.assertIn(str(Path('/opt/x4/X4')), cmd_headless)

        cmd_display = linuxplat.native_command(
            None, Path('/opt/x4/X4'), ('-logfile', 'x.log'),
            environ=dict(base_with_math, DISPLAY=':10'), sys_node=self.tmp / 'nonuma',
            which=fake_which,
        )
        self.assertEqual(cmd_display[0], str(Path('/opt/x4/X4')))

    def test_cross_os_upload_recipe_and_prepfinger(self):
        from lockstep.launcher import prepfinger

        win_sha = 'a' * 64
        so_bytes = make_elf64(e_type=linuxplat.ELF_ET_DYN, payload=b'gate-so')
        so_sha = hashlib.sha256(so_bytes).hexdigest()
        snap = self.tmp / 'session-save.xml.gz'
        snap.write_bytes(b'fake-save')
        snap_sha = hashlib.sha256(b'fake-save').hexdigest()
        overlay = self.tmp / 'overlay'
        (overlay / 'native').mkdir(parents=True)
        (overlay / 'ui').mkdir(parents=True)
        (overlay / 'native/libx4lan_gate_64.so').write_bytes(so_bytes)
        (overlay / 'ui/config.lua.append').write_text('-- cfg\n', encoding='utf-8')
        recipe = {
            'kind': 'x4ls-play-recipe',
            'version': 1,
            'role': 'session',
            'players': 4,
            'mode': 'coop',
            'minutes': 40,
            'set': [],
            'open': [2, 3, 4],
            'rejoin': [],
            'join_mode': 'report',
            'lua_block': 'Pause',
            'full_logs': False,
            'mixed_platform': False,
            'save_every': 0,
            'gate_dll_sha': so_sha,
            'gate_so_sha': so_sha,
            'snapshot_sha': snap_sha,
            'session': {'format': 'x4ls-netplay-session-1', 'players': 4, 'mode': 'coop',
                        'snapshot': {'path': 'session-save.xml.gz', 'sha256': snap_sha}},
        }
        (overlay / 'play-recipe.json').write_text(json.dumps(recipe), encoding='utf-8')
        files = netkit.SessionFiles(overlay=overlay, snapshot=snap, recipe=recipe, players=4, sha256=snap_sha)

        kit = mock.MagicMock()
        kit.release_info = {'release': 'ced2e3e9507a-17a0664b2b62', 'gate_dll_sha256': win_sha, 'platform': 'linux-native'}
        upload_dir = self.tmp / 'upload'
        with mock.patch.dict(os.environ, {'X4ONLINE_PLATFORM': 'linux-native'}):
            paths = netkit.upload_files(files, upload_dir, kit=kit)
            uploaded_recipe = json.loads(paths[netkit.RECIPE].read_text(encoding='utf-8'))
            self.assertEqual(uploaded_recipe['gate_dll_sha'], win_sha)
            self.assertEqual(uploaded_recipe['gate_so_sha'], so_sha)

            # Native Linux joiner accepts uploaded recipe via gate_so_sha or release_info.gate_dll_sha256
            join_dir = self.tmp / 'join-check'
            join_dir.mkdir()
            for name, src in paths.items():
                shutil.copy2(src, join_dir / name)
            checked_linux = netkit.check_session_files(join_dir, so_sha, kit=kit)
            self.assertEqual(checked_linux['gate_dll_sha'], win_sha)

            # prepfinger hashes libx4lan_gate_64.so instead of empty string on linux-native
            fp = prepfinger.of_session(files, 'ced2e3e9507a-17a0664b2b62')
            self.assertEqual(fp['gate_dll'], so_sha)

            # mixed-platform prepfinger tolerates OS-specific gate_dll/config/overlay while enforcing release/save/slots
            host_mixed = dict(fp, mixed_platform=True)
            win_joiner = dict(host_mixed, gate_dll=win_sha, config='b' * 64, overlay='c' * 64)
            self.assertIsNone(prepfinger.first_difference(win_joiner, host_mixed, 2))
            self.assertEqual(prepfinger.first_difference(dict(win_joiner, save='d' * 64), host_mixed, 2), 'save')
            self.assertEqual(prepfinger.first_difference(dict(win_joiner, release='other'), host_mixed, 2), 'release')

        # Windows/Proton joiner accepts the uploaded recipe via gate_dll_sha == win_sha
        with mock.patch.dict(os.environ, {'X4ONLINE_PLATFORM': 'linux-proton'}):
            checked_win = netkit.check_session_files(join_dir, win_sha)
            self.assertEqual(checked_win['gate_dll_sha'], win_sha)


if __name__ == '__main__':
    unittest.main()
