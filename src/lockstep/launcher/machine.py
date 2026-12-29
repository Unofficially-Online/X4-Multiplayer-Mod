"""What a problem report says about the PC it comes from: machine.json and the session profile's settings files in
every report (docs/NETPLAY.md "Problem reports", "What a report says about the PC").

Two halves, so that nothing slow runs while a game is played:
- The PC's facts (collect_static): CPU, its features, cores, memory, GPUs, displays, the OS, locale and UTC offset, the
  X4 installation (build, Steam build, DLCs and other extensions) and the mod (release, gate DLL hash). Collected once
  when the lobby or the helper starts (refresh_soon: a thread at the lowest priority) into .local/machine.json, and again
  when that is a day old or the X4 folder or the release changed. Registry and Win32 calls only (no WMI); the CPU's
  feature bits come from CPUID run in a child Python (a crash there costs nothing here).
- The game's facts (report_files), read when a report is made from the cache and cheap files only: the game folder
  (desync-status.json, relay.log, launcher.log, the delay line of chat.log, native-barrier.json's network summary), the
  X4 log's head and tail (the gate's X4_BUILD, WORKER_LAYOUT, DEFAULTS and ADAPTIVE_PLAN rows, X4's gamestart line), and
  the session profile's config.xml (and inputmap*.xml when small). Never WMI, never a child process.

Never in it: serial numbers, hardware, device or PNP IDs, MAC addresses, IP addresses, monitor names, user or PC names,
the user profile's path. Every text goes through the report's Scrubber (scrub) and a MAC pattern, and keys that name an
identifier are dropped.
"""
import datetime
import hashlib
import json
import os
import platform
import re
import subprocess
import sys
import threading
import time
import xml.etree.ElementTree as ET
from pathlib import Path

SCHEMA = 1
CACHE = 'machine.json'
CACHE_MAX_S = 86400                 # the PC's facts are collected again after a day
X4_APP = 392160                     # X4: Foundations on Steam (appmanifest_392160.acf)
LOG_HEAD = 4 << 20                  # the X4 log's start: the gate's boot rows (X4_BUILD, DEFAULTS, the first WORKER_LAYOUT)
LOG_TAIL = 2 << 20                  # ... and its end (the last ADAPTIVE_SCHEDULE)
SMALL_FILE = 64 * 1024              # inputmap*.xml go in when smaller than this
X4_INPUTMAP = re.compile(r'(?i)inputmap(?:_\d+)?\.xml')              # as X4 calls them
INPUTMAP_NAME = re.compile(r'(<inputmap\b[^>]*?\sname=")[^"]*(")')   # a control profile's name
CONFIG_MAX = 256 * 1024             # a config.xml larger than this is no X4 config
BARRIER_MAX = 16 << 20              # native-barrier.json is read for its network summary when smaller than this
MAC = re.compile(r'(?<![0-9A-Fa-f])(?:[0-9A-Fa-f]{2}[:-]){5}[0-9A-Fa-f]{2}(?![0-9A-Fa-f])')
IDENTIFYING = re.compile(r'(?i)serial|uuid|guid|(?:^|_)mac(?:$|_)|mac_?addr|hwid|pnp|device_?id|instance_?id|'
                         r'hardware_?id|product_?id|machine_?id|(?:^|_)sid$')
IDENTIFIER = re.compile(r'(?i)\b(\w+) Family (\d+) Model (\d+) Stepping (\d+)')

GPU_CLASS = r'SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}'
CPU_KEY = r'HARDWARE\DESCRIPTION\System\CentralProcessor\0'
NT_KEY = r'SOFTWARE\Microsoft\Windows NT\CurrentVersion'
PCI_VENDORS = {'0x10de': 'NVIDIA', '0x1002': 'AMD', '0x1022': 'AMD', '0x8086': 'Intel', '0x15ad': 'VMware',
               '0x1af4': 'Red Hat (virtio)', '0x1414': 'Microsoft'}

# CPUID in a child Python (x86-64 Windows): leaf 0, 1 and 7 as JSON. The code: push rbx; mov eax,ecx; mov ecx,edx; cpuid;
# mov [r8],eax; mov [r8+4],ebx; mov [r8+8],ecx; mov [r8+12],edx; pop rbx; ret
CPUID_CODE = '5389c889d10fa241890041895804418948084189500c5bc3'
CPUID_SCRIPT = f'''
import ctypes, json
k = ctypes.windll.kernel32
k.VirtualAlloc.restype = ctypes.c_void_p
k.VirtualAlloc.argtypes = (ctypes.c_void_p, ctypes.c_size_t, ctypes.c_uint32, ctypes.c_uint32)
k.VirtualFree.argtypes = (ctypes.c_void_p, ctypes.c_size_t, ctypes.c_uint32)
code = bytes.fromhex('{CPUID_CODE}')
mem = k.VirtualAlloc(None, 4096, 0x3000, 0x40)
ctypes.memmove(mem, code, len(code))
Regs = ctypes.c_uint32 * 4
fn = ctypes.CFUNCTYPE(None, ctypes.c_uint32, ctypes.c_uint32, ctypes.POINTER(Regs))(mem)
def cpuid(leaf, sub=0):
    out = Regs()
    fn(leaf, sub, out)
    return list(out)
l0 = cpuid(0)
l1 = cpuid(1) if l0[0] >= 1 else [0, 0, 0, 0]
l7 = cpuid(7, 0) if l0[0] >= 7 else [0, 0, 0, 0]
print(json.dumps({{'l0': l0, 'l1': l1, 'l7': l7}}))
k.VirtualFree(mem, 0, 0x8000)
'''


def safe(probe, *args, default=None):
    """probe(*args), or `default` when it fails in any way (a report goes out without that field)."""
    try:
        return probe(*args)
    except (Exception, SystemExit):   # noqa: BLE001 - every field is optional (SystemExit: a launcher helper's refusal)
        return default


