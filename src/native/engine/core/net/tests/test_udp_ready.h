/* On a fresh Windows loopback path the first datagram can take over 100 ms, and the rest of an immediate
 * burst can be lost. Send one distinct test marker in the direction under test and consume it before the
 * first burst or timed check. The setup wait leaves both sockets' receive timeouts alone. */
static int test_udp_ready(SOCKET sender, SOCKET receiver, const struct sockaddr_in *to) {
    static const char marker[] = "test loopback ready";
    const int size = (int)sizeof(marker);
    int sent;
    if (to) {
        union {
            struct sockaddr any;
            struct sockaddr_in in;
        } address;
        address.in = *to;
        sent = sendto(sender, marker, size, 0, &address.any, sizeof(address.in));
    } else {
        sent = send(sender, marker, size, 0);
    }
    fd_set readers;
    FD_ZERO(&readers);
    FD_SET(receiver, &readers);
    struct timeval limit = {2, 0};
    char got[sizeof(marker) + 1];
    return sent == size && select((int)(receiver + 1), &readers, NULL, NULL, &limit) == 1 &&
           recv(receiver, got, sizeof(got), 0) == size && !memcmp(got, marker, sizeof(marker));
}
