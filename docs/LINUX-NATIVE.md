# Silver's Multiplayer Mod — Native Linux ELF64 (`X4` + `libx4lan_gate_64.so`)

> [!NOTE]
> **Milestone 3 (experimental native Linux ELF64 build)** — `libx4lan_gate_64.so` (Rust `x4` + `engine` + `perf_engine` +
> `gate` + Linux C glue), `libx4mp_portable_math.so` `LD_PRELOAD` deterministic math wrapper, ELF64 `634655`
> addresses from the build table, and rootless installer/packager. For full playable Windows↔Linux cross-play today on the current
> X4 version from Steam (`634655`; older versions are no longer supported), use the **Linux (Steam Proton)** package (`X4-Online-<version>-linux-proton.tar.gz` / `.run`,
> see `docs/LINUX-PROTON.md`).

## Package Layout (`X4-Online-<version>-linux-native.{tar.gz,run}`)

```text
X4-Online-<version>-linux-native/
├── install-native.sh          # Rootless installer: checks ELF64 X4 + GNU Build ID + manifest
├── uninstall-native.sh        # Clean removal using installed.txt
├── x4-online-native           # Launcher wrapper: X4ONLINE_PLATFORM=linux-native + LD_PRELOAD
├── README-LINUX-NATIVE.txt    # This file
├── VERSION                    # Release version
└── kit/
    ├── release.json           # Release metadata ("platform": "linux-native")
    ├── kit-manifest.json      # SHA-256 of every kit file
    ├── native/
    │   ├── libx4lan_gate_64.so       # Native Linux ELF64 gate library
    │   ├── libx4mp_portable_math.so  # LD_PRELOAD transcendental + decimal + exact-reciprocal parity
    │   └── libx4mp_wire_crypto.so    # Optional relay wire crypto library
    └── repo/                  # Launcher, Lua UI, and tools
```

## Runtime Environment (`x4-online-native`)

`x4-online-native` launches native Linux `X4` with the deterministic parity environment required for
cross-OS Windows↔Linux lockstep:

```sh
X4ONLINE_PLATFORM=linux-native
LD_PRELOAD="<kit>/native/libx4mp_portable_math.so${LD_PRELOAD:+:$LD_PRELOAD}"
X4MP_PORTABLE_DECIMAL=1
X4MP_EXACT_RECIPROCAL=1
X4MP_SPLINE_MEAN=1
X4MP_CONTACT_BIAS=1
X4MP_SAMPLE_RECIP=1
SteamAppId=392160
SteamGameId=392160
```

## Supported Native Linux X4 Builds

- **X4 Foundations 9.00 (`611726`, Steam build `23660954`), no longer supported (since 0.29.3)**:
  - ELF64 x86-64 `ET_EXEC`, `60,459,280` bytes
  - GNU Build ID: `77cf7ac0ff32d88ffd3db7eb6ea2e025aecb711d`
- **X4 Foundations 9.00 hotfix (`634655`, Steam build `27093066`)**:
  - ELF64 x86-64 `ET_EXEC`, `60,459,280` bytes
  - GNU Build ID: `74509410c996918796e0c57d629a517553f09c3e` (mapped & verified; see `docs/native/linux_634655_audit.md`)

## Building `libx4lan_gate_64.so`

```sh
python tools/dev/build_native_gate_linux.py --zig PATH/TO/zig-0.15.2
python tools/dev/build_portable_math_preload.py --zig PATH/TO/zig-0.15.2
```

## Install & Uninstall

```sh
./install-native.sh [--data DIR] [--game-dir DIR]
x4-online-native env
x4-online-native check
x4-online-native uninstall [--purge]
```
