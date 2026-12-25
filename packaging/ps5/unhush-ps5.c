/* Unhush for a jailbroken PS5: a payload that turns the console into its own proxy.
 *
 *   PS5 network settings -> this file (HTTP proxy, port 10880) -> ByeDPI (127.0.0.1:10819) -> internet
 *
 * ByeDPI does the work and only touches connections that a provider cut: the first try is untouched, then its methods are
 * tried one after another and the one that works is remembered. This file adds what the console needs around it: plain
 * http:// requests, name lookups that a provider cannot fake, the messages on the screen and a page with an on/off button.
 * Only the console itself may use the proxy. */
#include <arpa/inet.h>
#include <errno.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <time.h>
#ifdef __PROSPERO__
#include <sys/syscall.h>
#endif
#include <unistd.h>

#define PORT 10880
#define ENGINE_PORT 10819
#define MAX_OPEN 200
#define HEAD_SIZE 32768
#define QUIT "UNHUSH QUIT\r\n\r\n"

/* page.html */
__asm__(".section .rodata\npage: .incbin \"" PAGE "\"\npage_end:\n.text\n");
extern const char page[] __attribute__((visibility("hidden"))), page_end[] __attribute__((visibility("hidden")));

/* Off: connections go out untouched, so the console keeps its internet with the proxy setting on */
static atomic_bool on = true;

/* Does the console's network setting point its proxy at us? Read straight from the live config, which is what the page asks about. */
static bool proxy_here(void)
{
#ifdef __PROSPERO__
    int sceNetCtlInit(void);
    int sceNetCtlGetInfo(int, void *);
    static atomic_bool started;
    char info[600];
    if (!atomic_exchange(&started, true)) sceNetCtlInit();
    memset(info, 0, 8);
    if (sceNetCtlGetInfo(19, info) || !*(int *)info) return false; /* 19: proxy on/off */
    memset(info, 0, 8);
    if (sceNetCtlGetInfo(21, info)) return false; /* 21: proxy port */
    return (*(int *)info & 0xffff) == PORT;
#else
    return false;
#endif
}

int ciadpi_main(int argc, char **argv);

static void notify(const char *format, ...)
{
    struct { char head[45]; char message[3075]; } n;
    va_list args;
    memset(&n, 0, sizeof n);
    va_start(args, format);
    vsnprintf(n.message, sizeof n.message, format, args);
    va_end(args);
    puts(n.message);
    fflush(stdout);
#ifdef __PROSPERO__
    int sceKernelSendNotificationRequest(int, void *, size_t, int);
    sceKernelSendNotificationRequest(0, &n, sizeof n, 0);
#endif
}

static int seconds(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (int)t.tv_sec;
}

static void set_timeout(int fd, int s)
{
    struct timeval t = {.tv_sec = s};
    setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &t, sizeof t);
    setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &t, sizeof t);
}

static bool send_all(int fd, const char *data, size_t size)
{
    while (size > 0) {
        ssize_t n = send(fd, data, size, 0);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) return false;
        data += n;
        size -= (size_t)n;
    }
    return true;
}

/* ---------------------------------------------------------------- names */

/* Providers answer or redirect everything sent to port 53; these public servers also listen elsewhere. */
static const struct { const char *ip; uint16_t port; } SERVERS[] = {{"9.9.9.9", 9953}, {"208.67.222.222", 5353}, {"149.112.112.112", 9953}, {"208.67.220.220", 443}};

/* Steps over a name; 0: broken message */
static size_t skip_name(const uint8_t *m, size_t size, size_t at)
{
    while (at < size) {
        uint8_t n = m[at];
        if (n == 0) return at + 1;
        if ((n & 0xc0) == 0xc0) return at + 2 <= size ? at + 2 : 0;
        if (n & 0xc0) return 0;
        at += (size_t)n + 1;
    }
    return 0;
}

