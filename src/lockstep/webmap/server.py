"""Pure-stdlib HTTP server for the X4 Online Live Galaxy Web Map (`x4ls webmap`)."""
from __future__ import annotations

import dataclasses
import gzip
from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
import secrets
import signal
import threading
from urllib.parse import urlsplit

from .extractor import MapStore

UI_HTML_PATH = Path(__file__).resolve().parent / 'ui.html'


def normalize_base_path(base_path: str) -> str:
    raw = (base_path or '').strip()
    if not raw or raw == '/':
        return ''
    if not raw.startswith('/'):
        raw = '/' + raw
    return raw.rstrip('/')


@dataclasses.dataclass
class WebMapOptions:
    lanes: Path | None = None
    runs: Path | None = None
    save: Path | None = None
    live_file: Path | None = None
    host: str = '127.0.0.1'
    port: int = 8088
    base_path: str = ''
    dashboard_url: str = ''
    title: str = "Silver's Multiplayer Mod: live map"
    poll_seconds: float = 2.0
    peer_live_file: Path | None = None
    local_stop: bool = False


def render_ui_html(title: str, base_path: str, dashboard_url: str, *,
                   stop_token: str = '') -> bytes:
    template = UI_HTML_PATH.read_text(encoding='utf-8')
    cfg = {
        'title': title or "Silver's Multiplayer Mod: live map",
        'basePath': normalize_base_path(base_path),
        'dashboardUrl': (dashboard_url or '').strip(),
        'stopToken': stop_token,
    }
    safe_json = json.dumps(cfg, ensure_ascii=False).replace('</', '<\\/')
    html = template.replace('__X4_WEBMAP_TITLE__', _escape_html(cfg['title']))
    html = html.replace('__X4_WEBMAP_CONFIG_JSON__', safe_json)
    return html.encode('utf-8')


def _escape_html(text: str) -> str:
    return (
        text.replace('&', '&amp;')
        .replace('<', '&lt;')
        .replace('>', '&gt;')
        .replace('"', '&quot;')
    )


class WebMapHTTPServer(ThreadingHTTPServer):
    allow_reuse_address = True
    daemon_threads = True

    def __init__(self, server_address: tuple[str, int], store: MapStore, options: WebMapOptions) -> None:
        self.store = store
        self.options = options
        self.session_map = None
        self._start_lock = threading.Lock()
        self.lazy = False
        self.base_path = normalize_base_path(options.base_path)
        self.stop_token = secrets.token_urlsafe(32) if options.local_stop else ''
        self._ui_bytes = render_ui_html(options.title, self.base_path, options.dashboard_url,
                                        stop_token=self.stop_token)
        self._ui_gzip = gzip.compress(self._ui_bytes, compresslevel=6)
        super().__init__(server_address, _WebMapHandler)


