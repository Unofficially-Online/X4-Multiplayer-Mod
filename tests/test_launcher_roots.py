"""Whom the launcher trusts when it asks over HTTPS (roots.py, 1 January 2027: a player's launcher called the lobby server's
certificate expired, although the server had sent a good one).

The case, with certificates the openssl program makes here for the time of the test: root A; root B, signed by itself and twice by
A (one of these ended in 2025, one is good); a server's certificate by B. The server sends its own and the good B by A. A PC that
keeps the ended B by A among its intermediates (Windows' store CA) takes that one with Python's own context. Y stands one further
down: signed by B, once ended and once good, and a server's certificate by Y.
The PC's stores are made up in every test, so they run alike on Linux and Windows. Nothing leaves this PC."""
import ast
import contextlib
import hashlib
import http.client
import json
import os
import shutil
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import unittest
import urllib.error
import urllib.request
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import knownmodsnews, masterclient, roots, updatecheck  # noqa: E402

X1 = '96bcec06264976f37460779acf28c5a7cfe8a3c0aae11a8ffcee05c0bddf08c6'
X2 = '69729b8e15a86efc177a57afb7171dfc64add28c2fca8cf1507e34453ccb1470'
OPENSSL = shutil.which('openssl')
NAME = 'lobby.example'
NOWHERE = str(ROOT / 'no such folder' / 'roots.pem')
CONFIG = f'''[req]
distinguished_name = name
[name]
[ca]
default_ca = own
[own]
database = index.txt
serial = serial
new_certs_dir = .
default_md = sha256
policy = any
unique_subject = no
[any]
commonName = supplied
[root]
basicConstraints = critical,CA:TRUE
keyUsage = critical,keyCertSign
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid
[server]
basicConstraints = CA:FALSE
keyUsage = critical,digitalSignature
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid
subjectAltName = DNS:{NAME},IP:127.0.0.1
'''
GOOD = '20200101000000Z', '20991231235959Z'
ENDED = '20200904000000Z', '20250915160000Z'


def certificates(folder):
    """Writes them into folder: a.pem, b-self.pem, b-old.pem, b-good.pem, y-old.pem, y-good.pem, leaf.pem and leaf-old.pem
    (by B, good and ended) and leaf-y.pem (by Y) with their key leaf.key, and c.pem, a root that signed none of them."""
    def run(*words):
        subprocess.run([OPENSSL, *words], cwd=folder, check=True, capture_output=True, stdin=subprocess.DEVNULL, timeout=60)

    signer = {'a': 'a.pem', 'b': 'b-self.pem', 'y': 'y-good.pem'}

    def sign(out, whose, by, kind, dates):
        run('ca', '-batch', '-notext', '-config', 'own.cnf', '-extensions', kind, '-in', f'{whose}.csr', '-out', f'{out}.pem',
            '-startdate', dates[0], '-enddate', dates[1], '-keyfile', f'{by}.key',
            *(['-selfsign'] if whose == by else ['-cert', signer[by]]))
    for name, text in (('own.cnf', CONFIG), ('index.txt', ''), ('serial', '01\n')):
        (folder / name).write_text(text, encoding='ascii', newline='\n')
    for whose, title in (('a', 'Root A'), ('b', 'Root B'), ('c', 'Root C'), ('y', 'Y'), ('leaf', 'server')):
        run('req', '-new', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes', '-config', 'own.cnf',
            '-subj', f'/CN={title}', '-keyout', f'{whose}.key', '-out', f'{whose}.csr')
    sign('a', 'a', 'a', 'root', GOOD)
    sign('c', 'c', 'c', 'root', GOOD)
    sign('b-self', 'b', 'b', 'root', GOOD)
    sign('b-old', 'b', 'a', 'root', ENDED)
    sign('b-good', 'b', 'a', 'root', GOOD)
    sign('y-old', 'y', 'b', 'root', ENDED)
    sign('y-good', 'y', 'b', 'root', GOOD)
    sign('leaf', 'leaf', 'b', 'server', GOOD)
    sign('leaf-old', 'leaf', 'b', 'server', ENDED)
    sign('leaf-y', 'leaf', 'y', 'server', GOOD)


def sums(context):
    """The SHA-256 sums of the roots a context trusts."""
    return {hashlib.sha256(cert).hexdigest() for cert in context.get_ca_certs(binary_form=True)}


