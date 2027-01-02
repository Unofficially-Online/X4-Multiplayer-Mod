"""Whom the launcher trusts when it asks over HTTPS: one context for every question, and the connection that asks with it.

Python's own context on Windows trusts two of the PC's stores alike: ROOT, and CA, where Windows keeps intermediate
certificates it once met, also those that have ended. OpenSSL looks for an issuer among the trusted ones before it looks at what
the server sent, and once it took one there it never comes back to what was sent. So with an old copy of an intermediate in CA it
calls the server's certificate expired, or its issuer unknown, although the server sent good ones (shown with certificates of our
own, tests/test_launcher_roots.py). On 1 January 2027 a player could neither host nor send a report: every question of his
launcher ended with 'certificate has expired', while Windows' own programs reached the server at once.

trusted() is Python's own context without CA: the PC's ROOT (a virus scanner that looks into connections puts its own root there),
the list SSL_CERT_FILE names, and two roots from here, so that it does not matter whether the PC has them: the two of the
authority that signs our lobby server's certificate, which ends at the one or the other. On Linux and a Mac: what Python trusts
there, and the two.
A site that does not send its intermediates was found through CA alone. So where the check fails, the same question is asked once
more with Python's own context, before anything but the handshake went out, and the log says both answers (Connection).
The certificate and the host's name are checked both times; nothing here or anywhere in the launcher turns that off."""
import http.client
import ssl
import sys
import threading
import urllib.request

# ISRG Root X1 and ISRG Root X2, each signed by itself (until 4 June 2035 and 17 September 2040). SHA-256:
# X1 96bcec06264976f37460779acf28c5a7cfe8a3c0aae11a8ffcee05c0bddf08c6
# X2 69729b8e15a86efc177a57afb7171dfc64add28c2fca8cf1507e34453ccb1470
OURS = """\
-----BEGIN CERTIFICATE-----
MIIFazCCA1OgAwIBAgIRAIIQz7DSQONZRGPgu2OCiwAwDQYJKoZIhvcNAQELBQAw
TzELMAkGA1UEBhMCVVMxKTAnBgNVBAoTIEludGVybmV0IFNlY3VyaXR5IFJlc2Vh
cmNoIEdyb3VwMRUwEwYDVQQDEwxJU1JHIFJvb3QgWDEwHhcNMTUwNjA0MTEwNDM4
WhcNMzUwNjA0MTEwNDM4WjBPMQswCQYDVQQGEwJVUzEpMCcGA1UEChMgSW50ZXJu
ZXQgU2VjdXJpdHkgUmVzZWFyY2ggR3JvdXAxFTATBgNVBAMTDElTUkcgUm9vdCBY
MTCCAiIwDQYJKoZIhvcNAQEBBQADggIPADCCAgoCggIBAK3oJHP0FDfzm54rVygc
h77ct984kIxuPOZXoHj3dcKi/vVqbvYATyjb3miGbESTtrFj/RQSa78f0uoxmyF+
0TM8ukj13Xnfs7j/EvEhmkvBioZxaUpmZmyPfjxwv60pIgbz5MDmgK7iS4+3mX6U
A5/TR5d8mUgjU+g4rk8Kb4Mu0UlXjIB0ttov0DiNewNwIRt18jA8+o+u3dpjq+sW
T8KOEUt+zwvo/7V3LvSye0rgTBIlDHCNAymg4VMk7BPZ7hm/ELNKjD+Jo2FR3qyH
B5T0Y3HsLuJvW5iB4YlcNHlsdu87kGJ55tukmi8mxdAQ4Q7e2RCOFvu396j3x+UC
B5iPNgiV5+I3lg02dZ77DnKxHZu8A/lJBdiB3QW0KtZB6awBdpUKD9jf1b0SHzUv
KBds0pjBqAlkd25HN7rOrFleaJ1/ctaJxQZBKT5ZPt0m9STJEadao0xAH0ahmbWn
OlFuhjuefXKnEgV4We0+UXgVCwOPjdAvBbI+e0ocS3MFEvzG6uBQE3xDk3SzynTn
jh8BCNAw1FtxNrQHusEwMFxIt4I7mKZ9YIqioymCzLq9gwQbooMDQaHWBfEbwrbw
qHyGO0aoSCqI3Haadr8faqU9GY/rOPNk3sgrDQoo//fb4hVC1CLQJ13hef4Y53CI
rU7m2Ys6xt0nUW7/vGT1M0NPAgMBAAGjQjBAMA4GA1UdDwEB/wQEAwIBBjAPBgNV
HRMBAf8EBTADAQH/MB0GA1UdDgQWBBR5tFnme7bl5AFzgAiIyBpY9umbbjANBgkq
hkiG9w0BAQsFAAOCAgEAVR9YqbyyqFDQDLHYGmkgJykIrGF1XIpu+ILlaS/V9lZL
ubhzEFnTIZd+50xx+7LSYK05qAvqFyFWhfFQDlnrzuBZ6brJFe+GnY+EgPbk6ZGQ
3BebYhtF8GaV0nxvwuo77x/Py9auJ/GpsMiu/X1+mvoiBOv/2X/qkSsisRcOj/KK
NFtY2PwByVS5uCbMiogziUwthDyC3+6WVwW6LLv3xLfHTjuCvjHIInNzktHCgKQ5
ORAzI4JMPJ+GslWYHb4phowim57iaztXOoJwTdwJx4nLCgdNbOhdjsnvzqvHu7Ur
TkXWStAmzOVyyghqpZXjFaH3pO3JLF+l+/+sKAIuvtd7u+Nxe5AW0wdeRlN8NwdC
jNPElpzVmbUq4JUagEiuTDkHzsxHpFKVK7q4+63SM1N95R1NbdWhscdCb+ZAJzVc
oyi3B43njTOQ5yOf+1CceWxG1bQVs5ZufpsMljq4Ui0/1lvh+wjChP4kqKOJ2qxq
4RgqsahDYVvTH9w7jXbyLeiNdd8XM2w9U/t7y0Ff/9yi0GE44Za4rF2LN9d11TPA
mRGunUHBcnWEvgJBQl9nJEiU0Zsnvgc/ubhPgXRR4Xq37Z0j4r7g1SgEEzwxA57d
emyPxgcYxn/eR44/KJ4EBs+lVDR3veyJm+kXQ99b21/+jh5Xos1AnX5iItreGCc=
-----END CERTIFICATE-----
-----BEGIN CERTIFICATE-----
MIICGzCCAaGgAwIBAgIQQdKd0XLq7qeAwSxs6S+HUjAKBggqhkjOPQQDAzBPMQsw
CQYDVQQGEwJVUzEpMCcGA1UEChMgSW50ZXJuZXQgU2VjdXJpdHkgUmVzZWFyY2gg
R3JvdXAxFTATBgNVBAMTDElTUkcgUm9vdCBYMjAeFw0yMDA5MDQwMDAwMDBaFw00
MDA5MTcxNjAwMDBaME8xCzAJBgNVBAYTAlVTMSkwJwYDVQQKEyBJbnRlcm5ldCBT
ZWN1cml0eSBSZXNlYXJjaCBHcm91cDEVMBMGA1UEAxMMSVNSRyBSb290IFgyMHYw
EAYHKoZIzj0CAQYFK4EEACIDYgAEzZvVn4CDCuwJSvMWSj5cz3es3mcFDR0HttwW
+1qLFNvicWDEukWVEYmO6gbf9yoWHKS5xcUy4APgHoIYOIvXRdgKam7mAHf7AlF9
ItgKbppbd9/w+kHsOdx1ymgHDB/qo0IwQDAOBgNVHQ8BAf8EBAMCAQYwDwYDVR0T
AQH/BAUwAwEB/zAdBgNVHQ4EFgQUfEKWrt5LSDv6kviejM9ti6lyN5UwCgYIKoZI
zj0EAwMDaAAwZQIwe3lORlCEwkSHRhtFcP9Ymd70/aTSVaYgLXTWNLxBo1BfASdW
tL4ndQavEi51mI38AjEAi/V3bNTIZargCyzuFJ0nN6T5U6VR5CmD1/iQMVtCnwr1
/q4AaOeMSQ+2b1tbFfLn
-----END CERTIFICATE-----
"""
STORE = 'ROOT'
_lock = threading.Lock()
_made = None     # the context of this process: reading the PC's store is paid for once
_said = set()    # (server, did the second try work) of the failed checks that stand in the log of this run
_log = print


