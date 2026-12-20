# Multi-Region P2P & CGNAT-Proof Mesh Architecture (US + EU)

Practical architecture, deployment guide, and integration blueprint for running **X4 Multiplayer** across **your US server + your friend's EU server** with automatic direct P2P hole-punching and zero-config, zero-disconnect fallback for players behind **CGNAT** (Starlink, 4G/5G mobile hotspots, DS-Lite, strict symmetric ISP routers).

> **Implementation & Verification:**
> - Standalone multi-region mesh daemon & path selector: `tools/dev/multi_region_mesh.py`
> - Loopback UDP simulation & unit test suite: `tests/test_multi_region_mesh.py`

---

## 1. Audit of the Existing P2P, NAT & Relay Stack

Before designing the US + EU mesh, we audited the existing networking stack across Rust (`src/native/rust/engine/core/net/`), Python (`tools/dev/` and `src/lockstep/master/`), and protocol specs (`docs/LOCKSTEP-NSLOT-WIRE.txt`, `docs/NETPLAY.md`, `docs/LATENCY-DESIGN.md`).

### What Already Works Today

| Subsystem | Files Audited | Current Capabilities |
|---|---|---|
| **Protocol 5 Extension 3 (`--adaptive-p2p` / `gate.adaptive_forward(2)`)** | `src/native/rust/engine/core/net/adaptive/paths_punch.rs`, `directs_read.rs`, `tools/dev/native_gate_p2p.py`, `tools/dev/native_gate_adaptive.py` | Opens a second unbound UDP socket per client (`NGP2PHELLO` -> `NGP2PADDR` with up to `CANDIDATES = 2`: observed public + LAN). Sends `NGP2PPING`/`NGP2PPONG` every `500 ms` (`QUIET_MS = 2000 ms`), delivers sealed proposals directly via `NGDIR`, reports telemetry via `NGP2PRTT`, and harvests unconfirmed direct copies before a stall drop (`NGP2PHAVE`/`NGP2PHAD`). Relay remains the sole deterministic referee (`NGGO` permits always verify every direct copy). |
| **NGNAT/1 Rendezvous & NAT Core (Protocol 4 peer links)** | `src/native/rust/engine/core/net/nat/{types.rs, candidates_resolve.rs, timers_resolve.rs, paths_find.rs}`, `src/native/rust/engine/core/net/peer/`, `tools/dev/native_gate_rendezvous.py` | Sans-IO NAT state machine using two UDP ports (`P` and `P+1` on one host) to classify `MAP_OPEN`, `MAP_EIM`, `MAP_EDM` and `FILTER_OPEN`, `FILTER_PORT`. Pads requests to `REQUEST_MIN = 256` bytes with HMAC-SHA256-128 (`Kr`), enforces zero amplification, checks `pair_unpunchable()`, and punches with per-pair 16-byte MAC keys. |
| **Monocypher 4.0.2 Wire Crypto (`--wire-crypto`)** | `src/native/rust/engine/core/net/wire_crypto/` | `X4H1` handshake (X25519 ephemeral DH + Ed25519 pinned relay signature + BLAKE2b-256 per-slot PSK), `X4C1` ChaCha20-Poly1305 AEAD datagrams with 65,536-counter subkey rotation, replay window of 1,024, and `wc_peer_seal`/`wc_peer_open` group keys for authenticated peer links. |
| **UPnP / NAT-PMP / PCP & Multi-Site Echo** | `src/lockstep/launcher/nat.py`, `src/lockstep/launcher/netifs.py`, `src/lockstep/master/sites.py`, `docs/NETPLAY.md` | Automatic host port mapping (PCP -> NAT-PMP -> UPnP IGD), virtual LAN support (ZeroTier, Tailscale, WireGuard, Hamachi, Radmin), `X4MPECHO`/`X4MPSEEN` UDP echo, and `--relay-site REGION=IPv4` ping selection (`sites.choose()`). |

### Exact Gaps for Dual-Server US + EU + CGNAT

1. **Single-IP `P / P+1` NAT detection misses IP-dependent CGNATs:**
   `NGNAT/1` (`tools/dev/native_gate_rendezvous.py`) tests ports `P` and `P+1` on the **same IPv4 address**. Many real-world ISP CGNATs (carrier NAT444, mobile 4G/5G, DS-Lite) reuse the same external port when only the destination port changes, and allocate a brand-new external port only when the **destination IP** changes. Probing **both** the US server IP and the EU server IP from the same local socket catches true Endpoint-Dependent Mapping (EDM) on every CGNAT.