@contextlib.contextmanager
def pc(root=(), ca=(), platform='win32', error=None, second=True, listed=NOWHERE):
    """A PC with these certificates in its stores ROOT and CA, and a launcher that has asked nothing yet: each an entry of
    ssl.enum_certificates, or the bytes alone. second: Python's own context is made too. listed: the file SSL_CERT_FILE names
    (none there: NOWHERE; None: as this PC has it). Gives (the stores the launcher's own context read, the log)."""
    stores, read, said = {'ROOT': root, 'CA': ca}, [], []

    def entries(name):
        read.append(name)
        if error:
            raise error
        return [entry if isinstance(entry, tuple) else (entry, 'x509_asn', True) for entry in stores[name]]
    with mock.patch.object(roots, '_made', None), mock.patch.object(roots, '_said', set()), \
            mock.patch.object(roots, '_log', said.append), \
            mock.patch.dict(os.environ, {'SSL_CERT_FILE': str(listed), 'SSL_CERT_DIR': NOWHERE} if listed else {}):
        with mock.patch.object(sys, 'platform', platform), mock.patch.object(ssl, 'enum_certificates', entries, create=True):
            roots.trusted()
            own = list(read)
            pythons = roots.pythons() if second else None   # made now: later this PC is itself again
        with mock.patch.object(roots, 'pythons', return_value=pythons) if second else contextlib.nullcontext():
            yield own, said


def shake(client, server, name=NAME):
    """One handshake between two contexts, without a line between them."""
    to_client, to_server = ssl.MemoryBIO(), ssl.MemoryBIO()
    sides = [client.wrap_bio(to_client, to_server, server_hostname=name), server.wrap_bio(to_server, to_client, server_side=True)]
    for _turn in range(10):
        for side in list(sides):
            try:
                side.do_handshake()
            except ssl.SSLWantReadError:
                continue
            sides.remove(side)
        if not sides:
            return
    raise AssertionError('the handshake does not end')