# ---- the CPU ----
def cpuid_facts(regs):
    """{vendor, family, model, stepping, features} of CPUID leaves 0, 1 and 7 ({'l0': [eax, ebx, ecx, edx], ...})."""
    l0, l1, l7 = regs['l0'], regs['l1'], regs['l7']
    vendor = b''.join(value.to_bytes(4, 'little') for value in (l0[1], l0[3], l0[2])).decode('ascii', 'replace').strip('\x00')
    eax = l1[0]
    family, model, stepping = (eax >> 8) & 0xF, (eax >> 4) & 0xF, eax & 0xF
    if family == 0xF:
        family += (eax >> 20) & 0xFF
    if family in (6, 0xF) or family > 0xF:
        model += ((eax >> 16) & 0xF) << 4
    ecx, ebx7 = l1[2], l7[1]
    features = {'sse4_1': bool(ecx >> 19 & 1), 'sse4_2': bool(ecx >> 20 & 1), 'avx': bool(ecx >> 28 & 1),
                'avx2': bool(ebx7 >> 5 & 1), 'avx512f': bool(ebx7 >> 16 & 1), 'fma3': bool(ecx >> 12 & 1),
                'source': 'cpuid'}
    return {'vendor': vendor, 'family': family, 'model': model, 'stepping': stepping, 'features': features}


def run_cpuid(run=subprocess.run, timeout=10):
    """CPUID leaves 0, 1 and 7 from a child Python, or None (not x86-64 Windows, or it failed)."""
    if os.name != 'nt' or platform.machine().lower() not in ('amd64', 'x86_64') or sys.maxsize <= 2 ** 32:
        return None
    done = run([sys.executable, '-I', '-c', CPUID_SCRIPT], capture_output=True, text=True, errors='replace', timeout=timeout,
               creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
    if done.returncode != 0:
        return None
    regs = json.loads(done.stdout.strip().splitlines()[-1])
    return regs if all(isinstance(regs.get(k), list) and len(regs[k]) == 4 for k in ('l0', 'l1', 'l7')) else None


def windows_features():
    """The features Windows says the CPU has and it supports (IsProcessorFeaturePresent; no FMA3 there)."""
    import ctypes
    present = ctypes.windll.kernel32.IsProcessorFeaturePresent
    flags = {'sse4_1': 37, 'sse4_2': 38, 'avx': 39, 'avx2': 40, 'avx512f': 41}
    return {**{name: bool(present(value)) for name, value in flags.items()}, 'fma3': None, 'source': 'windows'}


def windows_cpu():
    import winreg
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, CPU_KEY) as key:
        brand = winreg.QueryValueEx(key, 'ProcessorNameString')[0].strip()
        vendor = winreg.QueryValueEx(key, 'VendorIdentifier')[0].strip()
        ident = winreg.QueryValueEx(key, 'Identifier')[0]
    cpu = {'brand': brand, 'vendor': vendor}
    found = IDENTIFIER.search(ident or '')
    if found:
        cpu.update(family=int(found.group(2)), model=int(found.group(3)), stepping=int(found.group(4)))
    return cpu


def windows_physical_cores():
    """The processor cores (GetLogicalProcessorInformationEx, RelationProcessorCore records)."""
    import ctypes
    from ctypes import wintypes
    get = ctypes.windll.kernel32.GetLogicalProcessorInformationEx
    size = wintypes.DWORD(0)
    get(0, None, ctypes.byref(size))
    buffer = ctypes.create_string_buffer(size.value)
    if not get(0, buffer, ctypes.byref(size)):
        return None
    raw, offset, cores = buffer.raw, 0, 0
    while offset + 8 <= size.value:
        relation, length = int.from_bytes(raw[offset:offset + 4], 'little'), int.from_bytes(raw[offset + 4:offset + 8], 'little')
        if length <= 0:
            break
        cores += relation == 0
        offset += length
    return cores or None


def proc_cpuinfo(text):
    """{brand, vendor, family, model, stepping, physical_cores, features} of /proc/cpuinfo."""
    first, cores, flags = {}, set(), set()
    for block in text.split('\n\n'):
        fields = {}
        for line in block.splitlines():
            name, _, value = line.partition(':')
            fields[name.strip()] = value.strip()
        if not fields.get('processor', '').isdigit():
            continue
        first = first or fields
        cores.add((fields.get('physical id', '0'), fields.get('core id', fields.get('processor'))))
        flags.update(fields.get('flags', '').split())
    if not first:
        return {}
    number = lambda name: int(first[name]) if first.get(name, '').isdigit() else None   # noqa: E731
    return {'brand': first.get('model name'), 'vendor': first.get('vendor_id'), 'family': number('cpu family'),
            'model': number('model'), 'stepping': number('stepping'), 'physical_cores': len(cores) or None,
            'features': {'sse4_1': 'sse4_1' in flags, 'sse4_2': 'sse4_2' in flags, 'avx': 'avx' in flags,
                         'avx2': 'avx2' in flags, 'avx512f': 'avx512f' in flags, 'fma3': 'fma' in flags,
                         'source': 'proc'}}


def cpu_facts(run=subprocess.run):
    cpu = {'brand': None, 'vendor': None, 'family': None, 'model': None, 'stepping': None, 'physical_cores': None,
           'logical_cpus': os.cpu_count(), 'features': None}
    if os.name == 'nt':
        cpu.update(safe(windows_cpu, default={}))
        cpu['physical_cores'] = safe(windows_physical_cores)
        regs = safe(run_cpuid, run)
        if regs:
            found = cpuid_facts(regs)
            cpu['features'] = found['features']
            for name in ('vendor', 'family', 'model', 'stepping'):
                cpu[name] = cpu.get(name) if cpu.get(name) is not None else found[name]
        else:
            cpu['features'] = safe(windows_features)
    else:
        found = safe(lambda: proc_cpuinfo(Path('/proc/cpuinfo').read_text(encoding='utf-8', errors='replace')), default={})
        cpu.update({name: value for name, value in found.items() if value is not None})
    return cpu


