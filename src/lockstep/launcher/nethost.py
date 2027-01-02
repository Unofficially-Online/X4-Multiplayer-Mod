"""HOST: the session to host, the game at the master server or on the LAN, the start, and the host's part during the
session (docs/NETPLAY.md "Starting a game", "Port mapping and reachability", "VLANs").

With a master server: the ports are mapped on the router (nat.map_ports, renewed by nat.keep_mapped) and the master's
probe says whether this PC is reachable (nat.reachable). Reachable: the game is registered with direct ports and, when
the master starts it in direct mode, the relay runs on this PC (bound to every interface; it allows the addresses the
players checked in from at this PC's lobby). Not reachable: the master runs the relay (relay mode). The game's code
goes on the clipboard; a public game is announced on the LAN with its code (landisco.Announcer).

Without a master (none configured, or it does not answer): the LAN lobby, with a long invite code (X4MP-...) for a
private game, and announced on the LAN for a public one. A joiner downloads the session from this PC's file service. Such
a game goes over to the master as soon as it answers, while nobody has joined (HostJob.host_home, homecode.py).
"""
from dataclasses import replace
import json
import os
import re
import secrets
import shutil
import threading
import time
from pathlib import Path

from . import (autosavechoice, failedjoin, homecode, hoststarts, hostswitches, joinchoice, joinwords, letin, loadingchoice, loadview, lobby,
               mods, netdropin, netfiles, netkit, netlan, netplay, netprep, nothere, perflog, resyncline, session, waitroom)

MAPPING_LEASE_S = 3600
VLAN_HOLD_S = 8                # the start waits at most this long for joiners' virtual-LAN check-ins (vlan_hold)
VLAN_OFFER_MAX = 4             # at most this many virtual-LAN addresses go to the master (netifs.VIRTUAL_OFFER_MAX)
START_ANSWER_WAIT_S = 60       # after START, the master's start reaches the lobby answer within this
LOOP_S = 0.2
PORT_WAIT_S = 20          # the lobby's port still taken (on Linux also by any call of another program): asked again this long, ...
RESYNC_PORT_WAIT_S = 60   # ... and behind a resync, where the ended round's job may still be closing its own lobby
PORT_EVERY_S = 0.5
UPLOAD_AGAIN_S = 60       # an upload that broke off is sent again for this long: the server holds a dead line for 30 s
SENT_BACK = 3             # so often a server puts somebody out of another one's place (nobody_allows)
MOVED_AGAIN_S = 10        # not again before: what the lobby server answers may be older (netplay.LOBBY_CROWDED_S: 2 to 4 s) than the move
STILL_S, UNREADY_S = 300, 600   # a server waits so long for a friend whose launcher says nothing new (as rejoin.START_HOLD_MAX_S: a slow
                          # PC may unpack for minutes without a new word), and for one at all (nobody_waits_for)
UPLOAD_PAUSE_S = 3        # (limits.socket_timeout_s) and answers 'busy' to the same file until then
UPLOAD_MOVED_S = 45       # longer than a dead line is waited for (masterclient.SEND_STALL_S, then the answer)
UPLOAD_BREAKS = 5
SERVER_SILENT_S = 35      # behind a resync the lobby server is asked for this long before the others are awaited on the LAN
COMING_S = 600           # third_waits: so long a friend on his way into the running game holds up the reload for the others
SENT_AGAIN_S = 10        # third_waits: a third player who is still there so long after he was sent out is told once more
SESSION_LOOP_S = 0.5     # during the session: late check-ins, the players for the in-session page
# X4 closing for a session's restart, said first (lobbyfix-1, 11 Dec: the owner read it as a crash)
RESTART_SAY_S = netplay.RESTART_NOTICE_S
RESTART_SAY_LINES = ('X4 needs a fresh start for this game: this is not a crash.', 'Cancel now keeps X4 as it is.')
STORY_CLOSE_LINE = 'Then X4 closes once and comes back with the saved game (a story game needs that): about a minute.'


def restart_line(kind):
    return ('X4 closes once and comes back with the saved game: about a minute.' if kind == 'CONTINUE'
            else 'X4 closes once and comes back with the game: about a minute.')


MAPPING_NAMES = {'upnp': 'upnp', 'upnp-igd': 'upnp', 'natpmp': 'natpmp', 'nat-pmp': 'natpmp', 'pcp': 'pcp'}
LOBBY_FIRST_ENV = 'X4MP_LOBBY_FIRST'   # '0': disable Option B lobby-first (pre-build before opening lobby)


def lobby_first_on(environ=None):
    """Whether Option B lobby-first (open lobby in <1 s, build session once on Start) is enabled (experimental default ON)."""
    return ((os.environ if environ is None else environ).get(LOBBY_FIRST_ENV) or '1').strip() != '0'


def master_lobby_first(master):
    """True when the master advertises lobby_first == 1, or when hosting on LAN (master is None)."""
    if master is None:
        return True
    health = getattr(master, 'last_health', None)
    if not isinstance(health, dict) and callable(getattr(master, 'health_seen', None)):
        try:
            health = master.health_seen()
        except Exception:   # noqa: BLE001
            health = None
    if not isinstance(health, dict) and callable(getattr(master, 'health', None)):
        try:
            health = master.health()
        except Exception:   # noqa: BLE001
            health = None
    return isinstance(health, dict) and health.get('lobby_first') == 1


def server_trouble(error):
    """Whether a master call failed for a reason that passes: no answer, one request too many from this address, an error of the
    server's or of a proxy's own."""
    status = int(getattr(error, 'status', 0) or 0)
    return netplay.no_answer(error) or status in (408, 429) or status >= 500


def game_summary_pending(name, public, base_start, players_max, opened=()):
    """Summary dict for a lobby-first game before the session files are built."""
    return {'name': netplay.clean_name(name), 'public': bool(public),
            'start': base_start if (base_start and netplay.START_ID.fullmatch(base_start)) else None,
            'players_max': int(players_max), 'open': list(opened or ())}


def not_loaded_here(backend):
    """The DLC packs that lie on this PC and that its X4 does not run with, by X4's own word (netplay.Backend.not_loaded_dlcs)."""
    ask = getattr(backend, 'not_loaded_dlcs', None)
    names = ask() if callable(ask) else ()
    return names if isinstance(names, tuple) else ()


def check_continue_dlcs(save_path, installed, log=None, lacks=()):
    """Verify this PC runs every official DLC required by a saved game before CONTINUE builds or launches it.
    Missing DLCs raise netplay.JobFailed; extra installed DLCs (e.g. Hyperion/Envoy enabled after an older 5-DLC save)
    are logged so the launcher leaves them out or advertises active DLCs consistently. lacks: the ones among the missing whose
    folder is here and that X4 does not run with (dlcs.not_loaded)."""
    if installed is None or not save_path:
        return
    from . import game as x4game
    used = x4game.save_dlcs(save_path)
    if used is None:
        return
    missing, extra, _ = x4game.dlc_mismatch(used, installed)
    if missing and set(missing) & x4game.NOT_IN_VIEWS:
        raise netplay.JobFailed(
            f'This saved game uses DLC this PC switches off: {x4game.dlc_names(missing)}.',
            f'Take them out of {x4game.DLC_OFF_ENV}, then continue again.',
        )
    if set(missing) & set(lacks):
        from . import dlcs
        raise netplay.JobFailed(*dlcs.lacks_lines(missing, 'this saved game', 'continue'))
    if missing:
        raise netplay.JobFailed(
            f'This saved game uses DLC this PC does not have: {x4game.dlc_names(missing)}.',
            'Install them in Steam, then continue again.',
        )
    if extra and callable(log):
        log(f'netplay: CONTINUE: saved game was made without {x4game.dlc_names(extra)} '
            f'(installed on this PC): X4 will leave them out so every player runs the same DLCs')


NEW_CODE_LOCK = threading.Lock()   # HostJob.new_code


class ServerGone(Exception):
    """The lobby server had answered and does not any more: behind a resync, where the game made ahead came to nothing, and at a
    first start that did not get its game there (host_there). note: Flow.master's, which knows why."""
    def __init__(self, note=netplay.MASTER_SILENT):
        super().__init__(str(note))
        self.note = note