class OwnRoots(unittest.TestCase):
    """Without the openssl program."""

    def test_the_two_roots_are_the_right_ones(self):
        ends = '-----END CERTIFICATE-----\n'
        texts = [text + ends for text in roots.OURS.split(ends) if text]
        self.assertEqual([hashlib.sha256(ssl.PEM_cert_to_DER_cert(text)).hexdigest() for text in texts], [X1, X2])

    def test_a_pc_that_has_neither_trusts_the_two_and_nothing_else(self):
        with pc():
            self.assertEqual(sums(roots.trusted()), {X1, X2})

    def test_the_store_of_intermediates_is_not_read(self):
        with pc() as (read, _said):
            self.assertEqual(read, ['ROOT'])

    def test_a_store_that_cannot_be_read_leaves_the_two(self):
        with pc(error=PermissionError('no'), second=False):
            self.assertEqual(sums(roots.trusted()), {X1, X2})

    def test_elsewhere_the_systems_own_list_and_the_two(self):
        with pc(platform='linux', listed=None) as (read, _said):
            self.assertEqual(read, [])
            self.assertLessEqual(sums(roots.pythons()) | {X1, X2}, sums(roots.trusted()))

    def test_certificate_and_name_are_checked_both_times(self):
        for platform in ('win32', 'linux'):
            with pc(platform=platform):
                for context in (roots.trusted(), roots.pythons()):
                    self.assertEqual((context.verify_mode, context.check_hostname), (ssl.CERT_REQUIRED, True), platform)

    def test_as_strict_as_pythons_own(self):
        """Python 3.13 asks more of a certificate than 3.12; whatever a Python asks by itself, the launcher's own context asks."""
        made = ssl.create_default_context

        def stricter(*args, **kwargs):
            context = made(*args, **kwargs)
            context.verify_flags |= ssl.VERIFY_X509_STRICT
            return context
        for platform in ('win32', 'linux'):
            with self.subTest(platform=platform), mock.patch.object(ssl, 'create_default_context', stricter), pc(platform=platform):
                ours, pythons = roots.trusted(), roots.pythons()
                self.assertTrue(ours.verify_flags & ssl.VERIFY_X509_STRICT)
                self.assertEqual((ours.verify_flags, ours.options, ours.minimum_version),
                                 (pythons.verify_flags, pythons.options, pythons.minimum_version))

    def test_the_second_try_reads_the_pc_anew(self):
        """A root that came while the launcher runs (a virus scanner was installed) counts."""
        self.assertIsNot(roots.pythons(), roots.pythons())

    def connecting(self, *ends):
        """One roots.Connection for each try that is the first one; ends: how each handshake ends (an error, None: well).
        Gives (what came out of each connection, the number of handshakes, the log)."""
        came = []
        with pc() as (_read, said), mock.patch.object(http.client.HTTPSConnection, 'connect', side_effect=ends) as tried:
            while tried.call_count < len(ends):
                try:
                    came.append(roots.Connection(NAME, context=roots.trusted()).connect())
                except OSError as error:
                    came.append(error)
        return came, tried.call_count, said

    def test_who_does_not_answer_is_not_asked_twice(self):
        for error in (TimeoutError('timed out'), ConnectionRefusedError('refused'), ssl.SSLEOFError('cut'), ssl.SSLError('other')):
            with self.subTest(error=error):
                self.assertEqual(self.connecting(error), ([error], 1, []))

    def test_a_line_that_breaks_at_the_second_try_does_not_hide_the_first_answer(self):
        late = TimeoutError('timed out')
        came, _tries, said = self.connecting(ssl.SSLCertVerificationError(1, 'ended'), late)
        self.assertEqual(came, [late])
        self.assertEqual(len(said), 1, said)
        self.assertIn('(ended)', said[0])
        self.assertIn('that failed too (timed out)', said[0])

    def test_a_refusal_after_it_had_worked_is_in_the_log_too(self):
        def refused():
            return ssl.SSLCertVerificationError(1, 'not ours')
        came, tries, said = self.connecting(refused(), None, refused(), None, refused(), refused(), refused(), refused())
        self.assertEqual(([type(one) for one in came], tries),
                         ([type(None)] * 2 + [ssl.SSLCertVerificationError] * 2, 8))
        self.assertEqual(len(said), 2, said)
        self.assertIn('that worked', said[0])
        self.assertIn('that failed too (not ours)', said[1])

    def test_the_store_is_read_once_in_a_process(self):
        with pc() as (_read, _said):
            with mock.patch.object(ssl, 'enum_certificates', side_effect=AssertionError('read again'), create=True), \
                    mock.patch.object(ssl, 'create_default_context', side_effect=AssertionError('made again')):
                clients = [masterclient.MasterClient('https://master.example.org') for _ in range(3)]
                self.assertEqual({id(client.ssl_context) for client in clients}, {id(roots.trusted())})
                roots.Handler()

    def test_every_question_goes_through_it(self):
        def lobby():
            masterclient.MasterClient('https://master.example.org').health()
        asks = {'lobby server': lobby, 'list of mods': knownmodsnews.fetch,
                'new version': lambda: updatecheck.fetch_github_json(updatecheck.API_LATEST)}
        for fast in ('1', '0'):
            for what, ask in asks.items():
                with self.subTest(what=what, fast=fast), pc(), \
                        mock.patch.dict(masterclient.os.environ, {masterclient.NET_FAST_VARIABLE: fast}), \
                        mock.patch.object(urllib.request, 'getproxies', return_value={}), \
                        mock.patch.object(roots.Connection, 'connect', autospec=True, side_effect=OSError('here')) as tried:
                    with self.assertRaises((urllib.error.URLError, masterclient.MasterError)):
                        ask()
                    self.assertEqual(tried.call_count, 1)
                    self.assertIs(tried.call_args.args[0]._context, roots.trusted())

    def test_no_other_way_out_in_the_launcher(self):
        """Who asks over HTTPS in a new place uses roots.urlopen or roots.Handler. (master/ is the lobby server's own code.)"""
        others = {'urlopen', 'urlretrieve', 'HTTPSHandler', 'HTTPSConnection', 'create_default_context', 'SSLContext', 'CERT_NONE',
                  '_create_unverified_context', '_create_default_https_context'}
        found = []
        for path in sorted((ROOT / 'src' / 'lockstep').rglob('*.py')):
            if path.name == 'roots.py' or 'master' in path.parts:
                continue
            for node in ast.walk(ast.parse(path.read_text(encoding='utf-8'))):
                if isinstance(node, ast.Attribute) and node.attr in others and getattr(node.value, 'id', '') != 'roots':
                    found.append(f'{path.name}:{node.lineno} {node.attr}')
                elif isinstance(node, ast.ImportFrom):
                    found += [f'{path.name}:{node.lineno} {alias.name}' for alias in node.names if alias.name in others]
        self.assertEqual(found, [])