# ---- memory ----
def windows_memory():
    import ctypes

    class Status(ctypes.Structure):
        _fields_ = [('length', ctypes.c_uint32), ('load', ctypes.c_uint32), ('total', ctypes.c_uint64),
                    ('available', ctypes.c_uint64), ('commit_total', ctypes.c_uint64), ('commit_available', ctypes.c_uint64),
                    ('virtual_total', ctypes.c_uint64), ('virtual_available', ctypes.c_uint64), ('extended', ctypes.c_uint64)]
    status = Status()
    status.length = ctypes.sizeof(Status)
    if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
        return None
    mb = lambda value: round(value / (1 << 20))   # noqa: E731
    return {'total_mb': mb(status.total), 'available_mb': mb(status.available),
            'commit_limit_mb': mb(status.commit_total), 'page_file_mb': max(0, mb(status.commit_total - status.total))}


def proc_meminfo(text):
    values = {}
    for line in text.splitlines():
        name, _, rest = line.partition(':')
        parts = rest.split()
        if parts and parts[0].isdigit():
            values[name.strip()] = int(parts[0]) // 1024
    return {'total_mb': values.get('MemTotal'), 'available_mb': values.get('MemAvailable'),
            'commit_limit_mb': values.get('CommitLimit'), 'page_file_mb': values.get('SwapTotal')}


def memory_facts():
    if os.name == 'nt':
        return safe(windows_memory)
    return safe(lambda: proc_meminfo(Path('/proc/meminfo').read_text(encoding='utf-8', errors='replace')))


# ---- GPUs and displays ----
def windows_gpus():
    """Each display adapter's name, maker, driver version and memory (the display class's registry keys; never their
    hardware IDs)."""
    import winreg
    found = []
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, GPU_CLASS) as root:
        index = 0
        while True:
            try:
                name = winreg.EnumKey(root, index)
            except OSError:
                break
            index += 1
            if not name.isdigit():
                continue
            try:
                with winreg.OpenKey(root, name) as key:
                    def value(field):
                        try:
                            return winreg.QueryValueEx(key, field)[0]
                        except OSError:
                            return None
                    desc = value('DriverDesc')
                    if not desc:
                        continue
                    memory = value('HardwareInformation.qwMemorySize')
                    if memory is None:
                        raw = value('HardwareInformation.MemorySize')
                        memory = int.from_bytes(raw[:8], 'little') if isinstance(raw, bytes) else raw
                    found.append({'name': str(desc), 'vendor': value('ProviderName'), 'driver': value('DriverVersion'),
                                  'driver_date': value('DriverDate'),
                                  'vram_mb': round(int(memory) / (1 << 20)) if isinstance(memory, int) and memory > 0 else None})
            except OSError:
                continue
    return found


def linux_gpus(root=Path('/sys/class/drm')):
    found = []
    for card in sorted(root.glob('card[0-9]')) if root.is_dir() else []:
        device = card / 'device'
        vendor = safe(lambda: (device / 'vendor').read_text(encoding='utf-8').strip())
        driver = safe(lambda: os.path.basename(os.readlink(device / 'driver')))
        vram = safe(lambda: int((device / 'mem_info_vram_total').read_text(encoding='utf-8').strip()))
        found.append({'name': safe(lambda: (device / 'product_name').read_text(encoding='utf-8').strip()),
                      'vendor': PCI_VENDORS.get(vendor, None), 'driver': driver,
                      'driver_version': safe(lambda: Path(f'/sys/module/{driver}/version').read_text(encoding='utf-8').strip()) if driver else None,
                      'vram_mb': round(vram / (1 << 20)) if vram else None})
    return found


def windows_displays():
    """Each display on the desktop: its resolution, refresh rate and whether it is the main one (no monitor names)."""
    import ctypes
    from ctypes import wintypes

    class Device(ctypes.Structure):
        _fields_ = [('cb', wintypes.DWORD), ('name', wintypes.WCHAR * 32), ('string', wintypes.WCHAR * 128),
                    ('flags', wintypes.DWORD), ('id', wintypes.WCHAR * 128), ('key', wintypes.WCHAR * 128)]

    class Mode(ctypes.Structure):
        _fields_ = [('device', wintypes.WCHAR * 32), ('spec', wintypes.WORD), ('driver', wintypes.WORD),
                    ('size', wintypes.WORD), ('extra', wintypes.WORD), ('fields', wintypes.DWORD),
                    ('x', wintypes.LONG), ('y', wintypes.LONG), ('orientation', wintypes.DWORD), ('fixed', wintypes.DWORD),
                    ('color', ctypes.c_short), ('duplex', ctypes.c_short), ('yres', ctypes.c_short),
                    ('tt', ctypes.c_short), ('collate', ctypes.c_short), ('form', wintypes.WCHAR * 32),
                    ('logpixels', wintypes.WORD), ('bits', wintypes.DWORD), ('width', wintypes.DWORD),
                    ('height', wintypes.DWORD), ('display_flags', wintypes.DWORD), ('frequency', wintypes.DWORD),
                    ('icm_method', wintypes.DWORD), ('icm_intent', wintypes.DWORD), ('media', wintypes.DWORD),
                    ('dither', wintypes.DWORD), ('reserved1', wintypes.DWORD), ('reserved2', wintypes.DWORD),
                    ('panning_width', wintypes.DWORD), ('panning_height', wintypes.DWORD)]
    user32 = ctypes.windll.user32
    found, index = [], 0
    while index < 32:
        device = Device()
        device.cb = ctypes.sizeof(Device)
        if not user32.EnumDisplayDevicesW(None, index, ctypes.byref(device), 0):
            break
        index += 1
        if not device.flags & 1:          # DISPLAY_DEVICE_ATTACHED_TO_DESKTOP
            continue
        mode = Mode()
        mode.size = ctypes.sizeof(Mode)
        if user32.EnumDisplaySettingsW(device.name, -1, ctypes.byref(mode)):   # ENUM_CURRENT_SETTINGS
            found.append({'width': mode.width, 'height': mode.height, 'refresh_hz': mode.frequency,
                          'bits': mode.bits, 'primary': bool(device.flags & 4), 'adapter': device.string})
    return found