def tell(log):
    """Where a failed check is written from now on (netplay.Flow: the launcher's or the helper's log)."""
    global _log
    _log = log


def _ours():
    if sys.platform != 'win32':
        context = ssl.create_default_context()
        context.load_verify_locations(cadata=OURS)
        return context
    context = ssl.create_default_context(cadata=OURS)   # as strict as Python's own; with roots given it reads no store itself
    try:
        kept = ssl.enum_certificates(STORE)
    except OSError:   # the store cannot be read: our two then
        kept = ()
    for cert, encoding, trust in kept:   # from here the rule of Python's own SSLContext.load_default_certs
        if encoding == 'x509_asn' and (trust is True or ssl.Purpose.SERVER_AUTH.oid in trust):
            try:
                context.load_verify_locations(cadata=cert)
            except ssl.SSLError:   # one that cannot be read does not cost the others
                pass
    context.set_default_verify_paths()
    return context


def trusted():
    """The context of every HTTPS question of the launcher."""
    global _made
    with _lock:
        if _made is None:
            _made = _ours()
        return _made


def pythons():
    """Python's own, for the second try. Made anew for each: a root that came to the PC while the launcher runs (a virus scanner
    was installed) counts here."""
    return ssl.create_default_context()


def _say(server, first, second):
    """second: why the second try failed, None when it worked. Each once in a run: that it worked before does not hide that it
    fails now."""
    with _lock:
        if (server, second is None) in _said:
            return
        _said.add((server, second is None))
    end = 'that worked' if second is None else f'that failed too ({second})'
    _log(f"netplay: the certificate of {server} did not pass the check with the launcher's own roots ({first}); "
         f"asked once more with Python's own list: {end}")


def _why(error):
    return getattr(error, 'verify_message', None) or str(error)


class Connection(http.client.HTTPSConnection):
    """An HTTPS connection whose failed check is tried once more with pythons(). That happens before the request goes out, so
    no question reaches a server twice and no upload starts again. A server that does not answer is no failed check: nobody
    waits for it twice."""

    def connect(self):
        try:
            return super().connect()
        except ssl.SSLCertVerificationError as error:
            first = _why(error)
        # not close(): that would also forget the request which waits for this connection
        line, self.sock = self.sock, None
        if line is not None:
            line.close()
        server = getattr(self, '_tunnel_host', None) or self.host
        try:
            self._context = pythons()
            super().connect()
        except OSError as second:   # not the check alone: a line that broke now would hide why there was a second try
            _say(server, first, _why(second))
            raise
        _say(server, first, None)


class Handler(urllib.request.HTTPSHandler):
    """urllib's handler for https, with both."""

    def __init__(self, context=None):
        super().__init__(context=context or trusted())

    def https_open(self, req):
        return self.do_open(Connection, req, context=self._context)


def urlopen(request, timeout):
    """urllib.request.urlopen with it."""
    return urllib.request.build_opener(Handler()).open(request, timeout=timeout)