2. **Protocol 5 P2P (`paths_punch.rs`) has no NAT classification and only knows 1 relay:**
   `paths_punch.rs` blindly probes `[seen, lan]` through a single lockstep relay. When two EU CGNAT players join a US-hosted session, direct punching fails and every `NGFWD` copy bounces across the Atlantic (`EU -> US -> EU`, ~220 ms) instead of hairpinning locally through the EU server (~15–25 ms).
3. **No remote regional relay daemon or inter-server `US <-> EU` bridge:**
   As `src/lockstep/master/sites.py` explicitly notes: *"Today the master starts relays on its own machine only... relays on other servers need a relay agent there: not built."* There is currently no persistent encrypted UDP bridge linking a US server and an EU server, and no automatic failover if one server goes down.
4. **Aggressive CGNAT UDP pinhole expiry (30–60 s):**
   Carrier NATs drop idle UDP mappings rapidly (often 30 s on cellular/Starlink). During long X4 save pauses or loading screens (`2.8–33 s`), an unrefreshed relay pinhole silently dies and rebinds to a new source port. A dedicated **`15 s` keepalive** is required to hold carrier CGNAT pinholes open continuously.
5. **Authentication gap between Wire Crypto (Protocols 3–4) and Protocol 5:**
   `wire_crypto` currently seals Protocols 3–4 only (`docs/LOCKSTEP-NSLOT-WIRE.txt`), while Protocol 5 (`--adaptive-p2p`) uses a shared plaintext session token. A public two-server relay mesh exposed on the internet **must** require per-packet cryptographic authentication (HMAC-SHA256 / ChaCha20-Poly1305) with silent drop on unauthenticated packets and strict `len(reply) <= len(request)` anti-amplification so neither server can ever be abused as an open UDP reflector.

---

## 2. Architecture: US Server + EU Server + CGNAT-Proof P2P

```mermaid
flowchart LR
    subgraph US_Region["North America (US)"]
        US_Cone["US Player A<br/>(Cone NAT)"]
        US_CGNAT["US Player B<br/>(Starlink / CGNAT)"]
        US_Srv["Your US Server<br/>multi_region_mesh.py --region us<br/>UDP 47300"]
    end

    subgraph EU_Region["Europe (EU)"]
        EU_Cone["EU Player C<br/>(Cone NAT)"]
        EU_CGNAT1["EU Player D<br/>(4G/ISP CGNAT)"]
        EU_CGNAT2["EU Player E<br/>(DS-Lite CGNAT)"]
        EU_Srv["Friend's EU Server<br/>multi_region_mesh.py --region eu<br/>UDP 47300"]
    end

    US_Cone <-->|"Tier 1: Direct P2P UDP<br/>(paths_punch / NGDIR)"| EU_Cone
    EU_CGNAT1 <-->|"Tier 2: EU Hairpin (~20 ms)<br/>0 packets to US!"| EU_Srv
    EU_CGNAT2 <-->|"Tier 2: EU Hairpin (~20 ms)<br/>0 packets to US!"| EU_Srv
    US_CGNAT <-->|"Tier 2 / Ingress (~15 ms)"| US_Srv
    US_Srv <===>|"Tier 3: Persistent Authenticated<br/>US <-> EU UDP Bridge (~85 ms)"| EU_Srv
```

### Core Design Principle: Lockstep Determinism Stays Untouched

Just like `paths_punch.rs` (Protocol 5 Extension 3), the multi-region mesh is a **fast delivery fabric** for peer proposals (`NGDIR` / `NGFWD` copies) and optional lockstep transport tunneling:
- Every tick's authoritative permit (`NGGO`) and desync verification still belongs to the session's lockstep barrier (`native_gate_relay.py`).
- A faster path (Tier 1 Direct P2P, Tier 2 Regional Hairpin, or Tier 3 US↔EU Bridge) only delivers the exact same sealed bytes earlier; losing a direct P2P link or switching relay regions **never desyncs or disconnects the game**.

---

## 3. Built-In Dual-Server NAT Classification (Free STUN!)