class HostJob(netplay.Job):
    """One hosted game, from the session to the end of its session."""
    ASKS_IN = 'preparing'
    begun = False   # its session is on its way to the backend
    listed = False  # the lobby server has the game, whole (at_the_server)
    door = None     # homecode.Door while an open home lobby goes over to the server (go_over)
    home = None     # {token, mapping, invite, where, fault, note, clip, tries} of a lobby without the server (host_lan)

    def run(self):
        self.on_end(self.tell_not_continued)   # the first of them: it runs after what gives this round's own game up
        legacy = self.request.kind == 'HOST' and self.request.players == 0
        lobby_only_check(self.request, self.config)
        self.join_way = joinchoice.of_game(getattr(self.config, 'rejoin', None))   # how friends come in while it runs
        self.request = self.in_this_way(self.request)
        hostswitches.release()   # a game joined before had its host's
        loadingchoice.put_in(self.flow.log)   # the page's Dynamic Sector Loading: before the list for the joiners is made
        if not self.resync_round():
            cancel_pre_upload(self.flow.log)
        elif (ahead := _PRE_UPLOAD[0]) is not None:   # this round's only: the next resync may have started its own when this job ends
            # cancelled or failed before it took the game made ahead: no player waits in a game without a host
            self.on_end(lambda: cancel_pre_upload(self.flow.log, only=ahead))
        if callable(getattr(self.flow, 'log_identity', None)):
            self.flow.log_identity(slot=self.own_slot(), role='host')
        self.saved = None   # CONTINUE: the save the game goes on from (savedgames.entry)
        # This PC's slot: 1, or in a continued game the player it was in that game (hostslot, 7 Dec: whoever continues a
        # save plays its own player, where it was; savedgames.own_slot). Slot 1 is then a joiner's like any other.
        self.host_slot = 1
        # Drop-in slots (11 Dec): with the master this PC's own relay in direct mode when the master reaches it (the default
        # since 27 Dec: netplay.dropin_direct), else the master's (it keeps the join files); without it this PC's own on the LAN or by
        # invite code (serve_drop_ins: the join files through this PC's lobby port). No refusal any more.
        began = time.time()
        self.legacy = legacy
        self.initial_cards = self.host_own_cards(legacy)   # the players' own custom starts: the host's own, if any
        own = self.flow.backend.kit_session() if (self.request.kind == 'HOST' and not legacy) else None
        master_pre = None
        note_pre = ''
        master_asked = False
        if lobby_first_on() and self.request.kind == 'HOST' and not legacy and own is None:
            asked = time.monotonic()
            master_pre, note_pre = self.flow.master(self.ask_master)
            master_asked = True
            if master_pre is not None:
                dt = time.monotonic() - asked
                self.net_row('master health', dt, 'redone')
                perflog.record('host', 'master_health', dt * 1000.0, ok=True)
            if master_lobby_first(master_pre):
                self.run_lobby_first(began, master_pre, note_pre)
                return
        files = self.session_files(legacy)
        self.flow.log(f'host: session ready {ms_since(began)} ms ({self.request.kind})')
        self.prepared = self.fingerprint(files)   # what every joiner compares its prepared game with (prepfinger)
        resync_row(self.flow.log, 'fingerprint')
        self.pack_job = self.early_pack(files)   # the save packed for the master while X4 starts and the game registers
        players = files.players
        opened = drop_in(files)
        start_players = players - len(opened)
        name = (self.request.name or (self.saved and self.saved['game_name'])
                or (f'{start_players}+{len(opened)}-player game' if opened else f'{players}-player game'))
        self.flow.session_info['game_name'] = name   # the saves of this game carry it (savedgames.py lists them by it)
        if self.request.name or (self.saved and self.saved['game_name']):   # typed by a player: never in a report
            from . import report
            report.note_game_name(name)
        public = self.request.public and not legacy
        self.wanted()   # cancelled while the session was made: X4 stays as it is (the session stays kept for reuse)
        self.say_restart(files)
        self.show('preparing', 'Starting X4 with the session...')
        taken = time.time()
        self.x4_job = self.x4_beside(files, legacy, opened)
        if self.x4_job is None:
            self.flow.backend.install_session(files, self.session_progress, check=self.wanted)
            self.prepared = self.fingerprint(files)
        self.flow.log(f'host: X4 has the session {ms_since(taken)} ms')
        self.check()
        lobby_host = self.open_lobby(files, public)
        names, new = self.slot_view(files.players)   # whose player each slot was (9 Dec): the LAN joiners' pages too
        lobby_host.host_name = netplay.clean_name(self.flow.chat_name())
        lobby_host.slot_info = netplay.slot_info(names, new, files.players, self.new_slot_rows(files),
                                                 drop_in(files) if names or new else ())
        master = master_pre if master_asked else None
        note = note_pre if master_asked else ''
        if not master_asked and (not legacy or opened):
            asked = time.monotonic()
            master, note = self.flow.master(self.ask_master)
            if master is not None:
                dt = time.monotonic() - asked
                self.net_row('master health', dt, 'redone')
                perflog.record('host', 'master_health', dt * 1000.0, ok=True)
        self.check()
        listed = time.time()
        if master is not None:
            try:
                start, game = self.host_there(master, files, lobby_host, name, public)
                files = game.get('files') or files   # made again at the Start with the players' own custom starts (card_round)
            except ServerGone as gone:
                master, note = None, gone.note
        if master is None:
            self.x4_ready()
            start, game = self.host_home(files, lobby_host, name, public, note)
            files = game.get('files') or files
        self.flow.log(f'host: listed, joined and started {ms_since(listed)} ms (press to here {ms_since(began)} ms)')
        if (opened or rejoin_of(files)) and start.relay is not None:   # this PC's own relay takes the late players
            self.serve_drop_ins(start, lobby_host, files)
        self.flow.session_info['rejoin'] = self.rejoin_info(start, game)   # a restart after a desync (rejoin.py)
        self.begun = True
        self.flow.begin_session(start)
        self.in_session(start, game, lobby_host)

    def safe_way(self):
        """Friends come into this game by a common reload (joinchoice.SAFE): none of its places is open while it runs."""
        return getattr(self, 'join_way', joinchoice.SAFE) == joinchoice.SAFE

    def second_only(self, game):
        """The host chose the fast way: one friend comes in by it, those after him by the waiting room (third_waits)."""
        return joinchoice.second_only(getattr(self, 'join_way', joinchoice.SAFE)) and not game.get('joinable')

    def in_this_way(self, request):
        """The request without open places in the safe way; how many it named, for begins_without."""
        if self.safe_way():
            self.come_later = max(getattr(self, 'come_later', 0), joinchoice.places_open(request))
        return joinchoice.request_for(request, getattr(self, 'join_way', joinchoice.SAFE))

    def server_round(self):
        """A later round of x4ls server (serverkeep.py) in the fast way: it parks nobody, a place whose player does not come
        back is open."""
        from . import rejoin
        return rejoin.server_opens(getattr(getattr(self, 'config', None), 'rejoin', None))

    def begins_without(self, game, ready, joined):
        """A host with nobody at the page (x4ls host --drop-in N), in the safe way: the game begins once all but the players
        who are to come later are here."""
        later = getattr(self, 'come_later', 0)
        return bool(later and getattr(self.config, 'auto_start', False) and not self.resync_round()
                    and ready == joined and ready >= game['players_max'] - later - 1)

    def opens_places(self):
        """The places nobody sits in at the Start stay open while the game runs (the fast way to join)."""
        return not self.safe_way() and netplay.auto_open_on(self.config)

    def build_manifest(self, total, opened, start, story):
        """Lightweight lobby-first manifest validated by joiners in < 1 s before any capture or download."""
        from . import customstarts, dlcs as new_game, game as x4game
        dlcs = None
        try:
            dlcs = self.flow.backend.installed_dlcs()
        except Exception:   # noqa: BLE001
            dlcs = None
        rules = customstarts.host_rules() if customstarts.switch_on() else {'cards': False}
        manifest = {
            'release': self.config.release,
            'base_start': start,
            'mode': self.request.mode or self.config.mode or netkit.HOST_SESSION_MODE,
            'story': story,
            'players_max': int(total),
            'open_slots': list(opened),
            'mods': mods.active_record(),
            'card_rules': rules,
        }
        if dlcs is not None:   # the game to be made: without the packs this host turned off
            manifest['dlcs'] = new_game.of_new_game(dlcs)
        build = x4game.local_build()
        if build:
            manifest['x4'] = build
        starts = getattr(self.flow, 'host_starts', None)   # what a friend may pick here (pick_allowed): his page offers no other
        return hoststarts.with_starts(manifest, starts.wait(0) if starts is not None else None, start)

    def run_lobby_first(self, began, master, note):
        """Option B lobby-first host lifecycle: open lobby & get join code in < 1 s with ZERO pre-lobby capture;
        build, install, and upload the session ONCE when the host clicks Start (using Option B+ template when safe)."""
        self.after_cancelled()
        if callable(getattr(self.flow, 'activate_host_mods', None)):
            self.flow.activate_host_mods()
        total = self.request.players + self.request.open
        opened = netplay.drop_in_slots(self.request.players, self.request.open)
        start_players = total - len(opened)
        name = (self.request.name
                or (f'{start_players}+{len(opened)}-player game' if opened else f'{total}-player game'))
        if opened and self.opens_places() and self.own_slot() == 1 and not self.join_game(False):
            # Who loads with everybody is known at Start only (26 Dec: '1 player + 1 drop-in slot', the friend in the lobby
            # in time sat on the drop-in slot, counted as a late joiner and was refused by a server that takes none). The
            # lobby has ordinary places; at Start the empty ones become the drop-in slots (build_pending_session).
            self.later_places, opened = len(opened), ()
            self.flow.log(f'netplay: {self.later_places} drop-in slot(s): who is in the lobby at Start loads with everybody, '
                          'the places still empty then stay open')
        self.flow.session_info['game_name'] = name
        if self.request.name:
            from . import report
            report.note_game_name(name)
        public = self.request.public
        start, story = self.flow.host_start(self.request.start, getattr(self.request, 'others', ''),
                                            getattr(self.request, 'slots', ''))
        self.flow.log(f'netplay: HOST (lobby-first): the start {start}'
                      + {True: ' (every player has its own story)', False: '', None: ' (no table of starts on this PC)'}[story])
        self.base_start = start
        self.base_story = story
        self.host_slots = netkit.slot_starts()
        self.cards_here = True
        manifest = self.build_manifest(total, opened, start, story)
        self.manifest = manifest
        self.prepared = None
        self.pack_job = None
        self.x4_job = None
        self.wanted()
        joinable = self.join_game(False)
        lobby_host = self.open_lobby(None, public, players=total, opened=opened, joinable=joinable)
        lobby_host.session_pending = True
        lobby_host.manifest = manifest
        lobby_host.host_name = netplay.clean_name(self.flow.chat_name())
        lobby_host.slot_info = netplay.slot_info({}, (), total, {}, ())
        self.check()
        self.flow.log(f'host: lobby-first opened {ms_since(began)} ms (0 s pre-capture)')
        listed = time.time()
        shape = {'players': total, 'opened': opened, 'manifest': manifest}
        if master is not None:
            try:
                start_obj, game = self.host_there(master, None, lobby_host, name, public, **shape)
            except ServerGone as gone:
                master, note = None, gone.note
        if master is None:
            start_obj, game = self.host_home(None, lobby_host, name, public, note, **shape)
        files = game.get('files')
        effective_open = drop_in(files) if files is not None else tuple(game.get('open') or opened)
        self.flow.log(f'host: listed, joined and started {ms_since(listed)} ms (press to here {ms_since(began)} ms)')
        if files is not None and (effective_open or rejoin_of(files)) and start_obj.relay is not None:
            self.serve_drop_ins(start_obj, lobby_host, files)
        self.flow.session_info['rejoin'] = self.rejoin_info(start_obj, game)
        self.begun = True
        self.flow.begin_session(start_obj)
        self.in_session(start_obj, game, lobby_host)

    def build_or_reuse_session(self, total, opened):
        """Build or reuse the session ONCE on Start:
        1. Exact cache hit (netkit.cached_session) -> 0 s capture
        2. Option B+ base-start template + X4LAN_LateHulls (netkit.try_template_session) -> ~3 s, 0 s capture
        3. Single make_session / backend.host_session -> 1x capture only."""
        mode = self.request.mode or self.config.mode or netkit.HOST_SESSION_MODE
        start = getattr(self, 'base_start', '') or netkit.HOST_SESSION_START
        story = getattr(self, 'base_story', None)
        install = None
        finder = getattr(self.flow.backend, 'x4_install', None)
        if callable(finder):
            try:
                install = finder()
            except Exception:   # noqa: BLE001
                install = None
        files = None
        if netkit.base_template_on():
            cached = netkit.cached_session(self.config.kit, total, mode=mode, base_start=start, open_slots=opened,
                                           story=story, install=install, log=self.flow.log)
            if cached is not None:
                files = cached
            else:
                files = netkit.try_template_session(
                    self.config.kit, total, mode=mode, base_start=start, open_slots=opened, story=story,
                    install=install, game=install, seta=getattr(self.request, 'seta', ''),
                    relations=getattr(self.request, 'relations', ''), p2p=getattr(self.request, 'p2p', ''),
                    save_every=self.autosave_minutes(), rejoin=self.join_game(False), progress=self.session_progress, log=self.flow.log,
                    cancelled=self.cancelled,
                )
        if files is None:
            return self.session_files(False)
        return self.apply_session_rules(files, False)

    def autosave_minutes(self):
        """Every how many minutes this game saves itself (autosavechoice.py): the host's word, else a saved game's own."""
        saved = getattr(self, 'saved', None) if self.request.kind == 'CONTINUE' else None
        return autosavechoice.wanted(getattr(self.request, 'autosave', ''), saved)

    def with_autosave(self, files, legacy):
        if legacy:   # the kit's own session is played as it was made
            return files
        minutes = self.autosave_minutes()
        if self.request.kind == 'HOST' and getattr(self.request, 'autosave', ''):
            self.flow.keep_autosave(minutes)
        return netkit.session_with_autosave(self.config.kit, files, minutes, self.flow.log)

    def apply_session_rules(self, files, legacy):
        """Apply host rules (no time limit, autosave, SETA, p2p, company relations, rejoin slots) to built SessionFiles."""
        files = netkit.session_unlimited(self.config.kit, files, self.flow.log)
        files = self.with_autosave(files, legacy)
        if getattr(self.request, 'seta', '') and self.request.kind == 'HOST':
            files = netkit.session_with_seta(self.config.kit, files, self.request.seta, self.flow.log)
        if self.request.kind == 'HOST' and not legacy:
            files = netkit.session_with_p2p(self.config.kit, files, getattr(self.request, 'p2p', '') or netkit.P2P_DEFAULT,
                                            self.flow.log)
        if self.request.kind == 'HOST' and not legacy:
            files = netkit.session_with_relations(self.config.kit, files, getattr(self.request, 'relations', '') or 'friendly',
                                                  self.flow.log)
        return self.join_game_session(files, legacy)

    def collect_lobby_picks(self, game, rows):
        """Extract final (taken_cards, picked_starts, want_map) from lobby rows, honoring rules and prior failures."""
        from . import customstarts
        rules = customstarts.host_rules()
        taken, refused = customstarts.lobby_cards(rows, self.own_slot(), rules) if customstarts.switch_on() else ({}, [])
        picks, refused_picks = customstarts.lobby_picks(rows, self.own_slot(), self.pick_allowed())
        refused += refused_picks
        base = getattr(self, 'base_start', '')
        picks = {k: sid for k, sid in picks.items() if k not in taken and sid != base}
        failed = game.setdefault('cards_failed', set())
        for k in [k for k, card in taken.items() if (k, card['sha256']) in failed]:
            taken.pop(k)
        picks = {k: sid for k, sid in picks.items() if (k, customstarts.PICK_PREFIX + sid) not in failed}
        notes = refused + [n for n in game.get('card_fail_notes', []) if n not in refused]
        if notes != game.get('card_notes', []):
            game['card_notes'] = notes
            for note in notes:
                self.flow.log('netplay: ' + note + ': that player plays the host\'s start')
        if rules.get('cards') and self.own_slot() == 1:
            own = self.own_start(failed)
            if own is not None:
                taken[1] = own
        want = {k: self.start_key(k, card) for k, card in taken.items()}
        want.update({k: customstarts.PICK_PREFIX + sid for k, sid in picks.items()})
        return taken, picks, want

    def build_pending_session(self, game, lobby_host, answer):
        """Option B (master): build session ONCE on Host Start, install in host X4, upload 3 files ONCE, and wait
        for joiners to fetch & re-ready (auto-starting without a second Start click). Returns True while waiting."""
        rows = (answer or {}).get('players')
        if (self.opens_places() and not game.get('continued') and self.own_slot() == 1
                and not game.get('joinable')):
            present = {int(row['slot']) for row in (rows or ()) if isinstance(row, dict) and row.get('slot')} | {self.own_slot()}
            promoted = netplay.dormant_open_slots(game['players_max'], present, game['open'], self.own_slot())
            if game.get('line_changes') and len(present) > 1:
                promoted = tuple(game['open'])
            if promoted != tuple(game['open']):
                game['open'] = promoted
                game['auto_open_promoted'] = promoted
                lobby_host.open_slots = frozenset(promoted)
                self.flow.log(f'netplay: seamless hot-join: reserving unfilled slot(s) {", ".join(map(str, promoted))} '
                              'as dormant open slots (zero ships/CPU until a player joins)')
        taken, picks, want = self.collect_lobby_picks(game, rows)
        names = ', '.join(f"player {k}: '{taken[k]['name']}'" if k in taken else f'player {k}: {self.pick_label(picks[k])}'
                          for k in sorted(set(taken) | set(picks)))
        game['made_alone'] = self.safe_way() and not [row for row in rows or () if not row.get('host')]
        self.flow.log('netplay: lobby-first Start: building session once'
                      + (f' ({names})' if names else ''))
        self.show('preparing', 'Building the game session' + (f' ({names})' if names else '') + '...',
                  'The other players fetch it once it is ready; the game starts automatically once everyone is ready.',
                  progress={'what': 'session', 'done': 0.0})
        master = game['master']
        failed = game.setdefault('cards_failed', set())
        try:
            self.set_cards(taken)
            netkit.set_slot_starts({**getattr(self, 'host_slots', {}), **picks})
            self._active_picks = dict(picks)
            self._pending_open = tuple(game['open'])
            files = self.build_or_reuse_session(game['players_max'], game['open'])
        except (netkit.KitError, OSError, netplay.JobFailed) as error:
            if not want:
                raise
            why = ' '.join(getattr(error, 'lines', ()) or [str(error)])[:400]
            made = dict(want)
            blamed = {int(k) for k in re.findall(r'(?:player|slot) (\d)', why) if int(k) in made}
            for k in blamed or made:
                failed.add((k, made[k]))
            netkit.set_player_cards({}, None)
            netkit.set_slot_starts(getattr(self, 'host_slots', {}))
            game['card_fail_notes'] = game.get('card_fail_notes', []) + [f'the custom starts could not be made: {why}']
            self.flow.log(f'netplay: lobby-first build with custom starts failed: {why}')
            return True
        finally:
            self._active_picks = None
            self._pending_open = None
        self.say_restart(files)
        self.flow.backend.install_session(files, self.session_progress, check=self.wanted)
        self.check()
        self.prepared = self.fingerprint(files)
        lobby_host.prepared = self.prepared
        lobby_host.session_pending = False
        self.pack_job = self.early_pack(files)
        began = time.monotonic()
        self.upload(master, game, files)
        self.net_row('upload', time.monotonic() - began, 'redone')
        try:
            game['remade_stamp'] = int(master.lobby(game['game_id'], game['host_ticket'], since=0, wait=0).get('stamp') or 0)
        except netplay.master_error_types(self.net) as error:
            self.flow.log(f'netplay: the lobby after uploading the pending session was not read: {netplay.error_why(error)}')
        game['session_pending'] = False
        game['made_at_start'], game['gone_since'], game['gone_note'] = True, None, ()   # gone_behind_start
        game['files'] = files
        game['cards_made'] = want
        game['summary'] = game_summary(game.get('name') or '', game['public'], files)
        return True

    def build_pending_lan_session(self, game, lobby_host, token):
        """Option B (LAN): build session ONCE on Host Start, install in host X4, offer files, and broadcast
        files_ready to connected joiners so they fetch, install, and re-ready before the host sends start."""
        rows = lobby_host.rows(with_cards=True)
        if (self.opens_places() and not game.get('continued') and self.own_slot() == 1
                and not game.get('joinable')):
            present = {int(row['slot']) for row in (rows or ()) if isinstance(row, dict) and row.get('slot')} | {self.own_slot()}
            promoted = netplay.dormant_open_slots(game['players_max'], present, game['open'], self.own_slot())
            if promoted != tuple(game['open']):
                game['open'] = promoted
                game['auto_open_promoted'] = promoted
                lobby_host.open_slots = frozenset(promoted)
                self.flow.log(f'netplay: seamless hot-join (LAN): reserving unfilled slot(s) {", ".join(map(str, promoted))} '
                              'as dormant open slots (zero ships/CPU until a player joins)')
        taken, picks, want = self.collect_lobby_picks(game, rows)
        names = ', '.join(f"player {k}: '{taken[k]['name']}'" if k in taken else f'player {k}: {self.pick_label(picks[k])}'
                          for k in sorted(set(taken) | set(picks)))
        self.flow.log('netplay: lobby-first LAN Start: building session once'
                      + (f' ({names})' if names else ''))
        self.show('preparing', 'Building the game session' + (f' ({names})' if names else '') + '...',
                  'The other players fetch it once it is ready; the game starts automatically once everyone is ready.',
                  progress={'what': 'session', 'done': 0.0})
        self.set_cards(taken)
        netkit.set_slot_starts({**getattr(self, 'host_slots', {}), **picks})
        self._active_picks = dict(picks)
        self._pending_open = tuple(game['open'])
        try:
            files = self.build_or_reuse_session(game['players_max'], game['open'])
        finally:
            self._active_picks = None
            self._pending_open = None
        self.say_restart(files)
        self.flow.backend.install_session(files, self.session_progress, check=self.wanted)
        self.check()
        self.prepared = self.fingerprint(files)
        self.offer_files(files, lobby_host, token)
        lobby_host.publish_files(prepared=self.prepared)
        game['session_pending'] = False
        game['files'] = files
        game['cards_made'] = want
        game['summary'] = dict(game_summary(game.get('name') or '', game['public'], files), address=game['address'])
        return files

    def session_files(self, legacy):
        """The session this game hosts (prepare) with the host's rules applied: no time limit, its SETA rule, its
        companies' relations, a join game's rejoin slots."""
        files = netkit.session_unlimited(self.config.kit, self.prepare(legacy), self.flow.log)
        files = self.with_autosave(files, legacy)
        if getattr(self.request, 'seta', '') and self.request.kind == 'HOST':   # the host's SETA rule: the overlay's config
            files = netkit.session_with_seta(self.config.kit, files, self.request.seta, self.flow.log)
        if self.request.kind == 'HOST' and not legacy:   # direct connections between players, the host's choice (none: the
            # default): the recipe's settings every joiner builds from (netkit.session_with_p2p); a kept session follows it
            files = netkit.session_with_p2p(self.config.kit, files, getattr(self.request, 'p2p', '') or netkit.P2P_DEFAULT,
                                            self.flow.log)
        if self.request.kind == 'HOST' and not legacy:   # own companies: their relations, the host's choice (friendly by
            # default, split companies D1); a continued game keeps its own; coop sessions are left as they are
            files = netkit.session_with_relations(self.config.kit, files, getattr(self.request, 'relations', '') or 'friendly',
                                                  self.flow.log)
        return self.join_game_session(files, legacy)

    def host_own_cards(self, legacy):
        """The first session's cards: the host's own custom start as player 1 (customstarts.my_card, the host's rules on,
        a new game hosted as player 1), else none (the lobby's rows bring the joiners' at the Start: card_round).
        Returns {slot: sha256} of what the session is made with."""
        from . import customstarts
        own = None
        if (not legacy and self.request.kind == 'HOST' and self.own_slot() == 1 and customstarts.switch_on()
                and customstarts.host_rules().get('cards')):
            own = self.own_start()
        try:
            self.set_cards({1: own} if own else {})
        except (netkit.KitError, customstarts.CardError, OSError) as error:
            self.flow.log(f'netplay: the host\'s own custom start is not used: {error}')
            netkit.set_player_cards({}, None)
            own = None
        if own:
            self.flow.log(f"netplay: the host plays its own custom start '{own['name']}' as player 1")
        return {1: self.start_key(1, own)} if own else {}

    def own_start(self, failed=()):
        """The card of the host's own custom start as player 1, or None (none chosen, not usable, or its key in failed: a
        session with it could not be made). Its whole editor save is kept for set_cards: X4's new game is of that file."""
        from . import customstarts
        self.own_file = None
        try:
            own, whole = customstarts.host_start()
        except (customstarts.CardError, OSError, ValueError) as error:
            self.flow.log(f'netplay: the host\'s own custom start is not used: {error}')
            return None
        if own is None or customstarts.is_pick(own):   # a game start pick (start:<id>) is for joiners; slot 1 uses the Host form's Start
            return None
        if (1, customstarts.start_key(own, whole)) in failed:
            return None
        self.own_file = whole
        return own

    def start_key(self, slot, card):
        """What this player's start is told apart by (customstarts.start_key); the host's own with its whole editor save."""
        from . import customstarts
        return customstarts.start_key(card, getattr(self, 'own_file', None) if slot == 1 and self.own_slot() == 1 else None)

    def set_cards(self, taken):
        """The players' own starts ({slot: card}) for the sessions made from now on, the host's own as its whole editor
        save (own_start), which stays on this PC: the others get the session's save, as in every game."""
        netkit.set_player_cards(taken, self.flow.backend.work_folder() / 'cards',
                                whole=getattr(self, 'own_file', None) if self.own_slot() == 1 else None)

    def pick_allowed(self):
        """{id: label} of the starts the host's game gives the other players (hoststarts.others_rows of this game's start),
        None without a table of starts on this PC."""
        starts = getattr(self.flow, 'host_starts', None)
        rows = starts.wait(0) if starts is not None else None
        row = hoststarts.find(rows, getattr(self, 'base_start', '')) if rows else None
        if row is None:
            return None
        return {r['id']: r.get('label') or hoststarts.short(r['id']) for r in hoststarts.others_rows(rows, row)}

    def pick_label(self, sid):
        return f"the start {(self.pick_allowed() or {}).get(sid) or sid}"

    def continue_saved_cards(self):
        """(saved_cards {slot: its record}, saved_slot_starts) read from self.saved's sidecar so Continue skips re-applying a custom
        start that a returning player ALREADY started with in that savegame (preserving their saved progress)."""
        saved = getattr(self, 'saved', None)
        if not isinstance(saved, dict) or not saved.get('save'):
            return {}, {}
        from . import milestone
        try:
            sidecar = milestone.read_sidecar(saved['save'])
        except (SystemExit, OSError, ValueError):
            return {}, {}
        sess = sidecar.get('session') if isinstance(sidecar.get('session'), dict) else {}
        cards = {int(k): entry for k, entry in (sess.get('cards') or {}).items()
                 if str(k).isdigit() and isinstance(entry, dict) and isinstance(entry.get('sha256'), str)}
        slot_starts = {}
        if isinstance(sess.get('base_start'), str):
            slot_starts[1] = sess['base_start']
        for k, entry in (sess.get('slots') or {}).items():
            if str(k).isdigit() and isinstance(entry, dict) and isinstance(entry.get('gamestart'), str):
                slot_starts[int(k)] = entry['gamestart']
        return cards, slot_starts

    def collect_continue_picks(self, game, rows):
        """Extract (taken_cards, picked_starts, want_map) for a continued game's lobby rows.
        Skips automatic resyncs, the host's own slot, and any returning player whose selected card already matches
        the save's recorded card (customstarts.started_with; so continuing a save normally never wipes their saved ship)."""
        from . import customstarts
        if not getattr(self, 'saved', None) or self.resync_round():
            return {}, {}, {}
        rules = customstarts.host_rules()
        taken, refused = customstarts.lobby_cards(rows, self.own_slot(), rules) if customstarts.switch_on() else ({}, [])
        picks, refused_picks = customstarts.lobby_picks(rows, self.own_slot(), self.pick_allowed())
        refused += refused_picks
        saved_cards, saved_slot_starts = self.continue_saved_cards()
        new_slots = set(getattr(self, 'continue_new_slots', ()) or ())
        base = getattr(self, 'base_start', '')
        taken = {k: card for k, card in taken.items() if not customstarts.started_with(saved_cards.get(k), card)}
        picks = {k: sid for k, sid in picks.items()
                 if k not in taken and (k in new_slots or (sid != saved_slot_starts.get(k) and sid != base))}
        failed = game.setdefault('cards_failed', set())
        for k in [k for k, card in taken.items() if (k, card['sha256']) in failed]:
            taken.pop(k)
        picks = {k: sid for k, sid in picks.items() if (k, customstarts.PICK_PREFIX + sid) not in failed}
        notes = refused + [n for n in game.get('card_fail_notes', []) if n not in refused]
        if notes != game.get('card_notes', []):
            game['card_notes'] = notes
            for note in notes:
                self.flow.log('netplay: ' + note + ': that player keeps their default/saved start')
        want = {k: card['sha256'] for k, card in taken.items()}
        want.update({k: customstarts.PICK_PREFIX + sid for k, sid in picks.items()})
        return taken, picks, want

    def remake_continued_session(self, taken, picks):
        """Rebuild the continued session with joining players' chosen custom starts (`taken`) and stock picks (`picks`)."""
        from . import customstarts
        new_slots = set(getattr(self, 'continue_new_slots', ()) or ())
        base_starts = getattr(self, 'continue_starts', {}) or {}
        new_merged = {k: picks.get(k) or base_starts.get(k) for k in sorted(new_slots) if k not in taken}
        new_clean = {k: v for k, v in new_merged.items() if v}
        existing_picks = {k: sid for k, sid in picks.items() if k not in new_slots}
        opened = tuple(getattr(self, 'continue_open', ()) or ())
        players = getattr(self, 'continue_players', int(self.saved['players']))
        kw = {}
        if new_slots or players != int(self.saved['players']):
            kw['players'] = players
            kw['new_start'] = new_clean or None
        if opened:
            kw['open_slots'] = opened
        if taken:
            kw['slot_cards'] = taken
            kw['card_rules'] = customstarts.host_rules()
        if existing_picks:
            kw['slot_starts'] = existing_picks
        return self.flow.backend.continue_session(self.saved, self.session_progress, self.cancelled, **kw)

    def read_remade_stamp(self, master, game):
        """The lobby's stamp behind a session made again: rows from before it still say ready for the old one (card_round)."""
        try:
            game['remade_stamp'] = int(master.lobby(game['game_id'], game['host_ticket'], since=0, wait=0).get('stamp') or 0)
        except netplay.master_error_types(self.net) as error:
            self.flow.log(f'netplay: the lobby after the remade continued session was not read: {netplay.error_why(error)}')

    def places_to_open(self, game, missing, joined_ready, others=()):
        """The places a Start opens: a continued game with drop-in places cannot park a returning player who is not here (the
        relay does one or the other), and waited for them for good, also behind a Resync, where nobody chose those places
        (a new game's empty ones are such: auto_open). They come in while it runs instead, as with CONTINUE open=. Not with
        `others` here and a line that changes its address (line_changes): the server's relay, which open places need, would
        not hear this PC; the host alone plays on this PC, and the places stay empty (alone_start)."""
        return tuple(missing) if (game.get('continued') and (game.get('open') or self.server_round()) and joined_ready and self.own_slot() == 1
                                  and self.saved is not None and not game.get('open_failed')
                                  and not (game.get('line_changes') and others)) else ()

    def open_places(self, game, lobby_host, missing, rows):
        """The continued session made again with the places of the missing players open, and in this PC's X4: its files, or
        None (the page says why, and the start waits for those players as before)."""
        was, given = getattr(self, 'continue_open', ()), {*(game.get('auto_open_promoted') or ()), *missing}
        who = ', '.join(player_name(game, k) for k in missing)
        later = self.late_joins(game) is not False
        self.flow.log(f'netplay: the continued game starts without player(s) {", ".join(map(str, missing))}: their places '   # no name in the log
                      + ('are open while it runs' if later else 'stay empty, nobody can join this game once it runs'))
        self.show('preparing', f'Starting without {who}' + (': they can come in while the game runs...' if later else '...'),
                  progress={'what': 'session', 'done': 0.0})
        try:
            files = self.continued_files(game, {*game['open'], *missing}, rows)
        except (netkit.KitError, OSError, netplay.JobFailed, TypeError) as error:
            why = ' '.join(getattr(error, 'lines', ()) or [str(error)])[:400]
            self.flow.log(f'netplay: their places could not be opened: {why}')
            self.continue_open, game['open_failed'], game['start_asked'], game['start_refused'] = was, True, False, OPEN_NEEDS_ALL
            return None
        # (the places the host chose are the server's already, and it starts no game that names a place somebody sits on)
        game.update(auto_open_promoted=tuple(sorted(given)), start_asked=True)
        return self.take_continued(game, lobby_host, files)

    def continued_files(self, game, opened, rows):
        """The continued session made again with the places `opened` open."""
        self.continue_open = tuple(sorted(opened))
        taken, picks, want = self.collect_continue_picks(game, rows)
        files = self.remake_continued_session(taken, picks)
        game['cards_made'] = want
        return files

    def take_continued(self, game, lobby_host, files):
        """The session made again (continued_files) in this PC's X4 and this lobby."""
        self.flow.backend.install_session(files, self.session_progress, check=self.wanted)
        self.check()
        self.prepared = self.fingerprint(files)
        lobby_host.prepared, lobby_host.open_slots = self.prepared, frozenset(self.continue_open)
        game.update(files=files, open=self.continue_open)
        return files

    def card_round(self, game, lobby_host, answer):
        """The players' own custom starts (customstarts.py; switch X4LS_CUSTOM_CARDS): a joiner's card arrives with its
        ready, after this game's session was made. At the host's Start, when the lobby rows' cards (checked again here
        by the host's rules, customstarts.lobby_cards) are not the ones the session was made with, the session is made
        again with them (netkit.set_player_cards: new-session --card K=..), this PC's X4 takes it and it goes to the master
        again; the master makes every joiner unready until it has fetched that session and said ready again (the lobby
        answer's 'files', netjoin). True while that is under way (no start asked yet); False: start as asked."""
        from . import customstarts
        stamp = (answer or {}).get('stamp')
        if game.get('remade_stamp') and (not isinstance(stamp, int) or stamp < game['remade_stamp']):
            return True
        rows = (answer or {}).get('players')
        picked = any(customstarts.is_pick(row.get('card')) for row in rows or () if isinstance(row, dict))
        if game.get('continued'):
            if not getattr(self, 'saved', None) or self.resync_round():
                return False
            taken, picks, want = self.collect_continue_picks(game, rows)
            if want == game.get('cards_made', {}):
                stamp = (answer or {}).get('stamp')
                return isinstance(stamp, int) and stamp < game.get('remade_stamp', 0)
            names = ', '.join(f"player {k}: '{taken[k]['name']}'" if k in taken else f'player {k}: {self.pick_label(picks[k])}'
                              for k in sorted(set(taken) | set(picks)))
            self.flow.log(f'netplay: the continued game is made again with the players\' chosen starts ({names or "saved"})')
            self.show('preparing', 'Updating the continued game with the chosen starts' + (f' ({names})' if names else '') + '...',
                      'The other players fetch it again; the game starts once everyone is ready with it.',
                      progress={'what': 'session', 'done': 0.0})
            master = game['master']
            failed = game.setdefault('cards_failed', set())
            try:
                files = self.remake_continued_session(taken, picks)
            except (netkit.KitError, OSError, netplay.JobFailed, TypeError) as error:
                why = ' '.join(getattr(error, 'lines', ()) or [str(error)])[:400]
                made = dict(want)
                blamed = {int(k) for k in re.findall(r'(?:player|slot) (\d)', why) if int(k) in made}
                for k in blamed or made:
                    failed.add((k, made[k]))
                game['card_fail_notes'] = game.get('card_fail_notes', []) + [f'the chosen starts could not be made: {why}']
                self.flow.log(f'netplay: continued session remake with chosen starts failed: {why}')
                return True
            self.flow.backend.install_session(files, self.session_progress, check=self.wanted)
            self.check()
            self.prepared = self.fingerprint(files)
            lobby_host.prepared = self.prepared
            self.upload(master, game, files)
            self.read_remade_stamp(master, game)
            game['files'] = files
            game['cards_made'] = want
            return True
        if (not customstarts.switch_on() and not picked and not game.get('cards_made')) or not getattr(self, 'cards_here', False):
            return False   # a kit's own session, a legacy one: the session stays as it is
        rules = customstarts.host_rules()
        taken, refused = customstarts.lobby_cards(rows, self.own_slot(), rules) if customstarts.switch_on() else ({}, [])
        picks, refused_picks = customstarts.lobby_picks(rows, self.own_slot(), self.pick_allowed())
        refused += refused_picks
        base = getattr(self, 'base_start', '')
        picks = {k: sid for k, sid in picks.items() if k not in taken and sid != base}   # a card first; the host's own start: as is
        failed = game.setdefault('cards_failed', set())   # (slot, sha256) a remake refused (content, budget): left out
        for k in [k for k, card in taken.items() if (k, card['sha256']) in failed]:
            taken.pop(k)
        picks = {k: sid for k, sid in picks.items() if (k, customstarts.PICK_PREFIX + sid) not in failed}
        notes = refused + [n for n in game.get('card_fail_notes', []) if n not in refused]
        if notes != game.get('card_notes', []):
            game['card_notes'] = notes
            for note in notes:
                self.flow.log('netplay: ' + note + ': that player plays the host\'s start')
        if rules.get('cards') and self.own_slot() == 1:   # the host's own start (player 1: the session's base start)
            own = self.own_start(failed)
            if own is not None:
                taken[1] = own
        want = {k: self.start_key(k, card) for k, card in taken.items()}
        want.update({k: customstarts.PICK_PREFIX + sid for k, sid in picks.items()})
        if want == game.get('cards_made', getattr(self, 'initial_cards', {})):
            stamp = (answer or {}).get('stamp')
            return isinstance(stamp, int) and stamp < game.get('remade_stamp', 0)   # rows of before the remake: wait
        names = ', '.join(f"player {k}: '{taken[k]['name']}'" if k in taken else f'player {k}: {self.pick_label(picks[k])}'
                          for k in sorted(set(taken) | set(picks)))
        self.flow.log(f'netplay: the session is made again with the players\' own custom starts ({names or "none"})')
        self.show('preparing', 'Making the game again with the players\' own starts' + (f' ({names})' if names else '') + '...',
                  'The other players fetch it again; the game starts once everyone is ready with it.',
                  progress={'what': 'session', 'done': 0.0})
        master = game['master']
        try:
            self.set_cards(taken)
            netkit.set_slot_starts({**getattr(self, 'host_slots', {}), **picks})
            self._active_picks = dict(picks)
            files = self.session_files(getattr(self, 'legacy', False))
        except (netkit.KitError, OSError, netplay.JobFailed) as error:
            why = ' '.join(getattr(error, 'lines', ()) or [str(error)])[:400]
            made = dict(want)
            blamed = {int(k) for k in re.findall(r'(?:player|slot) (\d)', why) if int(k) in made}
            for k in blamed or made:   # the card / pick named (or, not named, every one of this try) is left out from now on
                failed.add((k, made[k]))
            netkit.set_player_cards({}, None)
            netkit.set_slot_starts(getattr(self, 'host_slots', {}))
            game['card_fail_notes'] = game.get('card_fail_notes', []) + [f'the custom starts could not be made: {why}']
            self.flow.log(f'netplay: the session with the players\' own starts failed: {why}')
            return True   # the next pass makes it without the refused card(s)
        finally:
            self._active_picks = None
        self.flow.backend.install_session(files, self.session_progress, check=self.wanted)
        self.check()
        self.prepared = self.fingerprint(files)
        lobby_host.prepared = self.prepared
        self.upload(master, game, files)
        try:   # the master's stamp after the uploads: only lobby rows of from then on count for the start
            game['remade_stamp'] = int(master.lobby(game['game_id'], game['host_ticket'], since=0, wait=0).get('stamp') or 0)
        except netplay.master_error_types(self.net) as error:
            self.flow.log(f'netplay: the lobby after the remade session was not read: {netplay.error_why(error)}')
        game['files'] = files
        game['cards_made'] = want
        return True

    def lan_card_round(self, game, lobby_host, token):
        """Non-lobby-first LAN counterpart to card_round: if the host or a joiner picked/changed their custom start
        while waiting in the LAN lobby, rebuild and re-offer the session before starting."""
        from . import customstarts
        if game.get('continued'):
            if (not getattr(self, 'saved', None) or self.resync_round()
                    or (getattr(getattr(self, 'config', None), 'rejoin', None) or {}).get('friends')):   # it was made with what they bring (friend_starts)
                return False
            rows = lobby_host.rows(with_cards=True) if callable(getattr(lobby_host, 'rows', None)) else []
            taken, picks, want = self.collect_continue_picks(game, rows)
            if want == game.get('cards_made', {}):
                return False
            names = ', '.join(f"player {k}: '{taken[k]['name']}'" if k in taken else f'player {k}: {self.pick_label(picks[k])}'
                              for k in sorted(set(taken) | set(picks)))
            self.flow.log(f'netplay: LAN continued game is made again with the players\' chosen starts ({names or "saved"})')
            self.show('preparing', 'Updating the continued game with the chosen starts' + (f' ({names})' if names else '') + '...',
                      'The other players fetch it again; the game starts once everyone is ready with it.',
                      progress={'what': 'session', 'done': 0.0})
            failed = game.setdefault('cards_failed', set())
            try:
                files = self.remake_continued_session(taken, picks)
            except (netkit.KitError, OSError, netplay.JobFailed, TypeError) as error:
                why = ' '.join(getattr(error, 'lines', ()) or [str(error)])[:400]
                made = dict(want)
                blamed = {int(k) for k in re.findall(r'(?:player|slot) (\d)', why) if int(k) in made}
                for k in blamed or made:
                    failed.add((k, made[k]))
                game['card_fail_notes'] = game.get('card_fail_notes', []) + [f'the chosen starts could not be made: {why}']
                self.flow.log(f'netplay: LAN continued session remake with chosen starts failed: {why}')
                return True
            self.flow.backend.install_session(files, self.session_progress, check=self.wanted)
            self.check()
            self.prepared = self.fingerprint(files)
            lobby_host.prepared = self.prepared
            self.offer_files(files, lobby_host, token)
            if callable(getattr(lobby_host, 'publish_files', None)):
                lobby_host.publish_files(prepared=self.prepared)
            game['files'] = files
            game['cards_made'] = want
            return True
        if not getattr(self, 'cards_here', False):
            return False
        if not customstarts.switch_on() and not game.get('cards_made'):
            return False
        rows = lobby_host.rows(with_cards=True) if callable(getattr(lobby_host, 'rows', None)) else []
        taken, picks, want = self.collect_lobby_picks(game, rows)
        if want == game.get('cards_made', getattr(self, 'initial_cards', {})):
            return False
        names = ', '.join(f"player {k}: '{taken[k]['name']}'" if k in taken else f'player {k}: {self.pick_label(picks[k])}'
                          for k in sorted(set(taken) | set(picks)))
        self.flow.log(f'netplay: LAN session is made again with the players\' own custom starts ({names or "none"})')
        self.show('preparing', 'Making the game again with the players\' own starts' + (f' ({names})' if names else '') + '...',
                  'The other players fetch it again; the game starts once everyone is ready with it.',
                  progress={'what': 'session', 'done': 0.0})
        failed = game.setdefault('cards_failed', set())
        try:
            self.set_cards(taken)
            netkit.set_slot_starts({**getattr(self, 'host_slots', {}), **picks})
            self._active_picks = dict(picks)
            files = self.session_files(getattr(self, 'legacy', False))
        except (netkit.KitError, OSError, netplay.JobFailed) as error:
            why = ' '.join(getattr(error, 'lines', ()) or [str(error)])[:400]
            made = dict(want)
            blamed = {int(k) for k in re.findall(r'(?:player|slot) (\d)', why) if int(k) in made}
            for k in blamed or made:
                failed.add((k, made[k]))
            netkit.set_player_cards({}, None)
            netkit.set_slot_starts(getattr(self, 'host_slots', {}))
            game['card_fail_notes'] = game.get('card_fail_notes', []) + [f'the custom starts could not be made: {why}']
            self.flow.log(f'netplay: LAN session with the players\' own starts failed: {why}')
            return True
        finally:
            self._active_picks = None
        self.flow.backend.install_session(files, self.session_progress, check=self.wanted)
        self.check()
        self.prepared = self.fingerprint(files)
        lobby_host.prepared = self.prepared
        self.offer_files(files, lobby_host, token)
        if callable(getattr(lobby_host, 'publish_files', None)):
            lobby_host.publish_files(prepared=self.prepared)
        game['files'] = files
        game['cards_made'] = want
        return True

    def join_game(self, legacy=False):
        """A slot is a slot (owner, 11 Dec; netplay.slots_on, X4MP_SLOTS=1 until the live proof): this game is a join game
        on this PC's own relay (LAN, invite code, direct with the master): every slot 2..N a rejoin slot. Never through the
        server's relay (relay only: it does not run rejoin slots before its update), never a legacy game, and only with
        this PC as player 1 (the join relay has no other host slot; a continue as player K stays an ordinary game)."""
        return (netplay.slots_on(self.config) and not legacy and self.request.kind in ('HOST', 'CONTINUE')
                and not netplay.relay_only(self.config) and self.own_slot() == 1 and not self.safe_way())

    def join_game_session(self, files, legacy=False):
        """The session as a join game or as an ordinary one (netkit.session_with_rejoin both ways: the switch may change
        between two games of one kit)."""
        want = self.join_game(legacy)
        if not want and not files.recipe.get('rejoin'):
            return files
        try:
            return netkit.session_with_rejoin(self.config.kit, files, want, self.flow.log)
        except (netkit.KitError, OSError) as error:
            if want:   # hosted as an ordinary game (every player loads together, a dropped player waits for a resync)
                self.flow.log(f'netplay: the game cannot be made joinable while it runs ({error}): an ordinary game')
                return files
            raise netplay.JobFailed(*netkit.failure_lines('The session cannot be made ready:', error)) from None

    def serve_drop_ins(self, start, lobby_host, files):
        """A drop-in game on this PC's own relay (LAN, invite code, direct; 11 Dec): the relay runs the join path for the
        open slots (netlobby.start_relay: --join --absent, this PC the saver), and this PC serves each join's files once
        the relay's ready row names them (hotjoin.HostJoins, the ready-row rule), through this PC's TCP lobby (the port a
        joiner on the internet reaches: the host maps it beside the relay's UDP port). The relay's join rows also tell
        the lobby which drop-in slots are taken (netlan.GameHost.relay_row)."""
        from . import hotjoin, joinfiles, serve
        opened = tuple(sorted({*drop_in(files), *rejoin_of(files)}))   # a join game: every slot 2..N may join late
        folder = self.flow.backend.save_folder()
        service = joinfiles.FileService(start.token, slots=opened, listen=False)
        service.allow = lobby_host.allow.addresses   # live: every admitted or checked-in address may fetch
        service.port = lobby_host.port               # single port for TCP lobby + file services + UDP relay
        record = self.flow.backend.work_folder() / 'join-session.json'
        try:
            tick_hz = session.overlay_tick_hz(files.overlay)
        except (OSError, ValueError):
            tick_hz = None   # the joiner reads the window only (hotjoin.session_window)
        service.offer(joinfiles.SESSION_NAME, joinfiles.write_session(
            record, start.window, start.clients, tick_hz, adaptive=bool(getattr(start, 'adaptive', False)),
            switches=hostswitches.values()))
        lobby_host.join_files = service
        if folder is None:
            self.flow.log('netplay: this launcher has no save folder: the drop-in joins cannot be served from here')
            return
        hosting = hotjoin.HostJoins(service, {start.slot: Path(folder)}, self.flow.log)

        def line(text):
            row = serve.JOIN_ROW.match(text)
            if row:
                lobby_host.relay_row(int(row.group(1)), row.group(2))
            dropped = DROP_ROW.match(text)
            if dropped:   # a join game: the slot of a gone player may be joined again (netlan.GameHost.relay_drop)
                lobby_host.relay_drop(int(dropped.group(1)))
            hosting.line(text)
        self.flow.join_host = line
        self.on_end(lambda: setattr(self.flow, 'join_host', None))
        self.on_end(lambda: hotjoin.remove_join_files({start.slot: Path(folder)}))
        self.flow.log(f'netplay: drop-in slot(s) {", ".join(map(str, opened))} join on this PC\'s relay; their join files '
                      f'come from this PC (TCP {lobby_host.port})')

    def away_at_start(self, start, game):
        """The slots without a player at the start: open, parked or gone, and in nobody's row of the lobby."""
        watch = game.get('watch')
        rows = netplay.player_rows(watch.latest() if watch is not None else None, game.get('players') or ())
        there = {row.get('slot') for row in rows if isinstance(row, dict)}
        free = {int(k) for part in ('open_slots', 'stand_in', 'gone_at_start') for k in getattr(start, part, ()) or ()}
        free |= {int(k) for k in game.get('open') or ()}
        return sorted(free - there - {self.own_slot()})

    def rejoin_info(self, start, game):
        """What a restart after a desync needs of this game (rejoin.py; netlobby.play_session makes its Watch of it): who
        tells the relay (this PC's own relay: netlobby, through its control file; the master's relay: the master, when it
        said it can), where the continued game will be (its code, this PC's lobby port and addresses), and what the next
        round hosts again (mode, name, public, this PC's player, a LAN game's token)."""
        from . import ownline, rejoin
        master = game.get('master')
        lan = start.mode == 'lan'
        info = {'role': 'host', 'mode': start.mode, 'slot': self.own_slot(), 'public': bool(game.get('public')),
                'name': str(self.flow.session_info.get('game_name') or ''), 'players': start.clients,
                # a save from before a mod was added goes on with it (savemods.still_on)
                'mods': mods.active_record(),
                'code': '' if lan or master is None else str(game.get('code') or ''),
                # a server game on this PC's own relay too: without the server the next round is this PC's on the LAN
                'token': start.token if lan or start.mode == 'direct' else '',
                # (a host alone has ended the server's game: its waiting room has the code)
                'game_id': str(game.get('game_id') or (game.get('held') or {}).get('game_id') or ''),
                'secret': str(game.get('secret') or ''), 'join_way': getattr(self, 'join_way', joinchoice.SAFE),
                'tcp_port': self.config.port, 'addresses': self.lan_candidates() if start.relay is not None else [],
                'names': names_held(game.get('names'), game.get('seated'), getattr(self.config, 'rejoin', None), start.clients),
                'own_relay': start.relay is not None,
                # the joiners' seats at the start (slot -> shown name): each keeps its company after a resync (takeovers)
                'seated': {str(k): v for k, v in (game.get('seated') or {}).items()},
                'sat_as': sat_as(getattr(self.config, 'rejoin', None), game.get('seated')),
                'brought': brought_of(getattr(self.config, 'rejoin', None), getattr(self, 'saved', None), getattr(self, 'request', None)),
                'never': list(HostJob.never_played(self, start, game)), 'sat': sorted(HostJob.sat_in(self, game)),
                # the reloads for friends until now (letin.Door.history)
                'let_in': list((getattr(self.config, 'rejoin', None) or {}).get('let_in') or ()),
                # (a host who plays on his own PC alone has ended the server's game and its places: they are the start's)
                'open': sorted(int(k) for k in game.get('open') or getattr(start, 'open_slots', ()) or ()),
                # the slots this round plays without (their ships parked): the next round does not wait for them
                'parked': sorted(int(k) for k in getattr(start, 'stand_in', ()) or ()),
                # the slots nobody plays when the game starts: free ones and parked ships (rejoin.Watch.away)
                'away': HostJob.away_at_start(self, start, game),
                # the join resync (rejoin.JOIN_SWITCH): its players come back into this running game; a master game only
                # when the master gives a join game's slots again while it runs (sync-4; an older one: the full resync)
                'join_ok': master is None or bool(game.get('slots_back')),
                # this round is a restart's or resync's: the saves of the round before are this game's too (/restart -N)
                'again': bool(getattr(self.config, 'rejoin', None)),
                # resync delta-pack base save (previous round's session-save.xml.gz path & SHA-256)
                'base_save': str(getattr(game.get('files'), 'snapshot', '') or ''),
                'base_save_sha256': str(getattr(game.get('files'), 'sha256', '') or '')}
        # A game with drop-in slots restarts as any other (10 Dec; it was never restarted: its saves were off and not
        # listed, and the master's relay did not take the word). Its next round continues the save with the same open
        # slots (next_round: players=, open=): one nobody joined is open again, one a player dropped into is theirs. The
        # host's own client must hear the word back from the master's relay (info['echo']): a master before 11 Dec does
        # not pass it to a drop-in game's players, and the host is then told so once (rejoin.WHY['server']).
        if info['open'] and start.relay is None:
            info['echo'] = True
        if master is not None and game.get('game_id') and game.get('rejoin') and callable(getattr(master, 'resync', None)):
            errors = netplay.master_error_types(self.net)

            def tell(word):
                try:
                    master.resync(game['game_id'], game['secret'], word)
                    if game.get('new_code') and word.startswith('2'):   # its code waits for the next round now (new_code)
                        game['new_code'] = 'told'
                        if game.get('heartbeat') is not None:
                            game['heartbeat'].stop()
                        self.end_game(master, game)
                    return True
                except errors as error:
                    self.flow.log(f'netplay: the master did not take the restart\'s word: {netplay.error_why(error)}')
                    if getattr(error, 'status', 0) == 404:   # started again since the last beat
                        self.server_forgot()
                    return False

            def tell_slot(slot, word):
                try:
                    master.resync(game['game_id'], game['secret'], word, slot=int(slot))
                    return True
                except errors as error:
                    self.flow.log(f'netplay: the master did not take the hot-join resync for slot {slot}: '
                                  f'{netplay.error_why(error)}')
                    return False
            if start.relay is None:
                info['tell'] = tell   # the master's relay hears it through the master
                info['tell_slot'] = tell_slot
            else:
                # direct mode: this PC's relay is told through its control file (netlobby.rejoin_watch); the master hears
                # the word too, so the ended game's code waits for the continued game (restart_keep_s) and a joiner that
                # looks the code up finds it (resync-1, 11 Dec: L3a's continued game got a new code)
                info['master_tell'] = tell
                info['ask_server'] = ownline.question(master, lambda: game.get('heartbeat'))
                if getattr(start, 'path', '') == 'turn':
                    self.new_code_for = lambda: self.new_code(master, game, info, errors)
        info['where'] = lambda: rejoin.where_word(info['code'], info['tcp_port'], info['addresses'])
        return info

    def never_played(self, start, game):
        """The places of this game nobody sits in or ever sat in, as far as this PC knows: they are parked, no player is named
        there, neither now nor in the saves, and nobody sat there in the rounds before (their places are the new friends')."""
        before = getattr(self.config, 'rejoin', None) or {}
        named = {int(k) for names in (game.get('names'), (getattr(self, 'saved', None) or {}).get('names'), before.get('names'))
                 for k, name in (names or {}).items() if name}
        return tuple(sorted({int(k) for k in getattr(start, 'stand_in', ()) or ()} - HostJob.sat_in(self, game) - named - {self.own_slot()}))

    def sat_in(self, game):
        """The places somebody sat in when this round or one before it began."""
        return {int(k) for k in (*(game.get('seated') or ()), *((getattr(self.config, 'rejoin', None) or {}).get('sat') or ()))}

    def rejoin_waiting(self, present, players_max, knocking=None):
        """The round after a restart after a desync: the page's line of who is not back yet (sticky, every phase).
        knocking: who asks to come in and is refused (netlan.GameHost.knocking)."""
        rejoin = getattr(self.config, 'rejoin', None)
        if not rejoin:
            return
        saved = (getattr(self, 'saved', None) or {}).get('names') or rejoin.get('names') or {}   # the desync save's names
        names = {int(k): v for k, v in saved.items() if str(k).isdigit()}
        names.update({int(k): one['name'] for k, one in (rejoin.get('friends') or {}).items() if one.get('name')})
        opened = {int(k) for k in rejoin.get('open') or ()}   # drop-in slots nobody had: nobody to wait for
        opened -= {int(k) for k in rejoin.get('came') or ()}   # but who came in while it ran, or still loaded
        parked = self.parked_before()   # slots the ended round played without: nobody to wait for either
        missing = [names.get(k) or f'Player {k}' for k in range(1, players_max + 1)
                   if k not in present and k != self.own_slot() and k not in parked
                   and not (k in opened and k not in names)]
        when = 'once they are back; one not heard from is left out after 90 s'
        text = (f'The game restarts: waiting for {", ".join(missing)} (the game starts by itself {when}).'
                if missing else 'The game restarts: everyone is back.')
        for k, why in sorted((knocking or {}).items()):
            text += f' {names.get(k) or f"Player {k}"} asks to come in and is refused: {why}. The game waits as long as they ask.'
        first = resyncline.line(resyncline.waiting_for(missing), on=bool(missing))
        text = f'{first} {text}' if first else text
        self.flow.state.stick(resync={'phase': 'waiting', 'text': text, 'running': True})

    # the session
    def prepare(self, legacy):
        """The session to host: the kit's own (a playtest kit), else one made here for the players and the start asked
        for (every player starts in that start's own ship; a story start gives each its own copy of the story)."""
        self.show('preparing', 'Getting the session ready...', progress={'what': 'session', 'done': 0.0})
        self.after_cancelled()
        if self.request.kind == 'CONTINUE':
            return self.prepare_continue()
        own = self.flow.backend.kit_session()
        if legacy or own is not None:   # the kit's own session: made without mods, and with the DLCs its save names
            from . import dlcs
            mods.activate([])
            dlcs.activate(())
        elif callable(getattr(self.flow, 'activate_host_mods', None)):   # the mods the host chose (mods.py): every view
            self.flow.activate_host_mods()                               # and the session tools run them
        if legacy:
            if own is None:
                start, story = self.flow.host_start()
                return self.flow.backend.host_session(netplay.PLAYERS_MIN, self.session_progress, self.cancelled,
                                                      base_start=start, story=story)
            return own
        total = self.request.players + self.request.open
        opened = (tuple(self._pending_open) if getattr(self, '_pending_open', None) is not None
                  else netplay.drop_in_slots(self.request.players, self.request.open))
        own_start = session_start_of(own) if own is not None else ''
        own_mode = (own.recipe.get('mode') or 'coop') if own is not None else ''
        if (own is not None and own.players == total and drop_in(own) == opened and self.request.start in ('', own_start)
                and self.request.mode in ('', own_mode)):
            return own
        if own is not None:
            what = (counts_text(own.players, drop_in(own)) + (f' at the start {own_start}' if own_start else '')
                    + (', every player with its own company' if own_mode == 'factions' else ''))
            raise netplay.JobFailed(f'This kit\'s session is made for {what}, not {counts_text(total, opened)}'
                                    + (f' at the start {self.request.start}' if self.request.start else '') + '.',
                                    f'Host a game for {what}.')
        start, story = self.flow.host_start(self.request.start, getattr(self.request, 'others', ''),
                                            getattr(self.request, 'slots', ''))
        self.flow.log(f'netplay: HOST: the start {start}' + {True: ' (every player has its own story)', False: '',
                                                               None: ' (no table of starts on this PC)'}[story])
        # the first game being prepared in the background (netprep): this game is waited for, another one stopped
        netprep.before_host(self, self.config.kit, total, self.request.mode or self.config.mode, start, opened)
        self.base_start = start   # the players' own picks are checked against this start's others_rows (pick_allowed)
        self.host_slots = netkit.slot_starts()   # the Host form's own start per slot (host_start); a joiner's pick comes first
        active_picks = getattr(self, '_active_picks', None)
        if active_picks:   # host_start() clears X4LS_SLOT_STARTS: restore joiner start picks before building
            netkit.set_slot_starts({**self.host_slots, **active_picks})
        self.cards_here = True   # made here for this game: the players' own custom starts may make it again (card_round)
        return self.flow.backend.host_session(total, self.session_progress, self.cancelled, open_slots=opened,
                                              base_start=start, story=story, mode=self.request.mode)

    def after_cancelled(self):
        """A host or continue cancelled just before may still be making its session (a continue's build does not stop
        mid-way; it is kept in the kit's sessions for reuse): this one waits for it, so the two never build or replace
        the same session at once, and a Continue of the same save then takes the kept one (lobbyfix-1)."""
        older = getattr(self.flow, 'unwinding', None)
        if older is None or older is self or not isinstance(older, HostJob) or not older.alive():
            return
        self.flow.log('netplay: the cancelled game\'s preparation is still finishing: waited for first')
        self.show('preparing', 'Finishing the cancelled preparation first...', progress={'what': 'session', 'done': 0.0})
        while older.alive():
            self.sleep(netplay.COMMAND_POLL_S)

    def prepare_continue(self):
        """CONTINUE: the session of a game that goes on from a save of this PC (x4ls continue: every player as saved;
        no X4 runs for it). The players come back to their own slots by their chat names (slot_keys)."""
        saved = self.flow.saved_game(self.request.save)
        if saved is None:
            raise netplay.JobFailed('This saved game is not on this PC any more.', 'Look at the list of saved games again.')
        self.saved = with_older_names(saved, self.flow.saved_games_folder())
        self.request = self.in_this_way(places_again(self.saved, self.request, self.safe_way()))
        installed_fn = getattr(self.flow.backend, 'installed_dlcs', None)
        installed = installed_fn() if callable(installed_fn) else None
        check_continue_dlcs(saved.get('save'), installed, self.flow.log, not_loaded_here(self.flow.backend))
        activate = getattr(self.flow, 'activate_saved_mods', None)
        if callable(activate):
            more = getattr(self.flow, 'with_added_mods', None)   # those the host adds to the save (savemods.py)
            # the mods the saved game was made with (mods.py)
            activate(more(saved, self.request, getattr(self.config, 'rejoin', None)) if callable(more) else saved)
        what = getattr(self.flow.backend, 'continue_session', None)
        if not callable(what):
            raise netplay.JobFailed('This launcher cannot continue a saved game.')
        self.flow.log(f"netplay: CONTINUE: {saved['label']} of {saved['game_name'] or 'a game'} ({saved['players']} players, "
                      f"{saved['mode']}, start {saved['start']}, saved {saved['save'].name})")
        from . import savedgames
        slot, how = savedgames.own_slot(saved, self.flow.chat_name())
        given = int(getattr(self.request, 'slot', 0) or 0)
        if given:
            if not 1 <= given <= saved['players']:
                raise netplay.JobFailed(f"This saved game has {saved['players']} players: there is no player {given}.")
            slot, how = given, 'asked'
        self.host_slot = slot
        self.base_start = saved.get('start') or ''
        self.continue_players = int(saved['players'])
        self.continue_open = ()
        self.continue_starts = {}
        self.continue_new_slots = ()
        self.cards_here = True
        self.flow.log(f'netplay: CONTINUE: this PC plays player {slot} of {saved["players"]} '
                      + {'saved': '(its own in that game, as the save records it)', 'name': '(its chat name was that player\'s)',
                         'host': '(the host\'s: the save does not say this PC was another player)', 'asked': '(asked for)'}[how])
        self.show('preparing', *self.continue_lines(saved), progress={'what': 'session', 'done': 0.0})
        players = int(getattr(self.request, 'players', 0) or 0)
        more = bool(players) and players != saved['players']
        # 11 Dec (flexible player count): returning players may be drop-in places too (open= naming saved slots): absent
        # at the start, they hot-join later and get their ship, inventory, library and missions back at the handover
        if more or getattr(self.request, 'open_slots', ()):   # new players (milestone.late_slots) or drop-in places
            if more:
                why = new_players_refusal(saved, players)
                if why:
                    raise netplay.JobFailed(why, f"Continue it with {saved['players']} to {netplay.PLAYERS_MAX} players.")
            players = players or int(saved['players'])
            # the round after a restart (rejoin.next_round's open= is the game's shape): a slot a player dropped into
            # is that player's, who was there at the desync and loads with everyone; only the host's own CONTINUE opens
            # returning players' slots (and x4ls server's round after a crash: serverkeep.py)
            again = getattr(self.config, 'rejoin', None)
            plan = continue_plan(saved, self.request, *self.can_open(slot), returning=not again or bool(again.get('server')))
            self.open_note = plan['note']
            back = [k for k in plan['open'] if k <= int(saved['players'])]
        if more or (getattr(self.request, 'open_slots', ()) and plan['open']):
            if more:
                self.base_start = saved.get('start') or ''
                self.continue_players = players
                self.continue_open = tuple(plan['open'])
                self.continue_starts = dict(plan['starts'])
                self.continue_new_slots = tuple(sorted(plan['starts']))
            self.flow.log(f"netplay: CONTINUE: {players - saved['players']} new player(s): "
                          + ', '.join(f"player {k} starts with {plan['starts'][k] or 'the game' + chr(39) + 's own start'}"
                                      + (' and joins while the game runs' if k in plan['open'] else '')
                                      for k in sorted(plan['starts']))
                          + (f"; returning player(s) {', '.join(map(str, back))} may join while the game runs" if back else '')
                          + (f" ({plan['note']})" if plan['note'] else ''))
            extra = {'players': players, 'new_start': plan['new_start'], **({'open_slots': plan['open']} if plan['open'] else {})}
            files = self.with_friends_starts(saved, what, extra)
            if files is not None:
                return files
            try:
                return what(saved, self.session_progress, self.cancelled, **extra)
            except TypeError:   # a backend of before (a test's stand-in): no new players there
                raise netplay.JobFailed('This launcher cannot add players to a saved game.') from None
            except netkit.KitError as error:
                return self.from_an_earlier_save(saved, error, what, extra)
        files = self.with_friends_starts(saved, what, {})
        if files is not None:
            return files
        try:
            return what(saved, self.session_progress, self.cancelled)
        except netkit.KitError as error:
            return self.from_an_earlier_save(saved, error, what, {})

    def with_friends_starts(self, saved, what, extra):
        """The session with what the friends out of the waiting room bring (friend_starts); None: they bring nothing, or it cannot be
        made with it: they then begin as the game does, for nobody waits for one friend's start."""
        brought = friend_starts(getattr(self.config, 'rejoin', None), saved['players'])
        if not brought:
            return None
        try:
            return what(saved, self.session_progress, self.cancelled, **extra, **brought)
        except (netkit.KitError, TypeError) as error:
            self.flow.log(f'netplay: the new players\' own starts could not be made ({error}): they begin as the game does')
            return None

    def from_an_earlier_save(self, saved, error, what, extra):
        """saved cannot be continued (25 Dec, two players: the launcher offered the refused save five times, until they
        thought of an older one). The game's furthest save before it that can be is found by making its session, as its own
        CONTINUE would (and takes it: it is kept). The round after a Resync goes on from it by itself: the other players wait
        for this game, as they do when the press's save cannot be made (rejoin.SAVE_FALLBACK_S). Who chose the save is told
        which one to choose."""
        from . import savedgames
        failed = netkit.failure_lines('The saved game cannot be continued:', error)
        runs = self.flow.saved_games_folder()
        again = bool(getattr(self.config, 'rejoin', None))   # the round after a Resync
        # Not the save's fault, or perhaps that of the new players and starts asked for with it: no other one would do.
        if getattr(error, 'save', None) is None or runs is None or (extra and not again):
            raise netplay.JobFailed(*failed) from None
        refused = self.flow.refused_saves
        refused.add(saved['id'])
        for one in savedgames.earlier_saves(runs, saved, refused):
            self.check()
            self.flow.log(f"netplay: CONTINUE: {saved['save'].name} cannot be continued ({error}): {one['save'].name} is tried")
            try:
                files = what(one, self.session_progress, self.cancelled, **extra)
            except netkit.KitError as refusal:
                refused.add(one['id'])
                self.flow.log(f'netplay: CONTINUE: nor can this one: {refusal}')
                continue
            when = savedgames.when_text(one['saved_at'])
            self.flow.named_saves.add(one['id'])
            self.flow.show_saved_games()   # the refused ones behind the others
            if not again:
                raise netplay.JobFailed(*failed, f"An earlier save of this game can be continued: {when}, "
                                        f"{savedgames.played_text(one['played_s'])} played. Choose it in the list of this game's saves.") from None
            self.flow.log(f"netplay: CONTINUE: the game goes on from {one['save'].name}")
            self.saved = with_older_names(one, runs)
            self.open_note = f'The newest save could not be continued. The game goes on from an earlier one: {when}.'
            return files
        raise netplay.JobFailed(*failed) from None

    def can_open(self, slot):
        """(can, why) for new players who join while a continued game runs (a drop-in slot): the host as player 1 of the
        game (the master as deployed hosts drop-in games as slot 1; the relay's --host-slot needs the adaptive window,
        which drop-in games do not run)."""
        if not getattr(self.request, 'open_slots', ()):
            return True, ''
        if slot != 1:
            return False, 'host'
        if server_takes_nobody_late(self.flow):
            return False, 'server'
        return True, ''   # with the master its relay; without it this PC's own relay (11 Dec: no refusal on the LAN)

    def slot_keys(self):
        from . import savedgames
        if not getattr(self, 'saved', None):
            return {}
        again = getattr(getattr(self, 'config', None), 'rejoin', None)
        if again:
            return kept_keys(self.saved, self.own_slot(), again, getattr(self, 'continue_players', 0))
        return savedgames.slot_keys(self.saved, self.own_slot())

    def given_keys(self):
        return given_keys(self.slot_keys(), getattr(getattr(self, 'config', None), 'rejoin', None))

    def keys_to(self, lobby_host):
        """This PC's own lobby: as the lobby server has them (create_game: slot_keys, and kept_places)."""
        lobby_host.slot_keys = {int(k): v for k, v in self.given_keys().items()}
        lobby_host.place_keys = {int(k): v for k, v in self.slot_keys().items()}

    def own_slot(self):
        return getattr(self, 'host_slot', 1) or 1

    def slot_view(self, players_max):
        """(names, new slots) of the lobby's slot list (9 Dec, slot select): a continued game's saved chat names by slot
        (who last played each one) and its slots beyond the save's players (a continue with more players: new players);
        ({}, ()) for a new game. Shown on this PC's page whatever the master; sent to the master and the LAN joiners."""
        saved = getattr(self, 'saved', None) or {}
        names = {int(k): netplay.clean_name(v) for k, v in (saved.get('names') or {}).items()
                 if str(k).isdigit() and isinstance(v, str) and netplay.clean_name(v)}
        had = int(saved.get('players') or 0)
        new = tuple(range(had + 1, players_max + 1)) if saved and 0 < had < players_max else ()
        return names, new

    def takeovers(self, game, players, command=None, lan=None, stamp=None):
        """Factions mode (names-1): the joiners who sit in another saved player's company and the host has not allowed
        yet ([{slot, name, last}], takeover_rows); the host's ALLOW|K allows the one who sits in slot K now."""
        game['seated'] = seated_names(players)   # who sits where now: the next round after a resync (rejoin_info)
        saved = getattr(self, 'saved', None) or {}
        if saved.get('mode') != 'factions':
            return []
        allowed = game.setdefault('allowed', set())
        # The round after the host's Resync continues the SAME game: a player back in the slot it sat in when the
        # resync began keeps that slot's company with no Allow (the owner, 18 Dec); someone else still asks.
        again = getattr(getattr(self, 'config', None), 'rejoin', None)
        seated, played = None, None
        if isinstance(again, dict):   # the ended round's seats, and the slots it played (its save's players, not parked)
            # (nor a friend's of the waiting room, who may sit in one that was parked: friends_at_home)
            seated, parked = again.get('seated'), {str(k) for k in (*(again.get('parked') or ()), *(again.get('friends') or ()))}
            played = {k: v for k, v in (saved.get('names') or {}).items() if str(k) not in parked}
        # (at a server one who came out of the waiting room did not play the ended round: no seat of it is his by sitting there)
        came = {one.get('key') or '' for one in (again.get('friends') or {}).values()} if isinstance(again, dict) and netkit.server_slot() else ()
        for slot, key in resync_back(players, seated, played):
            if (slot, key) not in allowed and (key or '') not in came:
                allowed.add((slot, key))
                self.flow.log(f'netplay: player {slot} is back in its own company after the resync (the slot it sat in '
                              'when the resync began): no Allow needed')
        rows = takeover_rows(players, saved.get('names') or {}, allowed)
        if command is not None and command.kind == 'ALLOW':
            for row in rows:
                if row['slot'] == command.slot:
                    allowed.add((row['slot'], savedgames_key(row['name'])))
                    self.flow.log(f'netplay: the host lets player {row["slot"]} play that company')
            rows = takeover_rows(players, saved.get('names') or {}, allowed)
        return self.nobody_allows(game, rows, allowed, lan, stamp) if rows and netkit.server_slot() else rows

    def nobody_allows(self, game, rows, allowed, lan=None, stamp=None):
        """At a headless server nobody sits who could press Allow: the round waited for it without end, and everybody with it (1 Jan: a
        friend came back under another name, and his own launcher took his old place). A friend is known by the name he shows and
        by nothing else: whoever played the place last under this very name in the lobby is its player (a save may have him under
        another form of it). Anybody else goes to the place of the name he shows, if that one is free (his own launcher takes the one
        it played last, under whatever name: a friend who went back to his old name was put out each time, 1 Jan), else to the new
        place that was made for him, and the company stays with its player's name. He is put there SENT_BACK times at the most, then
        he has to ask again. The rows that are left: until he sits elsewhere.
        stamp: the lobby server's answer these rows are of. They are looked at five times a second, and they stay the old ones until its
        next answer, while the place's own player may just have sat down there: a second move would put the two in each other's
        place, a removal would put out the wrong one. So nothing is done again for the same answer, nor within MOVED_AGAIN_S."""
        again, left = getattr(getattr(self, 'config', None), 'rejoin', None) or {}, []
        taken = {row['slot'] for row in rows} | {int(k) for k in game.get('seated') or ()} | {self.own_slot()}
        names = {int(k): name for one in (again.get('names'), self.saved.get('names')) for k, name in (one or {}).items() if name}
        sat, most = again.get('sat_as') or {}, int(game.get('players_max') or self.saved.get('players') or 0)
        for row in rows:
            slot, key = row['slot'], savedgames_key(row['name']) or ''
            if key and sat.get(str(slot)) == key:
                allowed.add((slot, key))
                self.flow.log(f'netplay: player {slot} is back in its own company, under the name it had in the lobby the last time')
                continue
            left.append(row)
            now, acted = time.monotonic(), game.setdefault('sent_at', {})
            if slot in acted and (now - acted[slot][0] < MOVED_AGAIN_S or stamp is not None and stamp == acted[slot][1]):
                continue
            acted[slot] = now, stamp
            sent = game.setdefault('sent_back', {})
            sent[slot, key] = sent.get((slot, key), 0) + 1
            own = [k for k in range(2, most + 1) if key and savedgames_key(names.get(k) or '') == key]
            own += [k for k in range(2, most + 1) if key and sat.get(str(k)) == key]
            places = [int(k) for k, one in sorted((again.get('friends') or {}).items()) if (one.get('key') or '') == key]
            places += [k for k in range(2, most + 1) if k not in names]
            to = next((k for k in [*own, *places] if k not in taken), None)
            if to is not None and sent[slot, key] <= SENT_BACK:
                self.flow.log(f'netplay: player {slot} is another name\'s: who sits there now ' + (
                    f'goes to place {to}, the one of the name he shows' if to in own else f'gets place {to}, as a new player'))
                taken.add(to)
                self.move(game, lan, slot, to)
            else:
                self.flow.log(f'netplay: player {slot} is another name\'s, and who sits there now has no place of his own: he has to ask again')
                self.kick(game, lan, slot)
        return left

    def nobody_waits_for(self, game, players, lan=None):
        """At a headless server: a friend who sits in the round's lobby and does not get ready holds everybody up, and nobody sits there
        to remove him. His launcher may stand at a question to him, or hang (1 Jan: a server stood nine minutes, until its friend
        gave up). One whose launcher says nothing new for STILL_S, or who is not ready after UNREADY_S, goes out: the round begins
        without him, his place is kept, and he may ask again: after ten minutes, and when it was not the first time within half an
        hour after thirty (failedjoin: his launcher comes back to the waiting room by itself, and everybody would load for him and
        stand for him once more)."""
        if not netkit.server_slot():
            return
        now, waits = time.monotonic(), game.setdefault('unready', {})
        unready = {row['slot']: row for row in players if not row.get('host') and not row.get('ready')}
        for slot in [slot for slot in waits if slot not in unready]:
            del waits[slot]
        for slot, row in unready.items():
            says = {k: v for k, v in (row.get('step') or {}).items() if k != 'age_s'}
            one = waits.get(slot)
            if one is None or one['name'] != row.get('name'):
                one = waits[slot] = {'name': row.get('name'), 'since': now, 'says': says, 'at': now}
            if one['says'] != says:
                one.update(says=says, at=now)
            if now - one['at'] < STILL_S and now - one['since'] < UNREADY_S:
                continue
            del waits[slot]
            again, key, until = getattr(getattr(self, 'config', None), 'rejoin', None), savedgames_key(row.get('name') or ''), ''
            if isinstance(again, dict):   # (the session's Failures begins with these)
                again['failed'] = failedjoin.held_up(again.get('failed'), key)
                until = failedjoin.clock_time(again['failed'][key or failedjoin.NO_NAME][-1] + failedjoin.AGAIN_S)
            self.flow.log(f'netplay: player {slot} is not ready after {int(now - one["since"])} s (the last word of that launcher: '
                          f'{says.get("what") or "none"}): the round begins without, the place is kept'
                          + (f'; not let in again before {until}' if until else ''))
            self.kick(game, lan, slot)

    def name_of_another(self, slot, key):
        """At a server with a company for everybody: whether a place is another name's (nobody_allows)."""
        saved, again = getattr(self, 'saved', None) or {}, getattr(getattr(self, 'config', None), 'rejoin', None) or {}
        name = (saved.get('names') or {}).get(slot) or (saved.get('names') or {}).get(str(slot))
        return bool(netkit.server_slot() and saved.get('mode') == 'factions' and name
                    and key not in (savedgames_key(name), (again.get('sat_as') or {}).get(str(slot))))

    def new_slot_rows(self, files):
        """{slot: {'start': gamestart, 'open': bool}} of a continued game's new players (the session's own slots), for
        the slot list (add-player 3, 9 Dec); {} for any other game."""
        return new_slot_rows(files) if getattr(self, 'saved', None) else {}

    def named_rows(self, players):
        """The lobby's rows with this PC's own chat name in the host's row (a master before 9 Dec names nobody)."""
        own = netplay.clean_name(self.flow.chat_name())
        return [dict(row, name=own) if row.get('host') and own and not row.get('name') else row for row in players]

    def slot_fields(self, players_max):
        """create_game's host_name, slot_names, new_slots (only what there is: a master client before 9 Dec takes none)."""
        names, new = self.slot_view(players_max)
        fields = {}
        own = netplay.clean_name(self.flow.chat_name())
        if own:
            fields['host_name'] = own
        if names:
            fields['slot_names'] = names
        if new:
            fields['new_slots'] = new
        return fields

    def session_progress(self, done):
        self.progress('session', done)

    def host_active_dlcs(self, files):
        """{DLC id: version} currently active in the host's running X4 view for `files`, or None when unknown."""
        finder = getattr(self.flow.backend, 'active_dlcs', None)
        if not callable(finder):
            return None
        try:
            got = finder(files)
        except TypeError:
            got = finder()
        except Exception:   # noqa: BLE001
            return None
        return dict(got) if isinstance(got, dict) else None

    def effective_dlcs(self, files):
        """The exact official DLCs ({id: version}) this hosted session runs: the save's/recipe's DLCs merged with
        any DLCs actually active in the host's running X4 (loading an older 5-DLC save inside a 7-DLC
        X4 activates all 7 DLCs, so the advertised/enforced DLC set must include every active DLC). None when unknown."""
        from . import game as x4game
        recipe = getattr(files, 'recipe', None) or {}
        recipe_dlcs = recipe.get('dlcs') if isinstance(recipe.get('dlcs'), dict) else None
        save_dlcs = x4game.save_dlcs(files.snapshot) if getattr(files, 'snapshot', None) else None
        active = self.host_active_dlcs(files)
        base = None
        if save_dlcs is not None or recipe_dlcs is not None:
            base = {}
            if save_dlcs is not None:
                base.update(save_dlcs)
            if recipe_dlcs is not None:
                base.update(recipe_dlcs)
        if active is None:
            # X4 is not up yet (x4_beside: the game is listed already): it will run this PC's versions, not the save's
            finder = getattr(self.flow.backend, 'installed_dlcs', None)
            installed = finder() if callable(finder) else None
            if base is None:   # a save and a recipe that name none (a host without a DLC): X4 will run what is installed
                from . import dlcs
                return dlcs.of_new_game(installed) if isinstance(installed, dict) else None
            return {name: (installed or {}).get(name) or version for name, version in base.items()}
        merged = dict(base or {})
        extra = sorted(set(active) - set(merged))
        if extra and base is not None:
            noted = getattr(self, '_logged_extra_dlcs', None)
            key = (str(getattr(files, 'overlay', '')), tuple(extra))
            if noted != key:
                self._logged_extra_dlcs = key
                self.flow.log(
                    f'netplay: host X4 has extra active DLC(s) not in the saved recipe ({x4game.dlc_names(extra)}): '
                    'advertising all active DLCs so joiners match'
                )
        merged.update(active)
        return merged

    def sync_active_dlcs(self, master, game, lobby_host, files):
        """After X4 finishes starting/installing (x4_ready), refresh the host's fingerprint and re-upload
        play-recipe.json if the running X4's active DLC set differs from what was uploaded."""
        dlcs = self.effective_dlcs(files)
        self.prepared = self.fingerprint(files)
        if lobby_host is not None:
            lobby_host.prepared = self.prepared
        if master is None or not isinstance(dlcs, dict):
            return
        if dlcs == game.get('uploaded_dlcs'):
            return
        errors = netplay.master_error_types(self.net)
        folder = self.flow.backend.work_folder() / 'upload'
        paths = netkit.upload_files(files, folder, kit=self.config.kit, dlcs=dlcs)
        try:
            master.upload(game['game_id'], game['secret'], netkit.RECIPE, paths[netkit.RECIPE])
            game['uploaded_dlcs'] = dict(dlcs)
            self.flow.log('netplay: updated play-recipe.json on master with host\'s live active DLCs: '
                          + (','.join(sorted(dlcs)) or '-'))
        except errors as error:
            self.flow.log(f'netplay: could not refresh play-recipe.json DLCs on master: {netplay.error_why(error)}')

    def fingerprint(self, files):
        """This game's prepared-game fingerprint (prepfinger.of_session), said in the log; None when it cannot be made
        (the joiners then check against the recipe only, and say that the host sent none)."""
        from . import prepfinger
        t0 = time.monotonic()
        try:
            found = prepfinger.of_session(files, self.config.release)
            dlcs = self.effective_dlcs(files)
            if isinstance(dlcs, dict):
                found = prepfinger.with_dlcs(found, dlcs)
        except Exception as error:   # noqa: BLE001 - the game goes on; the joiners check against the recipe
            perflog.record('host', 'fingerprint', (time.monotonic() - t0) * 1000.0, ok=False, err=type(error).__name__)
            self.flow.log(f'netplay: the prepared game\'s fingerprint could not be made: {type(error).__name__}: {error}')
            return None
        perflog.record('host', 'fingerprint', (time.monotonic() - t0) * 1000.0, ok=True)
        self.flow.log(f'netplay: prepared game {prepfinger.line(found)}')
        return found

    def say_restart(self, files):
        """X4 closing for the session's restart (a story game needs X4 to load the extension after the DLCs) was read as
        a crash (lobbyfix-1, 11 Dec): when X4 must close for this game, the page says so for RESTART_SAY_S first, and
        Cancel then still keeps X4 as it is. Not in a resync's round (its own notice says X4 closes and comes back)."""
        finder = getattr(self.flow.backend, 'restart_why', None)
        if not callable(finder) or getattr(self.config, 'rejoin', None):
            return
        try:
            why = finder(files)
        except Exception as error:   # noqa: BLE001 - not known: the restart is said by its own log rows only
            self.flow.log(f'netplay: whether X4 closes for the session is not known: {type(error).__name__}: {error}')
            return
        if not why:
            return
        self.flow.log(f'netplay: X4 closes once for this game ({why}): the page says so {RESTART_SAY_S} s before')
        self.show('preparing', restart_line(self.request.kind), *RESTART_SAY_LINES,
                  progress={'what': 'session', 'done': 1.0})
        if self.cancelled.wait(RESTART_SAY_S):   # a Cancel now ends the job here: nothing installed, no restart
            self.wanted()
        self.step('X4 closes once for the session')

    def continue_lines(self, saved):
        """The page's lines while a continue is prepared: how long, and (lobbyfix-1) when X4 will close once for it after
        that: a story game's session needs X4 started again (netlobby.LobbyGame.refusal), unless it runs one already."""
        lines = ['Preparing the saved game: about half a minute...']
        story = None
        try:
            rows = self.flow.host_starts.wait(0) if getattr(self.flow, 'host_starts', None) is not None else None
            row = hoststarts.find(rows, saved.get('start')) if rows else None
            story = bool(row['story']) if row else None
        except Exception:   # noqa: BLE001 - not known: the notice before the restart says it then (say_restart)
            story = None
        runs = getattr(self.flow.backend, 'runs_story', None)
        if story and not (callable(runs) and runs()) and not getattr(self.config, 'rejoin', None):
            lines.append(STORY_CLOSE_LINE)
        return lines

    def open_lobby(self, files, public, players=0, opened=(), joinable=False):
        """The host's TCP lobby (same port as UDP relay, netplay.host_address) and the relay's allow list beside it."""
        port = self.config.port
        allow = netlan.AllowList(self.flow.backend.work_folder() / 'allow.txt')
        inbox = getattr(self.flow, 'host_inbox', None)   # the players' records (hostreports.py)
        # The last game's lobby, still taking records: its port is this lobby's now. Every lingering lobby of this
        # process, not only this Flow's: the round after a restart is a new Flow with a new Inbox (netlobby.run_once), and
        # the round before's lobby, left open, took the joiners' connections beside this one (live-27 L3b1, 11 Dec).
        from . import hostreports
        closed = hostreports.stop_lingers()
        if inbox is not None:
            inbox.stop_linger()
        if closed:
            self.flow.log(f'netplay: the last game\'s lobby closed ({closed}): its port is this game\'s lobby now')
        total = files.players if files is not None else int(players)
        open_slots = drop_in(files) if files is not None else tuple(sorted(opened or ()))
        rejoin_slots = rejoin_of(files) if files is not None else (netkit.rejoin_slots_of(total, open_slots) if joinable else ())
        lobby_host = self.take_port(lambda: netlan.GameHost(
            port, total, self.config.release, self.config.kit.kit_id, allow, self.flow.log, public=public,
            host_slot=self.own_slot(), bind=netplay.host_address(self.config)), port)
        self.keys_to(lobby_host)
        lobby_host.places_kept = isinstance(getattr(self.config, 'rejoin', None), dict)   # behind a resync they are its players'
        lobby_host.open_slots = frozenset(open_slots)   # a LAN game's drop-in slots: given after the common load's
        lobby_host.rejoin_slots = frozenset(rejoin_slots)   # a join game: any slot joinable while it runs
        lobby_host.prepared = getattr(self, 'prepared', None)
        lobby_host.mods = (list((files.recipe or {}).get('mods') or [])
                           if files is not None and isinstance(getattr(files, 'recipe', None), dict)
                           else mods.active_record())
        if inbox is not None:   # after the game the lobby takes the players' records for a while (Inbox.linger)
            lobby_host.inbox = inbox
            self.on_end(lambda: self.flow.host_lobby_over(lobby_host))
        else:
            self.on_end(lobby_host.close)
        return lobby_host

    def take_port(self, listen, port):
        """The lobby (`listen`()) on its port, which is one program's alone (netlan.one_listener). Behind a resync the
        ended round's job may still be on its way out with its lobby open: it hands it to the records at its end
        (hostreports), where it is closed here; until then it is waited for, not sat beside."""
        from . import hostreports
        wait = RESYNC_PORT_WAIT_S if self.resync_round() else PORT_WAIT_S
        until, said = time.monotonic() + wait, False
        while True:
            try:
                return listen()
            except OSError as error:
                if time.monotonic() >= until:
                    raise netplay.JobFailed(f'Cannot host: TCP port {port} is taken ({error}).',
                                            'Close the other program or the other launcher that uses it.') from None
                if not said:
                    said = True
                    self.flow.log(f'netplay: TCP port {port} is still taken ({error}): asked again for at most {wait} s')
                    if not self.resync_round():
                        self.show('preparing', f'Waiting for TCP port {port}: another program uses it at the moment...')
            self.sleep(PORT_EVERY_S)
            if hostreports.stop_lingers():
                self.flow.log('netplay: the last game\'s lobby closed now: its port is this game\'s lobby')

    # with the master
    def host_master(self, master, files, lobby_host, name, public, players=0, opened=None, manifest=None):
        port = self.config.port
        tcp_port = port
        errors = netplay.master_error_types(self.net)
        pending = files is None
        total = int(players) if pending else files.players
        opened = tuple(sorted(opened or ())) if pending else drop_in(files)
        only = netplay.relay_only(self.config)   # the host's switch: the server's relay, nothing asked of the router
        # A drop-in game on this PC's own relay in direct mode (netplay.dropin_direct, 11 Dec; the default since 27 Dec):
        # the ports are mapped and probed as for any game; the master still picks its relay when the probe fails.
        own_relay = bool(opened) and netplay.dropin_direct(self.config) and not only
        # a join game (a slot is a slot: rejoin slots in the recipe, join_game_session) runs on this PC's relay only
        joinable = self.join_game(self.legacy) if pending else bool(files.recipe.get('rejoin'))
        rejoin_slots = netkit.rejoin_slots_of(total, opened) if (pending and joinable) else (rejoin_of(files) if not pending else ())
        if joinable and only:
            raise netplay.JobFailed(netplay.SLOTS_RELAY_REFUSAL, netplay.SLOTS_RELAY_HELP)
        line = self.line_beside(master)   # asked beside the rest: about one round trip, nobody waits for it here
        bg_echo = None
        bg_pings = None
        if (opened and not own_relay) or only:   # the master's relay: nothing reaches this PC from outside, no ports to open
            mapping, direct = None, False
            network = {'mode': 'relay', 'mapping': 'none', 'public_ip_known': False}
            if opened:
                network['drop_in'] = len(opened)
            if only:
                network['relay_only'] = True
                self.flow.log('netplay: relay only (the host\'s switch): no port mapping, the game runs through the server\'s relay')
        else:
            if netplay.no_direct():   # a test: as a PC nobody reaches from outside (the master may still pick a virtual LAN)
                self.flow.log('netplay: no port mapping and no probe (the no-direct test switch)')
                mapping, reach = None, {}
            else:
                self.show('preparing', 'Opening the game\'s ports on the router...')
                # Overlap master echo ping & relay site pings with port mapping + reachability probe on cold starts.
                if not self.resync_round() and self.net.get('nat') is not None:
                    bg_echo = {'done': threading.Event(), 'result': None, 'dt': 0.0, 'error': None}
                    bg_pings = {'done': threading.Event(), 'result': None, 'dt': 0.0, 'error': None}

                    def _run_echo():
                        t0 = time.monotonic()
                        try:
                            bg_echo['result'] = self.flow.master_ping(master)
                        except BaseException as err:   # noqa: BLE001
                            bg_echo['error'] = err
                        finally:
                            bg_echo['dt'] = time.monotonic() - t0
                            bg_echo['done'].set()

                    def _run_pings():
                        t0 = time.monotonic()
                        try:
                            bg_pings['result'] = netplay.site_pings(master, self.net, self.flow.log)
                        except BaseException as err:   # noqa: BLE001
                            bg_pings['error'] = err
                        finally:
                            bg_pings['dt'] = time.monotonic() - t0
                            bg_pings['done'].set()

                    threading.Thread(target=_run_echo, name='x4mp-host-echo', daemon=True).start()
                    threading.Thread(target=_run_pings, name='x4mp-host-pings', daemon=True).start()
                mapping, reach = self.ports_and_probe(master, port, tcp_port)
            direct = bool(reach.get('tcp') and reach.get('udp'))
            if joinable and not direct:   # the master would fall back to its relay, which does not run rejoin slots
                self.flow.log('netplay: a join game (every slot joinable while it runs) needs direct mode; the server did '
                              'not reach this PC\'s ports: not hosted through the server\'s relay')
                raise netplay.JobFailed(netplay.SLOTS_RELAY_REFUSAL, netplay.SLOTS_RELAY_HELP)
            network = {'mode': 'direct' if direct else 'relay', 'mapping': mapping_name(mapping, direct),
                       'public_ip_known': bool(reach.get('ip'))}
            if own_relay:
                network['drop_in'] = len(opened)
                self.flow.log('netplay: drop-in slots on this PC\'s own relay when the server reaches it (direct), '
                              'else on the server\'s relay')
        kept = getattr(self, 'net_kept', None)   # resync-net: what this round reuses of the round before (or None)
        if mapping is not None and not direct:
            if kept is not None and kept.firewall is not None:
                allowed = kept.firewall
            else:
                allowed = netplay.firewall_allowed()
            self.net_note(firewall=allowed)
            if allowed is False:
                network['firewall'] = 'blocked'   # no rule for this launcher's Python: the page offers FIREWALL
        if kept is not None and kept.echo is not None:
            known, ping = kept.echo
            self.net_row('echo ping', 0, 'reused')
        elif bg_echo is not None:
            bg_echo['done'].wait()
            if bg_echo['error'] is not None:
                raise bg_echo['error']
            known, ping = bg_echo['result']
            self.net_row('echo ping', bg_echo['dt'], 'redone')
            self.net_note(echo=(known, ping))
        else:
            began = time.monotonic()
            known, ping = self.flow.master_ping(master)
            self.net_row('echo ping', time.monotonic() - began, 'redone')
            self.net_note(echo=(known, ping))
        network['public_ip_known'] = network['public_ip_known'] or known
        if ping is not None:
            network['ping_ms'] = ping
        lan = {'candidates': self.lan_candidates(), 'udp_port': port, 'tcp_port': tcp_port}
        # The connection path (16 Dec): not reached from outside, the master may still run the game on this PC's relay
        # when every joiner reaches it over a virtual LAN (never for want relay or a join game's want direct)
        auto = not joinable and not ((opened and not own_relay) or only)
        vlan = self.vlan_offer(port, tcp_port) if auto and not direct else None
        if vlan:
            network['vlan'] = True
        self.check()
        self.show('preparing', 'Registering the game at the master server...', network=network)
        if kept is not None and kept.pings is not None:
            pings = dict(kept.pings)
            self.net_row('site pings', 0, 'reused')
            perflog.record('host', 'site_pings', 0.0, reused=True, sites=len(pings))
        elif bg_pings is not None:
            bg_pings['done'].wait()
            if bg_pings['error'] is not None:
                raise bg_pings['error']
            pings = bg_pings['result']
            dt = bg_pings['dt']
            self.net_row('site pings', dt, 'redone')
            perflog.record('host', 'site_pings', dt * 1000.0, reused=False, sites=len(pings or ()))
            self.net_note(pings=dict(pings or {}))
        else:
            began = time.monotonic()
            pings = netplay.site_pings(master, self.net, self.flow.log)
            dt = time.monotonic() - began
            self.net_row('site pings', dt, 'redone')
            perflog.record('host', 'site_pings', dt * 1000.0, reused=False, sites=len(pings or ()))
            self.net_note(pings=dict(pings or {}))
        # x4ls server --ping-target (opt-in): a drop-in game asks for the master's measured window (adaptive=True is that
        # ask for a game with open slots, relays.recipe_settings 'measured'), with every site's ping raised to the target:
        # the server alone measures only itself, its players come later and from farther away.
        served = netplay.server_pings(pings) if opened else None
        if served is not None:
            self.flow.log(f'netplay: server game: drop-in window asked for players up to '
                          f'{max(served.values()):g} ms (pings {served})')
        continues_id = str((getattr(self.config, 'rejoin', None) or {}).get('game_id') or '')
        pre = None
        if not pending and self.resync_round():
            match_key = pre_upload_match_key(files, name, public, total, opened, joinable,
                                             self.own_slot(), continues_id, direct, vlan)
            pre = take_pre_upload(match_key, check=self.check,
                                  show=lambda text: self.show('preparing', text, network=network),
                                  log=self.flow.log)
        if pre is not None:
            created = pre.created
            game = pre.game
            self.net_row('create_game', 0.0, 'reused (pre-uploaded)')
            perflog.record('host', 'create_game', 0.0, pending=False, players=total, pre_upload=True)
            game['rejoin'] = isinstance(created, dict) and bool(created.get('rejoin'))
            game['turn_available'] = isinstance(created, dict) and bool(created.get('turn'))
            game['token_address'] = isinstance(created, dict) and bool(created.get('token_address'))
            game['turn_bridge'] = None
            def _close_unused_turn():
                br = game.pop('turn_bridge', None)
                if br is not None:
                    try:
                        br.close()
                    except OSError:
                        pass
            self.on_end(_close_unused_turn)
            game['slots_back'] = isinstance(created, dict) and created.get('rejoin_slots') == 1
            game['name'] = name
            game['summary'] = game_summary(name, public, files)
            self.on_end(lambda: self.end_game(master, game))
            game['beat'] = 'lobby'
            beat = pre.heartbeat
            if beat is not None:
                beat.client = master
                beat.log = self.flow.log
                beat.state = lambda: (game['beat'], self.session_tick())
                beat.on_forgotten = self.server_forgot
            else:
                beat = netplay.Heartbeat(master, game['game_id'], game['secret'], errors, self.flow.log,
                                         state=lambda: (game['beat'], self.session_tick()), on_forgotten=self.server_forgot)
            self.on_end(beat.stop)
            game['heartbeat'] = beat
            self.net_row('upload', 0.0, 'reused (pre-uploaded)')
            perflog.record('host', 'upload_session', 0.0, bytes=pre.uploaded_bytes,
                           packed=pre.packed, delta=bool(getattr(pre, 'uploaded_delta', False)), ok=True, pre_upload=True)
            game['delta_pack'] = bool(getattr(pre, 'uploaded_delta', False))
            game['full_uploaded'] = False
        else:
            if getattr(self, 'not_asked', False):   # while the game made ahead was on its way (ask_master); it came to nothing
                try:
                    self.ask_master(master, master.health)
                except errors as error:
                    self.flow.log(f'netplay: the lobby server is gone behind the resync: {netplay.error_why(error)}')
                    raise ServerGone() from None

            def create():
                waitroom.settled()   # the running game's room had the code: it goes to this game once the room is gone
                own = self.own_slot()
                start_field = ({'gamestart': self.base_start} if (pending and getattr(self, 'base_start', ''))
                               else (game_start_field(files) if not pending else {}))
                adaptive_flag = (not os.environ.get('X4LS_FIXED_WINDOW')) if pending else session.adaptive_window(files.overlay)
                extra = ({'session_pending': True, 'manifest': manifest} if pending
                         else kept_places(master, self.slot_keys()) if self.resync_round() else {})
                return master.create_game(name, public, self.config.release, total, '' if pending else files.sha256,
                                          open_slots=opened,
                                          want='direct' if joinable else 'relay' if (opened and not own_relay) or only else 'auto',
                                          direct={'udp_port': port, 'tcp_port': tcp_port} if direct else None, lan=lan,
                                          adaptive=adaptive_flag or served is not None,
                                          pings=served if served is not None else pings, **start_field,
                                          **({'slot_keys': self.given_keys()} if self.given_keys() else {}),
                                          **({'host_slot': own} if own != 1 else {}), **self.continues(master),
                                          **places_back(rejoin_slots if joinable else (), opened if own_relay and direct else ()),
                                          **({'vlan': vlan} if vlan else {}),
                                          **self.report_save_field(master),
                                          **self.slot_fields(total), **extra)
            began = time.monotonic()
            try:
                try:
                    created = create()
                except errors as error:
                    if self.own_slot() == 1 or 'slot' not in netplay.error_why(error):
                        raise
                    created = None   # a master before 7 Dec: slot_keys of slots 2..N only (below)
                if self.own_slot() != 1 and (not isinstance(created, dict) or created.get('host_slot') != self.own_slot()):
                    # A master before 7 Dec has every host in slot 1: this PC then plays player 1, as before (the page says so).
                    if isinstance(created, dict) and netplay.GAME_ID.fullmatch(str(created.get('game_id') or '')):
                        self.end_game(master, {'game_id': created['game_id'], 'secret': str(created.get('secret') or '')})
                    self.flow.log(f'netplay: the master server is older: this PC hosts as player 1, not as its player {self.own_slot()}')
                    self.older_master = self.own_slot()
                    self.host_slot = 1
                    lobby_host.host_slot = 1
                    self.keys_to(lobby_host)
                    created = create()
            except errors as error:
                raise netplay.JobFailed('The master server did not take the game:', netplay.error_why(error)) from error
            game = checked_created(created)
            dt_create = time.monotonic() - began
            self.net_row('create_game', dt_create, 'redone')
            perflog.record('host', 'create_game', dt_create * 1000.0, pending=bool(pending), players=total)
            game['rejoin'] = isinstance(created, dict) and bool(created.get('rejoin'))   # its relay can restart the game (0.26.3)
            game['turn_available'] = isinstance(created, dict) and bool(created.get('turn'))
            game['token_address'] = isinstance(created, dict) and bool(created.get('token_address'))
            game['turn_bridge'] = None
            def _close_unused_turn():
                br = game.pop('turn_bridge', None)
                if br is not None:
                    try:
                        br.close()
                    except OSError:
                        pass
            self.on_end(_close_unused_turn)
            # a join game's slots joined again while it runs (sync-4): the join resync's players come back through it
            game['slots_back'] = isinstance(created, dict) and created.get('rejoin_slots') == 1
            game['name'] = name
            game['summary'] = (game_summary_pending(name, public, getattr(self, 'base_start', ''), total, opened)
                               if pending else game_summary(name, public, files))
            self.on_end(lambda: self.end_game(master, game))
            game['beat'] = 'lobby'
            beat = netplay.Heartbeat(master, game['game_id'], game['secret'], errors, self.flow.log,
                                     state=lambda: (game['beat'], self.session_tick()), on_forgotten=self.server_forgot)
            self.on_end(beat.stop)
            game['heartbeat'] = beat
            if not pending:
                began = time.monotonic()
                self.upload(master, game, files)
                self.net_row('upload', time.monotonic() - began, 'redone')
            game['delta_pack'] = bool(getattr(self, 'uploaded_delta', False))
            game['full_uploaded'] = False
        self.at_the_server()
        lobby_host.game_id = game['game_id']
        self.flow.game_seen(game['game_id'], self.own_slot(), total, 'host')
        lobby_host.code = game['code']
        self.flow.copy_text = game['code']
        self.hand_out(game)
        self.announce(public, game['code'], name, total)
        watch = netplay.LobbyWatch(master, game['game_id'], game['host_ticket'], errors, self.flow.log)
        self.on_end(watch.stop)
        game.update(master=master, watch=watch, network=network, mapping=mapping, players_max=total,
                    public=public, open=opened, joinable=bool(rejoin_slots),
                    session_pending=pending, manifest=manifest, files=files,
                    continued=getattr(self, 'saved', None) is not None, host_slot=self.own_slot(),
                    names=dict((self.saved or {}).get('names') or {}), older_master=getattr(self, 'older_master', 0),
                    new_slots=self.new_slot_rows(files) if files is not None else {},
                    open_note=getattr(self, 'open_note', ''))
        game['line_changes'] = bool(not direct and not game.get('token_address') and line())
        game['line_silent'] = None if direct else getattr(line, 'silent', None)   # (the probe came in: packets come through)
        if game['line_changes']:
            self.flow.log('netplay: the server\'s relay would not hear this PC\'s X4: with friends in the lobby the game takes '
                          'Cloudflare and keeps no place open; alone it is played on this PC')
        if not pending:
            self.x4_ready()   # X4 started beside the ports, the registration and the upload (x4_beside): ready before the start
            self.sync_active_dlcs(master, game, lobby_host, files)
        with perflog.span('host', 'lobby_wait_to_start', players=total, mode='master'):
            start = self.wait_for_master_start(game, lobby_host, files)
        return start, game

    def continues(self, master):
        """create_game's continues= after a restart after a desync (the old game's id and secret: a master since 0.26.3
        gives the continued game the old one's code); {} otherwise, or with a master client before it."""
        rejoin = getattr(self.config, 'rejoin', None) or {}
        held = code_holder(rejoin)
        if held is None:
            return {}
        import inspect
        try:
            takes = 'continues' in inspect.signature(master.create_game).parameters
        except (TypeError, ValueError, AttributeError):
            takes = False
        return {'continues': held} if takes else {}

    def report_save_field(self, master):
        """create_game's report_save= when the host opted out of save/journal retention (omitted when True or on older
        master clients that do not take the parameter)."""
        checker = getattr(self.flow, 'save_reports_on', None)
        if not callable(checker) or checker():
            return {}
        import inspect
        try:
            takes = 'report_save' in inspect.signature(master.create_game).parameters
        except (TypeError, ValueError, AttributeError):
            takes = False
        return {'report_save': False} if takes else {}

    # resync-net (18 Dec): the timing rows of the host's network set-up and what a resync's next round reuses of it
    def ask_master(self, client, question):
        """The first question to the lobby server in a round (Flow.master). Behind a Resync of one of its games it decides
        more than at a first start: without an answer this PC hosts on the LAN, and the players are parted. It is not asked
        while the game made ahead is there or its save still on the way: the server took that one moments ago, and on a slow
        line the question may wait behind the save (26 Dec, 1 Mbit/s up: 'does not answer', and the host began alone).
        Else it is asked for SERVER_SILENT_S when the others come to this PC's address (its own relay: they find the LAN's
        lobby there), and as long as they look for the game when all they have is its code at the server.
        At a first start it is asked as often as a join's (homecode.ask_again: not by a PC that is not online): one answer
        that came too late made a code that works in the host's home alone. Behind a Resync of a game without the server
        once, as ever: its players come back to this PC's lobby."""
        ended = self.config.rejoin if self.resync_round() else {}
        if not ended.get('secret'):
            return question() if getattr(self.config, 'rejoin', None) else self.ask_patiently(client, question, homecode.ask_again)
        ahead = _PRE_UPLOAD[0]
        if ahead is not None and ahead.game is not None and not ahead.cancelled.is_set() and (ahead.ok or not ahead.done.is_set()):
            self.not_asked = True
            return None
        from .rejoin import REJOIN_WAIT_S
        wait = SERVER_SILENT_S if ended.get('mode') == 'direct' else REJOIN_WAIT_S
        until, said = time.monotonic() + wait, False
        while True:
            try:
                return self.ask_patiently(client, question)
            except netplay.master_error_types(self.net) as error:
                status = int(getattr(error, 'status', 0) or 0)   # 408, 429: too late, too many at once: the server is there
                if 0 < status < 500 and status not in (408, 429) or time.monotonic() >= until:
                    raise
                if not said:
                    said = True
                    self.flow.log(f'netplay: the lobby server does not answer behind the resync ({netplay.error_why(error)}): '
                                  f'asked for about {wait} s, the other players come back through it')
            self.show('preparing', 'The lobby server does not answer yet. The other players come back through it: asking again...',
                      f'For about {max(1, int(until - time.monotonic()))} s more. Cancel stops it.')
            self.sleep(netplay.MASTER_ASK_GAP_S)

    def resync_round(self):
        """True when this round is a resync's next round (config.rejoin: the ended game's id)."""
        return bool((getattr(self.config, 'rejoin', None) or {}).get('game_id'))

    def x4_beside(self, files, legacy, opened):
        """X4 takes or starts with the session on its own thread while this one opens the ports, registers the game at
        the master and uploads the save (resync-net, 18 Dec: a players' resync waited 30 s for X4's menu before its
        first network step). Only for a game through the master (the LAN's lobby has nothing to wait on); None (X4
        installed in line, as before) without the master or with netplay.resync_net off. x4_ready joins it."""
        if not netplay.resync_net(self.config) or not self.config.master_url or (legacy and not opened):
            return None
        job = {'began': time.monotonic(), 'error': None, 'done': threading.Event(), 'seconds': 0.0}

        def install():
            try:
                # the page's progress bar is the network's meanwhile (the ports, the pack, the upload)
                self.flow.backend.install_session(files, lambda done: None, check=self.wanted)
            except BaseException as error:   # noqa: BLE001 - raised again on the job's own thread (x4_ready)
                job['error'] = error
            finally:
                job['seconds'] = time.monotonic() - job['began']
                job['done'].set()

        threading.Thread(target=install, name='x4-beside', daemon=True).start()
        return job

    def x4_ready(self):
        """Waits for X4 started by x4_beside (a cancel ends the wait) and raises what its start raised; rows 'x4 start'
        (its seconds) and 'x4 wait' (how long the network set-up waited for it after its own end)."""
        job = getattr(self, 'x4_job', None)
        if job is None:
            return
        self.x4_job = None
        began = time.monotonic()
        if not job['done'].is_set():
            self.show('preparing', 'Waiting for X4 to start with the session...')
        while not job['done'].wait(0.2):
            self.check()
        self.net_row('x4 start', job['seconds'], 'beside')
        self.net_row('x4 wait', time.monotonic() - began, 'beside')
        if job['error'] is not None:
            raise job['error']
        self.check()

    def net_row(self, step, seconds, how):
        """One timing row: 'resync net: <step> <ms> reused|redone|skipped' (a first start's: 'host net: ...')."""
        word = 'resync net' if self.resync_round() else 'host net'
        self.flow.log(f'{word}: {step} {int(round(max(0.0, seconds) * 1000))} ms {how}')

    def net_note(self, **fields):
        """What this round measured, for the next round of a resync (netkeep.Kept fields)."""
        kept = getattr(self, 'net_keep', None)
        if kept is not None:
            for name, value in fields.items():
                setattr(kept, name, value)

    def line_beside(self, master):
        """netplay.line_check on a thread of its own; what is returned waits for its answer. A resync's next round takes the
        round before's (netkeep)."""
        kept = getattr(getattr(self, 'net_kept', None), 'line', None)
        if kept is not None:
            self.net_note(line=kept)
            return lambda: kept
        ask = netplay.line_beside(master, self.net, self.flow.log)

        def answer():
            changes = ask(LINE_WAIT_S)
            self.net_note(line=changes)
            return changes
        answer.silent = ask.silent
        return answer

    def server_forgot(self):
        """The server does not know this game any more, nor that this PC's ports are open: a Resync's next round has them
        probed again, else a game over the host's own line would go on over the server's relay (25 Dec, a test game)."""
        self.net_note(forgotten=True)
        anew = getattr(self, 'new_code_for', None)
        if callable(anew):
            anew()

    def new_code(self, master, game, info, errors):
        """The server has forgotten this running game, which goes over Cloudflare's relay: its players find the round after a
        Resync by the code alone (nobody reaches this PC), and the old one is dead. The host opens a small private game that
        nobody plays: the Resync's word carries its code (rejoin.where_word), and the next round continues it and so takes
        the code over (the server's continued_code). Somebody who joins it in between is sent to look the code up again."""
        with NEW_CODE_LOCK:   # the heartbeat's thread and the Resync's word
            if game.get('new_code') == 'told':
                return   # its end was ours
            try:
                master.heartbeat(game['game_id'], game['secret'], tick=0, state='session')
                return   # the other thread was here before
            except errors as error:
                if getattr(error, 'status', 0) != 404:
                    return
            try:
                own = self.own_slot()
                new = checked_created(master.create_game(info['name'] or 'X4', False, self.config.release, info['players'], '0' * 64,
                                                         want='relay', **({'host_slot': own} if own != 1 else {})))
            except (*errors, netplay.JobFailed) as error:
                self.flow.log(f'netplay: no new code for this game ({netplay.error_why(error)}): after a Resync the other players '
                              'need the code the host\'s page then shows')
                return
            for part in (game, info):
                part.update({key: new[key] for key in ('game_id', 'code', 'secret')})
            game.update(host_ticket=new['host_ticket'], new_code='open')
            beat = game.get('heartbeat')
            if beat is not None:
                beat.moved(new['game_id'], new['secret'])
            self.flow.log('netplay: the lobby server gave this game a new code: a Resync takes every player along by it')

    def ports_and_probe(self, master, port, tcp_port):
        """(mapping or None, the master's probe answer). A resync's next round takes the round before's (netkeep) after
        one cheap check (the mapping renewed once; no mapping: the search found nothing then and is not repeated); a
        failed check, a first start or resync_net off: mapped and probed again."""
        from . import netkeep
        on = netplay.resync_net(self.config)
        self.net_kept = None
        kept = netkeep.take((port, tcp_port)) if on else None
        if kept is not None and not self.resync_round():
            kept.drop()   # a new game: its own set-up, as before
            kept = None
        if kept is not None:
            began = time.monotonic()
            ok = kept.check()
            if ok:
                dt = time.monotonic() - began
                self.net_row('port mapping', dt, 'reused' if kept.mapping is not None else 'skipped')
                perflog.record('host', 'port_mapping', dt * 1000.0, reused=True, mapped=kept.mapping is not None)
                fresh, dt = None, 0.0
                if kept.probe_old():   # a session of an hour: the server's record of the probe runs out, asked again
                    began = time.monotonic()
                    fresh = self.reachable(master, port, tcp_port)
                    dt = time.monotonic() - began
                if fresh:   # {}: the request failed (a lost line, a busy server): the kept answer stands
                    kept.reach, kept.probed, kept.forgotten = dict(fresh), kept.clock(), False
                self.net_row('probe', dt, 'redone' if fresh else 'reused')
                perflog.record('host', 'net_probe', dt * 1000.0, reused=not fresh,
                               direct=bool((kept.reach or {}).get('tcp') and (kept.reach or {}).get('udp')))
                self.adopt_net(kept, reused=True)
                return kept.mapping, dict(kept.reach)
            self.flow.log('resync net: the kept port mapping did not renew: mapped and probed again')
            kept.drop()
        nat_mod = self.net.get('nat')
        cache_key = _nat_cache_key(nat_mod, port, tcp_port) if (on and nat_mod is not None) else None
        if cache_key is not None:
            now_m = time.monotonic()
            with _NAT_NEGATIVE_CACHE_LOCK:
                cached_entry = _NAT_NEGATIVE_CACHE.get(cache_key)
            if cached_entry is not None and now_m - cached_entry[0] <= NAT_NEGATIVE_CACHE_TTL_S:
                cached_reach = dict(cached_entry[1])
                self.net_row('port mapping', 0.0, 'cached')
                self.net_row('probe', 0.0, 'cached')
                perflog.record('host', 'port_mapping', 0.0, reused=True, cached=True, mapped=False)
                perflog.record('host', 'net_probe', 0.0, reused=True, cached=True, direct=False)
                self.adopt_net(netkeep.Kept((port, tcp_port), None, None, self.mapping_release, reach=cached_reach))
                return None, cached_reach
        began = time.monotonic()
        mapping, stop = self.map_ports(port, tcp_port, keep=on)
        dt_map = time.monotonic() - began
        self.net_row('port mapping', dt_map, 'redone')
        perflog.record('host', 'port_mapping', dt_map * 1000.0, reused=False, mapped=mapping is not None)
        began = time.monotonic()
        reach = self.reachable(master, port, tcp_port)
        dt_probe = time.monotonic() - began
        self.net_row('probe', dt_probe, 'redone')
        direct = bool(reach.get('tcp') and reach.get('udp'))
        perflog.record('host', 'net_probe', dt_probe * 1000.0, reused=False, direct=direct)
        if cache_key is not None:
            with _NAT_NEGATIVE_CACHE_LOCK:
                if mapping is None and not direct:
                    _NAT_NEGATIVE_CACHE[cache_key] = (time.monotonic(), dict(reach))
                else:
                    _NAT_NEGATIVE_CACHE.pop(cache_key, None)
        if on:
            self.adopt_net(netkeep.Kept((port, tcp_port), mapping, stop, self.mapping_release, reach=reach))
        return mapping, reach

    def mapping_release(self, mapping):
        release_mapping(mapping, self.flow.log)

    def adopt_net(self, kept, reused=False):
        """This round's set-up (reused: the round before's, its echo, pings and firewall verdict taken too): parked for a
        resync's next round when this round ends for a resync (netkeep.park), else released at once, as before."""
        self.net_keep = kept
        if reused:
            self.net_kept = kept
        self.on_end(lambda: self.end_net(kept))

    def end_net(self, kept):
        from . import netkeep, rejoin
        info = getattr(self.flow, 'session_info', None) or {}
        try:
            follows = bool(rejoin.next_round(info.get('result'), info.get('rejoin')))
        except Exception:   # noqa: BLE001 - unknown: released as before
            follows = False
        if follows:
            netkeep.park(kept, log=self.flow.log)
            self.flow.log('resync net: the port mapping and the probe kept for the resync\'s next round')
        else:
            kept.drop()

    def map_ports(self, port, tcp_port, keep=False, extra_tcp_ports=()):
        """(mapping or None, the event that stops its renewal or None). keep: the mapping is not released at the job's
        end (the caller parks it for a resync's next round: netkeep)."""
        nat = self.net.get('nat')
        if nat is None:
            return None, None
        try:
            if extra_tcp_ports:
                try:
                    mapping = nat.map_ports(port, tcp_port, lease=MAPPING_LEASE_S, log=self.flow.log,
                                            extra_tcp_ports=extra_tcp_ports)
                except TypeError:
                    mapping = nat.map_ports(port, tcp_port, lease=MAPPING_LEASE_S, log=self.flow.log)
            else:
                mapping = nat.map_ports(port, tcp_port, lease=MAPPING_LEASE_S, log=self.flow.log)
        except OSError as error:
            self.flow.log(f'netplay: no port mapping: {error}')
            return None, None
        if mapping is None:
            return None, None
        stop = threading.Event()
        if not keep:
            self.on_end(lambda: release_mapping(mapping, self.flow.log))
            self.on_end(stop.set)
        nat.keep_mapped(mapping, stop)
        self.flow.log(f'netplay: ports mapped by {mapping.method}: UDP {mapping.udp_port}, TCP {mapping.tcp_port}')
        return mapping, stop

    def reachable(self, master, port, tcp_port):
        """The master's probe of this PC's ports (TCP connect to the lobby, one UDP datagram to the relay's port)."""
        nat = self.net.get('nat')
        if nat is None:
            return {}
        errors = (ValueError, TypeError) + netplay.master_error_types(self.net)
        try:
            answer = nat.reachable(master, port, tcp_port)
        except errors as error:
            self.flow.log(f'netplay: the reachability probe failed: {netplay.error_why(error)}')
            return {}
        return answer if isinstance(answer, dict) else {}

    def vlan_offer(self, port, tcp_port):
        """This PC's virtual-LAN addresses for the master (docs/NETPLAY.md "The connection path"): {candidates, udp_port,
        tcp_port, kinds}, or None (switched off, none found). kinds is one per candidate (the master keeps a site-range
        candidate only beside a named adapter kind). A site-range address only of a virtual-LAN adapter
        (netifs.virtual_addresses); never one of the test switch's; at most VLAN_OFFER_MAX."""
        offer = _vlan_offer_for(self.config, self.net, port, tcp_port, self.flow.log)
        if offer:
            self.flow.log(f'netplay: virtual LAN offered to the joiners ({", ".join(dict.fromkeys(offer["kinds"]))}; '
                          f'{len(offer["candidates"])} address(es)): the game runs on this PC\'s relay when every joiner '
                          'reaches it there')
        return offer

    def lan_candidates(self):
        """Every usable IPv4 address of every up interface (netifs.addresses): the LAN candidates of this host."""
        netifs = self.net.get('netifs')
        if netifs is None:
            return [lobby.local_address()]
        try:
            rows = netifs.addresses()
        except OSError as error:
            self.flow.log(f'netplay: the interfaces could not be listed: {error}')
            return [lobby.local_address()]
        found = [str(row.get('ip')) for row in rows if isinstance(row, dict) and netplay.session.IPV4.fullmatch(str(row.get('ip')))]
        return list(dict.fromkeys(found)) or [lobby.local_address()]

    def upload(self, master, game, files):
        errors = netplay.master_error_types(self.net)
        folder = self.flow.backend.work_folder() / 'upload'
        dlcs = self.effective_dlcs(files)
        paths = netkit.upload_files(files, folder, kit=self.config.kit, log=self.flow.log, dlcs=dlcs)
        game['uploaded_dlcs'] = dict(dlcs) if isinstance(dlcs, dict) else None
        cap = save_cap(game.get('file_caps'))
        original_save = Path(paths[netkit.SESSION_SAVE])
        saved = original_save.stat().st_size
        self.uploaded_delta = False
        paths[netkit.SESSION_SAVE] = self.save_for_upload(paths[netkit.SESSION_SAVE], saved, cap, folder, files=files)
        size = sum(Path(path).stat().st_size for path in paths.values())
        plain = f'Uploading the session for the other players ({size >> 20} MB)...'
        self.show('preparing', plain)
        sent = 0
        upload_t0 = time.monotonic()
        packed_save = Path(paths[netkit.SESSION_SAVE]).name != netkit.SESSION_SAVE
        used_delta = bool(self.uploaded_delta)
        try:
            for name, path in paths.items():
                self.check()
                try:
                    words = resyncline.sending(sent, size, host=False)
                    after = resyncline.round_after(self.config)
                    with resyncline.Ticker(lambda text: self.show('preparing', text, plain), words, on=after) as ticker:
                        def on_its_way():
                            ticker.words = resyncline.ON_ITS_WAY
                            self.show('preparing', resyncline.line(ticker.words, on=after) or f'{ticker.words}.', plain)
                        seconds = self.send_file(master, game, name, path, errors, on_its_way)
                    sent += Path(path).stat().st_size
                    if name == netkit.SESSION_SAVE:
                        note_uplink(Path(path).stat().st_size, seconds)
                except errors as error:
                    perflog.record('host', 'upload_session', (time.monotonic() - upload_t0) * 1000.0,
                                   bytes=sent, packed=packed_save, delta=used_delta, ok=False, err=type(error).__name__)
                    if name == netkit.SESSION_SAVE and getattr(error, 'code', '') == 'too_large':
                        raise netplay.JobFailed(*too_large_lines(saved, Path(path).stat().st_size, None),
                                                f'The server says: {netplay.error_why(error)}') from None
                    raise netplay.JobFailed(f'The upload of {name} failed:', netplay.error_why(error)) from error
            perflog.record('host', 'upload_session', (time.monotonic() - upload_t0) * 1000.0,
                           bytes=sent, packed=packed_save, delta=used_delta, ok=True)
        finally:
            if Path(paths[netkit.SESSION_SAVE]) != original_save:
                Path(paths[netkit.SESSION_SAVE]).unlink(missing_ok=True)
            (folder / savepack_name()).unlink(missing_ok=True)
            self.pack_job = None   # its file is gone: a session made again under the same name is packed again

    def send_file(self, master, game, name, path, errors, on_its_way=None):
        """One session file to the server (send_again). Returns the seconds of the try that arrived."""
        return send_again(master, game, name, path, errors, self.flow.log, self.check, on_its_way)

    def upload_full_fallback(self, master, game, files):
        """A joiner lacked the previous round's base save for delta unpack: pack and upload the full session save
        under session-save.xml.gz so the master replaces it in-lobby and wakes the joiner's poll."""
        from . import savepack
        errors = netplay.master_error_types(self.net)
        folder = self.flow.backend.work_folder() / 'upload'
        folder.mkdir(parents=True, exist_ok=True)
        save_path = Path(files.snapshot)
        saved = save_path.stat().st_size
        cap = save_cap(game.get('file_caps'))
        full_path = folder / (savepack_name() + '.full')
        upload_path = save_path
        try:
            if saved > cap or pack_wanted(saved):
                job = savepack.PackJob(save_path, full_path, preset=pack_preset(netplay.resync_net(self.config)))
                self.on_end(job.stop)
                try:
                    packed, _ = job.wait(self.check)
                    if packed.stat().st_size < saved or saved > cap:
                        upload_path = packed
                except savepack.PackError as error:
                    if saved > cap:
                        raise netplay.JobFailed(*too_large_lines(saved, None, cap),
                                                f'It cannot be packed smaller: {error}.') from None
                    self.flow.log(f'netplay: full fallback save is not packed ({error}): uploaded as it is')
            seconds = self.send_file(master, game, netkit.SESSION_SAVE, upload_path, errors)
            size = upload_path.stat().st_size
            self.flow.log(f'netplay: uploaded full session save ({size} bytes in {seconds:.1f} s) '
                          'for a joiner without the previous round\'s base save')
            game['delta_pack'] = False
            game['full_uploaded'] = True
        except errors as error:
            self.flow.log(f'netplay: full save fallback upload failed: {netplay.error_why(error)}')
        finally:
            full_path.unlink(missing_ok=True)

    def early_pack(self, files):
        """A PackJob for the session save when it will go to a master packed (pack_wanted), started now: its seconds
        overlap X4's start, the ports and the registration (a resync's restart takes this path too). Reuses a PackJob
        already started by prepare_ahead when present, and skips starting a second pack if a matching PreUpload is
        already packing/uploading this save. None otherwise."""
        from . import savepack
        if not self.config.master_url:
            return None
        if self.resync_round() and pre_upload_covers(files.snapshot):
            return None
        ahead_job = netkit.take_pack_ahead(files.snapshot)
        if ahead_job is not None:
            self.on_end(ahead_job.stop)
            self.flow.log('resync: reusing the continued save pack started ahead beside the leave')
            return ahead_job
        try:
            size = Path(files.snapshot).stat().st_size
        except (OSError, TypeError):
            return None
        if not pack_wanted(size):
            return None
        folder = self.flow.backend.work_folder() / 'upload'
        folder.mkdir(parents=True, exist_ok=True)
        preset = pack_preset(netplay.resync_net(self.config))
        if preset != savepack.XZ_PRESET:
            self.net_row(f'pack preset {preset} (uplink {UPLINK["bps"] * 8 / 1e6:.1f} Mbit/s)', 0, 'slow uplink')
        job = savepack.PackJob(files.snapshot, folder / savepack_name(), preset=preset)
        self.on_end(job.stop)
        return job

    def save_for_upload(self, save, size, cap, folder, files=None):
        """The session save as it goes to the master: packed for the transport (savepack: the joiners unpack the very
        same bytes) when it is larger than PACK_OVER or the server's cap, else itself. A save that cannot be packed
        exactly goes as it is when it fits (one log line); JobFailed with the sizes and the limit when it does not fit
        either way."""
        from . import savepack
        if size <= cap and not pack_wanted(size):
            return save
        job = getattr(self, 'pack_job', None)
        if job is None or job.source != Path(save):
            job = savepack.PackJob(save, Path(folder) / savepack_name(),
                                   preset=pack_preset(netplay.resync_net(self.config)))
            self.on_end(job.stop)
            self.pack_job = job
        if not job.finished.is_set():
            self.show('preparing', *resyncline.with_line(resyncline.YOU_PACKING,
                                                         f'Packing the saved game for upload ({mib(size)})...',
                                                         on=resyncline.round_after(self.config)),
                      progress={'what': 'pack', 'done': job.done})
        resync_row(self.flow.log, 'pack_wait' if not job.finished.is_set() else 'pack_ready')
        try:
            with resyncline.Ticker(lambda text: self.show('preparing', text, f'Packing the saved game for upload '
                                                          f'({mib(size)})...', progress={'what': 'pack', 'done': job.done}),
                                   resyncline.YOU_PACKING, on=resyncline.round_after(self.config)):
                packed, header = job.wait(self.check, lambda done: self.progress('pack', done))
            resync_row(self.flow.log, 'packed')
        except savepack.PackError as error:
            if size <= cap:
                self.flow.log(f'netplay: the session save is not packed ({error}): uploaded as it is')
                return save
            raise netplay.JobFailed(*too_large_lines(size, None, cap), f'It cannot be packed smaller: {error}.') from None
        packed_size = packed.stat().st_size
        is_delta = isinstance(header, dict) and header.get('format') == savepack.DELTA_FORMAT
        self.flow.log(f'netplay: the session save ({size} bytes; the master takes at most {cap}) '
                      + ('delta-packed' if is_delta else 'packed')
                      + f' to {packed_size} bytes in {job.seconds:.1f} s on its own thread')
        if packed_size >= size and size <= cap:
            packed.unlink(missing_ok=True)
            return save
        if packed_size > cap:
            packed.unlink(missing_ok=True)
            raise netplay.JobFailed(*too_large_lines(size, packed_size, cap))
        self.uploaded_delta = is_delta
        return packed

    def announce(self, public, code, name, players):
        """A public game is announced on every network this PC is on (landisco); a private one is not, nor a server's, whose
        players all come over the lobby server's relay: it listens to its own PC alone (netplay.host_address)."""
        landisco = self.net.get('landisco')
        if not public or landisco is None or not self.config.lan_discovery or netplay.host_address(self.config) == '127.0.0.1':
            return None
        try:
            announcer = landisco.Announcer(self.config.release, code or '-', name, self.config.port, 1, players)
            announcer.start()
        except OSError as error:
            self.flow.log(f'netplay: no LAN announcement: {error}')
            return None
        self.on_end(announcer.stop)
        self.announcer = announcer
        return announcer

    def wait_for_master_start(self, game, lobby_host, files):
        """hosting: the players come (the master's lobby); the host's START starts it once every player is ready (1 Dec:
        a full game no longer starts by itself; a test rig's config.auto_start does); the master's start."""
        master = game['master']
        watch = game['watch']
        asked_start = 0.0
        while True:
            self.check()
            answer = watch.latest()
            if watch.gone():
                raise netplay.JobFailed('The master server no longer holds this game.')
            players = netplay.player_rows(answer, [{'slot': self.own_slot(), 'ready': True, 'host': True}])
            if game.get('delta_pack') and not game.get('full_uploaded') and files is not None:
                need = [row for row in players if not row.get('host')
                        and str(((row.get('step') or {}).get('why') or '')).startswith(NEED_FULL_PREFIX)]
                if need:
                    self.flow.log(f'netplay: player {need[0]["slot"]} lacks the previous round\'s save for delta unpack: '
                                  'uploading the full session save')
                    self.upload_full_fallback(master, game, files)
            lobby_host.checkin_slots = {row['slot'] for row in players if not row['host']}
            self.friends_at_home(players)
            self.nobody_waits_for(game, players, lobby_host)
            self.rejoin_waiting({row['slot'] for row in players}, game['players_max'])
            lobby_host.poll()
            self.update_announcer(len(players))
            self.gone_behind_start(game, lobby_host, players, netplay.away_rows(answer))
            self.friends_gone(game, players, netplay.away_rows(answer))
            self.say_failed_joins(game, netplay.away_rows(answer))
            # the common load's slots (all but the drop-in ones) must be ready; the drop-in players join later
            came = self.came_behind_start(game, players)
            others = [row for row in players if not row['host'] and (row['slot'] not in game['open'] or row in came)]
            ready = [row for row in others if row['ready']]
            all_joined_ready = all(row['ready'] for row in others)
            full = not came and (len(ready) == game['players_max'] - len(game['open']) - 1
                                 or self.enough_here(game, len(ready), len(others)))
            if (not full and game.get('continued') and not game['open'] and not game.get('start_asked')
                    and self.all_back(missing_slots(players, game['players_max'], game['open']), all_joined_ready,
                                      netplay.away_rows(answer))):
                game['start_asked'] = True   # the round after a resync: everyone of the ended round is back and ready
            start = (answer or {}).get('start')
            if start:
                game['here'] = [row['slot'] for row in players]
                return self.master_start(netplay.checked_start(start), game, lobby_host, files)
            command = self.command()
            if command is not None and command.kind == 'LEAVE':
                raise netplay.Cancelled()
            if command is not None and command.kind == 'KICK':
                self.kick(game, None, command.slot)
            game['host_move'] = (answer or {}).get('host_move') is True   # a master since 11 Dec (slotui-1)
            if command is not None and command.kind == 'MOVE':
                self.move(game, None, command.slot, command.to)
            self.log_lobby(game, players)
            pending = self.takeovers(game, players, command, lobby_host, (answer or {}).get('stamp'))
            if pending:   # factions: a company changes hands only by the host's Allow (names-1)
                game['start_asked'] = False
                resync_row(self.flow.log, 'takeover_pending')
            if came and not pending and all(row['ready'] for row in came) and (answer or {}).get('stamp', 0) >= game.get('remade_stamp', 0):
                remade = self.make_room(game, lobby_host, came, (answer or {}).get('players'))   # made again with them, as at the Start
                if remade is not None:
                    files = remade
                    self.upload(master, game, files)
                    self.read_remade_stamp(master, game)
                continue
            if full:
                resync_row(self.flow.log, 'all_ready')
            # Partial lobby start:
            # - With seamless hot-join on a fresh lobby-first game, host can start immediately with whoever is ready
            #   (even alone): unfilled slots up to players_max are promoted to dormant open hot-join slots on Start.
            # - Otherwise, any game without drop-in/rejoin slots may start with unfilled slots parked via stand_in
            #   once every joined player is ready. A prepared kit skips session_pending, so count its explicit
            #   later places here too, without relaxing the required starting party.
            auto_open = (self.opens_places() and not game.get('continued') and self.own_slot() == 1
                         and bool(game.get('session_pending')) and not game.get('joinable')
                         and not (game.get('line_changes') and others))
            # The safe way to join: the host begins alone, his friends come in by the waiting room (in_session).
            later_start = self.begins_without(game, len(ready), len(others))
            alone_ok = self.safe_way() and not others and bool(game.get('session_pending') or game.get('made_alone') or later_start)
            partial_ok = ((not game['open'] and not game.get('joinable') and all_joined_ready
                           and (bool(game.get('continued')) or bool(others) or alone_ok))
                          or (auto_open and all_joined_ready))
            if partial_ok and not pending and later_start:
                game['start_asked'] = True
            game['late_joins'] = self.late_joins(game)
            late = () if full or pending else self.places_to_open(
                game, missing_slots(players, game['players_max'], game['open']), all_joined_ready, others)
            if ((command is not None and command.kind == 'START' and not pending and (full or partial_ok or auto_open or late))
                    or self.start_after_due(game, netplay.away_rows(answer), {row['slot'] for row in players})):
                game['start_asked'] = True
            if late and game.get('start_asked'):
                remade = self.open_places(game, lobby_host, late, (answer or {}).get('players'))
                if remade is not None:
                    files = remade
                    self.upload(master, game, files)
                    self.read_remade_stamp(master, game)
                continue
            short = bool(not full and partial_ok and game.get('start_asked') and not pending)
            game['stand_in'] = () if auto_open else (missing_slots(players, game['players_max'], game['open']) if short else ())
            if short and not others and not game['open'] and not auto_open and not game.get('session_pending'):
                # The host alone (a continued game nobody else came to): its own relay on this PC, every other
                # player parked; no network and no master needed.
                return self.alone_start(game, lobby_host, files)
            go = game.get('start_asked') or (full and getattr(self.config, 'auto_start', False))
            go = go and not pending
            retry_wait = 2.0 if game.get('start_retry') else START_ANSWER_WAIT_S
            if ((full or short) and go and time.time() - asked_start > retry_wait
                    and not self.vlan_hold(game, lobby_host)):
                if game.get('session_pending'):
                    self.build_pending_session(game, lobby_host, answer)
                    files = game.get('files') or files
                elif self.card_round(game, lobby_host, answer):   # the players' own custom starts: the session made again
                    files = game.get('files') or files
                else:
                    if game.get('line_changes') and game['open'] and len(players) == 1:   # the server's relay would not hear it
                        return self.alone_start(game, lobby_host, files)
                    asked_start = time.time()
                    resync_row(self.flow.log, 'start_asked')
                    outcome = self.ask_start(master, game, lobby_host)
                    game['start_retry'] = (outcome == 'retry')
            can = not pending and (full or partial_ok or bool(late))
            self.show('hosting', *homecode.with_note(game, [*gone_lines(game), *hosting_lines(game, players, full)]),
                      *takeover_lines(pending), code=game['code'], code_note=game.get('code_note'),
                      public=game['public'], takeovers=pending or None,
                      host=True, can_start=can, network=game['network'], players=self.named_rows(players),
                      game=game.get('summary'), away=netplay.away_rows(answer) or None,
                      slot_info=getattr(lobby_host, 'slot_info', None) or None, slot_move=bool(game.get('host_move')),
                      late_joins=game['late_joins'], **host_notice(game))
            self.sleep(LOOP_S)

    def came_behind_start(self, game, players):
        """The rows of the players who came while the session was being made, behind the Start (up to two minutes for a new
        start): each sits on a place this Start had given away as a drop-in slot. The server starts no game with a player
        on an open place, so the launcher asked again and again and both sides waited for good (26 Dec)."""
        given = () if game.get('session_pending') else game.get('auto_open_promoted') or ()
        return [row for row in players if not row['host'] and row['slot'] in given]

    def gone_behind_start(self, game, lobby_host, players, away):
        """The only other player at the Start of a new game left before it began (or was removed) while the session was made
        or fetched: it is made for them, nobody else can have their place, and the host waited for good, unable to start
        (26 Dec). After GONE_WAIT_S the lobby is as before the Start: who comes has a place, and the host presses Start
        again, not this: they may not want to begin alone. Whose launcher said that it is on its way back (its X4 starts
        again) is not gone. With others there the game starts without who left: stand_in, or beside an open place, where the
        relay parks nobody (OPEN_NEEDS_ALL), made once more with their place open too. True: the lobby is open again."""
        gone, others = (), any(not row['host'] for row in players)
        if game.get('made_at_start') and not game.get('session_pending') and (game['open'] or not others):
            coming = {row['slot'] for row in away or () if isinstance(row, dict) and isinstance(row.get('slot'), int)
                      and (row.get('step') or {}).get('what') not in (None, 'error')}
            gone = tuple(k for k in missing_slots(players, game['players_max'], game['open']) if k not in coming)
        if not gone:
            game['gone_since'] = None
            return False
        if game.get('gone_since') is None:
            game['gone_since'] = time.monotonic()
        if time.monotonic() - game['gone_since'] < GONE_WAIT_S:
            return False
        lobby_host.session_pending = game['session_pending'] = True
        game['gone_since'], game['made_at_start'] = None, False
        self.flow.log(f'netplay: player(s) {", ".join(map(str, gone))} left while the game was being made: '
                      + ('it is made again without them' if others else 'the lobby waits for the host\'s Start again'))
        if others:
            game['start_asked'] = True
            return True
        given = game.get('auto_open_promoted') or ()
        game['open'], game['auto_open_promoted'] = tuple(k for k in game['open'] if k not in given), ()
        lobby_host.open_slots = frozenset(game['open'])
        game['start_asked'] = game['start_retry'] = False
        game['gone_note'] = gone
        return True

    def say_failed_joins(self, game, away):
        """The log keeps why a join failed (netjoin.failing), each word once: the page shows it only for as long as it is new."""
        said = game.setdefault('failed_joins', {})
        for row in away or ():
            step = row.get('step') or {} if isinstance(row, dict) else {}
            if step.get('what') == 'error' and said.get(row.get('slot')) != step.get('why'):
                said[row.get('slot')] = step.get('why')
                self.flow.log(f"netplay: the join of player {row.get('slot')} failed: {step.get('why') or 'no reason given'}")

    def friends_at_home(self, players):
        """The round after a resync, before its start: a friend the waiting room did not know got a place nobody had sat in
        (rejoin.new_friends), and his own launcher, which knows him by its saves, took his old place back (netjoin.claim_own_place).
        From then on he is waited for where he sits, and the place the host had given him is one nobody plays, parked as in the
        round before. (31 Dec: a server and its one friend, both ready, stood START_AFTER_S for a place nobody was on his way to.)
        So it is with a friend the room knew by a place that his own launcher knows better ('back': he changed his place once).
        He is known by the key of his name, as in the room. One who sits there gives back one place: of two friends with the
        same name the other is still waited for. So is who sits in a place where the host waits for somebody else."""
        again = getattr(self.config, 'rejoin', None) or {}
        friends, parked = dict(again.get('friends') or {}), set(self.parked_before())
        back = dict(again.get('back') or {})
        here = {row['slot']: savedgames_key(row.get('name') or '') for row in players if not row['host']}
        for place, expected in sorted({**{k: {'key': key} for k, key in back.items()}, **friends}.items()):
            own = next((k for k, key in sorted(here.items()) if key and key == expected.get('key') and k in parked), None)
            if int(place) in here or own is None or self.name_of_another(own, expected.get('key')):
                continue
            if place in friends:
                one = friends.pop(place)
                friends[str(own)] = dict(one, start='', card=None)   # (what he brought was for a new place: his own has its ship)
            else:
                back[str(own)] = back.pop(place)
            parked = parked - {own} | {int(place)}
            self.flow.log(f'netplay: the friend for place {place} sits in place {own}, which he had before: nobody is waited for '
                          f'in place {place}')
            self.config.rejoin = dict(again, friends=friends, back=back, parked=sorted(parked))

    def friends_gone(self, game, players, away, lan=None):
        """The round after a resync, before its start: a friend out of the waiting room (rejoin.new_friends) gave up while it
        was loading, or never came. Nobody else waits for him: his place is behind the save's players and nothing else is on
        it, so the game is made once more without it, at the server too (its relay takes only the number of players the game
        was made for). The others follow its code (netjoin.game_replaced). One on a place of the save's is left out as any
        player is (start_after_due, stand_in)."""
        rejoin_info = getattr(self.config, 'rejoin', None) or {}
        had = int((getattr(self, 'saved', None) or {}).get('players') or 0)
        friends = {int(k): one for k, one in (rejoin_info.get('friends') or {}).items() if int(k) > had}
        if not (friends and had) or game.get('session_pending'):   # (friends are named only behind a resync; a LAN round has no game_id)
            return
        now, seen = time.monotonic(), game.setdefault('friends_seen', {})
        since = game.setdefault('friends_since', now)
        rows = {row['slot']: row for row in players}
        coming = {row['slot'] for row in away or () if isinstance(row, dict) and (row.get('step') or {}).get('what') not in (None, 'error')}
        gone = []
        for k in friends:
            row = rows.get(k)
            if row is not None:   # here: ready, or it moves on
                step = 'ready' if row.get('ready') else json.dumps(row.get('step') or {}, sort_keys=True, default=str)
                if seen.get(k, (None,))[0] != step or step == 'ready':
                    seen[k] = (step, now)
                elif now - seen[k][1] > FRIEND_STILL_S:
                    self.flow.log(f'netplay: player {k}, the friend who joins, has not moved on for {FRIEND_STILL_S} s')
                    self.kick(game, lan, k)
                    gone.append(k)
            elif k in coming:
                seen[k] = ('coming', now)
            elif now - (seen[k][1] if k in seen else since) > (GONE_WAIT_S if k in seen else FRIEND_COMES_S):
                gone.append(k)
        if gone:
            self.go_on_without(game, gone, rejoin_info, friends, lan)

    def go_on_without(self, game, gone, rejoin_info, friends, lan=None):
        """The same round again, as the next job of this launcher, for the friends who are left."""
        had = int(self.saved['players'])
        left = [k for k in sorted(friends) if k not in gone]
        places = {k: had + 1 + n for n, k in enumerate(left)}
        self.flow.log(f'netplay: player(s) {", ".join(map(str, sorted(gone)))}, who wanted to join, gave up: the game is made again for '
                      'those who are here')
        starts = dict(getattr(self.request, 'starts', ()) or ())
        request = replace(self.request, players=had + len(left) if left else 0,
                          starts=tuple((places[k], starts[k]) for k in left if starts.get(k)))
        kept = {k: one for k, one in (rejoin_info.get('friends') or {}).items() if int(k) <= had}
        self.config.rejoin = dict(rejoin_info, friends={**kept, **{str(places[k]): friends[k] for k in left}},
                                  parked=[k for k in rejoin_info.get('parked') or () if int(k) not in places.values()])
        if game.get('master') is not None:
            self.config.rejoin['code_holder'] = {'game_id': game['game_id'], 'secret': game['secret']}
            self.keep_code(game['master'], game)
        if lan is not None:
            lan.tell_again()
            time.sleep(0.5)   # the word leaves before the lobby closes
        self.begun = True   # (tell_not_continued: it is continued, by the next job)
        self.flow.unwinding = self   # which waits until this one has given its game up
        self.flow.begin(request)
        raise netplay.Cancelled()

    def make_room(self, game, lobby_host, came, rows=None):
        """The places of `came` are the common load's again; the Start, already asked for, makes the session once more
        (build_pending_session). At most once for each player who comes: who is in the new session is not on an open place.
        A continued game (open_places) is made from its save here, and its files come back: build_pending_session makes a
        new game."""
        slots = {row['slot'] for row in came}
        self.flow.log(f'netplay: player(s) {", ".join(map(str, sorted(slots)))} came while the session was being made: it is '
                      'made again, and they load with everybody')
        if game.get('continued'):
            game['auto_open_promoted'] = tuple(k for k in game['auto_open_promoted'] if k not in slots)
            return self.take_continued(game, lobby_host, self.continued_files(game, {*game['open']} - slots, rows))
        game['open'] = game['auto_open_promoted'] = tuple(k for k in game['open'] if k not in slots)
        lobby_host.open_slots = frozenset(game['open'])
        game['session_pending'] = game['start_asked'] = True

    def enough_here(self, game, ready, joined):
        """True when the players of the common load are here and ready in a lobby whose drop-in places are fixed at Start
        (run_lobby_first, later_places): everyone who joined is ready, and no more places than those are empty."""
        later = getattr(self, 'later_places', 0) if game.get('session_pending') else 0
        return bool(later) and ready == joined and ready >= game['players_max'] - later - 1

    def late_joins(self, game):
        """The lobby page's field late_joins: False when a player who comes after Start cannot join (the page then asks the
        host once before a Start alone), True when they can, None when this launcher does not know."""
        if game.get('joinable') or self.safe_way() or self.second_only(game):
            return True
        return HostJob.late_places(self, game)

    def late_places(self, game):
        """late_joins of the fast way: whether a friend can come into the running game while the others play on."""
        if game.get('line_changes'):
            return False   # alone he plays on this PC (alone_start), with friends no place stays open
        if game.get('continued') and not game.get('open') and not self.server_round():
            return False   # an empty place is parked for the session (parked_lines)
        master = game.get('master')
        if master is None:
            return True   # this PC's own relay takes them (LAN, invite code)
        if (game.get('network') or {}).get('mode') == 'direct' and not netplay.relay_only(self.config):
            return True
        health = getattr(master, 'last_health', None)
        return bool(health.get('lane_bytes')) if isinstance(health, dict) else None   # netplay.late_over_old_server

    def start_after_due(self, game, away=(), present=(), knocking=()):
        """x4ls host --continue ID --start-after S: a continued game starts S seconds after hosting by itself (the round
        after a restart: rejoin.START_AFTER_S). Not while a player's launcher said lately that it is on its way back
        (11 Dec, loadui-1: its X4 restarting for the round, the lobby's `away` rows other than an error; resync-1: or it
        asked the ended game's lobby on this PC for the continued game, knocked_slots): that player is waited for, at most
        rejoin.START_HOLD_MAX_S after hosting (the game never waits for good). A player who has joined (`present`) is
        waited for until it is ready anyway (the start needs every joined player ready); only a launcher nobody heard
        from is left out after S. One that asks to come in and is refused (`knocking`) is waited for as long as it asks:
        it gives up by itself (netjoin.REFUSED_S), and the host's page says why it is refused."""
        after = int(getattr(self.config, 'start_after', 0) or 0)
        if not (after > 0 and getattr(self, 'saved', None) is not None):
            return False
        since = game.setdefault('hosting_since', time.time())
        waited = time.time() - since
        if waited < after:
            return False
        if knocking:
            if game.get('knocking') != sorted(knocking):
                game['knocking'] = sorted(knocking)
                self.flow.log(f'netplay: the continued game does not begin without player(s) {", ".join(map(str, sorted(knocking)))}: '
                              'they ask to come in and are refused')
            return False
        from . import rejoin
        coming = {row['slot'] for row in away or () if isinstance(row, dict) and isinstance(row.get('slot'), int)
                  and (row.get('step') or {}).get('what') not in (None, 'error')}
        coming = sorted((coming | HostJob.knocked_slots(self)) - set(present or ()))
        if coming and waited < max(after, rejoin.START_HOLD_MAX_S):
            if game.get('held_for') != coming:
                game['held_for'] = coming
                self.flow.log(f'netplay: the continued game waits for player(s) {", ".join(map(str, coming))}: their '
                              f'launcher said it is on its way back (at most {rejoin.START_HOLD_MAX_S} s after hosting)')
            return False
        return True

    def parked_before(self):
        """The round after a restart: the slots the ended round played without (its stand-ins, their ships parked)."""
        rejoin = getattr(self.config, 'rejoin', None)
        if not isinstance(rejoin, dict):
            return frozenset()
        return frozenset(int(k) for k in rejoin.get('parked') or () if str(k).isdigit())

    def note_not_back(self, start, game):
        """The round after a Resync has started: the players of the round before who are not in it, for the host's page
        (parked_lines) and one row of the log. A host who waited for a friend's X4 read nothing of it (26 Dec: the game
        went on alone after START_AFTER_S)."""
        late = sorted({int(k) for k in getattr(start, 'stand_in', ()) or ()} - self.parked_before()) if self.resync_round() else []
        game['not_back'], game['not_back_from'] = tuple(late), joinwords.word()
        if late:
            self.flow.log(f'netplay: player(s) {", ".join(map(str, late))} did not come back after the Resync: the game goes '
                          'on without them')

    def all_back(self, missing, ready, away=()):
        """The round after a restart (a resync, in place or with X4 started again): True once every player who was in the
        ended round is back and ready, and only slots that round played without are missing: the continued game then
        starts by itself (no Start click; those slots stay parked as before). A player of the ended round who is not
        back keeps the rule of before (START_AFTER_S, the hold for a launcher on its way back)."""
        coming = {row['slot'] for row in away or () if isinstance(row, dict) and isinstance(row.get('slot'), int)
                  and (row.get('step') or {}).get('what') not in (None, 'error')}
        parked = self.parked_before() - self.knocked_slots() - coming
        if not (parked and ready and missing and set(missing) <= parked):
            return False
        if not getattr(self, '_back_said', False):
            self._back_said = True
            self.flow.log(f'netplay: everyone of the ended round is back and ready: the continued game starts by itself '
                          f'(slot(s) {", ".join(map(str, sorted(missing)))} stay parked, as in the round before)')
        return True

    def knocked_slots(self):
        """The round after a restart: the saved players' slots whose joiner asked the ended game's lobby on this PC for
        the continued game lately (hostreports.Inbox.knock, by the slot's name key; rejoin.START_HOLD_MAX_S)."""
        inbox = getattr(self.flow, 'host_inbox', None)
        if inbox is None or not callable(getattr(inbox, 'knocked', None)) or not getattr(self.config, 'rejoin', None):
            return set()
        from . import rejoin
        keys = {key: int(slot) for slot, key in self.slot_keys().items() if str(slot).isdigit() and key}
        return {keys[key] for key in inbox.knocked(set(keys), rejoin.START_HOLD_MAX_S)}

    def vlan_hold(self, game, lobby_host):
        """The connection path: a game that offers its virtual LAN waits up to VLAN_HOLD_S after the start was asked for
        while a joined player has not reached this PC there yet (its check-in may be under way), so the master's start
        knows; then it starts all the same (the server's relay for everyone)."""
        if not game['network'].get('vlan') or not callable(getattr(lobby_host, 'reached', None)):
            return False
        keys = getattr(lobby_host, 'reach_keys', {}) or {}
        joined = set(getattr(lobby_host, 'checkin_slots', ()) or ())
        if joined <= set(keys):
            return False
        since = game.setdefault('vlan_hold_since', time.monotonic())
        if time.monotonic() - since < VLAN_HOLD_S:
            return True
        if not game.get('vlan_hold_said'):
            game['vlan_hold_said'] = True
            self.flow.log(f'netplay: player(s) {", ".join(map(str, sorted(joined - set(keys))))} did not reach this PC '
                          'over the virtual LAN: the game runs on the server\'s relay')
        return False

    def prepare_turn(self, master, game, reached=()):
        """Allocate a Cloudflare TURN UDP bridge when direct & VLAN did not apply and master has TURN enabled.
        Returns {'host': relayed_ip, 'port': relayed_port} or None (caller falls back seamlessly to master relay)."""
        if (game['network'].get('mode') == 'direct' or reached or netplay.relay_only(self.config)
                or game.get('open') or game.get('auto_open_promoted')
                or not game.get('turn_available') or netplay.no_turn()):
            return None
        existing = game.get('turn_bridge')
        if existing is not None:
            return {'host': existing.relayed_ip, 'port': existing.relayed_port}
        if not callable(getattr(master, 'turn_credentials', None)):
            return None
        from . import turn
        try:
            answer = master.turn_credentials(game['game_id'], game['secret'])
            creds = answer.get('turn') if isinstance(answer, dict) else None
            peers = answer.get('peers') if isinstance(answer, dict) else ()
            if not isinstance(creds, dict):
                return None
            bridge = turn.TurnHostBridge(self.config.port, creds, peers=peers or (), log=self.flow.log)
            game['turn_bridge'] = bridge
            return {'host': bridge.relayed_ip, 'port': bridge.relayed_port}
        except (*netplay.master_error_types(self.net), turn.TurnClientError, OSError) as error:
            self.flow.log(f'netplay: Cloudflare TURN unavailable ({error}): falling back to master server relay')
            return None

    def ask_start(self, master, game, lobby_host=None):
        # page: this PC's X4 shows the page (a master since 9 Dec loads a few seconds after the start once every player
        # said so; an older one ignores it). On a resync/restart/automatic start, the host's X4 may still be bringing
        # up its Multiplayer page for a few seconds after Entering startmenu: wait for it before calling /start so the
        # master uses page_lead_s (3 s) instead of falling back to the 20-30 s long wait.
        page = self.page_up(0)
        if not page and (self.resync_round() or getattr(self.config, 'auto_start', False) or game.get('continued')):
            self.show('loading', "Waiting for X4's Multiplayer page...")
            page = self.page_up(netplay.PAGE_UP_WAIT_S)
        extra = {'page': True} if page else {}
        reached = lobby_host.reached() if game['network'].get('vlan') and callable(getattr(lobby_host, 'reached', None)) else []
        if reached:   # the joiners that reached this PC over a virtual LAN before the start (The connection path)
            extra['reached'] = reached
        if game.get('auto_open_promoted'):
            extra['open_slots'] = list(game['auto_open_promoted'])
        turn_ep = self.prepare_turn(master, game, reached=reached)
        if turn_ep:
            extra['turn'] = turn_ep
        try:
            if game.get('stand_in'):   # unfilled slots parked via stand_in
                master.start(game['game_id'], game['secret'], stand_in=game['stand_in'], **extra)
            else:
                master.start(game['game_id'], game['secret'], **extra)
            return 'ok'
        except netplay.master_error_types(self.net) as error:
            why = netplay.error_why(error)
            self.flow.log(f'netplay: the master did not start the game: {why}')
            if game.get('stand_in') and 'stand_in' in why:
                game['start_refused'] = (OPEN_NEEDS_ALL if game.get('open') else
                                         "The server's relay cannot start this game without its missing players (an older "
                                         'server): wait for every player, or host from a PC the others reach directly.')
                return 'refused'
            if getattr(error, 'code', '') in ('bad_request', 'not_ready') or 'not ready' in why.lower():
                return 'retry'
            return 'refused'

    def master_start(self, start, game, lobby_host, files):
        if (game['open'] and start['mode'] != 'relay' and not netplay.dropin_direct(self.config)
                and not game.get('auto_open_promoted')):
            raise netplay.JobFailed('The master server started this drop-in game without its relay.',
                                    'Drop-in joins need the master\'s relay: host it again.')
        if files.recipe.get('rejoin') and start['mode'] != 'direct':   # a join game: never on the server's relay (S3)
            raise netplay.JobFailed(netplay.SLOTS_RELAY_REFUSAL, netplay.SLOTS_RELAY_HELP)
        game['network'] = dict(game['network'], mode=start['mode'])
        netplay.sectors_as_the_relay_can(start, game['network'], self.flow.log)
        path = start.get('path') or ''
        if path:   # 'vlan': the others reach this PC over a virtual LAN (The connection path)
            game['network']['path'] = path
        stand_in = tuple(game.get('stand_in') or ())
        # (relay mode: a master since 7 Dec runs its relay with the stand-ins; an older one refused the start with 409
        # stand_in, which ask_start says on the page)
        if stand_in:
            self.flow.log(f'netplay: the game starts without slot(s) {", ".join(map(str, stand_in))}: their ships stay parked')
        turn_bridge = None
        local_port = start['port']
        if start['mode'] == 'direct':
            plan = netplay.RelayPlan(port=start['port'], token=start['token'], allow_file=lobby_host.allow.path,
                                     allow_from=tuple(sorted(lobby_host.allow.addresses)))
            relay_host = '127.0.0.1'   # this PC's own game sends to its own relay
        elif start['mode'] == 'relay' and path == 'turn' and game.get('turn_bridge') is not None:
            turn_bridge = game.pop('turn_bridge')
            local_port = self.config.port
            plan = netplay.RelayPlan(port=local_port, token=start['token'], allow_file=lobby_host.allow.path,
                                     allow_from=('127.0.0.1',))
            relay_host = '127.0.0.1'   # local relay bridged to Cloudflare TURN
        else:
            unused = game.pop('turn_bridge', None)
            if unused is not None:
                try:
                    unused.close()
                except OSError:
                    pass
            plan = None
            relay_host = netplay.resolve_ipv4(start['host'])
        resync_row(self.flow.log, 'start_told')
        self.flow.log(f'netplay: the game starts in {start["mode"]} mode'
                      + (' (virtual LAN)' if path == 'vlan' else f' (Cloudflare TURN {start["host"]}:{start["port"]})' if path == 'turn' else '')
                      + f', relay {relay_host}:{local_port}, load at {start["load_at"]}')
        self.flow.refusals.at_start()
        # the master picked the second by its clock, not this PC's: the host's gate arms by the master's too (armclock)
        shift = netplay.master_arm_shift(game, self.config.master_url, start['load_at'], self.flow.log)
        return netplay.SessionStart(slot=self.own_slot(), clients=files.players, relay_host=relay_host, port=local_port,
                                    token=start['token'], arm_at=start['load_at'], overlay=files.overlay,
                                    snapshot=files.snapshot, mode=start['mode'], relay=plan,
                                    adaptive=netplay.start_adaptive(start, files.overlay), window=start.get('window'),
                                    stand_in=stand_in, host_slot=self.own_slot(), open_slots=tuple(game['open']),
                                    arm_shift=shift, path=path, turn_bridge=turn_bridge, here=tuple(game.get('here') or ()))

    def alone_start(self, game, lobby_host, files):
        """A continued game started by its host alone: the master's game ends (nobody can join a continued game once it
        runs), this PC's relay stands in for every other player from tick 0 (their ships stay parked), on 127.0.0.1.
        So does a host alone with open slots whose line changes its address (line_changes): those slots stay empty."""
        master = game.get('master')
        for part in ('heartbeat', 'watch'):   # a game the master no longer holds: no beat, no lobby polls
            if game.get(part) is not None:
                game[part].stop()
                game[part] = None
        if master is not None and game.get('game_id'):
            if self.safe_way() or self.second_only(game):   # his friends come by its code all the same: the waiting room has it (open_the_room)
                game['held'] = {k: str(game.get(k) or '') for k in ('game_id', 'secret', 'code')}
                self.keep_code(master, game)
            self.end_game(master, game)
            game['game_id'] = None
        opened, game['open'] = tuple(game.get('open') or ()), ()
        game['stand_in'] = tuple(k for k in range(1, files.players + 1) if k != self.own_slot() and k not in opened)
        game['network'] = {'mode': 'lan', 'mapping': 'none', 'alone': True}
        # (the page showed the ended game's code, by which nobody can come any more, 27 Dec)
        game['code'] = (game.get('held') or {}).get('code') or ''
        token = secrets.token_hex(16)
        arm_at = self.common_load(True, min(self.config.load_wait, 10))
        plan = netplay.RelayPlan(port=self.config.port, token=token, allow_file=lobby_host.allow.path, allow_from=('127.0.0.1',))
        self.flow.log(f'netplay: the host starts alone as player {self.own_slot()}: its relay on this PC '
                      + (f'stands in for player(s) {", ".join(map(str, game["stand_in"]))} (their ships stay parked)'
                         if game['stand_in'] else f'keeps slot(s) {", ".join(map(str, opened))} empty'))
        return netplay.SessionStart(slot=self.own_slot(), clients=files.players, relay_host='127.0.0.1', port=self.config.port,
                                    token=token, arm_at=arm_at, overlay=files.overlay, snapshot=files.snapshot, mode='lan',
                                    relay=plan, adaptive=session.adaptive_window(files.overlay), stand_in=game['stand_in'],
                                    host_slot=self.own_slot(), open_slots=opened, here=(self.own_slot(),))

    def keep_code(self, master, game):
        """The code of a game that ends here stays free for its waiting room, also while X4 loads (the server forgets the code of
        an ended game after a minute, of one that is reloaded after ten)."""
        try:
            master.resync(game['game_id'], game['secret'], waitroom.ROOM_WORD)
        except netplay.master_error_types(self.net) as error:
            self.flow.log(f'netplay: the server does not keep the code: {netplay.error_why(error)}')

    def update_announcer(self, players):
        announcer = getattr(self, 'announcer', None)
        if announcer is not None:
            announcer.update(players=players)

    def kick(self, game, lan_host, slot, running=False):
        """The host's Remove of the player in `slot` (playtest 7 Dec item 17). In the game: this PC's relay (direct, LAN)
        drops the slot at once (its control file, session.RELAY_CONTROL); a master game also tells the master, which
        tells the player (its polls answer 'removed') and, in relay mode, its own relay. Before the start: the master
        frees the slot, or the LAN lobby closes the player's connection."""
        if slot == self.own_slot():
            return
        control = getattr(self.flow, 'relay_control', None) if running else None
        if control is not None:
            try:
                with open(control, 'a', encoding='ascii') as f:
                    print(f'kick {int(slot)}', file=f)
                self.flow.log(f"netplay: the host removes player {slot}: told this PC's relay")
            except OSError as error:
                self.flow.log(f'netplay: player {slot} could not be removed at the relay: {error}')
        if lan_host is not None and not running:
            lan_host.kick(slot)
        master = game.get('master')
        if master is not None and game.get('game_id'):
            try:
                master.kick(game['game_id'], game['secret'], slot)
                self.flow.log(f'netplay: the host removed player {slot} (master)')
            except netplay.master_error_types(self.net) as error:
                self.flow.log(f'netplay: the master did not remove player {slot}: {netplay.error_why(error)}')

    def move(self, game, lan_host, slot, to):
        """The host's Move on its lobby page (MOVE|slot|to, slotui-1, 11 Dec): before the start the joiner of `slot` goes
        to slot `to`; a joiner sitting there takes `slot` (a swap). A LAN game's lobby moves them itself (each joiner hears
        {'moved': K}); a master game asks the master (POST .../move, a master since 11 Dec; an older one answers 404:
        the page then says the player presses Take on their own page). The page's notice says what happened."""
        own = self.own_slot()
        if slot == to:
            return
        if own in (slot, to):
            game['move_note'] = f'Player {own} is your own player: you chose it when you hosted (Play as).'
            return
        master = game.get('master')
        if master is None or not game.get('game_id'):
            why = lan_host.move(slot, to) if lan_host is not None else 'no lobby'
            game['move_note'] = '' if why is None else f'Player {slot} was not moved: {why}.'
            return
        if not game.get('host_move') or not callable(getattr(master, 'move', None)):   # its lobby answer says host_move
            self.flow.log(f'netplay: player {slot} not moved to slot {to}: the master server has no host move yet')
            game['move_note'] = MOVE_OLDER_SERVER.format(slot=slot, to=to)
            return
        try:
            master.move(game['game_id'], game['secret'], slot, to)
        except netplay.master_error_types(self.net) as error:
            why = netplay.error_why(error)
            self.flow.log(f'netplay: the master did not move player {slot} to slot {to}: {why}')
            game['move_note'] = f'Player {slot} was not moved: {why}'[:netplay.LINE_MAX_CHARS]
            return
        game['move_note'] = ''
        self.flow.log(f'netplay: the host moved player {slot} to slot {to} (master)')

    def log_lobby(self, game, players):
        """One launcher.log line whenever the lobby's seats change (slotui-1): each slot, ready or not, and whether its
        player is the save's player of that slot (by name key), another saved player or a new one. No names: a report
        may leave the chat names out."""
        from . import savedgames
        names = {int(k): savedgames.name_key(v) for k, v in ((getattr(self, 'saved', None) or {}).get('names') or {}).items()
                 if str(k).isdigit() and isinstance(v, str)}
        parts = []
        for row in sorted(players, key=lambda row: row.get('slot') or 0):
            slot = row.get('slot')
            if row.get('host'):
                parts.append(f'{slot} host')
                continue
            key = savedgames.name_key(row.get('name') or '') if isinstance(row.get('name'), str) else ''
            whose = ''
            if names:
                if key and names.get(slot) == key:
                    whose = ' (the save\'s player of this slot)'
                elif key and key in names.values():
                    whose = ' (the save\'s player ' + str(next(k for k, v in names.items() if v == key)) + ')'
                else:
                    whose = ' (not this slot\'s saved player)' if names.get(slot) else ' (a new player)'
            parts.append(f'{slot} {"ready" if row.get("ready") else "joining"}{whose}')
        text = ', '.join(parts)
        if text != game.get('logged_lobby'):
            game['logged_lobby'] = text
            self.flow.log(f'netplay: the lobby\'s slots: {text}')

    def tell_not_continued(self):
        """The round after a Resync ended before its session began (a failure, a cancel): the other players look for it by the
        old game's code for minutes (netjoin.look_up), so the server is told, and their pages say how it stands."""
        old = code_holder(getattr(self.config, 'rejoin', None))
        if self.begun or old is None:
            return
        master, _ = self.flow.master()
        if master is None:
            return
        try:
            master.delete(old['game_id'], old['secret'], over=True)
            self.flow.log('netplay: the server knows that the game after the resync could not be opened here')
        except netplay.master_error_types(self.net) as error:
            self.flow.log(f'netplay: the server was not told that the game after the resync could not be opened: {netplay.error_why(error)}')

    def end_game(self, master, game):
        try:
            master.delete(game['game_id'], game['secret'])
        except netplay.master_error_types(self.net) as error:
            self.flow.log(f'netplay: the game was not deleted at the master: {netplay.error_why(error)}')

    def show(self, phase, *lines, **fields):
        """While an open lobby goes over to the server (go_over) its page stays as it is: the steps to there are not shown, and
        their Cancel would have ended the whole game."""
        if self.door is None:
            super().show(phase, *lines, **fields)
        else:
            self.moved()

    def to_server(self, master, files, lobby_host, name, public, shape, any_reason=False):
        """(what host_master returns, None), or (None, why: a homecode.Fault) when the game did not get to the lobby server:
        everything begun on the way is undone then. Only for a reason that passes (server_trouble), or for any_reason; another
        error, and every one once the server has the game, is the job's as ever."""
        self.listed, mark = False, len(self.cleanups)
        try:
            return self.host_master(master, files, lobby_host, name, public, **shape), None
        except (netplay.JobFailed, *netplay.master_error_types(self.net)) as error:
            kind = netplay.master_error_types(self.net)[0]
            said = next((one for one in homecode.causes(error) if isinstance(one, kind)), None)
            if self.listed or not (any_reason or said is not None and server_trouble(said)):
                raise
            fault = homecode.not_taken(error, said)
        finally:
            self.door = None
        undone, self.cleanups[mark:] = self.cleanups[mark:], []
        for action in reversed(undone):
            try:
                action()
            except Exception as error:   # noqa: BLE001 - every one of them runs (Job.main)
                self.flow.log(f'netplay: cleanup failed: {error}')
        return None, fault

    def host_there(self, master, files, lobby_host, name, public, **shape):
        """A round at the lobby server, which has answered. A first start whose game does not get there after all (no answer any
        more, one game too many from this address) goes on without it: ServerGone. Until 0.29.8 that was the end of hosting.
        Not for a host with nobody at the page (auto_start): it would begin alone, without a code; its launcher tries again."""
        if getattr(self.config, 'rejoin', None) or getattr(self.config, 'auto_start', False):
            return self.host_master(master, files, lobby_host, name, public, **shape)
        found, fault = self.to_server(master, files, lobby_host, name, public, shape)
        if found is None:
            self.home = {'tries': 1}   # the next question waits as behind a game it did not take
            self.flow.log(f'netplay: the game did not get to the lobby server ({fault.raw}): hosted without it for now')
            raise ServerGone(homecode.Silent(netplay.MASTER_SILENT, fault))
        return found

    # without the master
    def host_home(self, files, lobby_host, name, public, note, **shape):
        """host_lan, and the game at the lobby server once that answers again while nobody has joined (homecode.ServerWatch)."""
        typed = True
        while True:
            try:
                return self.host_lan(files, lobby_host, name, public, note, typed=typed, **shape)
            except homecode.ServerBack as back:
                found, fault = self.go_over(back.client, files, lobby_host, name, public, shape)
            if found is not None:
                return found
            note, typed = homecode.Silent(netplay.MASTER_SILENT, fault), False   # the same code: the clipboard is the player's by now

    def go_over(self, master, files, lobby_host, name, public, shape):
        """An open home lobby becomes a game of the lobby server: host_master on the same lobby, whose door stays answered
        meanwhile (homecode.Door). Whoever comes with the home code later is sent to the new one (netlan.GameHost.refuse).
        (None, why) when the server does not take the game: the home lobby goes on with its code. The page stays the lobby's all
        the while, only its row changes (show)."""
        self.flow.log('netplay: nobody is in the lobby: the game goes over to the lobby server')
        going = homecode.going_note()
        if self.current():
            self.flow.state.say((going['text'], *self.flow.state.view()[2][1:]))
        self.update(code_note=going, can_start=False)
        announcer, self.announcer = getattr(self, 'announcer', None), None
        if announcer is not None:   # it names a game without a join code
            announcer.stop()
        lobby_host.session_files, lobby_host.files, lobby_host.file_port = None, {}, 0
        with homecode.Door(lobby_host, self.flow.log) as self.door:
            found, fault = self.to_server(master, files, lobby_host, name, public, shape, any_reason=True)
        if found is None:
            self.home['tries'] = self.home.get('tries', 0) + 1
            self.flow.log(f'netplay: the lobby server did not take the game ({fault.raw}): it stays a game at home, asked again in '
                          f'{homecode.first_ask_s(self.home["tries"])} s')
        return found, fault

    def at_the_server(self):
        """host_master: the server has the game, whole. The home lobby's door, when there is one, ends with that (go_over)."""
        self.listed = True
        door, self.door = self.door, None
        if door is not None:
            door.close()

    def hand_out(self, game):
        """The join code to the clipboard. Behind a home code only where nothing came on it since that lobby opened, or the home
        code: the host may have copied something else. The page says that there is a new code either way (the state's code_note)."""
        home = self.home or {}
        given = home.get('invite')
        copied = not given or str(self.flow.backend.clipboard_get() or '').strip() in (given, home.get('clip'))
        if copied:
            self.flow.backend.clipboard_set(game['code'])
        if given:
            game['code_note'] = homecode.back_note(copied)
            self.flow.log('netplay: the game has a join code now' + ('' if copied else ' (the clipboard holds something else: left)'))

    def ask_server_once(self):
        """homecode.ServerWatch's question: (a client, None), or (None, why not)."""
        client = netplay.server_client(self.flow)
        try:
            client.health()
        except netplay.master_error_types(self.net) as error:
            return None, homecode.fault_of(error)
        return client, None

    def watch_server(self):
        """Goes on asking the lobby server while this home lobby is open (homecode.ServerWatch)."""
        watch = homecode.ServerWatch(self.ask_server_once, self.flow.log, first_s=homecode.first_ask_s(self.home.get('tries', 0)))
        self.on_end(watch.stop)
        return watch.start()

    def note_of_code(self, watch, game, lobby_host):
        """The page's row about this home lobby's code, as it stands now. Where the server answers again the game goes there by
        itself (ServerBack) while nobody is in the lobby or at its door and its session is still to be made: one that is made has a
        save to send, minutes on a slow line, and one whose places are all joined while it runs may be refused. Those, and a game
        with a friend in it, say how a friend elsewhere comes in; not where the server has refused this very game."""
        home, client = self.home, watch.client if watch is not None else None
        empty = not (lobby_host.players or lobby_host.pending or lobby_host.away_rows() or game.get('start_asked'))
        goes = watch is not None and empty and bool(game['session_pending']) and not game['joinable']
        if client is not None and goes and master_lobby_first(client):
            watch.stop()
            raise homecode.ServerBack(client)
        if client is not None and not home['fault'].refusal:
            return homecode.again_note(home['where'])
        if client is None and watch is not None and watch.fault is not None:
            home['fault'] = watch.fault
        waits = 'over' if goes else 'tell' if watch is not None and not home['fault'].refusal else ''
        home['note'] = homecode.home_note(home['fault'], home['where'], waits)
        return home['note']

    def host_lan(self, files, lobby_host, name, public, note, typed=True, players=0, opened=None, manifest=None):
        port = self.config.port
        home = self.home = self.home or {}   # of this lobby's time before, when it comes back (go_over)
        token = home.setdefault('token', secrets.token_hex(16))
        kept = str((getattr(self.config, 'rejoin', None) or {}).get('token') or '')
        if netplay.HEX32.fullmatch(kept):   # the round after a restart: the ended round's token still lets its players in
            token = kept
        lobby_host.token = token
        pending = files is None
        total = int(players) if pending else files.players
        opened = tuple(sorted(opened or ())) if pending else drop_in(files)
        joinable = self.join_game(self.legacy) if pending else bool(rejoin_of(files))
        # When hosting without the master server (offline / master unreachable), try automatic router port forwarding
        # (PCP / NAT-PMP / UPnP IGD) on this single port (UDP relay + TCP lobby/files) so internet friends connect
        # directly via the invite code without needing the master server.
        mapping = None
        nat_mod = self.net.get('nat')
        self.lan_file_ext_port = 0
        if not self.config.advertise and not netplay.no_direct() and nat_mod is not None:
            if 'mapping' not in home:
                self.show('preparing', 'Opening the game\'s ports on the router...')
                home['mapping'], _stop = self.map_ports(port, port)
            mapping = home['mapping']
        ext_ip = getattr(mapping, 'external_ip', None) if mapping is not None else None
        is_priv = getattr(nat_mod, 'is_private', None)
        ext_public = bool(ext_ip and (not callable(is_priv) or not is_priv(ext_ip)))
        udp_ext = getattr(mapping, 'udp_port', None) if mapping is not None else None
        tcp_ext = getattr(mapping, 'tcp_port', None) if mapping is not None else None
        mapped_ok = bool(mapping is not None and ext_public and isinstance(udp_ext, int) and tcp_ext == udp_ext)
        if mapped_ok:
            address = ext_ip
            invite_port = udp_ext
            lobby_host.external_port = udp_ext
            lobby_host.external_lobby_port = tcp_ext
            self.lan_file_ext_port = tcp_ext
            network = {'mode': 'lan', 'mapping': mapping.method, 'public_ip_known': True,
                       'offline_direct': True, 'udp_port': udp_ext, 'tcp_port': tcp_ext, 'file_port': tcp_ext,
                       **({'drop_in': len(opened)} if opened else {})}
            if netplay.firewall_allowed() is False:
                network['firewall'] = 'blocked'
        else:
            address = self.config.advertise or lobby.local_address()
            invite_port = port
            network = {'mode': 'lan', 'mapping': 'none',
                       **({'offline_lan_only': True} if not self.config.advertise else {}),
                       **({'drop_in': len(opened)} if opened else {})}
        invite = home['invite'] = lobby.invite(address, invite_port, token)
        silent = note == netplay.MASTER_SILENT   # there is a lobby server, and it did not answer
        shut = network.get('firewall') == 'blocked'   # the router let the port in, this PC's own firewall does not
        if silent:
            home['fault'] = homecode.fault_in(note)
            home['where'] = ('shut' if shut else 'long' if mapped_ok else
                             'home' if homecode.home_address(address, self.net) else 'other')
        self.flow.copy_text = invite
        if silent and home['where'] in homecode.HINTS:   # not for everybody: it is sent on purpose, by Copy, or not at all
            home.setdefault('clip', str(self.flow.backend.clipboard_get() or '').strip())
        elif typed:
            self.flow.backend.clipboard_set(invite)
        if not pending:
            self.offer_files(files, lobby_host, token)
        self.announce(public, '-', name, total)
        if mapped_ok:
            self.flow.log(f'netplay: hosting directly without master via {mapping.method} port forwarding '
                          f'(port {udp_ext} TCP+UDP); invite code:\n  {invite}')
        else:
            self.flow.log(f'netplay: hosting on the LAN (port {port} TCP+UDP); invite code:\n  {invite}')
        if silent and home['where'] in homecode.HINTS:
            self.flow.log('netplay: this code is not for a friend elsewhere: '
                          + ('this PC\'s firewall is in the way' if shut else 'the router opened no port')
                          + f'; the lobby server: {home["fault"].refusal or home["fault"].words}')
        game = {'invite': invite, 'address': address, 'public': public, 'players_max': total, 'name': name,
                'network': network,
                'joinable': joinable, 'session_pending': pending, 'manifest': manifest, 'files': files,
                'code': invite, 'note': '' if silent else note, 'code_note': None,
                'summary': dict(game_summary_pending(name, public, getattr(self, 'base_start', ''), total, opened)
                                if pending else game_summary(name, public, files), address=address),
                'continued': getattr(self, 'saved', None) is not None, 'host_slot': self.own_slot(),
                'names': dict((self.saved or {}).get('names') or {}),
                'new_slots': self.new_slot_rows(files) if files is not None else {},
                'open_note': getattr(self, 'open_note', ''), 'open': opened}
        lobby_wait_t0 = time.monotonic()
        # (behind a Resync the players are on their way to this very lobby; a router that lets them in gives a code that works)
        watch = (self.watch_server() if silent and home['where'] != 'long' and not self.config.advertise
                 and not getattr(self.config, 'rejoin', None) else None)
        while True:
            self.check()
            lobby_host.poll()
            self.update_announcer(len(lobby_host.players) + 1)
            self.friends_at_home(lobby_host.rows())
            self.nobody_waits_for(game, lobby_host.rows(), lobby_host)
            self.friends_gone(game, lobby_host.rows(), lobby_host.away_rows(), lan=lobby_host)
            self.say_failed_joins(game, lobby_host.away_rows())
            knocking = lobby_host.knocking() if self.resync_round() else {}
            self.rejoin_waiting({*lobby_host.players.keys(), self.own_slot()}, total, knocking)
            command = self.command()
            if command is not None and command.kind == 'LEAVE':
                raise netplay.Cancelled()
            if command is not None and command.kind == 'KICK':
                self.kick(game, lobby_host, command.slot)
            if command is not None and command.kind == 'MOVE':
                self.move(game, lobby_host, command.slot, command.to)
            self.log_lobby(game, lobby_host.rows())
            if silent and (command is None or game['code_note'] is None):
                game['code_note'] = self.note_of_code(watch if command is None else None, game, lobby_host)
            pending_takeover = self.takeovers(game, lobby_host.rows(), command, lobby_host)
            if pending_takeover and command is not None and command.kind == 'START':
                command = None   # factions: a company changes hands only by the host's Allow (names-1)
            if pending_takeover:
                resync_row(self.flow.log, 'takeover_pending')
            here = lobby_host.present_players().values()
            full = ((lobby_host.all_ready() or self.enough_here(game, sum(1 for p in here if p.ready), len(here)))
                    and not pending_takeover)
            if full:
                resync_row(self.flow.log, 'all_ready')
            if command is None and self.start_after_due(game, lobby_host.away_rows(), set(lobby_host.players), knocking):
                command = netplay.Request('START')   # x4ls host --continue --start-after S
            if (command is None and not full and getattr(self, 'saved', None) is not None and not opened
                    and self.all_back(lobby_host.free_slots(), all(p.ready for p in lobby_host.players.values()))):
                command = netplay.Request('START')   # the round after a resync: everyone of the ended round is back
            all_lan_ready = all(player.ready for player in lobby_host.players.values())
            auto_open_lan = (self.opens_places() and not game.get('continued') and self.own_slot() == 1
                             and bool(game.get('session_pending')) and not joinable)
            # As at the master, a prepared kit can have later places without a pending session.
            later_start = self.begins_without(game, len(lobby_host.ready_slots()), len(lobby_host.players))
            alone_ok = self.safe_way() and bool(game.get('session_pending') or later_start)
            partial_lan = ((not opened and not joinable and all_lan_ready
                            and (bool(game.get('continued')) or bool(lobby_host.players) or alone_ok))
                           or (auto_open_lan and all_lan_ready))
            if partial_lan and not pending_takeover and later_start:
                game['start_asked'] = True
            game['late_joins'] = self.late_joins(game)
            late = () if full or pending_takeover or joinable else self.places_to_open(
                game, [k for k in lobby_host.free_slots() if k not in opened], all_lan_ready)
            if (command is not None and command.kind == 'START' and not pending_takeover
                    and (full or partial_lan or joinable or auto_open_lan or late)):
                game['start_asked'] = True
            if late and game.get('start_asked'):
                remade = self.open_places(game, lobby_host, late, lobby_host.rows(with_cards=True))
                if remade is not None:
                    files, opened = remade, game['open']
                    self.offer_files(files, lobby_host, token)
                    lobby_host.publish_files(prepared=self.prepared)
                continue
            start_go = (
                (full and (game.get('start_asked') or getattr(self.config, 'auto_start', False)))
                or (joinable and not pending_takeover and (game.get('start_asked') or (command is not None and command.kind == 'START'))
                    and (game.get('session_pending') or all_lan_ready))
                or (not pending_takeover and partial_lan and game.get('start_asked'))
            )
            if start_go and game.get('session_pending'):
                files = self.build_pending_lan_session(game, lobby_host, token)
                opened = tuple(game.get('open') or ())
                if not any(not p.legacy for p in lobby_host.present_players().values()):
                    if partial_lan and not full and not joinable and not opened:
                        game['stand_in'] = tuple(lobby_host.free_slots())
                    break
                continue
            if start_go and not game.get('session_pending') and self.lan_card_round(game, lobby_host, token):
                files = game.get('files') or files
                continue
            if not game.get('session_pending'):
                if full and (game.get('start_asked') or getattr(self.config, 'auto_start', False)):
                    break   # the host's Start (1 Dec: a full game waits for it)
                if joinable and not pending_takeover and (game.get('start_asked') and all_lan_ready
                                                          or (command is not None and command.kind == 'START')):
                    break   # a join game starts with whoever is ready; the other slots are joined while it runs
                if not pending_takeover and partial_lan and (game.get('start_asked')
                                                             or (command is not None and command.kind == 'START')):
                    # Start with unfilled slots parked via stand_in (continued saves or fresh partial lobbies)
                    game['stand_in'] = tuple(lobby_host.free_slots())
                    self.flow.log(f'netplay: the game starts without slot(s) {", ".join(map(str, game["stand_in"]))}: their ships stay parked')
                    break
            can = not pending_takeover and (full or joinable or partial_lan or bool(late))
            self.show('hosting', *lan_lines(game, lobby_host, full), *takeover_lines(pending_takeover),
                      takeovers=pending_takeover or None, code=invite, invite=invite, public=public, host=True,
                      can_start=can, network=game['network'], players=lobby_host.rows(), game=game['summary'],
                      away=lobby_host.away_rows() or None, slot_info=getattr(lobby_host, 'slot_info', None) or None,
                      slot_move=True, late_joins=game['late_joins'], code_note=game['code_note'] or False, **host_notice(game))
            self.sleep(LOOP_S)
        if watch is not None:
            watch.stop()
        perflog.record('host', 'lobby_wait_to_start', (time.monotonic() - lobby_wait_t0) * 1000.0,
                       mode='lan', players=total, pending=pending)
        gone = lobby_host.gone_at_start() if joinable else ()
        if gone:
            lobby_host.gone = set(gone)   # (all_on_page: the common load's players only)
            self.flow.log(f'netplay: the game starts without player(s) {", ".join(map(str, gone))}: '
                          'they join while it runs')
        arm_at = self.common_load(lobby_host.all_on_page(), self.config.load_wait)
        addresses = lobby_host.start(arm_at, token, gone)
        time.sleep(0.5)   # the start lines leave before anything closes
        plan = netplay.RelayPlan(port=port, token=token, allow_file=lobby_host.allow.path,
                                 allow_from=tuple(dict.fromkeys(('127.0.0.1', *addresses))))
        start = netplay.SessionStart(slot=self.own_slot(), clients=files.players, relay_host='127.0.0.1', port=port, token=token,
                                     arm_at=arm_at, overlay=files.overlay, snapshot=files.snapshot, mode='lan', relay=plan,
                                     adaptive=session.adaptive_window(files.overlay),
                                     stand_in=tuple(game.get('stand_in') or ()), host_slot=self.own_slot(),
                                     open_slots=opened, gone_at_start=tuple(gone),
                                     here=tuple(row['slot'] for row in lobby_host.rows() if row['slot'] not in gone))
        game['players'] = lobby_host.rows()
        return start, game

    def common_load(self, joiners_on_page, long_wait):
        """The load second of a game this PC starts (LAN, the host alone): netplay.LOAD_LEAD_S after now when every
        joiner said its page is up and this PC's page is up too (waited for at most until the long wait would load);
        else the long wait (an older joiner: its config may come before its page)."""
        began = time.time()
        resync_row(self.flow.log, 'start_told')
        if joiners_on_page:
            self.show('loading', 'Starting the game...')
            if self.page_up(max(0, long_wait - netplay.LOAD_LEAD_S)):
                resync_row(self.flow.log, 'pages_up')
                arm_at = netplay.load_second()
                self.flow.log(f'netplay: every player\'s page is up: the game loads at {arm_at} '
                              f'({arm_at - time.time():.1f} s from now)')
                return arm_at
        arm_at = max(int(began) + long_wait, netplay.load_second())
        self.flow.log(f'netplay: not every player said its page is up: the game loads at {arm_at} '
                      f'({arm_at - time.time():.0f} s from now, the long wait)')
        return arm_at

    def offer_files(self, files, lobby_host, token):
        """The session files a LAN joiner of another kit downloads: multiplexed on the host's single TCP port."""
        dlcs = self.effective_dlcs(files)
        paths = netkit.upload_files(files, self.flow.backend.work_folder() / 'upload', kit=self.config.kit,
                                    log=self.flow.log, dlcs=dlcs)
        service = netfiles.FileHost(token, self.config.port, lobby_host.allow.addresses,
                                    [k for k in range(1, files.players + 1) if k != self.own_slot()],
                                    listen=False)
        for name, path in paths.items():
            service.offer(name, path)
        lobby_host.session_files = service
        self.on_end(lambda: setattr(lobby_host, 'session_files', None))
        lobby_host.files = netkit.described_files(paths)
        lobby_host.file_port = getattr(self, 'lan_file_ext_port', 0) or lobby_host.port

    # during the session
    def in_session(self, start, game, lobby_host):
        """The session runs: the page's state keeps the players, the code and the network; late check-ins are taken,
        the master hears a heartbeat. Ends when the backend says the session is over. Until the backend has written
        the session's config the page hears 'loading' (it runs the config on 'session'); the players check in at this
        PC's lobby exactly then, so the lobby is followed all the while."""
        host_left = False
        self.note_not_back(start, game)
        if ((game.get('open') or game.get('joinable') or getattr(start, 'open_slots', ()))
                and start.mode == 'relay' and game.get('watch') is not None):
            self.send_joins(game)
        share = self.load_share(game)
        door = self.open_the_room(start, game, lobby_host) if self.safe_way() else None
        fails = None
        if netkit.server_slot() and isinstance(self.flow.session_info.get('rejoin'), dict):   # nobody sits there: failedjoin.py
            fails = failedjoin.Failures(self.flow.session_info['rejoin'],
                                        (getattr(self.config, 'rejoin', None) or {}).get('failed'), log=self.flow.log)
        third = self.third_waits(start, game, lobby_host, fails) if self.second_only(game) else None
        while not self.flow.session_over.is_set():
            if self.cancelled.is_set():
                return
            if game.get('watch') is not None:
                answer = game['watch'].latest()
                players = netplay.player_rows(answer, game.get('players') or [])
                lobby_host.checkin_slots = {row['slot'] for row in players if not row['host']}
                if getattr(start, 'turn_bridge', None) is not None and isinstance(answer, dict):
                    for row in answer.get('players') or ():
                        if isinstance(row, dict) and not row.get('host') and row.get('ip'):
                            start.turn_bridge.allow_peer(row['ip'])
                self.flow.lobby_news(answer)
                game['beat'] = 'session'   # what the heartbeat tells the master from now on
                # Only update parked slots from master's roster in relay mode (direct/LAN uses local relay's
                # authoritative RELAY_DROP in rejoin.Watch), and freeze once resync/teardown starts so joiners
                # calling master.leave() on RESYNC_END_SEEN are never misclassified as parked.
                watch = self.flow.session_info.get('rejoin_watch')
                resync_active = (watch is not None and (getattr(watch, 'phase', 'play') != 'play'
                                                        or bool(getattr(watch, 'manual', False))
                                                        or bool(getattr(watch, 'restarting', False))))
                if (start.relay is None and not host_left and not resync_active
                        and self.flow.session_started.is_set() and isinstance(answer, dict)
                        and isinstance(answer.get('players'), list)):
                    present_slots = {row['slot'] for row in players}
                    if start.slot in present_slots:
                        rejoin_data = self.flow.session_info.get('rejoin')
                        if isinstance(rejoin_data, dict):
                            open_set = set(game.get('open') or ())
                            base_parked = {int(k) for k in getattr(start, 'stand_in', ()) or ()}
                            absent = {k for k in range(1, start.clients + 1)
                                      if k != start.slot and k not in open_set and k not in present_slots}
                            rejoin_data['parked'] = sorted(base_parked | absent)
            elif game.get('open') or game.get('joinable'):   # drop-in / join game: players come while it runs
                players = lobby_host.rows()
            else:
                players = game.get('players') or lobby_host.rows()
            lobby_host.poll()
            share.tick(players)
            self.flow.check_local_desync()
            if fails is not None:
                fails.look([(row['slot'], savedgames_key(netplay.clean_name(row.get('name') or ''))) for row in players
                            if row['slot'] != self.own_slot()], self.flow.session_info.get('rejoin_watch'))
            if third is not None and not host_left:
                door = third(players)
            if fails is not None and door is not None:
                door.keep_out(fails.out())
            command = self.command()
            if command is not None and command.kind == 'LEAVE':
                host_left = True
                self.flow.log('netplay: the host left its game; the relay goes on for the others until the session ends')
                if door is not None:   # nobody is there any more to save the game
                    door.close()
                    door = None
            if command is not None and command.kind == 'KICK':
                if door is not None:
                    door.removed(next((savedgames_key(netplay.clean_name(row.get('name') or '')) for row in players
                                       if row['slot'] == command.slot), None))
                self.kick(game, None, command.slot, running=True)
            if command is not None and command.kind == 'LETIN' and door is not None:
                door.let_in(command.slot)
            line, network = session_network_line(start, game), game.get('network')
            if door is not None and (network or {}).get('alone'):
                line, network = ALONE_WITH_A_ROOM, {**network, 'room': True}
            # (during the game the page says it, too, while the code is for the home alone; nobody is asked to host again there)
            at_home = (game.get('code_note') or {}).get('home') and (getattr(self, 'home', None) or {}).get('note')
            fields = {'code': game.get('code'), 'public': game.get('public'), 'host': True, 'network': network, 'code_note': at_home or False,
                      'players': players, 'slot': start.slot, 'arm_at': start.arm_at}
            left = netplay.load_in(netplay.local_arm(start))
            if left > 0:   # before the load: the page counts the last seconds 3, 2, 1 (also from 'session')
                fields['load_in'] = left
            if not self.flow.session_started.is_set():
                note = self.flow.session_info.get('load_note') or netplay.loading_line(start.slot, start.clients, host=True)
                self.show('loading', note, line, *parked_lines(start, game), **fields)
                self.sleep(LOOP_S)
                continue
            lines = [self.flow.left_line() if host_left else
                     f'You are player {start.slot} of {start.clients}, the host.', line, *loadview.refusals(),
                     *parked_lines(start, game, room=door is not None)]
            if game.get('open') and (door is None or door.alone):
                lines.append(drop_in_session_line(game, players))
            if door is not None:
                watch = self.flow.session_info.get('rejoin_watch')
                if watch is not None:
                    watch.room = door
                if getattr(watch, 'room_no', False) is True:
                    door.refused()
                door.empty = self.nobody_reads(start, game, players)
                if self.steps_run():
                    door.plays_here(self.who_plays(start, game, players))
                fields['room'] = door.look(self.resync_phase(), self.steps_run())
            self.show('session', *lines, **fields)
            self.sleep(SESSION_LOOP_S)

    def resync_phase(self):
        watch = self.flow.session_info.get('rejoin_watch')
        phase = getattr(watch, 'phase', 'play')
        return 'saving' if phase == 'play' and getattr(watch, 'manual', False) else phase   # just pressed

    def third_waits(self, start, game, lobby_host, fails=None):
        """The rule of the fast way (second_only) for one session: look(players) in its loop gives the waiting room's door once
        there is one. Over the lobby server the room is opened, and gets the game's code, as soon as somebody else is in the game or
        on his way into it, and at once where nobody can come into the running game (a relay of the lobby server that cannot
        take him, no open place): then the second player loads with everybody too. Who came into the running game beside him all the same (a public list, a code just looked up) is sent
        out again and finds the room (JoinJob.sent_to_the_room). The LAN's lobby asks by_room() at every hello instead.
        fails: at a server where nobody sits, the joins that failed: for a while everybody comes in by the room (failedjoin.py)."""
        own, opened = self.own_slot(), {*(game.get('open') or ()), *(getattr(start, 'open_slots', ()) or ())}
        began = set(range(1, start.clients + 1)) - {own, *(getattr(start, 'stand_in', ()) or ())} - opened
        inside, seats, sent, coming, door = set(began), set(began), {}, {}, None
        lan, third = game.get('watch') is None, joinchoice.THIRD_BY_THE_ROOM
        straight = bool(opened) and (start.mode == 'relay' and bool(getattr(start, 'path', '')) and not game.get('line_changes')
                                     or self.late_places(game) is not False)
        if not straight:
            self.flow.log('netplay: nobody can come into this running game: every friend waits in the waiting room')

        def watch():
            return self.flow.session_info.get('rejoin_watch')

        def closed():
            return fails is not None and fails.closed()

        def going():
            return fails.leaving if fails is not None else set()

        def others(players=()):
            """The places of the other players in the running game or on their way into it; None: the server did not say."""
            if lan:
                return began - set(getattr(watch(), 'dropped_slots', ())) | set(lobby_host.late_held())
            there = {row['slot'] for row in players}
            return there - {own} if own in there else None

        def look(players):
            nonlocal door
            now = others(players)
            if now is None:
                return door
            arrived = set(getattr(watch(), 'arrived', ()))
            inside.intersection_update(now)
            if not inside and now and not closed():
                inside.add(min(now))
            inside.update(now & arrived)
            seats.intersection_update(now)
            for slot in now - seats - arrived:   # on the way in; one who never gets there holds nobody up for good
                coming.setdefault(slot, time.monotonic())
            for slot in set(coming) - (now - seats - arrived):
                del coming[slot]
            if door is None and (third and (now or lan) or not straight or closed()):
                door = self.open_the_room(start, game, lobby_host, had=max({own} | began | (now - going())) if opened else start.clients)
                if door is None:
                    return None
            if door is None:
                return None
            for row in players:
                if row['slot'] in inside:
                    door.room.knows(row['slot'], savedgames_key(netplay.clean_name(row.get('name') or '')))
            door.alone = not now and straight and not closed()
            door.busy = any(time.monotonic() - at < COMING_S for at in coming.values())
            for slot in now - inside - going() if third or closed() else ():
                if getattr(door.room, 'game', None) is not None and time.monotonic() - sent.get(slot, -SENT_AGAIN_S) >= SENT_AGAIN_S:
                    sent[slot] = time.monotonic()
                    self.flow.log(f'netplay: player {slot} came into the running game beside another: a third player waits in the '
                                  'waiting room')
                    self.kick(game, None, slot, running=True)
            return door
        if lan:
            lobby_host.by_room = lambda: door is not None and (third and bool(others()) or closed())
        return look

    def open_the_room(self, start, game, lobby_host, had=0):
        """The waiting room of this session, or None. It closes when the session is over (netlobby.out_of_the_room), and its
        friends go into the next round. had: how many of its places have players (0: all)."""
        master = game.get('master')
        info = self.flow.session_info.get('rejoin') or {}
        held = game.get('held') or game
        if info.get('off') or master is not None and not (held.get('game_id') and held.get('secret')):
            return None
        names, players = {**(info.get('names') or {}), **{k: v for k, v in (info.get('seated') or {}).items() if v}}, had or start.clients

        def on_code(code):
            game['code'] = code
            self.flow.log('netplay: the game has another join code from now on (the waiting room\'s)')
        both = {'manifest': self.room_manifest(start, game), 'keys': {k: savedgames_key(name) for k, name in names.items()},
                'players': players, 'never': info.get('never') or (), 'allowed': self.pick_allowed, 'log': self.flow.log}
        if master is None:
            room = waitroom.LanRoom(lobby_host, host_slot=self.own_slot(), **both)
        else:
            room = waitroom.WaitRoom(
                master=master, errors=netplay.master_error_types(self.net), running=held,
                name=str(self.flow.session_info.get('game_name') or ''), public=bool(game.get('public')), release=self.config.release,
                host_slot=self.own_slot(), host_name=netplay.clean_name(self.flow.chat_name()), on_code=on_code,
                server=bool(netkit.server_slot()), **both)
        # (nobody sits at a server to let a stranger in by a click)
        door = letin.Door(room, public=bool(game.get('public')) and not netkit.server_slot(), listed=bool(game.get('public')), log=self.flow.log,
                          reloaded=self.reloaded_at(start), held=self.resync_held, before=info.get('let_in') or ())
        self.flow.session_info['wait_room'] = door
        self.on_end(door.close)
        room.start()
        return door

    def resync_held(self):
        """This round's first steps behind a Resync were equal, or nobody else is in it (resynchold.Hold)."""
        from . import rejoin
        hold = getattr(self.flow, 'resync_hold', None)   # (the round before's until this one's session begins)
        return hold is not None and hold.round_no == rejoin.ROUNDS[0] and hold.state in ('held', 'alone')

    def reloaded_at(self, start):
        """The clock of this session's begin for the pause behind a reload (letin.PAUSE_S). None: it is no reload itself, or a
        server began it alone, where nobody waits for one (28 Dec, srv-new-2: a friend stood five minutes before an empty server)."""
        return time.monotonic() if getattr(self.config, 'rejoin', None) and not server_alone(start) else None

    def nobody_reads(self, start, game, players):
        """Nobody is in this game now but a headless server itself: no player waits for its next step or reads its chat (letin.Door.empty).
        players: the lobby server's rows, as long as it has the game; else the round's start says it. In doubt there is somebody."""
        if game.get('watch') is None:
            return server_alone(start)
        return bool(netkit.server_slot()) and {row['slot'] for row in players} == {start.slot}

    def room_manifest(self, start, game):
        """What a friend's launcher checks before he waits (build_manifest's fields): this game's DLCs and mods."""
        made = getattr(self, 'manifest', None)
        if isinstance(made, dict):
            return made
        story = ((game.get('files') and getattr(game['files'], 'recipe', None)) or {}).get('story')
        manifest = self.build_manifest(start.clients, (), getattr(self, 'base_start', ''), story)
        saved = getattr(self, 'saved', None) or {}
        if saved.get('mode'):
            manifest['mode'] = saved['mode']
        return manifest

    def load_share(self, game):
        """Every player's load (loadview): the host's own phase to the master (a server that takes the host's step; an
        older one turns the sender off), the joiners' from the master's answers; a LAN or direct joiner asks this PC's
        lobby TCP, which answers from the same board (netlan.GameHost.load_query)."""
        send = None
        master = game.get('master')
        if master is not None and game.get('game_id') and game.get('host_ticket'):
            sender = netplay.StepSender(lambda step: master.step(game['game_id'], game['host_ticket'], step),
                                        netplay.master_error_types(self.net), self.flow.log, host=True, client=master)
            self.on_end(sender.stop)
            send = lambda step: sender.put(step['what'], step.get('done'), None, step.get('why'))   # noqa: E731
        return loadview.Share(send=send, watch=game.get('watch'), log=self.flow.log)

    def send_joins(self, game):
        """This PC saves the drop-in players' joins (the relay asks the common load): their files go to the master."""
        folder = self.flow.backend.save_folder()
        if folder is None:
            self.flow.log('netplay: this launcher has no save folder: the drop-in joins cannot be sent from here')
            return
        sender = netdropin.JoinSender(game['master'], game['game_id'], game['secret'], folder, game['watch'],
                                      netplay.master_error_types(self.net), self.flow.log)
        self.on_end(sender.stop)
        sender.start()

    def steps_run(self):
        """The game plays on this PC. Its own relay says its step (session_tick); on the lobby server's relay there is no such word
        here, the host's own X4 says it (28 Dec: the waiting room never reloaded a game that went over the server). A headless
        server's is ready for a save a few steps later: one asked for in its first step is lost (serverkeep.BEGUN_STEPS), and with
        nobody in the game a friend who already waits is let in after 3 s."""
        from . import serverkeep
        watch = self.flow.session_info.get('rejoin_watch')
        if getattr(watch, 'server', None) is not None and watch.own_step < serverkeep.BEGUN_STEPS:
            return False
        return self.session_tick() > 0 or getattr(watch, 'plays', False) is True

    def who_plays(self, start, game, players):
        """The name keys of the joiners in the running game (letin.Door.plays_here): by the lobby server's rows, as long as it has the
        game, else by who began the round."""
        names = seated_names(players) if game.get('watch') is not None else {
            k: name for k, name in (game.get('seated') or {}).items() if int(k) not in (getattr(start, 'stand_in', ()) or ())}
        return [savedgames_key(netplay.clean_name(name or '')) for name in names.values()]

    def session_tick(self):
        reader = self.flow.session_info.get('tick')
        try:
            return max(0, int(reader())) if callable(reader) else 0   # the relay says -1 before its first step
        except (OSError, ValueError, TypeError):
            return 0