# ---- the OS ----
def windows_os():
    import winreg
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, NT_KEY) as key:
        def value(field):
            try:
                return winreg.QueryValueEx(key, field)[0]
            except OSError:
                return None
        build = value('CurrentBuild')
        product = value('ProductName') or 'Windows'
        if str(build).isdigit() and int(build) >= 22000:
            product = product.replace('Windows 10', 'Windows 11')
        found = {'system': 'Windows', 'name': product, 'edition': value('EditionID'), 'version': value('DisplayVersion'),
                 'build': f'{build}.{value("UBR")}' if value('UBR') is not None else build}
    found.update(safe(wine_version, default={}))
    return found


def wine_version():
    """Wine's and the host's versions when this Windows is Wine (Proton), else {}."""
    import ctypes
    ntdll = ctypes.WinDLL('ntdll')
    if not hasattr(ntdll, 'wine_get_version'):
        return {}
    ntdll.wine_get_version.restype = ctypes.c_char_p
    found = {'wine': ntdll.wine_get_version().decode('ascii', 'replace')}
    if hasattr(ntdll, 'wine_get_host_version'):
        sysname, release = ctypes.c_char_p(), ctypes.c_char_p()
        ntdll.wine_get_host_version(ctypes.byref(sysname), ctypes.byref(release))
        found['host'] = (sysname.value or b'').decode('ascii', 'replace')
        found['kernel'] = (release.value or b'').decode('ascii', 'replace')
    if os.environ.get('PROTON_VERSION'):
        found['proton'] = os.environ['PROTON_VERSION']
    return found


def linux_os():
    pretty = None
    text = safe(lambda: Path('/etc/os-release').read_text(encoding='utf-8', errors='replace'), default='')
    for line in text.splitlines():
        if line.startswith('PRETTY_NAME='):
            pretty = line.split('=', 1)[1].strip().strip('"')
    from . import linuxplat
    return {'system': platform.system(), 'name': pretty, 'kernel': platform.release(), 'machine': platform.machine(),
            **(safe(linuxplat.clipboard_facts, default={}) or {})}


def windows_locale():
    import ctypes
    kernel = ctypes.windll.kernel32
    name = ctypes.create_unicode_buffer(85)
    kernel.GetUserDefaultLocaleName(name, 85)
    decimal, thousands = ctypes.create_unicode_buffer(8), ctypes.create_unicode_buffer(8)
    kernel.GetLocaleInfoEx(name.value, 0x0E, decimal, 8)     # LOCALE_SDECIMAL
    kernel.GetLocaleInfoEx(name.value, 0x0F, thousands, 8)   # LOCALE_STHOUSAND
    return {'name': name.value or None, 'decimal': decimal.value or None, 'thousands': thousands.value or None}


def posix_locale(env=os.environ):
    name = env.get('LC_ALL') or env.get('LC_NUMERIC') or env.get('LANG') or None
    return {'name': name, 'decimal': None, 'thousands': None}


def utc_offset_minutes(now=None):
    offset = (now or datetime.datetime.now().astimezone()).utcoffset()
    return int(offset.total_seconds() // 60) if offset is not None else None


def os_facts():
    found = safe(windows_os if os.name == 'nt' else linux_os, default={}) or {}
    found['locale'] = safe(windows_locale if os.name == 'nt' else posix_locale)
    found['utc_offset_min'] = safe(utc_offset_minutes)
    found['python'] = sys.version.split()[0]
    return found


# ---- X4 and the mod ----
def content_attributes(path):
    head = Path(path).read_bytes()[:16384].decode('utf-8', 'replace')
    tag = re.search(r'<content\b[^>]*>', head)
    return dict(re.findall(r'(\w+)="([^"]*)"', tag.group(0))) if tag else {}


def steam_build(install):
    """The Steam build id of the X4 installation (its library's appmanifest_392160.acf), or None."""
    manifest = Path(install).parent.parent / f'appmanifest_{X4_APP}.acf'
    found = re.search(r'"buildid"\s+"(\d+)"', manifest.read_text(encoding='utf-8', errors='replace'))
    return int(found.group(1)) if found else None


def x4_facts(install):
    """The X4 installation: its X4.exe build (the builds the gate accepts, or its size), Steam build, DLCs and other
    extensions (names and versions only; not its folder), its language."""
    from . import game, savetext
    if not install or not Path(install).is_dir():
        return {'found': False}
    install = Path(install)
    exe = install / 'X4.exe'
    build = safe(game.exe_build, exe)
    found = {'found': True, 'shop': safe(game.shop_of, install), 'steam_library': 'steamapps' in {part.lower() for part in install.parts},
             'exe_build': {'name': build['name'], 'number': build['number'], 'steam': build['steam']} if build else None,
             'exe_size': safe(lambda: exe.stat().st_size),
             'exe_sha256': build.get('sha256') if build and build.get('sha256') else safe(sha256_file, exe),
             'steam_build': safe(steam_build, install),
             'dlcs': safe(game.installed_dlcs, install, default={}), 'extensions': [],
             # X4's language: the installation's lang.dat (Steam's language setting; X4 writes it into no log)
             'language': safe(savetext.own_language, install)}
    extensions = install / 'extensions'
    for folder in sorted(extensions.iterdir()) if extensions.is_dir() else []:
        if not folder.is_dir() or folder.name.startswith(game.DLC_PREFIX):
            continue
        attributes = safe(content_attributes, folder / 'content.xml', default={}) or {}
        found['extensions'].append({'id': attributes.get('id') or folder.name, 'name': attributes.get('name'),
                                    'version': attributes.get('version'), 'enabled': attributes.get('enabled')})
    return found


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, 'rb') as handle:
        for block in iter(lambda: handle.read(1 << 20), b''):
            digest.update(block)
    return digest.hexdigest()