/* The first IPv4 address in an answer to `query` */
static bool first_address(const uint8_t *m, size_t size, const uint8_t *query, size_t query_size, struct in_addr *out)
{
    if (size < query_size || memcmp(m, query, 2) || !(m[2] & 0x80) || (m[3] & 15) || memcmp(m + 12, query + 12, query_size - 12)) return false;
    size_t at = query_size;
    for (int left = m[6] << 8 | m[7]; left > 0; left--) {
        at = skip_name(m, size, at);
        if (!at || at + 10 > size) return false;
        int type = m[at] << 8 | m[at + 1];
        size_t length = (size_t)(m[at + 8] << 8 | m[at + 9]);
        at += 10;
        if (at + length > size) return false;
        if (type == 1 && length == 4) {
            memcpy(out, m + at, 4);
            return true;
        }
        at += length;
    }
    return false;
}

static size_t question(const char *host, uint8_t *q, size_t room)
{
    static const uint8_t head[12] = {0, 0, 1, 0, 0, 1};
    if (strlen(host) + 18 > room) return 0;
    memcpy(q, head, 12);
    uint16_t id = (uint16_t)arc4random();
    memcpy(q, &id, 2);
    size_t at = 12;
    while (*host) {
        size_t n = strcspn(host, ".");
        if (n == 0 || n > 63) return 0;
        q[at++] = (uint8_t)n;
        memcpy(q + at, host, n);
        at += n;
        host += n;
        if (*host == '.') host++;
    }
    memcpy(q + at, "\0\0\1\0\1", 5);
    return at + 5;
}

static bool ask(int which, const uint8_t *q, size_t size, struct in_addr *out)
{
    struct sockaddr_in to = {.sin_family = AF_INET, .sin_port = htons(SERVERS[which].port)};
    inet_pton(AF_INET, SERVERS[which].ip, &to.sin_addr);
    int fd = socket(AF_INET, SOCK_DGRAM, 0);
    if (fd < 0) return false;
    set_timeout(fd, 2);
    uint8_t m[1500];
    bool ok = false;
    /* connected: answers from anyone else are dropped by the system */
    if (!connect(fd, (void *)&to, sizeof to) && send(fd, q, size, 0) == (ssize_t)size) {
        ssize_t n = recv(fd, m, sizeof m, 0);
        ok = n > 12 && first_address(m, (size_t)n, q, size, out);
    }
    close(fd);
    return ok;
}

static struct { char host[256]; struct in_addr ip; int until; } names[256];
static pthread_mutex_t names_lock = PTHREAD_MUTEX_INITIALIZER;

/* The console's own lookup, with whatever the user set up in between (NanoDNS and the like) */
static bool ask_system(const char *host, struct in_addr *out)
{
    struct addrinfo hints = {.ai_family = AF_INET, .ai_socktype = SOCK_STREAM}, *found = NULL;
    if (getaddrinfo(host, NULL, &hints, &found) || !found) return false;
    *out = ((struct sockaddr_in *)(void *)found->ai_addr)->sin_addr;
    freeaddrinfo(found);
    return true;
}

static bool under(const char *host, const char *domain)
{
    size_t h = strlen(host), d = strlen(domain);
    return h >= d && !strcasecmp(host + h - d, domain) && (h == d || host[h - d - 1] == '.');
}

/* Updates and sign-in: a jailbroken console usually blocks these on purpose, so nobody else is ever asked about them. */
static bool sony(const char *host)
{
    static const char *const all[] = {"playstation.com", "playstation.net", "psndl.net", "sonyentertainmentnetwork.com", "sony.com", "sie.com"};
    for (size_t i = 0; i < sizeof all / sizeof *all; i++)
        if (under(host, all[i])) return true;
    return false;
}

/* 0.0.0.0, 127.0.0.1 and home addresses mean "blocked" when they are the answer for a site */
static bool blocked(struct in_addr ip)
{
    uint32_t a = ntohl(ip.s_addr);
    return a >> 24 == 0 || a >> 24 == 127 || a >> 24 == 10 || a >> 20 == 0xac1 || a >> 16 == 0xc0a8;
}