def missing_slots(players, players_max, opened=()):
    """The slots of the common load nobody has joined (the lobby's player rows, the host's own among them): 2..N, or in a
    game continued by another of its players slot 1 too. Drop-in slots (opened) are not missing: they join while it runs."""
    here = {row['slot'] for row in players}
    return tuple(k for k in range(1, players_max + 1) if k not in here and k not in set(opened or ()))


def player_name(game, slot):
    """'player K (Name)' of a continued game's saved names, or 'player K'."""
    name = (game.get('names') or {}).get(slot)
    return f'player {slot}' + (f' ({name})' if name else '')


def continued_lines(game, players):
    """A continued game's lobby, plainly (the coordinator, 7 Dec): who this PC plays, who is missing, what becomes of them;
    the new players (add-player 3, 9 Dec): who joins now and who while the game runs."""
    own = game.get('host_slot') or 1
    lines = []
    if game.get('older_master'):
        lines.append(f"The master server is older: you play player 1 here, not your own player {game['older_master']}. "
                     'Let player 1 host it, or wait for the server\'s update.')
    else:
        lines.append(f'You play {player_name(game, own)}: your own ship and missions, where you were.')
    here = {row['slot'] for row in players}
    new = game.get('new_slots') or {}
    opened = set(game.get('open') or ())
    missing = [k for k in range(1, game['players_max'] + 1) if k not in here and k != own and k not in new]
    now = [k for k in sorted(new) if k not in opened and k not in here]
    later = [k for k in sorted(new) if k in opened and k not in here]
    if missing and not (now or later):
        who = ', '.join(player_name(game, k) for k in missing)
        text = f'Not here yet: {who}. Each gets their own place back by joining with the code.'
        lines.append(text if len(text) <= netplay.LINE_MAX_CHARS else f'Not here yet: {len(missing)} players. Each gets their '
                     'own place back by joining with the code.')
    elif missing or now or later:   # one line (the page has six): the returning players, then the new players' places
        lines.append(new_players_line(game, missing, now, later))
    return lines