def collect_static(install=None, release='', gate_dll=None, run=subprocess.run):
    """The PC's facts (the module text): {hardware, os, x4, mod}. Slow parts: the CPUID child, X4.exe's hash."""
    hardware = {'cpu': cpu_facts(run), 'memory': memory_facts(),
                'gpus': safe(windows_gpus if os.name == 'nt' else linux_gpus, default=[]),
                'displays': safe(windows_displays, default=[]) if os.name == 'nt' else []}
    return {'hardware': hardware, 'os': os_facts(), 'x4': x4_facts(install),
            'mod': {'release': release or None, 'gate_sha256': safe(sha256_file, gate_dll) if gate_dll else None}}


# ---- the cache ----
def cache_key(install, release, gate_dll):
    """What the cache was made for (a hash: the cache names no folder): the X4 folder and its X4.exe's size and time
    (a Steam update), the release, the gate DLL."""
    folder = lambda path: os.path.normcase(os.path.abspath(str(path))) if path else ''   # noqa: E731
    exe = safe(lambda: (Path(install) / 'X4.exe').stat()) if install else None
    stamp = [exe.st_size, int(exe.st_mtime)] if exe is not None else None
    text = json.dumps([folder(install), stamp, str(release or ''), folder(gate_dll)])
    return hashlib.sha256(text.encode('utf-8')).hexdigest()[:16]


def read_cache(local):
    try:
        data = json.loads((Path(local) / CACHE).read_text(encoding='utf-8'))
    except (OSError, ValueError):
        return None
    return data if isinstance(data, dict) and data.get('schema') == SCHEMA else None


def refresh(local, install=None, release='', gate_dll=None, now=None, force=False, collect=collect_static):
    """The cache (.local/machine.json): the one there while it is younger than a day and made for this X4 folder,
    release and gate; else collected now and written. Returns it."""
    now = time.time() if now is None else now
    key = cache_key(install, release, gate_dll)
    cached = read_cache(local)
    if (not force and cached and cached.get('key') == key
            and 0 <= now - float(cached.get('collected_at') or 0) < CACHE_MAX_S):
        return cached
    facts = collect(install=install, release=release, gate_dll=gate_dll)
    data = {'schema': SCHEMA, 'key': key, 'collected_at': now,
            'collected': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime(now)), **facts}
    path = Path(local) / CACHE
    path.parent.mkdir(parents=True, exist_ok=True)
    temp = path.with_name(f'{CACHE}.{os.getpid()}.tmp')
    temp.write_text(json.dumps(data, indent=1, default=str) + '\n', encoding='utf-8')
    os.replace(temp, path)
    return data


def refresh_soon(local, install=None, release='', gate_dll=None, log=print, env=os.environ, collect=collect_static):
    """refresh in a daemon thread at the lowest priority (the lobby's and the helper's start). X4MP_MACHINE_INFO=0
    turns it off (the report then says the PC's facts are missing). Returns the thread, or None."""
    if str(env.get('X4MP_MACHINE_INFO', '1')).strip() == '0':
        return None

    def work():
        from .report import low_priority
        low_priority()
        try:
            refresh(local, install, release, gate_dll, collect=collect)
        except Exception as error:   # noqa: BLE001 - reports go out without the PC's facts
            log(f'report: the PC facts for reports were not collected ({type(error).__name__}: {error})'[:240])
    thread = threading.Thread(target=work, name='machine-facts', daemon=True)
    thread.start()
    return thread


# ---- the game's facts, at report time ----
ROW_X4_BUILD = re.compile(r'NATIVE_GATE X4_BUILD number=(\d+) name=(\S+)')
ROW_WORKERS = re.compile(r'NATIVE_GATE WORKER_LAYOUT(?:_ARMED)? (?:tick=(\d+) )?armed=\d+ applied=(\d+) workers=(\d+) '
                         r'native_workers=(\d+) layout=(\S+) native=(\S+)')