class Server:
    """An HTTPS server on this PC that answers every question with {"ok": true}."""

    def __init__(self, context):
        self.context, self.lines, self.asked = context, 0, []
        self.listener = socket.create_server(('127.0.0.1', 0))
        self.url = f'https://127.0.0.1:{self.listener.getsockname()[1]}'
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()

    def serve(self):
        while True:
            try:
                line, _address = self.listener.accept()
            except OSError:
                return
            self.lines += 1
            line.settimeout(10)
            try:
                with self.context.wrap_socket(line, server_side=True) as line:
                    self.answer(line)
            except OSError:   # the client refused the certificate
                line.close()

    def answer(self, line):
        got = b''
        while b'\r\n\r\n' not in got:
            block = line.recv(65536)
            if not block:
                return
            got += block
        head, _end, body = got.partition(b'\r\n\r\n')
        length = next((int(row.split(b':')[1]) for row in head.split(b'\r\n') if row.lower().startswith(b'content-length:')), 0)
        while len(body) < length:
            body += line.recv(65536)
        self.asked.append((head.split(b'\r\n')[0].decode('ascii'), body))
        line.sendall(b'HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 12\r\nConnection: close\r\n\r\n'
                     b'{"ok": true}')

    def close(self):
        try:
            self.listener.shutdown(socket.SHUT_RDWR)   # Linux: close() alone does not wake accept()
        except OSError:
            pass
        self.listener.close()
        self.thread.join(20)