def new_players_line(game, missing, now, later):
    """A continued game's line of who is not here yet, the new players' places among them (add-player 3)."""
    def slots(ks):
        return ', '.join(map(str, ks))
    parts = []
    if missing:
        parts.append(f"{', '.join(player_name(game, k) for k in missing)}, back with the code")
    news = ([f"new player{'s' if len(now) > 1 else ''} {slots(now)} before the start"] if now else []) + (
        [f"new player{'s' if len(later) > 1 else ''} {slots(later)} while the game runs"] if later else [])
    if news:
        parts.append(' and '.join(news) + ': anyone new, with the code')
    text = 'Not here yet: ' + '; '.join(parts) + '.'
    if len(text) <= netplay.LINE_MAX_CHARS:
        return text
    short = ([f'{len(missing)} returning players (with the code)'] if missing else []) + (
        [f'{len(now) + len(later)} new players (anyone new, with the code' + (f'; {len(later)} while the game runs)' if later else ')')]
        if now or later else [])
    return 'Not here yet: ' + '; '.join(short) + '.'


def open_notice(game):
    """The page's notice when the new players were asked to join while the game runs and this game cannot (OPEN_NOTES)."""
    return {'notice': {'level': 'warning', 'text': game['open_note']}} if game.get('open_note') else {}