ROW_DEFAULTS = re.compile(r'NATIVE_GATE DEFAULTS version=(\d+) applied=(\d+) explicit=(\d+) off=(\d+) skipped=(\d+)')
ROW_DEFAULT_KEYS = re.compile(r'NATIVE_GATE (DEFAULTS_APPLIED|DEFAULTS_EXPLICIT|DEFAULTS_EXPLICIT_OFF) keys=(\S*)')
ROW_DEFAULT_SKIPPED = re.compile(r'NATIVE_GATE ERROR DEFAULT_SKIPPED key=(\S+)')
ROW_STACK = re.compile(r'NATIVE_GATE DEFAULTS_STACK digest=([0-9a-f]+)')
ROW_PLAN = re.compile(r'NATIVE_GATE (ADAPTIVE_PLAN|ADAPTIVE_SCHEDULE) (.*)')
ROW_LANGUAGE = re.compile(r'(?i)\blanguage\b(?: ?id)?\s*[:=]\s*\'?(\w{1,16})')
ROW_GAMESTART = re.compile(r"gamestart '([^']+)' started in ([0-9.]+) \((\d+)\)")
# The rendering at the desync (log-1, 12 Dec: the two open splits of 0.26.5.5 came between two different PCs): the gate's
# last RENDER_FRAMES and RENDER_DISPLAY status rows (frames per step, refresh, the window's mode), and the rows the probe
# wrote when this PC heard of the split (DESYNC_RENDER: frame rate, focus; DESYNC_DAMAGE_RING: the damage ring's dump).
ROW_RENDER = re.compile(r'NATIVE_GATE (RENDER_FRAMES|RENDER_DISPLAY|DESYNC_RENDER|DESYNC_DAMAGE_RING) (.*)')
RENDER_KEYS = {'RENDER_FRAMES': 'frames', 'RENDER_DISPLAY': 'display', 'DESYNC_RENDER': 'at_desync', 'DESYNC_DAMAGE_RING': 'damage_ring'}
RENDER_FIELDS_MAX = 64                # fields kept of one row
FIELD = re.compile(r'\b([a-z_]+)=([^\s=]+)')
PLAN_FIELDS = ('epoch', 'k', 'pilot_delay', 'kmax', 'lag', 'pings', 'resends', 'stale', 'duplicates', 'gaps', 'ahead_max')
RELAY_PLAN = re.compile(r'NATIVE_GATE PLAN (.*)')
LAUNCH_MODE = re.compile(r'the game starts in (\w+) mode')
LAUNCH_PLAYER = re.compile(r'player (\d+) of (\d+)')
LAUNCH_REQUEST = re.compile(r'request (HOST|CONTINUE) players=(\d+)')
LAUNCH_START = re.compile(r'the start (\S+)')
LAUNCH_PROFILE = re.compile(r'profile (\d{5})\b')
CHAT_DELAY = re.compile(r'input delay (\d+) ms, planned for a ping up to (\d+) ms')


def number(text):
    try:
        return int(text)
    except (TypeError, ValueError):
        try:
            return float(text)
        except (TypeError, ValueError):
            return text


def log_text(path, head=LOG_HEAD, tail=LOG_TAIL):
    """The X4 log's start and end (whole lines; the middle left out of a long one): (head text, tail text)."""
    with open(path, 'rb') as handle:
        handle.seek(0, os.SEEK_END)
        size = handle.tell()
        handle.seek(0)
        first = handle.read(head)
        last = b''
        if size > head:
            handle.seek(max(head, size - tail))
            last = handle.read(tail)
            last = last[last.find(b'\n') + 1:] if size - tail > head else last
    return first.decode('utf-8', 'replace'), last.decode('utf-8', 'replace')


def log_facts(path, head=LOG_HEAD, tail=LOG_TAIL):
    """The gate's rows of an X4 log that say how this PC ran the game (none: {})."""
    head, tail = log_text(path, head, tail)
    found = {}
    builds = ROW_X4_BUILD.findall(head)
    if builds:
        found['x4_build'] = {'number': int(builds[-1][0]), 'name': builds[-1][1]}
    language = ROW_LANGUAGE.findall(head)
    if language:
        found['language'] = language[0]
    started = ROW_GAMESTART.findall(head)
    if started:
        found['gamestart'], found['x4_version'] = started[-1][0], f'{started[-1][1]} ({started[-1][2]})'
    layouts = ROW_WORKERS.findall(head)
    if layouts:
        applied = [row for row in layouts if row[1] == '1'] or layouts
        _tick, _applied, workers, native_workers, layout, native = applied[0]
        found['worker_layout'] = {'workers': int(workers), 'native_workers': int(native_workers), 'layout': layout,
                                  'native': native}
    last = None
    for match in ROW_DEFAULTS.finditer(head):
        last = match
    if last is not None:
        version, applied, explicit, off, skipped = (int(value) for value in last.groups())
        after = head[last.start():]
        keys = {'DEFAULTS_APPLIED': [], 'DEFAULTS_EXPLICIT': [], 'DEFAULTS_EXPLICIT_OFF': []}
        for kind, names in ROW_DEFAULT_KEYS.findall(after):
            keys[kind] += [name for name in names.split(',') if name]
        stack = ROW_STACK.findall(after) + ROW_STACK.findall(tail)
        found['defaults'] = {'version': version, 'applied': applied, 'explicit': explicit, 'off': off, 'skipped': skipped,
                             'explicit_keys': keys['DEFAULTS_EXPLICIT'], 'off_keys': keys['DEFAULTS_EXPLICIT_OFF'],
                             'skipped_keys': sorted(set(ROW_DEFAULT_SKIPPED.findall(after))),
                             'stack_digest': stack[-1] if stack else None, 'applied_keys': keys['DEFAULTS_APPLIED']}
    render = {}
    for kind, fields in ROW_RENDER.findall(head) + ROW_RENDER.findall(tail):   # the last row of each kind
        render[RENDER_KEYS[kind]] = dict(list(FIELD.findall(fields))[:RENDER_FIELDS_MAX])
    if render:
        found['render'] = render
    plans = ROW_PLAN.findall(head) + ROW_PLAN.findall(tail)
    if plans:
        first = dict(FIELD.findall(plans[0][1]))
        latest = dict(FIELD.findall(plans[-1][1]))
        found['adaptive'] = {'plan': {name: number(first[name]) for name in PLAN_FIELDS if name in first},
                             'last': {name: number(latest[name]) for name in PLAN_FIELDS if name in latest},
                             'schedules': len(plans) - 1}
    return found


def read_json(path, limit=None):
    path = Path(path)
    if limit is not None and path.stat().st_size > limit:
        return None
    data = json.loads(path.read_text(encoding='utf-8', errors='replace'))
    return data if isinstance(data, dict) else None