static bool resolve(const char *host, struct in_addr *out)
{
    if (inet_pton(AF_INET, host, out) == 1) return true;
    if (under(host, "update.playstation.net")) return false; /* a system update would undo the jailbreak */
    if (!strcasecmp(host, "localhost")) return inet_pton(AF_INET, "127.0.0.1", out) == 1;
    unsigned slot = 5381;
    for (const char *c = host; *c; c++) slot = slot * 33 + (unsigned char)(*c | 32);
    slot %= sizeof names / sizeof *names;
    pthread_mutex_lock(&names_lock);
    bool known = names[slot].until > seconds() && !strcasecmp(names[slot].host, host);
    if (known) *out = names[slot].ip;
    pthread_mutex_unlock(&names_lock);
    if (known) return true;

    bool ok = false;
    if (sony(host)) {
        ok = ask_system(host, out) && !blocked(*out);
    } else {
        uint8_t q[300];
        size_t size = question(host, q, sizeof q);
        for (int i = 0; size && !ok && i < (int)(sizeof SERVERS / sizeof *SERVERS); i++) ok = ask(i, q, size, out);
        if (!ok) ok = ask_system(host, out);
    }
    if (!ok) return false;
    pthread_mutex_lock(&names_lock);
    snprintf(names[slot].host, sizeof names[slot].host, "%s", host);
    names[slot].ip = *out;
    names[slot].until = seconds() + 60;
    pthread_mutex_unlock(&names_lock);
    return true;
}

/* ---------------------------------------------------------------- proxy */

struct ask {
    char host[256];
    uint16_t port;
    bool tunnel;
    /* what the site gets instead of the original head */
    char head[HEAD_SIZE + 64];
    size_t size;
};

static bool authority(const char *text, size_t size, int port, struct ask *a)
{
    const char *colon = memchr(text, ':', size);
    size_t host = colon ? (size_t)(colon - text) : size;
    if (colon) {
        port = 0;
        for (const char *c = colon + 1; c < text + size; c++) {
            if (*c < '0' || *c > '9' || port > 65535) return false;
            port = port * 10 + *c - '0';
        }
    }
    if (host == 0 || host >= sizeof a->host || port <= 0 || port > 65535) return false;
    memcpy(a->host, text, host);
    a->host[host] = 0;
    a->port = (uint16_t)port;
    return true;
}

static bool ours(const char *line, size_t size)
{
    static const char *const drop[] = {"connection:", "keep-alive:", "proxy-connection:", "proxy-authorization:"};
    for (size_t i = 0; i < sizeof drop / sizeof *drop; i++)
        if (size >= strlen(drop[i]) && !strncasecmp(line, drop[i], strlen(drop[i]))) return true;
    return false;
}

static void add(struct ask *a, const char *text, size_t size)
{
    if (a->size + size <= sizeof a->head) {
        memcpy(a->head + a->size, text, size);
        a->size += size;
    }
}

/* `head` ends with an empty line and has a 0 after it. The connection is renewed for every http:// request: the next one may
 * be for another site. */
static bool parse(const char *head, struct ask *a)
{
    const char *end = strstr(head, "\r\n"), *target = strchr(head, ' ');
    if (!end || !target || target > end) return false;
    target++;
    const char *version = memchr(target, ' ', (size_t)(end - target));
    if (!version || end - version != 9 || strncmp(version, " HTTP/1.", 8)) return false;
    a->size = 0;
    a->tunnel = !strncmp(head, "CONNECT ", 8);
    if (a->tunnel) return authority(target, (size_t)(version - target), 0, a);
    if (version - target < 8 || strncasecmp(target, "http://", 7)) return false;
    const char *site = target + 7, *path = site;
    while (path < version && *path != '/' && *path != '?') path++;
    if (!authority(site, (size_t)(path - site), 80, a)) return false;
    add(a, head, (size_t)(target - head));
    if (path == version || *path != '/') add(a, "/", 1);
    add(a, path, (size_t)(end + 2 - path));
    for (const char *line = end + 2; strncmp(line, "\r\n", 2);) {
        const char *next = strstr(line, "\r\n") + 2;
        if (!ours(line, (size_t)(next - line))) add(a, line, (size_t)(next - line));
        line = next;
    }
    add(a, "Connection: close\r\n\r\n", 21);
    return true;
}