def host_notice(game):
    """The host's lobby notice: why the last Move did not happen (slotui-1), else open_notice's."""
    if game.get('move_note'):
        return {'notice': {'level': 'warning', 'text': game['move_note'][:netplay.LINE_MAX_CHARS]}}
    if game.get('card_notes'):   # a player's custom start the host's rules refused (card_round): that player plays the host's
        text = '; '.join(game['card_notes']) + ': they play the host\'s start.'
        return {'notice': {'level': 'warning', 'text': text[:netplay.LINE_MAX_CHARS]}}
    if game.get('line_changes') and (game.get('open') or not game.get('continued')):
        chosen = LINE_CONTINUED_OPEN if game.get('continued') else LINE_CHOSEN_OPEN
        return {'notice': {'level': 'warning', 'text': chosen if game.get('open') and not game.get('auto_open_promoted')
                           else LINE_CHANGES}}
    if callable(game.get('line_silent')) and game['line_silent']():
        return {'notice': {'level': 'warning', 'text': netplay.NO_PACKETS}}
    return open_notice(game)


# The page of a host whose line takes another address for every connection (netplay.line_check), before the start.
LINE_WAIT_S = 4.0   # its answer is waited for at most this long (the echo's own limit is 2 s)
LINE_CHANGES = ('Your internet line changes its address all the time. Friends must be here before you start; nobody can '
                'join later. Alone you play on this PC.')
