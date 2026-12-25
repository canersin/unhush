/* The icon on the home screen. It hands the payload that is built into it to the ELF loader (port 9021), asks it to open
 * its page and closes. */
#include <arpa/inet.h>
#include <netinet/in.h>
#include <stddef.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

#define LOADER 9021
#define PROXY 10880

__asm__(".section .rodata\n.balign 16\n.hidden payload\n.hidden payload_end\n.globl payload, payload_end\n"
        "payload: .incbin \"" PAYLOAD "\"\npayload_end:\n.text\n");
extern const char payload[] __attribute__((visibility("hidden"))), payload_end[] __attribute__((visibility("hidden")));

int sceKernelSendNotificationRequest(int, void *, size_t, int);
int sceSystemServiceHideSplashScreen(void);
int sceSystemServiceLoadExec(const char *, const char **);

static void notify(const char *text)
{
    static struct { char head[45]; char message[3075]; } n;
    strcpy(n.message, text);
    sceKernelSendNotificationRequest(0, &n, sizeof n, 0);
}

static int dial(int port)
{
    struct sockaddr_in to;
    memset(&to, 0, sizeof to);
    to.sin_len = sizeof to;
    to.sin_family = AF_INET;
    to.sin_port = htons(port);
    to.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd >= 0 && connect(fd, (struct sockaddr *)&to, sizeof to)) {
        close(fd);
        return -1;
    }
    return fd;
}

/* Only a running payload of this same build says yes */
static int open_page(void)
{
    static const char ask[] = "GET /open?" BUILD " HTTP/1.1\r\nHost: 127.0.0.1:10880\r\nX-Unhush: 1\r\n\r\n";
    char answer[13] = "";
    int fd = dial(PROXY);
    if (fd < 0) return 0;
    if (send(fd, ask, sizeof ask - 1, 0) == sizeof ask - 1) recv(fd, answer, 12, MSG_WAITALL);
    close(fd);
    return !strcmp(answer, "HTTP/1.1 200");
}

static void start(void)
{
    if (open_page()) return;
    int fd = dial(LOADER);
    if (fd < 0) {
        notify("Unhush: the ELF loader is not running. Run the jailbreak first.");
        return;
    }
    for (const char *at = payload; at < payload_end;) {
        ssize_t n = send(fd, at, (size_t)(payload_end - at), 0);
        if (n <= 0) {
            notify("Unhush: the ELF loader did not take the payload.");
            close(fd);
            return;
        }
        at += n;
    }
    shutdown(fd, SHUT_WR);
    for (int i = 0; i < 24; i++) {
        usleep(250000);
        if (open_page()) return;
    }
    notify("Unhush did not start. This console version may be too new for it.");
}

int main(void)
{
    sceSystemServiceHideSplashScreen();
    start();
    sceSystemServiceLoadExec("exit", NULL);
    return 0;
}