class _WebMapHandler(BaseHTTPRequestHandler):
    server: WebMapHTTPServer

    def log_message(self, format: str, *args) -> None:  # noqa: A002
        # Quiet request logging; errors still surface via stderr if needed
        return

    def _strip_route(self, raw_path: str) -> tuple[str | None, str | None]:
        """Return (route, redirect_location) supporting both prefixed and proxy-stripped paths."""
        path = urlsplit(raw_path).path or '/'
        bp = self.server.base_path
        if bp:
            if path == bp:
                return None, bp + '/'
            if path.startswith(bp + '/'):
                return path[len(bp):] or '/', None
            # Also accept root-relative requests when reverse-proxy strips --base-path
            if path in ('/', '/api/map.json', '/api/live.json', '/health'):
                return path, None
            return None, None
        return path, None

    def _wants_gzip(self) -> bool:
        ae = self.headers.get('Accept-Encoding', '')
        return 'gzip' in ae.lower()

    def _finish_response(self, payload: bytes = b'') -> None:
        # A tab can close while the initial save is parsed. Only handle a
        # disconnect writing to that client, never a failure preparing its data.
        try:
            self.end_headers()
            if payload:
                self.wfile.write(payload)
        except (BrokenPipeError, ConnectionResetError, ConnectionAbortedError):
            self.close_connection = True

    def _send_bytes(
        self,
        body: bytes,
        content_type: str,
        status: int = 200,
        cache_control: str = 'no-cache',
        etag: str | None = None,
        precompressed_gzip: bytes | None = None,
    ) -> None:
        if etag and self.headers.get('If-None-Match') == etag:
            self.send_response(HTTPStatus.NOT_MODIFIED)
            self.send_header('ETag', etag)
            self.send_header('Cache-Control', cache_control)
            self._finish_response()
            return

        use_gz = self._wants_gzip() and len(body) >= 1024
        payload = (precompressed_gzip if (use_gz and precompressed_gzip is not None) else (gzip.compress(body, compresslevel=5) if use_gz else body))
        self.send_response(status)
        self.send_header('Content-Type', content_type)
        self.send_header('Content-Length', str(len(payload)))
        self.send_header('Cache-Control', cache_control)
        self.send_header('X-Content-Type-Options', 'nosniff')
        if self.server.stop_token:
            self.send_header('X-Frame-Options', 'DENY')
        if etag:
            self.send_header('ETag', etag)
        if use_gz:
            self.send_header('Content-Encoding', 'gzip')
            self.send_header('Vary', 'Accept-Encoding')
        self._finish_response(payload)

    def do_HEAD(self) -> None:  # noqa: N802
        route, redir = self._strip_route(self.path)
        if redir:
            self.send_response(HTTPStatus.MOVED_PERMANENTLY)
            self.send_header('Location', redir)
            self._finish_response()
            return
        if route in ('/', '/api/map.json', '/api/live.json', '/health'):
            self.send_response(HTTPStatus.OK)
            self._finish_response()
            return
        self.send_error(HTTPStatus.NOT_FOUND)

    def do_POST(self) -> None:  # noqa: N802
        # The button controls this one local process. Never accept a simple browser form or a proxy route.
        if self.path != '/api/stop' or not self.server.stop_token:
            self.send_error(HTTPStatus.NOT_FOUND)
            return
        host = f'127.0.0.1:{self.server.server_port}'
        if (self.client_address[0] != '127.0.0.1' or self.headers.get('Host') != host
                or self.headers.get('Origin') != 'http://' + host
                or self.headers.get('X-X4-Map-Stop') != self.server.stop_token):
            self.send_error(HTTPStatus.FORBIDDEN)
            return
        self._send_bytes(b'{"stopping":true}', 'application/json', cache_control='no-store')
        # ThreadingHTTPServer runs this handler outside serve_forever. Its owner closes the socket and watcher.
        self.server.shutdown()

    def do_GET(self) -> None:  # noqa: N802
        if self.server.stop_token and self.headers.get('Host') != f'127.0.0.1:{self.server.server_port}':
            self.send_error(HTTPStatus.FORBIDDEN)
            return
        route, redir = self._strip_route(self.path)
        if redir:
            self.send_response(HTTPStatus.MOVED_PERMANENTLY)
            self.send_header('Location', redir)
            self._finish_response()
            return

        if route == '/':
            self._send_bytes(
                self.server._ui_bytes,
                'text/html; charset=utf-8',
                cache_control='no-store' if self.server.stop_token else 'no-cache',
                precompressed_gzip=self.server._ui_gzip,
            )
            return

        if route in ('/api/map.json', '/api/live.json') and self.server.lazy:
            # The first reader initializes the store. A map request needs its
            # result, but concurrent live polls can use the current snapshot.
            if self.server._start_lock.acquire(blocking=route == '/api/map.json'):
                try:
                    if self.server.lazy:
                        self.server.store.start()
                        self.server.lazy = False
                finally:
                    self.server._start_lock.release()

        if route == '/api/map.json':
            raw, etag = self.server.store.get_map_bytes()
            self._send_bytes(
                raw,
                'application/json; charset=utf-8',
                cache_control='no-store' if self.server.session_map else 'public, max-age=5',
                etag=None if self.server.session_map else etag,
            )
            return

        if route == '/api/live.json':
            live = self.server.store.get_live_dict()
            raw = json.dumps(live, separators=(',', ':'), ensure_ascii=False).encode('utf-8')
            self._send_bytes(raw, 'application/json; charset=utf-8', cache_control='no-store')
            return

        if route == '/health':
            health = self.server.store.get_health()
            if self.server.session_map:
                health['session_map'] = self.server.session_map
            raw = json.dumps(health, separators=(',', ':')).encode('utf-8')
            self._send_bytes(raw, 'application/json; charset=utf-8', cache_control='no-store')
            return

        self._send_bytes(b'{"error":"not_found"}', 'application/json; charset=utf-8', status=404, cache_control='no-store')


def create_server(options: WebMapOptions, start_watcher: bool = True, *, lazy: bool = False) -> tuple[WebMapHTTPServer, MapStore]:
    if options.local_stop and (options.host != '127.0.0.1' or normalize_base_path(options.base_path)):
        raise ValueError('Local stop requires 127.0.0.1 without a base path')
    store = MapStore(
        lanes_dir=options.lanes,
        runs_dir=options.runs,
        save_path=options.save,
        live_file=options.live_file,
        peer_live_file=options.peer_live_file,
        title=options.title,
        poll_seconds=options.poll_seconds,
    )
    httpd = WebMapHTTPServer((options.host, int(options.port)), store, options)
    httpd.lazy = lazy
    try:
        if not lazy:
            if start_watcher:
                store.start()
            else:
                store.refresh_once()
    except Exception:
        httpd.server_close()
        raise
    return httpd, store


def run(options: WebMapOptions, *, open_browser: bool = False) -> int:
    httpd, store = create_server(options, start_watcher=True)
    bp = normalize_base_path(options.base_path)
    url = f'http://{options.host}:{httpd.server_port}{bp or ""}/'
    print(f'x4ls webmap: serving {url}', flush=True)
    if open_browser:
        import webbrowser
        threading.Thread(target=webbrowser.open, args=(url,), daemon=True).start()
    if options.lanes:
        print(f'x4ls webmap: watching lanes {options.lanes}', flush=True)
    if options.save:
        print(f'x4ls webmap: explicit save {options.save}', flush=True)

    stop_once = threading.Event()

    def _shutdown(_sig=None, _frame=None):
        if stop_once.is_set():
            return
        stop_once.set()
        threading.Thread(target=httpd.shutdown, daemon=True).start()

    try:
        signal.signal(signal.SIGINT, _shutdown)
        if hasattr(signal, 'SIGTERM'):
            signal.signal(signal.SIGTERM, _shutdown)
    except ValueError:
        pass

    try:
        httpd.serve_forever(poll_interval=0.5)
    finally:
        store.stop()
        httpd.server_close()
    return 0