@unittest.skipUnless(OPENSSL, 'needs openssl for certificates')
class Certificates(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        made = tempfile.TemporaryDirectory()
        cls.addClassCleanup(made.cleanup)
        cls.folder = Path(made.name)
        certificates(cls.folder)
        cls.text = {path.stem: path.read_text(encoding='ascii') for path in cls.folder.glob('*.pem')}
        cls.der = {name: ssl.PEM_cert_to_DER_cert(text) for name, text in cls.text.items()}

    def sending(self, *names):
        """A server's context that sends these certificates."""
        chain = self.folder / 'sent.txt'
        chain.write_text(''.join(self.text[name] for name in names), encoding='ascii')
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(chain, self.folder / 'leaf.key')
        return context

    def server(self, *names):
        server = Server(self.sending(*names))
        self.addCleanup(server.close)
        return server

    def player(self):
        """What the player's PC is taken to hold: root A, and the B by A that ended in 2025."""
        return pc([self.der['a']], [self.der['b-old']])

    def test_an_old_intermediate_on_the_pc_does_not_hide_the_good_one_that_was_sent(self):
        good = self.sending('leaf', 'b-good')
        with self.player():
            with self.assertRaises(ssl.SSLCertVerificationError) as caught:   # the case itself, with Python's own context
                shake(roots.pythons(), good)
            self.assertEqual(caught.exception.verify_message, 'certificate has expired')
            shake(masterclient.MasterClient('https://master.example.org').ssl_context, good)

    def test_nor_does_one_further_down(self):
        with pc([self.der['a']], [self.der['y-old']]):
            with self.assertRaises(ssl.SSLCertVerificationError):   # 'unable to get issuer certificate' (Python 3.13: expired)
                shake(roots.pythons(), self.sending('leaf-y', 'y-good', 'b-good'))
            shake(roots.trusted(), self.sending('leaf-y', 'y-good', 'b-good'))
        with pc([self.der['a']], [self.der['y-good']]):   # a good one without its issuer: Python 3.12's own context refuses too
            shake(roots.trusted(), self.sending('leaf-y', 'y-good', 'b-good'))

    def test_a_list_of_roots_the_environment_names_counts(self):
        for platform in ('win32', 'linux'):
            with self.subTest(platform=platform), pc(platform=platform, listed=self.folder / 'c.pem'):
                self.assertEqual(sums(roots.trusted()), {X1, X2, hashlib.sha256(self.der['c']).hexdigest()})

    def test_our_own_copy_serves_a_pc_without_the_root(self):
        with mock.patch.object(roots, 'OURS', self.text['b-self']), pc([], [self.der['b-old']]):
            shake(roots.trusted(), self.sending('leaf', 'b-good'))
            shake(roots.trusted(), self.sending('leaf'))

    def test_the_root_of_a_virus_scanner_counts_and_what_is_not_for_servers_does_not(self):
        """The same rule as Python's own (SSLContext.load_default_certs)."""
        server, client = ssl.Purpose.SERVER_AUTH.oid, ssl.Purpose.CLIENT_AUTH.oid
        a, c = (hashlib.sha256(self.der[name]).hexdigest() for name in 'ac')
        kinds = (('x509_asn', True, True), ('x509_asn', frozenset({server}), True), ('x509_asn', frozenset({client}), False),
                 ('pkcs_7_asn', True, False))
        for encoding, trust, counts in kinds:
            entry = self.der['a'], encoding, trust
            stores = [(b'no certificate', 'x509_asn', True), entry, self.der['c']]
            with self.subTest(entry=entry[1:]), pc(stores, second=False):
                self.assertEqual(sums(roots.trusted()), {X1, X2, c} | ({a} if counts else set()))

    def test_strangers_and_wrong_names_are_refused(self):
        with pc([self.der['c']], []):
            for context in (roots.trusted(), roots.pythons()):
                with self.assertRaises(ssl.SSLCertVerificationError):
                    shake(context, self.sending('leaf', 'b-good'))
        with self.player(), self.assertRaises(ssl.SSLCertVerificationError):
            shake(roots.trusted(), self.sending('leaf', 'b-good'), 'another.example')

    def test_a_server_whose_own_certificate_has_ended_is_refused_twice(self):
        """Everything else about it is good: its name, and the chain, which is sent whole."""
        sent = 'leaf-old', 'b-good'
        with pc([self.der['a']], []) as (_read, said):
            for context in (roots.trusted(), roots.pythons()):
                with self.assertRaises(ssl.SSLCertVerificationError) as caught:
                    shake(context, self.sending(*sent))
                self.assertEqual(caught.exception.verify_message, 'certificate has expired')
                shake(context, self.sending('leaf', 'b-good'))   # the same chain with a good one passes: the date alone refuses
            server = self.server(*sent)
            with self.assertRaises(masterclient.MasterError) as caught:
                masterclient.MasterClient(server.url).health()
            self.assertEqual(caught.exception.code, 'unreachable')
            self.assertEqual((server.lines, server.asked), (2, []))   # asked twice, told nothing
        self.assertEqual(len(said), 1, said)
        self.assertEqual(said[0].count('certificate has expired'), 2, said)

    def test_the_lobby_server_answers_such_a_pc(self):
        for fast in ('1', '0'):
            server = self.server('leaf', 'b-good')
            with self.subTest(fast=fast), self.player() as (_read, said), \
                    mock.patch.dict(masterclient.os.environ, {masterclient.NET_FAST_VARIABLE: fast}):
                self.assertEqual(masterclient.MasterClient(server.url).health(), {'ok': True})
                self.assertEqual((server.lines, len(server.asked), said), (1, 1, []))

    def test_a_site_without_its_intermediates_is_asked_once_more(self):
        for fast in ('1', '0'):
            server = self.server('leaf')
            with self.subTest(fast=fast), pc([self.der['a']], [self.der['b-good']]) as (_read, said), \
                    mock.patch.dict(masterclient.os.environ, {masterclient.NET_FAST_VARIABLE: fast}):
                client = masterclient.MasterClient(server.url)
                for _ in range(2):
                    self.assertEqual(client._call('POST', '/games', body={'name': 'x' * 300_000}), {'ok': True})
                self.assertEqual(server.lines, 4)
                self.assertEqual([json.loads(body)['name'] for _head, body in server.asked], ['x' * 300_000] * 2)   # never twice
                self.assertEqual(len(said), 1, said)   # once in a run
                self.assertIn('unable to get local issuer certificate', said[0])
                self.assertIn('that worked', said[0])
                with roots.urlopen(urllib.request.Request(server.url), timeout=10) as answer:
                    self.assertEqual(answer.read(), b'{"ok": true}')

    def test_what_fails_twice_is_refused_and_the_log_has_both_words(self):
        server = self.server('leaf')
        with self.player() as (_read, said):
            client = masterclient.MasterClient(server.url)
            for _ in range(2):
                with self.assertRaises(masterclient.MasterError) as caught:
                    client.health()
                self.assertEqual(caught.exception.code, 'unreachable')
        self.assertEqual((server.lines, server.asked), (4, []))
        self.assertEqual(len(said), 1, said)
        self.assertIn('(unable to get local issuer certificate)', said[0])
        self.assertIn('that failed too (certificate has expired)', said[0])


if __name__ == '__main__':
    unittest.main()