static int dial(struct in_addr ip, uint16_t port, int wait)
{
    struct sockaddr_in to = {.sin_family = AF_INET, .sin_port = htons(port), .sin_addr = ip};
    int fd = socket(AF_INET, SOCK_STREAM, 0), one = 1;
    if (fd < 0) return -1;
    set_timeout(fd, wait);
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one);
    setsockopt(fd, SOL_SOCKET, SO_KEEPALIVE, &one, sizeof one);
    if (connect(fd, (void *)&to, sizeof to)) {
        close(fd);
        return -1;
    }
    return fd;
}

static int milliseconds(void)
{
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (int)(t.tv_sec % 1000000 * 1000 + t.tv_nsec / 1000000);
}

/* Through ByeDPI. Its answer is read byte by byte: what follows belongs to the site. */
static int dial_engine(struct in_addr ip, uint16_t port)
{
    char text[80], answer[64];
    int fd = dial((struct in_addr){htonl(INADDR_LOOPBACK)}, ENGINE_PORT, 30);
    if (fd < 0) return -1;
    int size = snprintf(text, sizeof text, "CONNECT %s:%d HTTP/1.1\r\n\r\n", inet_ntoa(ip), port);
    size_t got = 0;
    if (send_all(fd, text, (size_t)size)) {
        while (got < sizeof answer - 1 && recv(fd, answer + got, 1, 0) == 1) {
            answer[++got] = 0;
            if (got > 4 && !strcmp(answer + got - 4, "\r\n\r\n")) {
                if (!strncmp(answer, "HTTP/1.1 200", 12)) return fd;
                break;
            }
        }
    }
    close(fd);
    return -1;
}

static void refuse(int fd, const char *status)
{
    static const char body[] = "Unhush is running. Enter this address as the proxy server in the network settings.\n";
    char text[300];
    int n = snprintf(text, sizeof text, "HTTP/1.1 %s\r\nContent-Type: text/plain\r\nContent-Length: %zu\r\nConnection: close\r\n\r\n%s", status, sizeof body - 1, body);
    send_all(fd, text, (size_t)n);
}

static void join_both(int a, int b)
{
    struct pollfd p[2] = {{.fd = a, .events = POLLIN}, {.fd = b, .events = POLLIN}};
    int both[2] = {a, b}, open = 2;
    char *buffer = malloc(65536);
    while (buffer && open > 0) {
        /* one side finished: the other gets two minutes of silence at most */
        int n = poll(p, 2, open == 2 ? -1 : 120000);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) break;
        for (int i = 0; i < 2; i++) {
            if (p[i].fd < 0 || !p[i].revents) continue;
            ssize_t got = recv(both[i], buffer, 65536, 0);
            if (got < 0 || (got > 0 && !send_all(both[!i], buffer, (size_t)got))) {
                free(buffer);
                return;
            }
            if (got == 0) {
                shutdown(both[!i], SHUT_WR);
                p[i].fd = -1;
                open--;
            }
        }
    }
    free(buffer);
}

/* ---------------------------------------------------------------- page */

/* The start of a TLS 1.2 connection: the part a provider reads the site's name from */
static size_t hello(const char *host, uint8_t *m, size_t room)
{
    static const uint8_t ciphers[] = {0, 12, 0xc0, 0x2f, 0xc0, 0x30, 0xc0, 0x2b, 0xc0, 0x2c, 0xcc, 0xa8, 0xcc, 0xa9, 1, 0};
    static const uint8_t rest[] = {0, 10, 0, 6, 0, 4, 0, 29, 0, 23, 0, 11, 0, 2, 1, 0,
        0, 13, 0, 18, 0, 16, 4, 3, 8, 4, 4, 1, 5, 3, 8, 5, 5, 1, 8, 6, 6, 1};
    size_t name = strlen(host), extensions = 9 + name + sizeof rest, body = 2 + 32 + 1 + sizeof ciphers + 2 + extensions, at = 0;
    if (9 + body > room || name > 253) return 0;
#define BIG(n) m[at++] = (uint8_t)((n) >> 8), m[at++] = (uint8_t)(n)
    m[at++] = 22; BIG(0x301); BIG(4 + body);
    m[at++] = 1; m[at++] = 0; BIG(body);
    BIG(0x303);
    arc4random_buf(m + at, 32); at += 32;
    m[at++] = 0;
    memcpy(m + at, ciphers, sizeof ciphers); at += sizeof ciphers;
    BIG(extensions);
    BIG(0); BIG(5 + name); BIG(3 + name); m[at++] = 0; BIG(name);
#undef BIG
    memcpy(m + at, host, name); at += name;
    memcpy(m + at, rest, sizeof rest);
    return at + sizeof rest;
}

