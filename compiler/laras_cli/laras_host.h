/* Host-OS syscall shim for the Laras product CLI & REPL (ops 401..409).
 *
 * Pure OS glue only: contains NO parser, type checker, formatter, manifest,
 * or evaluator logic (all language logic lives in compiler/laras_cli/laras.laras
 * and is compiled by the sealed E1 Laras compiler via emit-c).
 */
#ifndef LARAS_HOST_H
#define LARAS_HOST_H

#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <stdlib.h>

static volatile int l_sigint_seen = 0;

#if defined(_WIN32)
#include <io.h>
#include <psapi.h>

static BOOL WINAPI l_win_ctrl_handler(DWORD ctrl) {
    if (ctrl == CTRL_C_EVENT || ctrl == CTRL_BREAK_EVENT) {
        l_sigint_seen = 1;
        return TRUE;
    }
    return FALSE;
}

static uint64_t l_wide_to_utf8_buf(const WCHAR *w, char *out, uint64_t cap) {
    if (!w || !out || cap == 0) return 0;
    int need = WideCharToMultiByte(CP_UTF8, 0, w, -1, NULL, 0, NULL, NULL);
    if (need <= 0 || (uint64_t)need > cap) { out[0] = 0; return 0; }
    int wrote = WideCharToMultiByte(CP_UTF8, 0, w, -1, out, (int)cap, NULL, NULL);
    if (wrote <= 0) { out[0] = 0; return 0; }
    return (uint64_t)(wrote - 1);
}

static uint64_t l_host_op(uint64_t n, uint64_t a1, uint64_t a2, uint64_t a3) {
    if (n == 401) { /* isatty(fd) */
        int fd = (int)a1;
        DWORD mode = 0;
        HANDLE h = GetStdHandle(fd == 0 ? STD_INPUT_HANDLE : (fd == 1 ? STD_OUTPUT_HANDLE : STD_ERROR_HANDLE));
        if (h != NULL && h != INVALID_HANDLE_VALUE && GetConsoleMode(h, &mode)) return 1;
        return 0;
    }
    if (n == 402) { /* exe_path(buf, cap) -> len */
        WCHAR wbuf[2048];
        DWORD wn = GetModuleFileNameW(NULL, wbuf, 2048);
        if (wn == 0 || wn >= 2048) return 0;
        return l_wide_to_utf8_buf(wbuf, (char *)(uintptr_t)a1, a2);
    }
    if (n == 403) { /* getcwd(buf, cap) -> len */
        WCHAR wbuf[2048];
        DWORD wn = GetCurrentDirectoryW(2048, wbuf);
        if (wn == 0 || wn >= 2048) return 0;
        return l_wide_to_utf8_buf(wbuf, (char *)(uintptr_t)a1, a2);
    }
    if (n == 404) { /* getenv(name_utf8, out_buf, cap) -> len */
        const char *name = (const char *)(uintptr_t)a1;
        char *out = (char *)(uintptr_t)a2;
        uint64_t cap = a3;
        if (!name || !out || cap == 0) return 0;
        WCHAR wname[256];
        if (MultiByteToWideChar(CP_UTF8, 0, name, -1, wname, 256) <= 0) return 0;
        WCHAR wval[2048];
        DWORD wn = GetEnvironmentVariableW(wname, wval, 2048);
        if (wn == 0 || wn >= 2048) return 0;
        return l_wide_to_utf8_buf(wval, out, cap);
    }
    if (n == 405) { /* rmdir(path_utf8) -> 0 ok, else err */
        WCHAR *wp = l_utf8_to_wide((const char *)(uintptr_t)a1);
        if (!wp) return (uint64_t)0 - 22;
        BOOL ok = RemoveDirectoryW(wp);
        l_wfree(wp);
        return ok ? 0 : l_map_errno();
    }
    if (n == 406) { /* sigint: 0=install, 1=poll&clear, 2=clear */
        if (a1 == 0) {
            SetConsoleCtrlHandler(l_win_ctrl_handler, TRUE);
            l_sigint_seen = 0;
            return 0;
        }
        if (a1 == 1) {
            int v = l_sigint_seen;
            l_sigint_seen = 0;
            return (uint64_t)v;
        }
        l_sigint_seen = 0;
        return 0;
    }
    if (n == 407) { /* is_windows */
        return 1;
    }
    if (n == 408) { /* temp_dir(buf, cap) -> len */
        WCHAR wbuf[2048];
        DWORD wn = GetTempPathW(2048, wbuf);
        if (wn == 0 || wn >= 2048) return 0;
        return l_wide_to_utf8_buf(wbuf, (char *)(uintptr_t)a1, a2);
    }
    if (n == 409) { /* rss_bytes */
        PROCESS_MEMORY_COUNTERS pmc;
        if (GetProcessMemoryInfo(GetCurrentProcess(), &pmc, sizeof(pmc)))
            return (uint64_t)pmc.WorkingSetSize;
        return 0;
    }
    return (uint64_t)0 - 38;
}
#else
#include <unistd.h>
#include <signal.h>
#include <errno.h>
#include <sys/stat.h>
#include <sys/resource.h>