def lines_matching(path, pattern, limit=2 << 20):
    """The matches of `pattern` in a text file's first and last `limit` bytes."""
    with open(path, 'rb') as handle:
        handle.seek(0, os.SEEK_END)
        size = handle.tell()
        handle.seek(0)
        text = handle.read(limit)
        if size > limit:
            handle.seek(max(limit, size - limit))
            text += b'\n' + handle.read(limit)
    return list(pattern.finditer(text.decode('utf-8', 'replace')))


def network_facts(run, log_found):
    """How the game's network went: the relay's status (when this PC ran the relay), its plan rows, the network summary
    of native-barrier.json, this X4's adaptive rows and the delay line. No addresses."""
    found = {}
    if run is not None:
        status = safe(read_json, run / 'desync-status.json')
        if status:
            found['relay_status'] = {name: status.get(name) for name in
                                     ('k', 'pilot_delay', 'lookahead', 'adaptive', 'epoch', 'stalls', 'dropped',
                                      'clock_splits', 'rtt_p90_ms', 'tick')}
        plans = safe(lines_matching, run / 'relay.log', RELAY_PLAN, default=[]) or []
        if plans:
            first, last = dict(FIELD.findall(plans[0].group(1))), dict(FIELD.findall(plans[-1].group(1)))
            found['relay_plan'] = {'first': {k: number(v) for k, v in first.items()},
                                   'last': {k: number(v) for k, v in last.items()}, 'plans': len(plans)}
        barrier = safe(read_json, run / 'native-barrier.json', BARRIER_MAX)
        adaptive = (barrier or {}).get('adaptive') if isinstance((barrier or {}).get('adaptive'), dict) else None
        if adaptive:
            rtt = adaptive.get('rtt_ms') if isinstance(adaptive.get('rtt_ms'), dict) else {}
            found['rtt_ms'] = {str(slot): {name: values.get(name) for name in ('n', 'min', 'p50', 'p90', 'max')}
                               for slot, values in rtt.items() if isinstance(values, dict)}
            found['jitter_ms'] = {slot: round(values['p90'] - values['p50'], 3) for slot, values in found['rtt_ms'].items()
                                  if isinstance(values.get('p90'), (int, float)) and isinstance(values.get('p50'), (int, float))}
            found['pongs'], found['late_pongs'] = adaptive.get('pongs'), adaptive.get('late_pongs')
            stalls = adaptive.get('stalls')
            found['dropped'], found['stalls'] = adaptive.get('dropped'), len(stalls) if isinstance(stalls, list) else stalls
        modes = safe(lines_matching, run / 'launcher.log', LAUNCH_MODE, default=[]) or []
        if modes:
            mode = modes[-1].group(1)
            found['path'] = mode
            found['forwarding'] = {'direct': 'the host\'s relay', 'relay': 'the master\'s relay',
                                   'lan': 'the host\'s relay (LAN)'}.get(mode, mode)
        delays = safe(lines_matching, run / 'chat.log', CHAT_DELAY, default=[]) or []
        if delays:
            found['input_delay_ms'], found['planned_ping_ms'] = int(delays[-1].group(1)), int(delays[-1].group(2))
    adaptive = log_found.get('adaptive')
    if adaptive:
        found['client'] = adaptive
    defaults = log_found.get('defaults') or {}
    skipped, applied = defaults.get('skipped_keys') or [], defaults.get('applied_keys') or []
    if defaults:
        found['peer_links'] = (False if 'native_gate_peer_window' in skipped else
                               True if 'peer_window' in applied else None)
    return found


def config_values(text):
    """{tag: text} of an X4 config.xml's settings (its root's children)."""
    root = ET.fromstring(text)
    return {child.tag: (child.text or '').strip() for child in root if len(child) == 0}


def disposable_profile(profile_id):
    from . import profile
    try:
        return profile.profile_dir(int(profile_id)) if int(profile_id) in profile.ALL_PROFILES else None
    except (SystemExit, ValueError, OSError):
        return None


def is_disposable(folder):
    """A launcher's disposable profile folder (named by its profile id): the only profile whose settings a report
    reads (never the player's own X4 profile)."""
    from . import profile
    name = Path(folder).name
    return name.isdigit() and int(name) in profile.ALL_PROFILES


def settings_facts(folder, names=False):
    """The session profile's config.xml (its values, the session's own ones apart) and its small inputmap files:
    ({config, session_config}, [(name, text)]). names: whether a control profile's name, which the player typed, may stay
    (it stands in the file, and in its name when he copied it); else it goes, and the file is told by a number."""
    from . import ownsettings
    found, files = {}, []
    if folder is None or not Path(folder).is_dir():
        return found, files
    config = Path(folder) / 'config.xml'
    if config.is_file() and config.stat().st_size <= CONFIG_MAX:
        text = config.read_text(encoding='utf-8', errors='replace')
        values = safe(config_values, text, default=None)
        if values is not None:
            found['config'] = values
            found['session_config'] = {tag: values[tag] for tag in sorted(ownsettings.SESSION_CONFIG) if tag in values}
        files.append(('settings/config.xml', text))
    for number, path in enumerate(sorted(Path(folder).glob('inputmap*.xml'))[:3], 1):
        size = safe(lambda: path.stat().st_size, default=SMALL_FILE)
        name = path.name if names or X4_INPUTMAP.fullmatch(path.name) else f'inputmap-other{number}.xml'
        if size < SMALL_FILE:
            text = path.read_text(encoding='utf-8', errors='replace')
            files.append((f'settings/{name}', text if names else INPUTMAP_NAME.sub(r'\1-\2', text)))
        else:
            found.setdefault('left_out', []).append(f'{name} ({size >> 10} KiB)')
    return found, files