LINE_CHOSEN_OPEN = ('Your internet line changes its address all the time, so nobody can join later. Host again with 0 drop-in '
                    'slots, with your friends in the lobby.')
# (a continued game: the Continue form's own words of when the new players join, native_gate_lobby.lua ADD.JOIN_CHOICES)
LINE_CONTINUED_OPEN = ("Your internet line changes its address all the time, so nobody can join later. Continue this save again "
                       "with the new players 'At the start, with everyone'.")


# The host's Move through a master server older than 11 Dec (no POST .../move): the player moves itself with Take.
MOVE_OLDER_SERVER = ('The server cannot move players yet (needs an update): player {slot} presses Take on the free '
                     'row of player {to} on their own page.')


# Why the new players of a continued game load with everyone although the host asked for them to join while it runs
# (continue_plan; the page's line). 'host': the server as deployed takes drop-in players only in a game hosted by its
# player 1; 'lan': without the master server no game takes drop-in players; 'server': the server would refuse each of them
# at the join (netplay.late_over_old_server).
OPEN_NOTES = {'host': 'New players join at the start, with everyone: players who join while the game runs need player 1 '
                      'of this game as the host.',
              'lan': 'New players join at the start, with everyone: players who join while the game runs need the lobby '
                     'server, which this PC does not reach.',
              'server': 'Everyone joins at the start: the lobby server cannot yet bring a player of this version into a '
                        'running game.'}