Having **two real public IPv4 servers** (your US server + your friend's EU server) gives us a **built-in dual-IP NAT detector** with zero third-party STUN dependencies.

### Probe Sequence (Single Local UDP Socket)

1. The client binds **one** local UDP socket `S` (`0.0.0.0:0`).
2. From socket `S`, the client sends an anti-amplification padded `PING` (≥ 96 bytes, HMAC-authenticated) to **US:47300** and **EU:47300**.
3. Each server replies ONLY to the packet's UDP source address with `PONG|<nonce>|<region>|<obs_ip>:<obs_port>|<ts_ms>` (verified `len(PONG) <= len(PING)`).
4. The client compares `obs_us` vs `obs_eu` and its own `local_addr` via `classify_nat()`:

| `obs_us` vs `obs_eu` | Matches Local Public Addr? | `NatKind` | Meaning |
|---|---|---|---|
| `obs_us == obs_eu` | Yes (non-private IPv4) | **`OPEN`** | Direct public IP or static 1:1 port forward. Every peer can reach this player directly. |
| `obs_us == obs_eu` | No (behind RFC 1918 / 100.64/10) | **`CONE`** | **Endpoint-Independent Mapping (EIM).** The router/NAT reuses the exact same external `(ip, port)` for all destinations → direct UDP hole-punching works! |
| `obs_us != obs_eu` | N/A | **`SYMMETRIC_CGNAT`** | **Endpoint-Dependent Mapping (EDM / CGNAT).** Different external port (or different CGNAT pool IP) for US vs EU → skip futile Symmetric↔Symmetric punching and route via Regional Relay / Bridge immediately! |
| Only 1 server replied | No | **`UNKNOWN`** | Degraded probe (one server unreachable) → fall back safely to the reachable regional relay while retrying. |

### Pair Hole-Punch Compatibility Matrix

| Peer A \ Peer B | `OPEN` | `CONE` (EIM) | `SYMMETRIC_CGNAT` (EDM) |
|---|---|---|---|
| **`OPEN`** | Tier 1 Direct P2P | Tier 1 Direct P2P | Tier 1 Direct P2P (CGNAT initiates to Open) |
| **`CONE` (EIM)** | Tier 1 Direct P2P | **Tier 1 Direct P2P** | **Asymmetric Punch** (succeeds if Cone filter is EIF/ADF; seamless Tier 2/3 fallback if port-restricted) |
| **`SYMMETRIC_CGNAT`** | Tier 1 Direct P2P | Asymmetric Punch / Relay | **Instant Tier 2/3 Relay** (`should_attempt_direct_punch() == False`; 0 wasted punch packets!) |

---

## 4. 3-Tier Per-Pair Routing & Zero-Disconnect Failover

`PairPathSelector` in `tools/dev/multi_region_mesh.py` scores every peer pair independently so a single CGNAT player never drags Cone↔Cone pairs onto a relay, and two EU CGNAT players never bounce across the Atlantic.

### The Three Tiers

1. **Tier 1 — Direct P2P UDP (`PathTier.DIRECT_P2P`):**
   - Selected whenever direct probes (`P2P_PING` / `NGP2PPING`) are fresh (`age <= 2.0 s`, matching `paths_punch.rs` `QUIET_MS = 2000`) **and** `direct_rtt_ms - direct_bonus_ms` (`5 ms` relay-offload preference) beats the best relay score.
   - Zero server bandwidth used for gameplay copies.
2. **Tier 2 — Regional Hairpin Relay (`PathTier.REGIONAL_RELAY`, `us` or `eu`):**
   - Score: `rtt(local, R) + rtt(remote, R)` for each healthy region `R` (`us` or `eu`).
   - **Example (2 EU CGNAT peers):** `15 ms + 18 ms = 33 ms` via EU server vs `110 ms + 115 ms = 225 ms` via US server. Both peers register on EU; the EU server hairpins `FWD -> DELIVER` locally and sends **0 packets to the US server**.
   - **Example (2 US CGNAT peers):** Hairpins locally on the US server (~25–35 ms), **0 packets to the EU server**.
3. **Tier 3 — Cross-Region Server-to-Server Bridge (`PathTier.CROSS_REGION_BRIDGE`, `us <-> eu`):**
   - Score: `rtt(local, R_local) + bridge_rtt(US, EU) + rtt(remote, R_remote)`.
   - **Example (US CGNAT ↔ EU CGNAT):**
     `US-client -> US-server ===(persistent authenticated UDP bridge)===> EU-server -> EU-client`
     - `15 ms (US access) + 85 ms (datacenter US<->EU bridge) + 15 ms (EU access) = 115 ms` RTT (one-way ~57.5 ms — fits comfortably in `k=2` at 30 Hz or `k=4` at 60 Hz!).
     - Both servers exchange `BRIDGE_SYNC` peer directories automatically on registration and every `5 s`, plus `BRIDGE_PING`/`BRIDGE_PONG` health & RTT probes.

### Anti-Flap Hysteresis & Immediate Failover

- **Healthy → Healthy switch:** A candidate must beat the active path by at least **`hysteresis_ms = 12.0 ms`** for **`switch_confirmations = 2`** consecutive evaluations before switching (prevents route flapping on jittery Wi-Fi/cellular links).
- **Active path dies → Immediate failover (0 wait):**
  - If Direct P2P goes quiet for `> 2.0 s` (`QUIET_MS`), the pair drops to Tier 2 Regional Relay on the very next packet — **zero disconnect**.
  - If the EU server goes offline (`> 15 s` timeout or unreachable), EU peers automatically re-register on the surviving US server and fall back to US hairpin relay — **zero disconnect** as long as either server is alive.

---

## 5. Firewall, Port-Forwarding & Server Setup Checklist

Each regional server needs **only ONE UDP port** open (default: **`UDP 47300`**). No TCP ports, no reverse proxy, and no root privileges are required for the mesh daemon.

### Step 1: Generate One Shared Secret (Run Once)

Generate a 256-bit random hex secret and share it privately with your friend in Europe (never commit it to git):

```bash
python3 -c "import secrets; print(secrets.token_hex(32))"
```

### Step 2: Port Forwarding & Firewall (Both US & EU Servers)

- [ ] **Port choice:** `UDP 47300` on US server (`<US_PUBLIC_IP>:47300`) and `UDP 47300` on EU server (`<EU_PUBLIC_IP>:47300`).
- [ ] **If hosted on a VPS (Hetzner, OVH, DigitalOcean, Vultr, AWS, etc.):** Open inbound `UDP 47300` in the cloud firewall / security group.
- [ ] **If hosted at home behind a router:** Forward external `UDP 47300` → internal LAN IP of the server `UDP 47300` (and confirm the home server's WAN IP is **not** itself behind CGNAT; if your home ISP uses CGNAT, rent a \$4/mo VPS for that region).
- [ ] **No outbound blocks:** Allow outbound UDP `47300` (for the `US <-> EU` bridge) and outbound ephemeral UDP replies.

#### Linux Firewall (`ufw` or `firewalld`)

```bash
# Ubuntu / Debian (ufw)
sudo ufw allow 47300/udp comment "X4 Multiplayer Multi-Region Mesh"

# Fedora / Rocky / RHEL (firewalld)
sudo firewall-cmd --permanent --add-port=47300/udp
sudo firewall-cmd --reload
```

#### Windows Firewall (Admin PowerShell)

```powershell
New-NetFirewallRule `
  -DisplayName "X4 Multiplayer Mesh Relay (UDP 47300)" `
  -Direction Inbound `
  -Protocol UDP `
  -LocalPort 47300 `
  -Action Allow
```

### Step 3: Run as a Persistent Service

#### Option A: Linux `systemd` Service

Create `/etc/x4mp-mesh.env` (`chmod 600` so only root/service user can read the secret):

```ini
# On your US server:
X4MESH_REGION=us
X4MESH_LISTEN=0.0.0.0:47300
X4MESH_PEER=<EU_PUBLIC_IP>:47300
X4MESH_SECRET=<64-hex-shared-secret>
```

*(On your friend's EU server, set `X4MESH_REGION=eu` and `X4MESH_PEER=<US_PUBLIC_IP>:47300` with the exact same `X4MESH_SECRET`.)*

Create `/etc/systemd/system/x4mp-mesh.service`:

```ini
[Unit]
Description=X4 Multiplayer Multi-Region P2P & CGNAT Relay Mesh
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=x4mp
Group=x4mp
EnvironmentFile=/etc/x4mp-mesh.env
WorkingDirectory=/opt/X4-Multiplayer-60hz
ExecStart=/usr/bin/python3 tools/dev/multi_region_mesh.py \
    --region ${X4MESH_REGION} \
    --listen ${X4MESH_LISTEN} \
    --peer-server ${X4MESH_PEER} \
    --secret ${X4MESH_SECRET}
Restart=always
RestartSec=3
NoNewPrivileges=true
ProtectSystem=strict
PrivateTmp=true

[Install]
WantedBy=multi-user.target
```

Enable and verify:

```bash
sudo systemctl daemon-reload
sudo systemctl enable --now x4mp-mesh
sudo journalctl -u x4mp-mesh -f
# Expected output:
# X4MESH READY region=us listen=0.0.0.0:47300 peer_server=<EU_IP>:47300 peer_region=eu ttl_s=60
# X4MESH STATUS region=us local_peers=0 remote_peers=0 bridge_rtt=84.2ms ...
```

#### Option B: Windows Background Service (PowerShell / NSSM or Task Scheduler)

Test interactively first:

```powershell
python tools\dev\multi_region_mesh.py `
  --region us `
  --listen 0.0.0.0:47300 `
  --peer-server <EU_PUBLIC_IP>:47300 `
  --secret <64-hex-shared-secret>
```

For unattended startup on Windows Server / Windows 11, install via [NSSM](https://nssm.cc/) or Task Scheduler (`At startup`, `Run whether user is logged on or not`, restart on failure every 1 minute).

### Step 4: Security & Anti-Abuse Checklist

| Threat | Defense Built Into `multi_region_mesh.py` |
|---|---|
| **Open UDP DDoS reflection / amplification** | Every unauthenticated, malformed, or wrong-secret packet is **silently dropped** (`0` bytes sent). `PING` requests must be padded to `>= 96` bytes, and `PONG` responses are strictly rejected if `len(pong) > len(ping)`. |
| **Peer spoofing / session hijacking** | `FWD` and `KEEPALIVE` packets are accepted **only** when the UDP source `(ip, port)` matches the currently registered `(session_id, src_peer)` address. |
| **Bridge injection** | `BRIDGE_*` messages use a domain-separated key (`K_bridge = HMAC(secret, "X4MESH|1|bridge") != K_client`) and enforce strict `src == peer_server` source matching. |
| **UDP flood / CPU exhaustion** | Per-IP (`400 pkt/s`, burst `800`) and global (`8000 pkt/s`) monotonic token buckets (`RateBucket`). |
| **End-to-end payload confidentiality** | `multi_region_mesh.py` treats payloads as opaque raw bytes (≤ 1400 B), so Monocypher `X4C1` ChaCha20-Poly1305 ciphertext and Ed25519-signed input records pass through transparently without the relay servers ever seeing plaintext inputs. For production multi-tenant deployment, mint per-session HMAC tokens from the master's Ed25519 session credential (`core/net/wire_crypto/`). |

### Step 5: CGNAT Keepalive Tuning (`15 s` Cadence)

| Carrier / Router Class | Typical Idle UDP Timeout | Mesh Keepalive (`15 s`) Margin |
|---|---|---|
| Consumer home router (Cone NAT) | 120–180 s | 8–12× safety margin |
| Starlink CGNAT (`100.64.0.0/10`) | 60 s | 4× safety margin |
| Mobile 4G/5G carrier NAT / DS-Lite | 30–45 s | 2–3× safety margin |
| Strict enterprise / university firewall | 20–30 s | Safe; lower to `--keepalive-s 10` if needed |

---

## 6. Integration Plan with `native_gate_relay.py` & `paths_punch.rs`

To wire this standalone mesh directly into live X4 multiplayer sessions while keeping 100% backwards compatibility with existing Protocol 5 clients:

### 1. Candidate & Region Exchange (`tools/dev/native_gate_p2p.py` + `native_gate_relay.py`)

- Add an optional CLI flag `--mesh-servers us=<US_IP>:47300,eu=<EU_IP>:47300 --mesh-secret <token>` to `tools/dev/native_gate_relay.py`.
- Keep the lockstep barrier (`AdaptiveBarrier`) completely unchanged as the single deterministic referee (`NGSTATE` / `NGGO` / digest checks).
- Extend `P2pBook` (`tools/dev/native_gate_p2p.py`) to track each slot's classified `NatKind` and home region (`us` or `eu`) reported in an optional trailing field of `NGP2PHELLO` (or sidecar launcher probe):
  - **Cone ↔ Cone pairs:** Hand out their real `(seen, lan)` candidates in `NGP2PADDR` exactly as today -> Tier 1 Direct P2P via `paths_punch.rs`.
  - **Same-region CGNAT pairs (e.g. 2 EU CGNAT players):** Hand out the **local EU `RegionRelayNode` virtual forward endpoint** as candidate 2 in `NGP2PADDR` -> `paths_punch.rs` probes it with `NGP2PPING`, sees `~20 ms` RTT (beating the `~220 ms` US lockstep relay!), and automatically routes `NGDIR` copies locally through EU with **zero changes to `directs_read.rs` verification logic**!
  - **Cross-region CGNAT pairs (US CGNAT ↔ EU CGNAT):** Hand out each peer's local regional mesh server endpoint; the `US <-> EU` bridge delivers `NGDIR` copies across the datacenter link while `NGP2PRTT` reports the bridge RTT to `AdaptiveBarrier.pair_paths()` so the adaptive input window `k` stays optimal.

### 2. Native Rust Gate (`src/native/rust/engine/core/net/adaptive/paths_punch.rs`)

Minimal, surgical additions when ready to upgrade the native DLL (leaving existing `NGP2P*` messages backwards-compatible):
1. **Dual-server probe on socket open:** When `paths_punch::socket()` opens the P2P UDP socket, send one `PING` to both configured regional endpoints (`US` and `EU`) to classify `NatKind` (`OPEN`, `CONE`, `SYMMETRIC_CGNAT`) before advertising candidates.
2. **Relay-assisted candidate slot (`CANDIDATES: usize = 3`):** Expand `[seen, lan]` to `[seen, lan, mesh_relay]` so `paths_punch::send_probes()` naturally measures direct P2P RTT **and** regional mesh RTT in parallel on the exact same `p2p_socket`, letting `directs_read.rs` pick whichever path answers fastest and automatically fail over within `QUIET_MS = 2000 ms`.
3. **15 s CGNAT keepalive timer:** Add `KEEPALIVE_MS: u64 = 15_000` in `paths_punch::poll()` so idle sockets during X4 save pauses or loading screens never lose their carrier CGNAT port mapping.

### 3. Master Multi-Site Integration (`src/lockstep/master/sites.py`)

`src/lockstep/master/sites.py` already parses `--relay-site us=<US_IP> --relay-site eu=<EU_IP>` and collects player `pings: {region: ms}`. Pointing each regional server's `multi_region_mesh.py` beside the master's echo port enables both:
- **Optimal lockstep barrier placement** (via `sites.choose()` for `NGSTATE`/`NGGO`), and
- **Per-pair regional hairpin & US↔EU bridging** (via `multi_region_mesh.py` for `NGDIR` / CGNAT traffic).

---

## 7. Quickstart & Verification

Run the standalone loopback UDP simulation test suite (zero external dependencies, Python 3.12+):

```bash
python -m unittest discover -s tests -p "test_multi_region_mesh.py" -v
```

What the test suite proves live over real loopback UDP sockets:
1. **Dual-server NAT classification:** `FakeNatBox` simulates Cone NAT (shared external port across US & EU → `NatKind.CONE`), Symmetric/CGNAT (distinct external port per server → `NatKind.SYMMETRIC_CGNAT`), and direct public hosts (`NatKind.OPEN`).
2. **Tier 1 Direct P2P + seamless failover:** Cone↔Cone peers select `PathTier.DIRECT_P2P` (0 relay forwards), then immediately fail over to `PathTier.REGIONAL_RELAY` when P2P goes quiet past `QUIET_MS` (plus hysteresis anti-flap check).
3. **Tier 2 EU CGNAT local hairpin:** Two EU CGNAT peers exchange payloads locally via the EU server with **0 data packets** touching the US server.
4. **Tier 3 US↔EU Bridge + server outage failover:** US CGNAT and EU CGNAT peers exchange binary + ASCII payloads bidirectionally across the live `US-server <-> EU-server` UDP bridge, and continue communicating via the surviving US server when the EU server shuts down.
5. **Security / anti-amplification:** Garbage, wrong-secret, tampered-MAC, undersized `PING`, spoofed `FWD`, and spoofed `BRIDGE_FWD` datagrams produce **0 reply bytes** and are counted cleanly in rejection metrics.