/* Milliseconds until the site itself answers, -1: it does not */
static int reach(const char *host, struct in_addr ip, bool with_engine)
{
    uint8_t m[600];
    char answer;
    int start = milliseconds(), fd = with_engine ? dial_engine(ip, 443) : dial(ip, 443, 4);
    if (fd < 0) return -1;
    size_t size = hello(host, m, sizeof m);
    /* 22: its side of the start, 21: a complaint about ours. Both only come from a TLS server. */
    bool ok = size && send_all(fd, (char *)m, size) && recv(fd, &answer, 1, 0) == 1 && (answer == 22 || answer == 21);
    close(fd);
    return ok ? milliseconds() - start : -1;
}

static bool start_thread(void *(*run)(void *), void *arg, size_t stack)
{
    pthread_t t;
    pthread_attr_t attr;
    pthread_attr_init(&attr);
    pthread_attr_setdetachstate(&attr, PTHREAD_CREATE_DETACHED);
    pthread_attr_setstacksize(&attr, stack);
    bool ok = !pthread_create(&t, &attr, run, arg);
    pthread_attr_destroy(&attr);
    return ok;
}

static void reply(int fd, const char *status, const char *type, const char *body, size_t size)
{
    char head[300];
    int n = snprintf(head, sizeof head, "HTTP/1.1 %s\r\nContent-Type: %s\r\nContent-Length: %zu\r\nCache-Control: no-store\r\n"
        "X-Frame-Options: DENY\r\nConnection: close\r\n\r\n", status, type, size);
    if (send_all(fd, head, (size_t)n)) send_all(fd, body, size);
}

#ifdef __PROSPERO__
/* The icon is still closing when it asks for this */
static void *open_page(void *arg)
{
    int sceUserServiceInitialize(void *);
    int sceSystemServiceLaunchWebBrowser(const char *, void *);
    static atomic_bool ready;
    (void)arg;
    if (!atomic_exchange(&ready, true)) sceUserServiceInitialize(0);
    usleep(1500000);
    sceSystemServiceLaunchWebBrowser("http://127.0.0.1:10880/", 0);
    return NULL;
}
#endif

/* A request for this program itself. The name check keeps out sites whose name leads to 127.0.0.1, and the X-Unhush header
 * can only be sent by our own page or the icon: a browser does not let other sites add it. */
static void local(int fd, const char *head)
{
    char what[320], body[200];
    const char *path = strchr(head, ' ') + 1;
    size_t size = strcspn(path, " \r\n");
    int n = 0;
    if (!strcasestr(head, "\r\nHost: 127.0.0.1:10880\r\n") || size >= sizeof what) {
        refuse(fd, "400 Bad Request");
        return;
    }
    memcpy(what, path, size);
    what[size] = 0;
    if (!strcmp(what, "/")) {
        reply(fd, "200 OK", "text/html; charset=utf-8", page, (size_t)(page_end - page));
        return;
    }
    if (!strcasestr(head, "\r\nX-Unhush: 1\r\n")) {
        refuse(fd, "403 Forbidden");
        return;
    }
    if (!strcmp(what, "/on") || !strcmp(what, "/off")) on = what[2] == 'n';
#ifdef __PROSPERO__
    /* Another build answers 404 and the icon loads its own over it */
    if (!strcmp(what, "/open?" BUILD) && start_thread(open_page, NULL, 256 << 10)) n = snprintf(body, sizeof body, "{}");
#endif
    if (!strcmp(what, "/state") || !strcmp(what, "/on") || !strcmp(what, "/off")) {
        n = snprintf(body, sizeof body, "{\"on\":%s,\"proxy\":%s}", on ? "true" : "false", proxy_here() ? "true" : "false");
    } else if (!strncmp(what, "/test?", 6)) {
        const char *host = what + 6;
        struct in_addr ip;
        bool name = *host && !host[strspn(host, "abcdefghijklmnopqrstuvwxyz0123456789-.")] && resolve(host, &ip) && !blocked(ip);
        int direct = name ? reach(host, ip, false) : -1, unhush = name ? reach(host, ip, true) : -1;
        n = snprintf(body, sizeof body, "{\"name\":%s,\"direct\":%d,\"unhush\":%d}", name ? "true" : "false", direct, unhush);
    }
    if (n) reply(fd, "200 OK", "application/json", body, (size_t)n);
    else refuse(fd, "404 Not Found");
}