static void l_posix_sigint_handler(int sig) {
    (void)sig;
    l_sigint_seen = 1;
}

static uint64_t l_host_op(uint64_t n, uint64_t a1, uint64_t a2, uint64_t a3) {
    if (n == 401) { /* isatty(fd) */
        return isatty((int)a1) ? 1 : 0;
    }
    if (n == 402) { /* exe_path(buf, cap) -> len */
        char *out = (char *)(uintptr_t)a1;
        if (!out || a2 == 0) return 0;
        ssize_t k = readlink("/proc/self/exe", out, (size_t)(a2 - 1));
        if (k <= 0) return 0;
        out[k] = 0;
        return (uint64_t)k;
    }
    if (n == 403) { /* getcwd(buf, cap) -> len */
        char *out = (char *)(uintptr_t)a1;
        if (!out || a2 == 0) return 0;
        if (!getcwd(out, (size_t)a2)) return 0;
        return (uint64_t)strlen(out);
    }
    if (n == 404) { /* getenv(name, out_buf, cap) -> len */
        const char *name = (const char *)(uintptr_t)a1;
        char *out = (char *)(uintptr_t)a2;
        if (!name || !out || a3 == 0) return 0;
        const char *val = getenv(name);
        if (!val) return 0;
        size_t vl = strlen(val);
        if (vl + 1 > (size_t)a3) return 0;
        memcpy(out, val, vl + 1);
        return (uint64_t)vl;
    }
    if (n == 405) { /* rmdir(path) -> 0 ok, else err */
        if (rmdir((const char *)(uintptr_t)a1) == 0) return 0;
        return (uint64_t)0 - (uint64_t)errno;
    }
    if (n == 406) { /* sigint: 0=install, 1=poll&clear, 2=clear */
        if (a1 == 0) {
            struct sigaction sa;
            memset(&sa, 0, sizeof(sa));
            sa.sa_handler = l_posix_sigint_handler;
            sigemptyset(&sa.sa_mask);
            sa.sa_flags = 0; /* no SA_RESTART so read returns EINTR */
            sigaction(SIGINT, &sa, NULL);
            l_sigint_seen = 0;
            return 0;
        }
        if (a1 == 1) {
            int v = l_sigint_seen;
            l_sigint_seen = 0;
            return (uint64_t)v;
        }
        l_sigint_seen = 0;
        return 0;
    }
    if (n == 407) { /* is_windows */
        return 0;
    }
    if (n == 408) { /* temp_dir(buf, cap) -> len */
        char *out = (char *)(uintptr_t)a1;
        if (!out || a2 < 6) return 0;
        const char *td = getenv("TMPDIR");
        if (!td || !td[0]) td = "/tmp";
        size_t tl = strlen(td);
        if (tl + 1 > (size_t)a2) return 0;
        memcpy(out, td, tl + 1);
        return (uint64_t)tl;
    }
    if (n == 409) { /* rss_bytes */
        struct rusage ru;
        if (getrusage(RUSAGE_SELF, &ru) == 0)
            return (uint64_t)ru.ru_maxrss * 1024ULL;
        return 0;
    }
    return (uint64_t)0 - 38;
}
#endif

#endif /* LARAS_HOST_H */