# The relay cannot stand in for a missing player in a game with drop-in places (native_gate_relay: --stand-in and --join
# exclude each other): their place becomes a drop-in place too (HostJob.open_places), else the start waits for them.
OPEN_COMES_LATER = 'Start plays without them: their own places stay open, and they come in while the game runs.'
OPEN_NOT_LATER = ('Start plays without them: the lobby server cannot bring anybody into this game once it runs. Save and continue '
                  'it to play together again.')
OPEN_STAYS_EMPTY = ('Start plays without them on this PC alone: your internet line changes its address all the time, so nobody '
                    'can join later.')
OPEN_NEEDS_ALL = ('Start waits for every returning player of the start: a game with drop-in places parks nobody '
                  '(continue it with that player as a drop-in place instead).')


def server_takes_nobody_late(flow):
    """True where a player who joins a running game over the server's relay is refused (netplay.late_over_old_server): a
    continued game then opens no place for later. Not asked behind a Resync: the next round keeps the game's shape. A server
    that does not answer is not asked again here; the hosting says so itself."""
    config = flow.config
    if getattr(config, 'rejoin', None) or netplay.dropin_direct_asked(config):
        return False
    master, _note = flow.master()
    if master is None:
        return False
    try:
        health = master.health_seen() if callable(getattr(master, 'health_seen', None)) else master.health()
    except Exception:   # noqa: BLE001
        return False
    return isinstance(health, dict) and not health.get('lane_bytes')


def continue_plan(saved, request, can_open=True, why='', returning=False):
    """What a CONTINUE with more players than the save has asks of the session: {'players', 'new_start' (one start, None
    for the game's own, or {slot: start}), 'starts' ({slot: start or None} of every new player), 'open' (the new players
    who join while the game runs), 'note' (why none does when some were asked: OPEN_NOTES)}. can_open, why: HostJob.can_open."""
    had = int(saved['players'])
    players = int(getattr(request, 'players', 0) or 0) or had
    new = range(had + 1, players + 1)
    one = getattr(request, 'start', '') or None
    own = dict(getattr(request, 'starts', ()) or ())
    starts = {k: own.get(k) or one for k in new}
    # drop-in places: new players' and, with returning (11 Dec: the host's own choice), returning players' who may come
    # later; never slot 1 (X4's own player)
    asked = tuple(k for k in getattr(request, 'open_slots', ()) or () if k in new or (returning and 2 <= k <= players))
    opened = asked if can_open else ()
    return {'players': players, 'starts': starts, 'open': opened,
            'new_start': {k: v for k, v in starts.items() if v} if any(k in own for k in new) else one,
            'note': OPEN_NOTES.get(why, '') if asked and not opened else ''}


def places_again(saved, request, safe=False):
    """The CONTINUE of a save only its host ever played: a session needs two players (native_gate_players.plan_of), so the
    places nobody sat in are open again, as behind a Restart (27 Dec: no save of such a game could be continued). safe: they
    are ordinary places nobody sits in (joinchoice.request_for)."""
    empty = tuple(saved.get('left_out') or ())
    if int(saved['players']) > 1 or not empty or request.players or request.open_slots or not (safe or netplay.drop_in_on()):
        return request
    return replace(request, players=1 + len(empty), open_slots=empty)


def with_older_names(saved, runs):
    """The save with the names of its game's older saves for slots it names nobody in (names-1: a player who did not
    come last time is named by the session before; savedgames.slot_table), so that the slot list and the slot match
    know every player who played the game."""
    from . import savedgames, serverplaces
    try:
        record = savedgames.own_record(runs, saved.get('game'), '') if runs and saved.get('game') else None
    except (OSError, ValueError, TypeError):
        record = None
    names = dict(saved.get('names') or {})
    for row in (record or {}).get('slots') or ():
        if row.get('name') and not names.get(row['slot']):
            names[row['slot']] = row['name']
    names = serverplaces.names_left(names)   # a server's owner let a place go: its friend holds it no more
    return dict(saved, names=names) if names != (saved.get('names') or {}) else saved


def server_alone(start):
    """A headless server began this round with every other place parked."""
    return bool(netkit.server_slot()) and len(getattr(start, 'stand_in', ()) or ()) >= start.clients - 1


def names_held(names, seated, before, players):
    """{place: name} of who holds the places of a running game, for its waiting room and its next rounds (rejoin_info): the names
    of its save and the older ones (with_older_names) and, where they name nobody, who was there in the round before it (its
    rejoin_info). A save names only who told his name in its own session: behind a round that a server played alone its friend was
    a stranger to the room, and got a new place (31 Dec). Where somebody sits now the place is his; nobody holds two."""
    out, seated = {str(k): v for k, v in (names or {}).items()}, {str(k): v for k, v in (seated or {}).items()}
    held = {**((before or {}).get('names') or {}), **((before or {}).get('seated') or {})}   # ('': one without a name sat there last)
    keys = {savedgames_key(name) for name in (*out.values(), *seated.values()) if name}
    for k, name in held.items():
        key = savedgames_key(name or '')
        if key and key not in keys and not out.get(k) and k not in seated and int(k) <= players:
            out[k] = name
            keys.add(key)
    return out


def savedgames_key(name):
    from . import savedgames
    return savedgames.name_key(name)


def resync_row(log, what):
    """'resync: <what> <ms>' (rejoin.resync_step): once per step while a resync runs, nothing otherwise."""
    from . import rejoin
    rejoin.resync_step(log, what)


def takeover_rows(players, names, allowed):
    """[{slot, name, last}]: the joiners (not the host) who sit in a slot whose saved player is someone else (by name:
    savedgames.name_key) and (slot, their name's key) is not in allowed. A joiner without a name in a named slot counts."""
    out = []
    for row in players or ():
        slot = row.get('slot')
        last = names.get(slot) or names.get(str(slot)) or ''
        if row.get('host') or not last:
            continue
        name = row.get('name') or ''
        key = savedgames_key(name)
        if key == savedgames_key(last) or (slot, key) in allowed:
            continue
        out.append({'slot': slot, 'name': name, 'last': last})
    return out


def sat_as(before, seated):
    """{place: the key of the name its last player showed in the lobby}, over the rounds (rejoin_info)."""
    return {**((before or {}).get('sat_as') or {}), **{str(k): savedgames_key(name) for k, name in (seated or {}).items() if name}}


def seated_names(players):
    """{slot: shown name ('' for none)} of the joiners (not the host) in the lobby's rows."""
    return {row['slot']: row.get('name') if isinstance(row.get('name'), str) else ''
            for row in players or () if not row.get('host') and isinstance(row.get('slot'), int)}


def resync_back(players, seated, played=None):
    """[(slot, name key)]: the joiners of the round after a resync who are back in a slot the ended round played: each
    keeps that slot's company with no Allow (the owner's rule: a resync keeps every player's company, no host action).
    The SEAT decides, not the name: a joiner's shown name may change form between two rounds (the lobby's name comes
    from the page, the profile's /name, Steam: playername.resolve; the owner's game of 18 Dec night, 0.27.2: the same
    player, the same slot 2, another name key -> the host's Allow; earlier the lobby name against the save's in-game
    chat name, c7fa180ca). Only a seat swap still asks: a joiner whose name is the one another slot's player had when the
    resync began. seated: the ended round's seated_names (str or int slots), taken in its lobby before its start.
    played: the desync save's players by slot without the parked ones, given in a resync round only: a slot the ended
    round played but its lobby did not seat (the player came in while it ran) is its returning player's too.
    None or {} for both: no resync round, nobody."""
    if not isinstance(seated, dict):
        seated = {}
    before = {int(k): v if isinstance(v, str) else '' for k, v in seated.items() if str(k).isdigit()}
    late = {int(k) for k, v in (played or {}).items() if str(k).isdigit() and v} - set(before)
    if not before and not late:
        return []
    keys = {slot: savedgames_key(name) for slot, name in before.items() if name}
    out = []
    for row in players or ():
        slot = row.get('slot')
        if row.get('host') or not isinstance(slot, int) or (slot not in before and slot not in late):
            continue
        name = row.get('name') if isinstance(row.get('name'), str) else ''
        key = savedgames_key(name)
        if name and keys.get(slot) != key and key in {k for s, k in keys.items() if s != slot}:
            continue   # another slot's player of the ended round sits here: a seat swap, the host decides
        out.append((slot, key))
    return out


def takeover_lines(rows):
    """The host's lines for takeover_rows: who would play whose company, and what to do."""
    return [f"{row['name'] or 'A player without a name'} sits in {row['last']}'s company (player {row['slot']}): its ships, "
            "stations and money. Allow it, or Remove the player; Start waits for it." for row in rows]


def new_slot_rows(files):
    """{slot: {'start', 'open'}} of a continued session's new players: session.json 'continue' 'late' (made in this
    session) and 'fresh' (open before and never joined), each slot's gamestart, and whether it joins while it runs
    (the recipe's open slots). {} for a session without new players."""
    recipe = getattr(files, 'recipe', None) or {}
    session = recipe.get('session') if isinstance(recipe.get('session'), dict) else {}
    block = session.get('continue') if isinstance(session.get('continue'), dict) else {}
    opened = {int(k) for k in recipe.get('open') or ()}
    slots = session.get('slots') if isinstance(session.get('slots'), dict) else {}
    out = {}
    for k in sorted({int(k) for k in (block.get('late') or []) + (block.get('fresh') or []) if str(k).isdigit()}):
        start = (slots.get(str(k)) or {}).get('gamestart')
        out[k] = {'start': start if isinstance(start, str) and netplay.START_ID.fullmatch(start) else '', 'open': k in opened}
    return out


def new_players_refusal(saved, players):
    """Why a saved game cannot be continued by `players` (None: it can): the page's text."""
    from . import milestone
    why = milestone.late_refusal(int(saved['players']), int(players), saved.get('mode') or 'coop', set(range(1, 9)))
    return f'This saved game cannot be continued by {players} players: {why}.' if why else None


CONTINUED_START = 'Start without them: they stay parked for this session and cannot join once it runs.'
FRIEND_STILL_S = 120   # friends_gone: a friend whose download or preparation has not moved for this long is left out,
FRIEND_COMES_S = 60    # and one who has not come at all
GONE_WAIT_S = 10   # a player who left behind the Start may be back at once (a line that broke for a moment)
NOT_BACK_HELP = 'To play together again, save and continue the game: they can join the lobby before it starts.'
PARTIAL_START = 'Start now with empty slots parked, or wait for more players to join.'
CONTINUED_OPEN_START = ('Every returning player who loads at the start is here: Start the game when you are; the drop-in '
                        'places join while it runs.')


def gone_lines(game):
    """The lobby's first line behind HostJob.gone_behind_start, until the next Start has made the session."""
    gone = game.get('gone_note') or ()
    return [f'{", ".join(f"player {k}" for k in gone)} left while the game was being made. Press Start again when you are '
            'ready.'] if gone else []


def parked_lines(start, game, room=False):
    """During a continued game: the players parked for this session (room: with a waiting room, by which they come).
    Behind a Resync those who were in the round before and did not come back in time (game not_back: HostJob.note_not_back)
    stand on their own, with what brings them back."""
    parked = [k for k in getattr(start, 'stand_in', ()) or ()]
    late = [k for k in parked if k in (game.get('not_back') or ())]
    parked = [k for k in parked if k not in late]
    lines = []
    if late:
        lines += [f'{", ".join(player_name(game, k) for k in late)} did not come back after the {game.get("not_back_from") or "Resync"}: '
                  'the game went on without them.', NOT_BACK_HELP]
    if parked:
        who = nothere.listed((game.get('names') or {}).get(k) or f'player {k}' for k in parked)
        lines.append(f'Playing without {who} (their ships stay where they were, safe; '
                     f'{"whoever comes back waits until the game is saved and loaded again" if room else "they cannot join it now"}).')
    return lines


def session_start_of(files):
    """The base start of a session (its recipe's session.json), '' when the recipe does not name one."""
    start = str((files.recipe.get('session') or {}).get('base_start') or '')
    return start if netplay.START_ID.fullmatch(start) else ''


def game_summary(name, public, files):
    """The hosted game as the page's game view sums it up (state field game: its name, Public or Private, the start,
    the session's players and its drop-in slots; docs/MULTIPLAYER-PAGE.md)."""
    return {'name': netplay.clean_name(name), 'public': bool(public), 'start': session_start_of(files) or None,
            'players_max': int(files.players), 'open': list(drop_in(files))}


def game_start_field(files):
    """create_game's gamestart for the public list (the joiners' page names the start); none when unknown."""
    start = session_start_of(files)
    return {'gamestart': start} if start else {}


def lobby_only_check(request, config):
    """Lobby joins only (netplay.DROP_IN_JOINS off, 0.27.0): a HOST with drop-in slots or a CONTINUE whose players join
    while it runs (open=) fails at once, before anything is made. A resync's next round (config.rejoin) is the same
    game's players and is never refused here."""
    if netplay.drop_in_on() or getattr(config, 'rejoin', None):
        return
    if int(getattr(request, 'open', 0) or 0) > 0 or getattr(request, 'open_slots', ()):
        raise netplay.JobFailed(netplay.DROP_IN_OFF_LINE, 'Host the game with every player in the lobby.')


def drop_in(files):
    """The session's drop-in slots (the recipe's open slots), sorted."""
    return tuple(sorted(int(slot) for slot in files.recipe.get('open') or ()))


DROP_ROW = re.compile(r'NATIVE_GATE DROP slot=(\d+) ')   # the relay dropped a slot (native_gate_join.JoinBarrier)


def rejoin_of(files):
    """A join game's rejoin slots (the recipe's 'rejoin': a slot is a slot), sorted; () for an ordinary game."""
    return tuple(sorted(int(slot) for slot in files.recipe.get('rejoin') or ()))


def places_back(rejoin_slots, opened):
    """create_game's rejoin_slots: the places the lobby server gives again while the game runs. The open places too, where the
    server reaches this PC: with this PC as the relay it does not see a late friend leave the game, and his place stayed
    taken for good. Only places that are open from the start: a new game opens its empty ones at Start, which today's server
    is not told as given again (behind a quick Resync the friend keeps his place himself: JoinJob.keep_place). {} without any."""
    slots = sorted({*(rejoin_slots or ()), *(opened or ())})
    return {'rejoin_slots': slots} if slots else {}


def counts_text(players, opened):
    """'3 players' or '1 player and 2 drop-in slots'."""
    start = players - len(opened)
    text = f'{start} player' + ('' if start == 1 else 's')
    if opened:
        text += f' and {len(opened)} drop-in slot' + ('' if len(opened) == 1 else 's')
    return text


def checked_created(created):
    """create_game's answer, checked: {game_id, code, secret, host_ticket}."""
    if not isinstance(created, dict):
        raise netplay.JobFailed('The master server sent no game.')
    game = {key: str(created.get(key) or '') for key in ('game_id', 'code', 'secret', 'host_ticket')}
    if not netplay.GAME_ID.fullmatch(game['game_id']) or not game['code'] or not netplay.HEX32.fullmatch(game['secret']):
        raise netplay.JobFailed('The master server\'s answer is not one this launcher understands (game, code, secret).')
    if not netplay.HEX32.fullmatch(game['host_ticket']):
        raise netplay.JobFailed('The master server\'s answer has no host ticket.')
    caps = created.get('file_caps')   # a master since 11 Dec: {name: bytes} of the files it stores
    if isinstance(caps, dict):
        game['file_caps'] = {str(name): value for name, value in caps.items()
                             if type(value) is int and 0 < value <= FILE_CAP_MAX}
    return game


OLD_SAVE_CAP = 64 << 20        # session-save.xml.gz on a master that does not say its caps (before 11 Dec)
FILE_CAP_MAX = 1 << 40
PACK_OVER = 8 << 20            # a larger session save goes to the master packed (savepack: about 44 % of its size)
SAVE_PACK_VARIABLE = 'X4MP_SAVE_PACK'   # 0: a save goes packed only when it is over the master's cap
NEED_FULL_PREFIX = 'need_full:'         # joiner step.why prefix requesting full save fallback when base save is missing


def ms_since(then, clock=time.time):
    """Whole milliseconds since then (the 'host: <step> <ms>' rows)."""
    return max(0, int(round((clock() - then) * 1000)))


def pack_wanted(size, environ=None):
    """A session save of `size` bytes goes to the master packed even when it fits: larger than PACK_OVER, and the
    packing not turned off (X4MP_SAVE_PACK=0)."""
    setting = ((os.environ if environ is None else environ).get(SAVE_PACK_VARIABLE) or '').strip()
    return size > PACK_OVER and setting != '0'


# resync-net (18 Dec): this launcher's last measured upload of a session save (bytes per second, this process only: a
# resync's next round runs in the same launcher). A slow uplink's next pack takes savepack.XZ_SLOW_PRESET: about 20 %
# fewer bytes for more seconds of packing, which run beside X4's start and the ports (a players' resync: 16.1 MB in
# 88 s = 1.5 Mbit/s; at that rate 20 % of 16 MB is about 18 s of upload, the slower pack about 10 s on three threads).
UPLINK = {'bps': None}
SLOW_UPLINK_BPS = 500_000         # 4 Mbit/s: below it the slower pack's fewer bytes win
UPLINK_MIN_BYTES = 1 << 20        # a smaller upload's rate says little (the request's own round trips)


def note_uplink(size, seconds):
    """Keeps the upload rate of a session save of `size` bytes sent in `seconds` (a small one is not kept)."""
    if size >= UPLINK_MIN_BYTES and seconds > 0:
        UPLINK['bps'] = size / seconds


def pack_preset(on=True):
    """The xz preset of the next session save's pack: XZ_SLOW_PRESET when this launcher's last upload was slower than
    SLOW_UPLINK_BPS (and netplay.resync_net is on), else savepack.XZ_PRESET as before. Inside a resync (rejoin.
    resync_running) always XZ_PRESET: there the pack runs beside X4's restart or reload on a loaded PC, where the slow
    preset's minutes cost more than its fewer bytes save (19 Dec)."""
    from . import rejoin, savepack
    rate = UPLINK['bps']
    if on and rate is not None and rate < SLOW_UPLINK_BPS and not rejoin.resync_running():
        return savepack.XZ_SLOW_PRESET
    return savepack.XZ_PRESET


def save_cap(caps):
    """The master's cap for the session save, in bytes: what its create answer said, else an older master's 64 MiB."""
    value = (caps or {}).get(netkit.SESSION_SAVE)
    return value if type(value) is int and value > 0 else OLD_SAVE_CAP


def savepack_name():
    return netkit.SESSION_SAVE + '.pack'


def mib(size):
    return f'{size / (1 << 20):.1f} MiB'


def too_large_lines(saved, packed, cap):
    """The page's lines for a session save the master does not take: its size as saved, packed (when it was) and the
    server's limit (when known)."""
    sizes = f'{mib(saved)} as saved' + (f', {mib(packed)} packed' if packed is not None else '')
    limit = f': the master server takes at most {mib(cap)}' if cap else ''
    return (f'The saved game is too large for the master server ({sizes}){limit}.',
            'Host it on the local network (LAN), where the save goes from this PC to the players directly.')


# Process-local cache of negative NAT + reachability results keyed by (id(nat), gateway_ip, local_ip, port, tcp_port).
# Avoids repeating a silent-router port-map + probe wait on re-hosts / cancel+reopen within the same launcher process.
NAT_NEGATIVE_CACHE_TTL_S = 300.0
_NAT_NEGATIVE_CACHE_LOCK = threading.Lock()
_NAT_NEGATIVE_CACHE = {}   # key -> (monotonic_at, reach_dict)


def clear_nat_cache():
    """Clear the process-local host NAT/probe negative cache (for tests or network changes)."""
    with _NAT_NEGATIVE_CACHE_LOCK:
        _NAT_NEGATIVE_CACHE.clear()


def _nat_cache_key(nat, port, tcp_port):
    """(id(nat), gateway_ip, local_ip, port, tcp_port) when nat exposes gateway discovery, else None."""
    gw_fn = getattr(nat, 'default_gateway', None)
    if not callable(gw_fn):
        return None
    try:
        gw = gw_fn()
    except OSError:
        return None
    if not gw:
        return None
    local_ip = ''
    ip_fn = getattr(nat, 'local_ip_towards', None)
    if callable(ip_fn):
        try:
            local_ip = ip_fn((gw, getattr(nat, 'PCP_PORT', 5351)))
        except OSError:
            local_ip = ''
    return (id(nat), gw, local_ip, int(port), int(tcp_port))


def release_mapping(mapping, log):
    try:
        mapping.release()
    except OSError as error:
        log(f'netplay: the port mapping was not deleted: {error}')


def mapping_name(mapping, direct):
    """The state's network.mapping: how this PC is reachable (or 'none')."""
    if mapping is not None:
        method = str(getattr(mapping, 'method', '') or '').lower()
        return MAPPING_NAMES.get(method, method or 'upnp')
    return 'manual' if direct else 'none'


VLAN_HOST_LINE = 'Virtual LAN: the other players reach this PC over their virtual LAN; the relay runs on this PC.'


def network_line(network):
    mode = network.get('mode')
    if mode == 'direct' and network.get('path') == 'vlan':
        line = VLAN_HOST_LINE
    elif mode == 'direct':
        how = {'upnp': 'UPnP', 'natpmp': 'NAT-PMP', 'pcp': 'PCP', 'manual': 'a forwarded port'}.get(network.get('mapping'), 'its ports')
        line = f'Direct: the other players reach this PC ({how}).'
    elif mode == 'relay' and network.get('mapping') not in (None, 'none', 'manual'):
        # the router opened the ports, yet the master's probe did not reach this PC: a firewall on the PC (Windows Defender
        # Firewall has never been told about a release's own python.exe; the live run of 23 Nov)
        line = 'Through the server\'s relay: a firewall on this PC blocks the ports the router opened.'   # Allow: FIREWALL
    elif mode == 'relay' and network.get('relay_only'):
        line = 'Through the master server\'s relay (relay only: no port mapping on the router).'
    elif mode == 'relay' and network.get('drop_in'):
        line = 'Through the master server\'s relay (drop-in players join there).'
    elif mode == 'relay' and network.get('vlan'):
        line = ('Not reachable from outside: on the server\'s relay, or on this PC\'s own when every player reaches it '
                'over a virtual LAN (Hamachi, Radmin, ZeroTier, Tailscale).')
    elif mode == 'relay':
        line = 'Through the master server\'s relay (this PC is not reachable from outside).'
    else:
        line = 'On the local network.'
    if network.get('ping_ms') is not None:
        line += f' Ping to the server {network["ping_ms"]} ms.'
    return line