/* ---------------------------------------------------------------- connections */

static int listener = -1;
static int open_now;
static pthread_mutex_t open_lock = PTHREAD_MUTEX_INITIALIZER;

static void serve(int fd)
{
    struct ask *a = malloc(sizeof *a);
    char *head = malloc(HEAD_SIZE + 1), *end = NULL;
    size_t got = 0;
    int until = seconds() + 20, site = -1, one = 1;
    set_timeout(fd, 20);
    setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one);
    setsockopt(fd, SOL_SOCKET, SO_KEEPALIVE, &one, sizeof one);
    while (a && head && got < HEAD_SIZE && seconds() < until) {
        ssize_t n = recv(fd, head + got, HEAD_SIZE - got, 0);
        if (n <= 0) break;
        got += (size_t)n;
        head[got] = 0;
        if (strlen(head) != got && !strstr(head, "\r\n\r\n")) break; /* a 0 inside the head */
        if ((end = strstr(head, "\r\n\r\n"))) break;
    }
    if (end) {
        size_t size = (size_t)(end + 4 - head), rest = got - size;
        char first = head[size];
        struct in_addr ip;
        head[size] = 0;
        if (!strcmp(head, QUIT)) {
            _exit(0);
        }
        if (!strncmp(head, "GET /", 5) || !strncmp(head, "POST /", 6)) {
            local(fd, head);
            goto done;
        }
        bool ok = parse(head, a);
        head[size] = first;
        if (!ok) {
            refuse(fd, "400 Bad Request");
        } else if (!resolve(a->host, &ip)) {
            refuse(fd, "502 Bad Gateway");
        } else {
            site = a->tunnel && on ? dial_engine(ip, a->port) : dial(ip, a->port, 10);
            if (site < 0) {
                refuse(fd, "502 Bad Gateway");
            } else {
                static const char yes[] = "HTTP/1.1 200 Connection established\r\n\r\n";
                set_timeout(fd, 60);
                set_timeout(site, 60);
                ok = a->tunnel ? send_all(fd, yes, sizeof yes - 1) : send_all(site, a->head, a->size);
                if (ok && send_all(site, end + 4, rest)) join_both(fd, site);
            }
        }
    }
done:
    if (site >= 0) close(site);
    free(a);
    free(head);
}

static void *serve_thread(void *arg)
{
    int fd = (int)(intptr_t)arg;
    serve(fd);
    close(fd);
    pthread_mutex_lock(&open_lock);
    open_now--;
    pthread_mutex_unlock(&open_lock);
    return NULL;
}

/* The address of both ends is the same when the console talks to itself, by 127.0.0.1 or by its own address. */
static bool from_here(int fd)
{
    struct sockaddr_in a, b;
    socklen_t sa = sizeof a, sb = sizeof b;
    return !getpeername(fd, (void *)&a, &sa) && !getsockname(fd, (void *)&b, &sb) && a.sin_addr.s_addr == b.sin_addr.s_addr;
}