def newest_run(sources):
    from .report import newest_runs
    if sources.current is not None and Path(sources.current).is_dir():
        return Path(sources.current)
    runs = safe(newest_runs, sources.runs, 1, default=[]) or []
    return Path(runs[0]) if runs else None


def game_log(sources, run, context):
    if context.get('log') and Path(context['log']).is_file():
        return Path(context['log'])
    for name, path in sources.live:
        if str(name).endswith('engine-output.log') and Path(path).is_file():
            return Path(path)
    for path in sorted(run.glob('client*/engine-output.log')) if run is not None else []:
        return path
    return None


def session_facts(meta, run, log_found, local):
    from . import universe
    found = {'game_id': meta.get('game') or None, 'slot': meta.get('slot'), 'players': None, 'role': None,
             'start': log_found.get('gamestart'), 'universe': safe(universe.current)}
    if run is not None:
        launcher = run / 'launcher.log'
        players = safe(lines_matching, launcher, LAUNCH_PLAYER, default=[]) or []
        requests = safe(lines_matching, launcher, LAUNCH_REQUEST, default=[]) or []
        starts = safe(lines_matching, launcher, LAUNCH_START, default=[]) or []
        if players:
            found['players'] = int(players[-1].group(2))
            if found['slot'] is None:
                found['slot'] = int(players[-1].group(1))
        if requests:   # this PC asked to host (or continue) a game
            found['role'] = 'host'
            found['players'] = found['players'] or int(requests[-1].group(2))
        elif players:
            found['role'] = 'join'
        if starts and not found['start']:
            found['start'] = starts[-1].group(1)
    last = safe(read_json, Path(local) / 'netplay-last-game.json')
    if last and found['players'] is None and last.get('game_id') == found['game_id']:
        found['players'] = last.get('players')
    return found


def scrub(value, scrubber):
    """Every text of `value` through the report's Scrubber and the MAC pattern; keys naming an identifier dropped."""
    if isinstance(value, dict):
        return {key: scrub(item, scrubber) for key, item in value.items() if not IDENTIFYING.search(str(key))}
    if isinstance(value, (list, tuple)):
        return [scrub(item, scrubber) for item in value]
    if isinstance(value, str):
        text = scrubber.apply(value) if scrubber is not None else value
        return MAC.sub('<mac>', text)
    return value


def report_files(sources, meta, scrubber=None, now=None):
    """machine.json and the settings files of a report: [(name, text)] (no WMI, no child process: the cache and
    cheap files only)."""
    context = dict(getattr(sources, 'machine', None) or {})
    local = Path(sources.local)
    run = newest_run(sources)
    cached = read_cache(local)
    machine = {'schema': SCHEMA, 'made': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime(now or time.time()))}
    if cached:
        machine['collected'] = cached.get('collected')
        for part in ('hardware', 'os', 'x4', 'mod'):
            machine[part] = cached.get(part)
    else:
        machine['collected'] = None
        machine['missing'] = 'the PC facts are collected when the lobby or the helper starts; none yet'
    hardware =machine['hardware'] = dict(machine.get('hardware') or {})
    now_memory = memory_facts()
    if now_memory:
        hardware['memory_now'] = {'available_mb': now_memory.get('available_mb')}
    path = game_log(sources, run, context)
    log_found = safe(log_facts, path, default={}) if path is not None else {}
    x4 = machine['x4'] = dict(machine.get('x4') or {})
    x4['log'] = {name: log_found.get(name) for name in ('x4_build', 'x4_version', 'gamestart', 'worker_layout', 'render')}
    x4['language'] = log_found.get('language') or x4.get('language')
    if isinstance(hardware.get('cpu'), dict) and log_found.get('worker_layout'):
        hardware['cpu'] = {**hardware['cpu'], 'x4_native_workers': log_found['worker_layout']['native_workers']}
    mod = machine['mod'] = dict(machine.get('mod') or {})
    mod['defaults'] = log_found.get('defaults')
    folder = context.get('profile')
    if folder is None:
        census = [entry for entry in getattr(sources, 'census', ()) if len(entry) >= 2]
        folder = census[0][1] if census else None
    if folder is None and run is not None:
        found = safe(lines_matching, run / 'launcher.log', LAUNCH_PROFILE, default=[]) or []
        folder = disposable_profile(found[-1].group(1)) if found else None
    if folder is not None and not is_disposable(folder):
        folder = None
    names = scrubber is None or scrubber.names or scrubber.keep_usernames
    settings, files = safe(settings_facts, folder, names, default=({}, [])) if folder is not None else ({}, [])
    machine['settings'] = {**settings, 'files': [name for name, _text in files]}
    if not x4.get('language') and isinstance(settings.get('config'), dict):
        x4['language'] = settings['config'].get('language') or settings['config'].get('lang')
    machine['network'] = safe(network_facts, run, log_found, default={})
    machine['session'] = safe(session_facts, meta, run, log_found, local, default={})
    machine = scrub(machine, scrubber)
    return ([('machine.json', json.dumps(machine, indent=1, ensure_ascii=False, default=str) + '\n')]
            + [(name, scrub(text, scrubber)) for name, text in files])


def main(argv=None):
    """python -m lockstep.launcher.machine [--local DIR] [--install X4] [--release R] [--gate DLL]: collect the PC's
    facts into DIR/machine.json now and print them scrubbed."""
    import argparse
    from .report import this_pc_scrubber
    parser = argparse.ArgumentParser(description=main.__doc__)
    parser.add_argument('--local', default='.local')
    parser.add_argument('--install', default=None)
    parser.add_argument('--release', default='')
    parser.add_argument('--gate', default=None)
    args = parser.parse_args(argv)
    data = refresh(args.local, args.install, args.release, args.gate, force=True)
    print(json.dumps(scrub(data, this_pc_scrubber()), indent=1, default=str))
    return 0


if __name__ == '__main__':
    sys.exit(main())