def hosting_lines(game, players, full):
    opened = game.get('open') or ()
    if opened and game.get('continued'):
        return continued_open_lines(game, players, full)
    if opened:
        return drop_in_lines(game, players, full)
    joined = len(players)
    ready = sum(1 for row in players if row['ready'])
    lines = [f'Join code: {game["code"]} (on the clipboard). Send it to the others.',
             f'{"Public" if game["public"] else "Private"} game, {joined} of {game["players_max"]} players here, {ready} ready.',
             network_line(game['network'])]
    if game.get('continued'):
        lines += continued_lines(game, players)
    if game.get('start_refused'):
        lines.append(game['start_refused'])
    elif full:
        lines.append('Every player is ready: Start the game when you are.')
    elif game.get('continued'):
        lines.append(CONTINUED_START if joined > 1 else 'Start plays it alone. ' + CONTINUED_START.replace('Start without them: t', 'T'))
    elif joined > 1 and ready == joined and not game.get('joinable'):
        lines.append(PARTIAL_START)
    elif game.get('start_asked'):
        lines.append(f'Start waits for every player: this session is made for {game["players_max"]}.')
    else:
        lines.append(f'The game loads when all {game["players_max"]} players are ready.')
    return lines


def drop_in_lines(game, players, full):
    """A drop-in game before its start: the common load's players, then the drop-in slots."""
    opened = game['open']
    start = game['players_max'] - len(opened)
    here = [row for row in players if row['slot'] not in opened]
    ready = sum(1 for row in here if row['ready'])
    lines = [f'Join code: {game["code"]} (on the clipboard). Send it to the others.',
             f'{"Public" if game["public"] else "Private"} game, {len(here)} of {start} players here, {ready} ready; '
             f'{len(opened)} drop-in slot{"" if len(opened) == 1 else "s"} for players who come later.',
             network_line(game['network'])]
    if full:
        lines.append('Every player is ready: Start the game when you are; drop-in players join it while it runs.')
    else:
        lines.append(f'The game loads when all {start} players are ready.')
    return lines


def continued_open_lines(game, players, full):
    """A continued game whose new players join while it runs: the code, who is here, the continued game's lines, then
    what Start does (the places of returning players who are not here stay open: HostJob.open_places)."""
    opened = game['open']
    start = game['players_max'] - len(opened)
    here = [row for row in players if row['slot'] not in opened]
    ready = sum(1 for row in here if row['ready'])
    lines = [f'Join code: {game["code"]} (on the clipboard). Send it to the others.',
             f'{"Public" if game["public"] else "Private"} game, {len(here)} of {start} players here, {ready} ready.',
             network_line(game['network'])]
    lines += continued_lines(game, players)
    if game.get('start_refused'):
        lines.append(game['start_refused'])
    elif full:
        lines.append(CONTINUED_OPEN_START)
    elif game.get('line_changes'):   # HostJob.places_to_open: with friends here on such a line the start waits for the missing one
        lines.append(LINE_CHOSEN_OPEN if len(players) > 1 else OPEN_STAYS_EMPTY)
    else:
        lines.append(OPEN_NOT_LATER if game.get('late_joins') is False else OPEN_COMES_LATER)
    return lines


def drop_in_session_line(game, players):
    """During a drop-in game: how many drop-in slots are taken."""
    opened = game.get('open') or ()
    taken = sum(1 for row in players if row['slot'] in opened)
    return f'Drop-in: {taken} of {len(opened)} slot{"" if len(opened) == 1 else "s"} taken; the code still works for them.'


def lan_lines(game, lobby_host, full=False):
    names = ', '.join(f'player {slot}' for slot in sorted(lobby_host.players)) or 'nobody yet'
    net = game.get('network') or {}
    # no address on the page (a video or stream shows it): the invite code carries it, the log keeps it
    if net.get('offline_direct'):
        p = net.get('udp_port') or lobby_host.port
        method = str(net.get('mapping') or 'router').upper()
        header = f'Hosting directly via {method} port forwarding (port {p}, TCP+UDP).'
    else:
        header = f'Hosting on the local network (port {lobby_host.port}, TCP+UDP).'
    about = game.get('code_note') or {}   # the lobby server did not answer (homecode.home_note)
    lines = [header,
             f'Invite code ({"press Copy" if about.get("home") else "on the clipboard"}): {game["invite"]}',
             f'Joined: {names} ({len(lobby_host.players) + 1} of {lobby_host.clients}).',
             'Every player is ready: Start the game when you are.' if full else
             'Start the game once every player has joined and is ready.']
    if about.get('home'):
        lines[0] = about['text']
    if net.get('offline_lan_only') and net.get('mode') == 'lan':
        lines.append(f'Local network only: automatic port forwarding did not succeed '
                     f'(enable UPnP/NAT-PMP, forward port {lobby_host.port} TCP+UDP, '
                     f'or use Tailscale/ZeroTier for internet friends).')
    opened = game.get('open') or ()
    if opened:   # 11 Dec: drop-in slots on this PC's own relay (no server)
        start = lobby_host.clients - len(opened)
        lines[3] = ('Every player is ready: Start the game when you are; drop-in players join it while it runs.' if full
                    else f'The game loads when all {start} players are ready and you start it.')
        lines.insert(3, f'{len(opened)} drop-in slot{"" if len(opened) == 1 else "s"} for players who come later, with the '
                        'invite code, while the game runs.')
    if game.get('continued'):
        lines[2:2] = continued_lines(game, lobby_host.rows())
        if not full and not opened:
            lines[-1] = CONTINUED_START if lobby_host.players else 'Start plays it alone. ' + CONTINUED_START.replace('Start without them: t', 'T')
        elif not full:   # instead of the drop-in places' line, too: the page has six rows, and what Start does was cut off
            lines[-2:] = [game.get('start_refused') or OPEN_COMES_LATER]
    elif not full and not opened and lobby_host.players and all(p.ready for p in lobby_host.players.values()):
        lines[-1] = PARTIAL_START
    if game.get('note'):
        lines.append(game['note'])
    if about and not about.get('home'):
        lines.append(about['text'])
    return lines


# The round of a host who started a continued game alone (alone_start): its game at the master is over, so its code is dead.
ALONE_LINE = ('You play this round alone: nobody can join it. To play together, end it and host it again when your friends '
              'are ready to join.')
ALONE_WITH_A_ROOM = 'You play alone until a friend joins: the game is then saved and loaded again, with the friend in it.'


def session_network_line(start, game):
    if (game.get('network') or {}).get('alone'):
        return ALONE_LINE
    if start.mode == 'lan':
        return f'On the local network; the relay runs on this PC (UDP {start.port}).'
    if start.mode == 'direct' and getattr(start, 'path', '') == 'vlan':
        return f'Virtual LAN: the relay runs on this PC (UDP {start.port}).'
    if start.mode == 'direct':
        return f'Direct: the relay runs on this PC (UDP {start.port}).'
    if getattr(start, 'path', '') == 'turn':
        return f'Cloudflare TURN: local relay (UDP {start.port}) bridged via edge.'
    return 'Through the master server\'s relay.'


# ---- resync pre-upload: create_game + savepack + upload overlapping X4's return to the start menu ----
# '1': on. Off by default (24 Dec) until it was played: its game has the old join code at once, so joiners are in it before the host
# claims it; a host that then makes another one takes them along (cancel, netjoin.join_master).
PRE_UPLOAD_SWITCH = 'X4MP_PRE_UPLOAD'
DISCARD_WAIT_S = 25.0   # the master's answer to a game being made right now, before that game can be thrown away
_PRE_UPLOAD_LOCK = threading.Lock()
_PRE_UPLOAD = [None]


def pre_upload_on(config=None, environ=None):
    """The resync host's upload ahead: on in every session (X4MP_PRE_UPLOAD=0: off; off too with X4MP_RESYNC_NET=0)."""
    env = os.environ if environ is None else environ
    if (env.get(PRE_UPLOAD_SWITCH) or '1').strip() != '1':
        return False
    return netplay.resync_net(config, env)


PRE_UPLOAD_KEY = ('save', 'recipe', 'name', 'public', 'players', 'open slots', 'joinable', 'host slot', 'continues', 'direct', 'virtual LAN')


def pre_upload_match_key(files, name, public, total, opened, joinable, host_slot, continues_id, direct, vlan):
    """Exact compatibility tuple for claiming a pre-uploaded master game in HostJob.host_master."""
    recipe_json = json.dumps(netkit.sanitized(files.recipe), sort_keys=True)
    return (
        str(getattr(files, 'sha256', '') or ''),
        recipe_json,
        str(name or ''),
        bool(public),
        int(total),
        tuple(sorted(int(k) for k in (opened or ()))),
        bool(joinable),
        int(host_slot),
        str(continues_id or ''),
        bool(direct),
        json.dumps(vlan, sort_keys=True) if vlan else '',
    )


def _lan_candidates_for(net, log):
    netifs = (net or {}).get('netifs')
    if netifs is None:
        return [lobby.local_address()]
    try:
        rows = netifs.addresses()
    except OSError as error:
        log(f'netplay: the interfaces could not be listed: {error}')
        return [lobby.local_address()]
    found = [str(row.get('ip')) for row in rows
             if isinstance(row, dict) and netplay.session.IPV4.fullmatch(str(row.get('ip')))]
    return list(dict.fromkeys(found)) or [lobby.local_address()]


def _vlan_offer_for(config, net, port, tcp_port, log):
    """HostJob.vlan_offer's offer, also for the upload ahead: the two are compared (pre_upload_match_key)."""
    if not netplay.vlan_path(config):
        return None
    netifs = (net or {}).get('netifs')
    override = netplay.vlan_override()
    if override is not None:
        site = getattr(netifs, 'site_address', None) if netifs is not None else None
        found = [(ip, 'other') for ip in override if not (callable(site) and site(ip))]
    elif netifs is None or not callable(getattr(netifs, 'virtual_addresses', None)):
        return None
    else:
        try:
            found = netifs.virtual_addresses(netifs.addresses())
        except OSError as error:
            log(f'netplay: the interfaces could not be listed: {error}')
            return None
    found = found[:VLAN_OFFER_MAX]
    if not found:
        return None
    return {'candidates': [ip for ip, _ in found], 'udp_port': port, 'tcp_port': tcp_port,
            'kinds': [kind for _, kind in found]}


def code_holder(rejoin):
    """{game_id, secret} the next round continues: whoever held the join code last. That is the ended game's waiting room when it
    had one (waitroom.WaitRoom.holder), else the ended game; None: neither is known."""
    for held in ((rejoin or {}).get('code_holder'), rejoin):
        if isinstance(held, dict) and held.get('game_id') and held.get('secret'):
            return {'game_id': str(held['game_id']), 'secret': str(held['secret'])}
    return None


def friend_starts(rejoin, had):
    """What the new players out of the waiting room bring, for the session of their round (netkit.milestone_session): their own
    custom starts, and the game's starts they picked on places of the save (its `had` players) nobody ever sat in. For the
    places behind those the request has them (starts=)."""
    from . import customstarts
    friends = {int(k): one for k, one in ((rejoin or {}).get('friends') or {}).items()}
    cards = {k: one['card'] for k, one in friends.items() if one.get('card')}
    stock = {k: one['start'] for k, one in friends.items() if k <= int(had) and one.get('start') and k not in cards}
    return {**({'slot_cards': cards, 'card_rules': customstarts.host_rules()} if cards else {}), **({'slot_starts': stock} if stock else {})}


def friend_keys(rejoin, players):
    """The slot keys of the new players out of the waiting room (rejoin.next_info's friends), each kept for that friend."""
    return {str(k): one['key'] for k, one in ((rejoin or {}).get('friends') or {}).items() if one.get('key') and int(k) <= int(players or 0)}


def kept_places(master, keys):
    """create_game's manifest= in the round after a resync: whose places its lobby has, {slot: the first KEY_PART characters of
    the key of its player's name}. The server gives a player it does not know the first free place; his launcher leaves it to its
    player (netjoin.place_of_another)."""
    import inspect
    try:
        takes = 'manifest' in inspect.signature(master.create_game).parameters
    except (TypeError, ValueError, AttributeError):
        takes = False
    return {'manifest': {'places': {str(k): v[:netplay.KEY_PART] for k, v in keys.items()}}} if takes and keys else {}


def brought_of(rejoin, saved, request):
    """{place: {'start', 'card', 'save'}} of this round's players who are new to its save (rejoin.played_since): what they
    brought out of the waiting room (friend_starts), or the start asked for with their places. save: the save's id."""
    asked = {str(k): {'start': one} for k, one in dict(getattr(request, 'starts', ()) or ()).items()} if saved else {}
    return {k: {'start': one.get('start') or '', 'card': one.get('card'), 'save': (saved or {}).get('id')}
            for k, one in {**asked, **((rejoin or {}).get('friends') or {})}.items()}


def kept_keys(saved, own_slot, again, players):
    """The slot keys of the round after a restart, the HostJob's and those of the upload before it: the save's players; where it
    names nobody, whoever sat there in the ended round (again['seated']: he came while the game ran) or held the place while
    nobody did (names_held), else the place's own key (a nameless player gets his old one back too); and the new players'."""
    from . import rejoin, savedgames
    if not saved:
        return {}
    keys, held = savedgames.slot_keys(saved, own_slot), {**((again or {}).get('names') or {}), **((again or {}).get('seated') or {})}
    for k in range(1, int(saved.get('players') or 0) + 1):
        if k != own_slot and str(k) not in keys:
            key = savedgames.name_key(str(held.get(str(k)) or ''))
            keys[str(k)] = key if key and key not in keys.values() else rejoin.slot_key(k)
    return {**keys, **friend_keys(again, players)}


def given_keys(keys, rejoin):
    """kept_keys as a lobby gives its places away: without the place that a friend out of the waiting room got who has no name. Nobody
    can find a key for him, and with one on his own place the lobby gave him the first free one: somebody else's, which his launcher
    left to that player again and again (netjoin.place_of_another), while everybody waited for him in his own. kept_places names his
    place all the same: a friend with a name leaves it to him."""
    nameless = {str(k) for k, one in ((rejoin or {}).get('friends') or {}).items() if not one.get('key')}
    return {k: key for k, key in keys.items() if str(k) not in nameless}


def _slot_fields_for(saved, chat_name, players_max):
    fields = {}
    own = netplay.clean_name(chat_name or '')
    if own:
        fields['host_name'] = own
    names = {int(k): netplay.clean_name(v) for k, v in ((saved or {}).get('names') or {}).items()
             if str(k).isdigit() and isinstance(v, str) and netplay.clean_name(v)}
    had = int((saved or {}).get('players') or 0)
    new = tuple(range(had + 1, players_max + 1)) if saved and 0 < had < players_max else ()
    if names:
        fields['slot_names'] = names
    if new:
        fields['new_slots'] = new
    return fields


def send_again(master, game, name, path, errors, log, check, on_its_way=None):
    """One session file to the server, sent again from its start when the connection broke: a line that drops for a moment
    in a big save ended the round for every player. So did 'slow down', the server's word to an address that asks too often
    (masterclient.SLOW_DOWN: several players in one house). Before that the server is asked what became of the try (came_after_all).
    UPLOAD_AGAIN_S after the break it is given up, the seconds in which the server was still receiving not counted. A try that
    ran longer than a dead line is waited for has moved: its break counts anew, UPLOAD_BREAKS times. Returns the seconds of
    the try that arrived."""
    broke, breaks, first = None, 0, None
    while True:
        began = time.monotonic()
        try:
            master.upload(game['game_id'], game['secret'], name, path)
            return time.monotonic() - began
        except errors as error:
            if getattr(error, 'code', '') not in ('unreachable', 'busy') and not getattr(error, 'slow_down', False):
                raise
            now = time.monotonic()
            first = first or error   # what broke it: a 'busy' behind it tells a player nothing
            if broke is None or (now - began > UPLOAD_MOVED_S and breaks < UPLOAD_BREAKS):
                broke, breaks = now, breaks + 1
            elif now - broke >= UPLOAD_AGAIN_S:
                raise first
            why = netplay.error_why(error)
        there, coming = came_after_all(master, game, name, path, errors, log, check, on_its_way)
        if there:
            return time.monotonic() - began
        broke += coming
        log(f'netplay: the upload of {name} broke off after {now - began:.1f} s ({why}): sent once more')


def came_after_all(master, game, name, path, errors, log, check, on_its_way=None):
    """Behind a break at this end: (True when the file stands at the server whole, the seconds in which the server was still
    receiving it). Something near the PC may take a save in a second and let it out in a minute: the launcher hears no answer
    and calls it broken off, while the server receives it. A second copy sent then only keeps the server busy (26 Dec: the
    first one stood there whole for 30 s when the round was given up). So nothing is sent as long as the server receives (it
    lets a dead line go after its 30 s), and before anything is sent it is asked what it has."""
    began, coming = time.monotonic(), 0.0
    while True:
        end = time.monotonic() + UPLOAD_PAUSE_S
        while time.monotonic() < end:
            check()
            time.sleep(min(LOOP_S, UPLOAD_PAUSE_S))
        check()
        try:
            if master.receiving(game['game_id'], game['secret'], name):
                if not coming:
                    log(f'netplay: the server is still receiving {name}: waited for, not sent again')
                    if on_its_way:
                        on_its_way()
                coming = time.monotonic() - began
                continue
            if master.stands(game['game_id'], game['host_ticket'], name, path):
                log(f'netplay: {name} stands at the server whole, {time.monotonic() - began:.1f} s after its upload broke '
                    'off here: taken as sent')
                return True, coming
            return False, coming
        except errors as error:   # no answer: asked on, as long as a dead line is waited for
            if getattr(error, 'status', 0) == 404:   # the game is gone
                raise
            if time.monotonic() - began - coming >= UPLOAD_AGAIN_S:
                return False, coming


class PreUpload:
    """Overlaps continued-session packaging, master create_game, and file upload with X4's return to the start
    menu during a host resync. Strictly cleaned up (heartbeat stopped + master.delete) on cancel, error, or mismatch."""

    def __init__(self, *, config, net, master_fn, saved, request, rejoin_info, work_dir, chat_name,
                 runs_folder=None, install=None, save_reports=True, settle=None, log=print):
        self.config = config
        self.net = net
        self.master_fn = master_fn
        self.saved = with_older_names(saved, runs_folder) if runs_folder else saved
        self.request = request
        self.rejoin_info = dict(rejoin_info or {})
        self.work_dir = Path(work_dir)
        self.chat_name = chat_name or ''
        self.install = install
        self.save_reports = bool(save_reports)
        self.settle = settle
        self.log = log
        self.lock = threading.Lock()
        self.cancelled = threading.Event()
        self.done = threading.Event()
        self.snapshot_key = None
        self.key = None
        self.status_text = 'Uploading the continued session for the other players...'
        self.master = None
        self.created = None
        self.game = None
        self.heartbeat = None
        self.pack_job = None
        self.uploaded_bytes = 0
        self.packed = False
        self.uploaded_delta = False
        self.ok = False
        self.claimed = False
        self.cleaned = False
        self.creating = False           # the master is asked for the game now: its answer decides what there is to delete
        self.gone = threading.Event()   # thrown away, and the master holds no game of it any more
        self.upload_dir = self.work_dir / 'pre-upload'
        self.thread = threading.Thread(target=self._run, name='nethost-pre-upload', daemon=True)

    def start(self):
        self.thread.start()
        return self

    def _check_cancel(self):
        if self.cancelled.is_set():
            raise netplay.Cancelled()

    def on_its_way(self):
        self.status_text = f'{resyncline.ON_ITS_WAY}...'

    def not_ahead(self, why):
        """Nothing is uploaded beside X4's leave: the next round does it, which everybody waits for. The log says why."""
        self.log(f'resync: nothing is uploaded ahead ({why}): the continue uploads normally')

    def cancel(self):
        """Thrown away. Its game has left the master when this returns, also while its upload still runs: as long as it is
        there, the next game that continues the same one gets another join code, and the players hold the old one."""
        self.cancelled.set()
        with self.lock:
            pack_job, creating = self.pack_job, self.creating
        if pack_job is not None:
            try:
                pack_job.stop()
            except Exception:   # noqa: BLE001
                pass
        if creating:
            self.done.wait(DISCARD_WAIT_S)
        self.cleanup()

    def alive(self):
        """The master still holds the game: a PC that slept, or a master that started again, has lost it. No answer at all
        says nothing about it."""
        try:
            self.master.heartbeat(self.game['game_id'], self.game['secret'], tick=0, state='lobby')
        except Exception as error:   # noqa: BLE001
            return getattr(error, 'status', 0) not in (403, 404)
        return True

    def cleanup(self):
        with self.lock:
            if self.claimed:
                return
            first, self.cleaned = not self.cleaned, True
        if not first:   # the other thread is at it: the game is gone when it is done
            self.gone.wait(DISCARD_WAIT_S)
            return
        try:
            self.throw_away()
        finally:
            self.gone.set()

    def throw_away(self):
        with self.lock:
            beat = self.heartbeat
            self.heartbeat = None
            game = self.game
            master = self.master
            pack_job = self.pack_job
            self.pack_job = None
        if pack_job is not None:
            try:
                pack_job.stop()
            except Exception:   # noqa: BLE001
                pass
        if beat is not None:
            try:
                beat.stop()
            except Exception:   # noqa: BLE001
                pass
        if master is not None and isinstance(game, dict) and game.get('game_id') and game.get('secret'):
            try:
                master.delete(game['game_id'], game['secret'])
            except Exception as error:   # noqa: BLE001
                self.log(f'resync: pre-uploaded game was not deleted at the master: {netplay.error_why(error)}')
        shutil.rmtree(self.upload_dir, ignore_errors=True)

    def _run(self):
        import inspect
        from . import netkeep, rejoin, savepack, savedgames
        began = time.monotonic()
        try:
            self._check_cancel()
            if callable(self.settle):
                try:
                    self.settle(2.0)
                except Exception:   # noqa: BLE001
                    pass
            self._check_cancel()
            saved = self.saved
            way = joinchoice.of_game(self.rejoin_info)   # as the round itself does (HostJob.run)
            req = joinchoice.request_for(self.request, way)
            slot, _how = savedgames.own_slot(saved, self.chat_name)
            given = int(getattr(req, 'slot', 0) or 0)
            if given and 1 <= given <= int(saved['players']):
                slot = given
            players = int(getattr(req, 'players', 0) or 0)
            more = bool(players) and players != int(saved['players'])
            if more:
                if new_players_refusal(saved, players):
                    return self.not_ahead('new players this save cannot take')
                players = players or int(saved['players'])
                can_open = (slot == 1) if getattr(req, 'open_slots', ()) else True
                plan = continue_plan(saved, req, can_open=can_open, returning=False)
                total = plan['players']
                opened = tuple(plan['open'])
                new_start = plan['new_start']
            else:
                total = int(saved['players'])
                opened = ()
                new_start = None
            files = netkit.milestone_session(self.config.kit, saved['save'], total, opened, None, self.log,
                                             new_start=new_start if more else None, game=self.install,
                                             **friend_starts(self.rejoin_info, saved['players']))
            self._check_cancel()
            self.snapshot_key = str(Path(files.snapshot).resolve())
            files = netkit.session_unlimited(self.config.kit, files, self.log)
            want_rejoin = (netplay.slots_on(self.config) and not netplay.relay_only(self.config) and slot == 1
                           and way != joinchoice.SAFE)
            if want_rejoin or files.recipe.get('rejoin'):
                try:
                    files = netkit.session_with_rejoin(self.config.kit, files, want_rejoin, self.log)
                except (netkit.KitError, OSError) as error:
                    if not want_rejoin:
                        return self.not_ahead(f'its session was not made again: {error}')
            self._check_cancel()
            opened = drop_in(files)
            total = files.players
            start_players = total - len(opened)
            name = (req.name or (saved and saved.get('game_name'))
                    or (f'{start_players}+{len(opened)}-player game' if opened else f'{total}-player game'))
            public = bool(req.public)
            port = self.config.port
            tcp_port = port
            only = netplay.relay_only(self.config)
            own_relay = bool(opened) and netplay.dropin_direct(self.config) and not only
            joinable = bool(files.recipe.get('rejoin'))
            rejoin_slots = rejoin_of(files)
            if joinable and only:
                return self.not_ahead('a game to join while it runs, and only the server\'s relay')
            kept = netkeep.peek((port, tcp_port))
            if (opened and not own_relay) or only:
                direct = False
            elif netplay.no_direct():
                direct = False
            elif kept is not None:
                reach = dict(kept.reach or {})
                direct = bool(reach.get('tcp') and reach.get('udp'))
            else:   # no parked NAT/probe state: let HostJob run ports_and_probe normally
                return self.not_ahead('the ports of the round before are not kept')
            if joinable and not direct:
                return self.not_ahead('a game to join while it runs, and this PC is not reached from outside')
            master, note = self.master_fn()
            if master is None:
                return self.not_ahead(f'no server: {note}' if note else 'no server')
            self._check_cancel()
            errors = netplay.master_error_types(self.net)
            if kept is not None and kept.pings is not None:
                pings = dict(kept.pings)
            else:
                pings = netplay.site_pings(master, self.net, self.log)
            self._check_cancel()
            lan = {'candidates': _lan_candidates_for(self.net, self.log), 'udp_port': port, 'tcp_port': tcp_port}
            auto = not joinable and not ((opened and not own_relay) or only)
            vlan = _vlan_offer_for(self.config, self.net, port, tcp_port, self.log) if auto and not direct else None
            served = netplay.server_pings(pings) if opened else None
            continues_id = str(self.rejoin_info.get('game_id') or '')
            held, continues_kw = code_holder(self.rejoin_info), {}
            if held is not None:
                try:
                    if 'continues' in inspect.signature(master.create_game).parameters:
                        continues_kw = {'continues': held}
                except (TypeError, ValueError, AttributeError):
                    pass
            report_kw = {}
            if not self.save_reports:
                try:
                    if 'report_save' in inspect.signature(master.create_game).parameters:
                        report_kw = {'report_save': False}
                except (TypeError, ValueError, AttributeError):
                    pass
            slot_keys = kept_keys(saved, slot, self.rejoin_info, total)
            slot_fields = _slot_fields_for(saved, self.chat_name, total)
            self.key = pre_upload_match_key(files, name, public, total, opened, joinable,
                                            slot, continues_id, direct, vlan)
            waitroom.settled()   # (HostJob's create)
            with self.lock:
                self._check_cancel()
                self.creating = True
            self.log(f'resync: pre-uploading the continued game to the master beside X4\'s leave ({name})')
            created = master.create_game(
                name, public, self.config.release, total, files.sha256,
                open_slots=opened,
                want='direct' if joinable else 'relay' if (opened and not own_relay) or only else 'auto',
                direct={'udp_port': port, 'tcp_port': tcp_port} if direct else None,
                lan=lan,
                adaptive=session.adaptive_window(files.overlay) or served is not None,
                pings=served if served is not None else pings,
                **game_start_field(files),
                **({'slot_keys': given} if (given := given_keys(slot_keys, self.rejoin_info)) else {}),
                **({'host_slot': slot} if slot != 1 else {}),
                **continues_kw,
                **places_back(rejoin_slots if joinable else (), opened if own_relay and direct else ()),
                **({'vlan': vlan} if vlan else {}),
                **report_kw,
                **slot_fields,
                **kept_places(master, slot_keys),
            )
            if slot != 1 and (not isinstance(created, dict) or created.get('host_slot') != slot):
                if isinstance(created, dict) and netplay.GAME_ID.fullmatch(str(created.get('game_id') or '')):
                    try:
                        master.delete(created['game_id'], str(created.get('secret') or ''))
                    except Exception:   # noqa: BLE001
                        pass
                # older master: let HostJob run its slot-1 fallback + notice
                return self.not_ahead('the server does not take this player as the host')
            game = checked_created(created)
            beat = netplay.Heartbeat(master, game['game_id'], game['secret'], errors, self.log,
                                     state=lambda: ('lobby', 0))
            with self.lock:
                self.master = master
                self.created = created
                self.game = game
                self.heartbeat = beat
                self.creating = False
            self._check_cancel()
            folder = self.upload_dir
            paths = netkit.upload_files(files, folder, kit=self.config.kit, log=self.log)
            cap = save_cap(game.get('file_caps'))
            original_save = Path(paths[netkit.SESSION_SAVE])
            saved_size = original_save.stat().st_size
            packed_path = original_save
            pack_s, how = 0.0, 'as it is'
            used_delta = False
            if saved_size > cap or pack_wanted(saved_size):
                job = netkit.take_pack_ahead(files.snapshot)
                if job is None:
                    job = savepack.PackJob(original_save, folder / savepack_name(),
                                           preset=pack_preset(netplay.resync_net(self.config)))
                with self.lock:
                    self.pack_job = job
                try:
                    packed, header = job.wait(self._check_cancel)
                    packed_size, pack_s = packed.stat().st_size, job.seconds
                    rejoin.resync_step(self.log, 'packed')
                    if packed_size < saved_size and packed_size <= cap:
                        packed_path = packed
                        used_delta = isinstance(header, dict) and header.get('format') == savepack.DELTA_FORMAT
                        how = f'packed whole in {pack_s:.1f} s'
                    else:
                        packed.unlink(missing_ok=True)
                        if saved_size > cap:
                            return self.not_ahead(f'its save is too large for the server ({packed_size} bytes packed, {cap} allowed)')
                        how = f'as it is ({packed_size} bytes packed, no smaller)'
                except savepack.PackError as error:
                    if saved_size > cap:
                        return self.not_ahead(f'its save is too large for the server and cannot be packed: {error}')
                    how = f'as it is (not packed: {error})'
                finally:
                    with self.lock:
                        self.pack_job = None
            paths[netkit.SESSION_SAVE] = packed_path
            size = sum(Path(p).stat().st_size for p in paths.values())
            self.status_text = f'Uploading the session for the other players ({size >> 20} MB)...'
            packed_save = Path(paths[netkit.SESSION_SAVE]).name != netkit.SESSION_SAVE
            sent, send_s = 0, 0.0
            try:
                for fname, fpath in paths.items():
                    self._check_cancel()
                    seconds = send_again(master, game, fname, fpath, errors, self.log, self._check_cancel, self.on_its_way)
                    fsize = Path(fpath).stat().st_size
                    sent += fsize
                    if fname == netkit.SESSION_SAVE:
                        send_s = seconds
                        note_uplink(fsize, send_s)
                        self.log(f'resync: the save went {how}: {saved_size} -> {fsize} bytes, sent in {send_s:.1f} s '
                                 f'({fsize * 8 / 1e6 / max(send_s, 0.001):.1f} Mbit/s)')
            finally:
                if packed_path != original_save:
                    packed_path.unlink(missing_ok=True)
                shutil.rmtree(folder, ignore_errors=True)
            self._check_cancel()
            dt = time.monotonic() - began
            with self.lock:
                if self.cancelled.is_set():
                    return
                self.uploaded_bytes = sent
                self.packed = packed_save
                self.uploaded_delta = used_delta
                self.ok = True
            self.log(f'resync: pre-uploaded continued game {game["game_id"]} ({sent} bytes'
                     + (', delta' if used_delta else '') + f') in {dt:.1f} s beside the leave')
            rejoin.resync_step(self.log, 'pre_uploaded')
            perflog.record('host', 'pre_upload_ms', dt * 1000.0, bytes=sent, packed=packed_save,
                           delta=used_delta, ok=True, pack_ms=round(pack_s * 1000), send_ms=round(send_s * 1000))
        except netplay.Cancelled:
            pass
        except Exception as error:   # noqa: BLE001 - never blocks or breaks the resync; HostJob uploads normally
            if not self.cancelled.is_set():   # else its game was deleted under its upload: said where it was thrown away
                self.log(f'resync: pre-upload skipped ({type(error).__name__}: {error}): the continue uploads normally')
        finally:
            if not self.ok or self.cancelled.is_set():
                self.cleanup()
            self.done.set()


def start_pre_upload(**kwargs):
    """Start a resync PreUpload in the background, cancelling any older unclaimed one."""
    cancel_pre_upload(kwargs.get('log', print))
    pre = PreUpload(**kwargs)
    with _PRE_UPLOAD_LOCK:
        _PRE_UPLOAD[0] = pre
    return pre.start()


def pre_upload_covers(snapshot):
    """True when an active or completed PreUpload already covers `snapshot` (so early_pack skips duplicate packing)."""
    try:
        key = str(Path(snapshot).resolve())
    except (OSError, TypeError):
        return False
    with _PRE_UPLOAD_LOCK:
        pre = _PRE_UPLOAD[0]
    if pre is None or pre.cancelled.is_set():
        return False
    if pre.done.is_set() and not pre.ok:
        return False
    return pre.snapshot_key == key


def take_pre_upload(match_key, check=None, show=None, log=print):
    """Wait for and claim a matching PreUpload, or cancel & delete it. Returns PreUpload or None. However long the host needed
    to come here, a game the master still holds is taken: the other players may be in it already (24 Dec: at 180 s it was
    thrown away, with everybody in it)."""
    with _PRE_UPLOAD_LOCK:
        pre = _PRE_UPLOAD[0]
        _PRE_UPLOAD[0] = None
    if pre is None:
        return None
    if pre.cancelled.is_set():
        pre.cleanup()
        return None
    try:
        while not pre.done.is_set():
            if pre.key is not None and pre.key != match_key:
                _not_the_same(pre, match_key, log)
                pre.cancel()
                return None
            if callable(check):
                check()
            if callable(show):
                show(pre.status_text)
            pre.done.wait(0.2)
    except BaseException:
        pre.cancel()
        raise
    if pre.ok and pre.key != match_key:
        _not_the_same(pre, match_key, log)
    elif pre.ok and not pre.alive():
        log('resync: the master no longer holds the pre-uploaded game: the continue makes it again')
    else:
        with pre.lock:
            if pre.ok and not pre.cancelled.is_set() and pre.game is not None:
                pre.claimed = True
                return pre
    pre.cancel()
    return None


def _not_the_same(pre, match_key, log):
    changed = [what for what, a, b in zip(PRE_UPLOAD_KEY, pre.key or (), match_key) if a != b]
    log(f'resync: the pre-uploaded game is not the one to host now ({", ".join(changed) or "unknown"}): thrown away')


def cancel_pre_upload(log=print, only=None):
    """Cancel and clean up any unclaimed PreUpload (called on launcher exit or non-resync host); only: no other than this."""
    with _PRE_UPLOAD_LOCK:
        pre = _PRE_UPLOAD[0]
        if only is not None and pre is not only:
            return
        _PRE_UPLOAD[0] = None
    if pre is not None:
        pre.cancel()