/* ByeDPI's own run() ends when its socket does. It is renamed in build.sh and started again here, with what it learned. */
union sockaddr_u;
int ciadpi_run(const union sockaddr_u *at);
int run(const union sockaddr_u *at);
int run(const union sockaddr_u *at)
{
    for (;;) {
        ciadpi_run(at);
        usleep(250000);
    }
}

static void *engine(void *arg)
{
    /* Reverse order (-d, -q) comes last: this system may resend both halves as one packet.
     * Untouched first. A reset, a broken answer or five seconds of silence moves the site to the next method. */
    static char *args[] = {"ciadpi", "-i", "http://127.0.0.1", "-p", "10819", "-N", "-U", "-c", "400", "-W", "5:1:1",
        "-A", "t,s", "-K", "t", "-r", "1+s",
        "-A", "t,s", "-K", "t", "-r", "0+sm", "-s", "1",
        "-A", "t,s", "-K", "t", "-s", "1", "-s", "3+s", "-s", "6+s", "-s", "9+s",
        "-A", "t,s", "-K", "t", "-r", "1+s", "-d", "1",
        "-A", "t,s", "-K", "t", "-o", "1",
        "-A", "t,s", "-K", "t", "-d", "1",
        "-A", "t,s", "-K", "t", "-d", "1+s",
        "-A", "t,s", "-K", "t", "-q", "1+s", NULL};
    (void)arg;
    ciadpi_main((int)(sizeof args / sizeof *args) - 1, args);
    notify("Unhush: the engine stopped. Load the payload again.");
    _exit(1);
}

static int listen_at(uint16_t port)
{
    struct sockaddr_in at = {.sin_family = AF_INET, .sin_port = htons(port), .sin_addr.s_addr = htonl(INADDR_ANY)};
    int fd = socket(AF_INET, SOCK_STREAM, 0), one = 1;
    if (fd < 0) return -1;
    setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
    if (bind(fd, (void *)&at, sizeof at) || listen(fd, 64)) {
        close(fd);
        return -1;
    }
    return fd;
}

int main(void)
{
    struct in_addr here = {htonl(INADDR_LOOPBACK)};
    signal(SIGPIPE, SIG_IGN);
#ifdef __PROSPERO__
    syscall(SYS_thr_set_name, -1, "unhush.elf"); /* what process lists show */
#endif
    /* Loaded again: the new one takes over */
    int old = dial(here, PORT, 3);
    if (old >= 0) {
        char c;
        send_all(old, QUIT, sizeof QUIT - 1);
        recv(old, &c, 1, 0);
        close(old);
    }
    for (int i = 0; i < 20 && (listener = listen_at(PORT)) < 0; i++) usleep(250000);
    if (listener < 0) {
        notify("Unhush could not start: port %d is in use (%s).", PORT, strerror(errno));
        return 1;
    }
    if (!start_thread(engine, NULL, 1 << 20)) {
        notify("Unhush could not start its engine.");
        return 1;
    }
    int check = -1;
    for (int i = 0; i < 40 && (check = dial(here, ENGINE_PORT, 1)) < 0; i++) usleep(100000);
    if (check < 0) {
        notify("Unhush could not start its engine.");
        return 1;
    }
    close(check);
    notify("Unhush is on.");
    for (;;) {
        int fd = accept(listener, NULL, NULL);
        if (fd < 0) {
            if (errno == EINTR || errno == ECONNABORTED) continue;
            usleep(250000);
            if (errno == EMFILE || errno == ENFILE || errno == ENOBUFS || errno == ENOMEM) continue;
            /* The console ends every socket when its network settings change, for example when the proxy is entered */
            close(listener);
            while ((listener = listen_at(PORT)) < 0) usleep(250000);
            continue;
        }
        pthread_mutex_lock(&open_lock);
        bool room = open_now < MAX_OPEN && from_here(fd);
        open_now += room;
        pthread_mutex_unlock(&open_lock);
        if (!room) {
            close(fd);
        } else if (!start_thread(serve_thread, (void *)(intptr_t)fd, 256 << 10)) {
            pthread_mutex_lock(&open_lock);
            open_now--;
            pthread_mutex_unlock(&open_lock);
            close(fd);
        }
    }
}
