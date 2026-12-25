/* The icon on the home screen. It hands the payload that is built into it to the ELF loader (port 9021) and closes.
 * No libraries: it talks to the system directly, so it does not depend on the console's version. */
#define LOADER 9021
#define PROXY 10880

__asm__(".section .rodata\n.balign 16\npayload: .incbin \"" PAYLOAD "\"\npayload_end:\n.text\n");
extern const char payload[], payload_end[];

static long call(long n, long a, long b, long c, long d, long e, long f)
{
    register long r10 __asm__("r10") = d;
    register long r8 __asm__("r8") = e;
    register long r9 __asm__("r9") = f;
    unsigned long ret;
    char failed;
    __asm__ __volatile__("syscall" : "=a"(ret), "=@ccc"(failed), "+r"(r10), "+r"(r8), "+r"(r9) : "a"(n), "D"(a), "S"(b), "d"(c) : "rcx", "r11", "memory");
    return failed ? -(long)ret : (long)ret;
}

enum { EXIT = 1, READ = 3, WRITE = 4, OPEN = 5, CLOSE = 6, SOCKET = 97, CONNECT = 98, SHUTDOWN = 134, NANOSLEEP = 240 };

static void wait_ms(long ms)
{
    long t[2] = {ms / 1000, ms % 1000 * 1000000};
    call(NANOSLEEP, (long)t, 0, 0, 0, 0, 0);
}

static void notify(const char *text)
{
    static struct { char head[45]; char message[3075]; } n;
    long fd = call(OPEN, (long)"/dev/notification0", 1, 0, 0, 0, 0);
    for (int i = 0; text[i]; i++) n.message[i] = text[i];
    if (fd >= 0) {
        call(WRITE, fd, (long)&n, sizeof n, 0, 0, 0);
        call(CLOSE, fd, 0, 0, 0, 0, 0);
    }
}

static long dial(int port)
{
    /* length, family, port, 127.0.0.1 */
    unsigned char to[16] = {16, 2, (unsigned char)(port >> 8), (unsigned char)port, 127, 0, 0, 1};
    long fd = call(SOCKET, 2, 1, 0, 0, 0, 0);
    if (fd >= 0 && call(CONNECT, fd, (long)to, sizeof to, 0, 0, 0) < 0) {
        call(CLOSE, fd, 0, 0, 0, 0, 0);
        return -1;
    }
    return fd;
}

static void start(void)
{
    long fd = dial(LOADER), size = payload_end - payload, sent = 0;
    if (fd < 0) return notify("Unhush: the ELF loader is not running. Run the jailbreak first.");
    while (sent < size) {
        long n = call(WRITE, fd, (long)(payload + sent), size - sent, 0, 0, 0);
        if (n <= 0) return notify("Unhush: the ELF loader did not take the payload.");
        sent += n;
    }
    call(SHUTDOWN, fd, 1, 0, 0, 0, 0);
    for (int i = 0; i < 24; i++) {
        wait_ms(250);
        long up = dial(PROXY);
        if (up >= 0) return; /* the payload shows its own message */
    }
    notify("Unhush did not start. This console version may be too new for it.");
}

void _start(void)
{
    start();
    call(EXIT, 0, 0, 0, 0, 0, 0);
    __builtin_trap();
}
