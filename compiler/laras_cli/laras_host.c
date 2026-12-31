/* Host operations for the CLI, REPL and language server. Keep the ABI in sync with the caller. */
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#include "laras_host.h"

#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <stdlib.h>

static volatile int l_sigint_seen = 0;
static uint64_t l_stage_seq = 0;
static char l_cap_buf[65536];
static uint64_t l_cap_len = 0;

#ifdef LARAS_HAVE_E2_LIB
extern int laras_e2_check_buf(const char *src, size_t len, const char *mod_dir, char *diag_out, size_t diag_cap);
#endif

static uint64_t l_fmt_hex64(uint64_t v, char *out) {
    static const char hex[] = "0123456789abcdef";
    for (int i = 0; i < 16; i++) {
        out[i] = hex[(v >> ((15 - i) * 4)) & 15];
    }
    return 16;
}

#if defined(_WIN32)
#define WIN32_LEAN_AND_MEAN
#include <winsock2.h>
#include <ws2tcpip.h>
#include <windows.h>
#include <stdio.h>
#include <io.h>
#include <fcntl.h>
#include <psapi.h>

static int l_wsa_ready = 0;
static int l_wsa_init(void) {
    if (!l_wsa_ready) {
        WSADATA wsa;
        if (WSAStartup(MAKEWORD(2, 2), &wsa) != 0) return -1;
        l_wsa_ready = 1;
    }
    return 0;
}
static uint64_t l_wsa_errno(void) {
    int e = WSAGetLastError();
    if (e == WSAEINVAL) return (uint64_t)0 - 22;
    if (e == WSAEACCES) return (uint64_t)0 - 13;
    if (e == WSAEADDRINUSE) return (uint64_t)0 - 98;
    if (e == WSAECONNREFUSED) return (uint64_t)0 - 111;
    if (e == WSAETIMEDOUT) return (uint64_t)0 - 110;
    if (e == WSAEBADF || e == WSAENOTSOCK) return (uint64_t)0 - 9;
    return (uint64_t)0 - 5;
}
static int l_sock_wait(SOCKET s, int write_mode, int timeout_ms) {
    fd_set fds;
    FD_ZERO(&fds);
    FD_SET(s, &fds);
    struct timeval tv;
    tv.tv_sec = timeout_ms / 1000;
    tv.tv_usec = (timeout_ms % 1000) * 1000;
    return select(0, write_mode ? NULL : &fds, write_mode ? &fds : NULL, NULL, &tv);
}

static WCHAR *l_utf8_to_wide(const char *s) {
    if (!s) return NULL;
    int need = MultiByteToWideChar(CP_UTF8, 0, s, -1, NULL, 0);
    if (need <= 0) return NULL;
    WCHAR *w = (WCHAR *)malloc((size_t)need * sizeof(WCHAR));
    if (!w) return NULL;
    if (MultiByteToWideChar(CP_UTF8, 0, s, -1, w, need) <= 0) { free(w); return NULL; }
    return w;
}
static void l_wfree(WCHAR *w) { free(w); }
static uint64_t l_map_errno(void) {
    DWORD e = GetLastError();
    if (e == ERROR_FILE_NOT_FOUND || e == ERROR_PATH_NOT_FOUND) return (uint64_t)0 - 2;
    if (e == ERROR_ACCESS_DENIED) return (uint64_t)0 - 13;
    if (e == ERROR_FILE_EXISTS || e == ERROR_ALREADY_EXISTS) return (uint64_t)0 - 17;
    return (uint64_t)0 - 5;
}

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

uint64_t l_host_op(uint64_t n, uint64_t a1, uint64_t a2, uint64_t a3) {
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
    if (n == 419) return GetTickCount64() * 1000000ULL;
    if (n == 409) { /* rss_bytes */
        PROCESS_MEMORY_COUNTERS pmc;
        if (GetProcessMemoryInfo(GetCurrentProcess(), &pmc, sizeof(pmc)))
            return (uint64_t)pmc.WorkingSetSize;
        return 0;
    }
    if (n == 410) { /* check_alias(src_utf8, dst_utf8) -> 0 safe, 1 alias, 2 dst_is_dir, 3 err */
        WCHAR *wa = l_utf8_to_wide((const char *)(uintptr_t)a1);
        WCHAR *wb = l_utf8_to_wide((const char *)(uintptr_t)a2);
        if (!wa || !wb) {
            if (wa) l_wfree(wa);
            if (wb) l_wfree(wb);
            return 3;
        }
        HANDLE ha = CreateFileW(wa, 0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                                NULL, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, NULL);
        if (ha == INVALID_HANDLE_VALUE) {
            l_wfree(wa); l_wfree(wb);
            return 3;
        }
        BY_HANDLE_FILE_INFORMATION ia;
        if (!GetFileInformationByHandle(ha, &ia)) {
            CloseHandle(ha); l_wfree(wa); l_wfree(wb);
            return 3;
        }
        CloseHandle(ha);
        DWORD attrb = GetFileAttributesW(wb);
        if (attrb == INVALID_FILE_ATTRIBUTES) {
            DWORD err = GetLastError();
            l_wfree(wa); l_wfree(wb);
            if (err == ERROR_FILE_NOT_FOUND || err == ERROR_PATH_NOT_FOUND) return 0;
            return 3;
        }
        HANDLE hb = CreateFileW(wb, 0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                                NULL, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, NULL);
        if (hb == INVALID_HANDLE_VALUE) {
            if (attrb & FILE_ATTRIBUTE_DIRECTORY) {
                l_wfree(wa); l_wfree(wb);
                return 2;
            }
            l_wfree(wa); l_wfree(wb);
            return 3;
        }
        BY_HANDLE_FILE_INFORMATION ib;
        if (!GetFileInformationByHandle(hb, &ib)) {
            CloseHandle(hb); l_wfree(wa); l_wfree(wb);
            return 3;
        }
        CloseHandle(hb);
        l_wfree(wa); l_wfree(wb);
        if (ib.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) return 2;
        if (ia.dwVolumeSerialNumber == ib.dwVolumeSerialNumber &&
            ia.nFileIndexHigh == ib.nFileIndexHigh &&
            ia.nFileIndexLow == ib.nFileIndexLow) {
            return 1;
        }
        return 0;
    }
    if (n == 411) { /* unique_id(buf, cap) -> len */
        char *out = (char *)(uintptr_t)a1;
        uint64_t cap = a2;
        if (!out || cap < 33) return 0;
        uint64_t seq = ++l_stage_seq;
        uint64_t pid = (uint64_t)GetCurrentProcessId();
        uint64_t tick = (uint64_t)GetTickCount64();
        uint64_t h1 = (pid << 32) ^ tick;
        uint64_t h2 = (seq * 11400714819323198485ULL) ^ (uintptr_t)&seq;
        l_fmt_hex64(h1, out);
        l_fmt_hex64(h2, out + 16);
        out[32] = 0;
        return 32;
    }
    if (n == 412) { /* file_equal(path_a, path_b) -> 1 equal, 0 diff/err */
        WCHAR *wa = l_utf8_to_wide((const char *)(uintptr_t)a1);
        WCHAR *wb = l_utf8_to_wide((const char *)(uintptr_t)a2);
        if (!wa || !wb) {
            if (wa) l_wfree(wa);
            if (wb) l_wfree(wb);
            return 0;
        }
        HANDLE ha = CreateFileW(wa, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                                NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
        HANDLE hb = CreateFileW(wb, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                                NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
        l_wfree(wa); l_wfree(wb);
        if (ha == INVALID_HANDLE_VALUE || hb == INVALID_HANDLE_VALUE) {
            if (ha != INVALID_HANDLE_VALUE) CloseHandle(ha);
            if (hb != INVALID_HANDLE_VALUE) CloseHandle(hb);
            return 0;
        }
        LARGE_INTEGER sa, sb;
        int eq = 0;
        if (GetFileSizeEx(ha, &sa) && GetFileSizeEx(hb, &sb) && sa.QuadPart == sb.QuadPart) {
            eq = 1;
            uint8_t ba[4096], bb[4096];
            for (;;) {
                DWORD ra = 0, rb = 0;
                if (!ReadFile(ha, ba, sizeof(ba), &ra, NULL) || !ReadFile(hb, bb, sizeof(bb), &rb, NULL)) {
                    eq = 0; break;
                }
                if (ra != rb) { eq = 0; break; }
                if (ra == 0) break;
                if (memcmp(ba, bb, ra) != 0) { eq = 0; break; }
            }
        }
        CloseHandle(ha); CloseHandle(hb);
        return (uint64_t)eq;
    }
    if (n == 413) { /* atomic_replace_if_diff(tmp_path, dst_path) -> 0 replaced, 1 unchanged, 2 err */
        uint64_t eq = l_host_op(412, a1, a2, 0);
        WCHAR *wt = l_utf8_to_wide((const char *)(uintptr_t)a1);
        WCHAR *wd = l_utf8_to_wide((const char *)(uintptr_t)a2);
        if (!wt || !wd) {
            if (wt) l_wfree(wt);
            if (wd) l_wfree(wd);
            return 2;
        }
        if (eq == 1) {
            DeleteFileW(wt);
            l_wfree(wt); l_wfree(wd);
            return 1;
        }
        BOOL ok = MoveFileExW(wt, wd, MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH);
        if (!ok) {
            DeleteFileW(wt);
            l_wfree(wt); l_wfree(wd);
            return 2;
        }
        l_wfree(wt); l_wfree(wd);
        return 0;
    }
    if (n == 414) { /* read_stdin_byte() -> 0..255 byte, 256 EOF, 257 EINTR/SIGINT, 258 err */
        if (l_sigint_seen) { l_sigint_seen = 0; return 257; }
        HANDLE h = GetStdHandle(STD_INPUT_HANDLE);
        if (h == NULL || h == INVALID_HANDLE_VALUE) return 258;
        uint8_t ch = 0;
        DWORD got = 0;
        if (!ReadFile(h, &ch, 1, &got, NULL)) {
            if (l_sigint_seen || GetLastError() == ERROR_OPERATION_ABORTED) {
                l_sigint_seen = 0;
                return 257;
            }
            if (GetLastError() == ERROR_BROKEN_PIPE) return 256;
            return 258;
        }
        if (got == 0) {
            if (l_sigint_seen) { l_sigint_seen = 0; return 257; }
            return 256;
        }
        return (uint64_t)ch;
    }
    if (n == 415) { /* run_capture(cmd_utf8, out_path_utf8, timeout_ms) -> exit_code (124 on timeout) */
        WCHAR *wcmd = l_utf8_to_wide((const char *)(uintptr_t)a1);
        WCHAR *wout = l_utf8_to_wide((const char *)(uintptr_t)a2);
        if (!wcmd || !wout) {
            if (wcmd) l_wfree(wcmd);
            if (wout) l_wfree(wout);
            return 127;
        }
        DWORD timeout_ms = (a3 > 0) ? (DWORD)a3 : 5000U;
        SECURITY_ATTRIBUTES sa;
        memset(&sa, 0, sizeof(sa));
        sa.nLength = sizeof(sa);
        sa.bInheritHandle = TRUE;
        HANDLE hf = CreateFileW(wout, GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE,
                                &sa, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
        if (hf == INVALID_HANDLE_VALUE) {
            l_wfree(wcmd); l_wfree(wout);
            return 127;
        }
        STARTUPINFOW si;
        PROCESS_INFORMATION pi;
        memset(&si, 0, sizeof(si));
        si.cb = sizeof(si);
        si.dwFlags = STARTF_USESTDHANDLES;
        si.hStdInput = GetStdHandle(STD_INPUT_HANDLE);
        si.hStdOutput = hf;
        si.hStdError = hf;
        memset(&pi, 0, sizeof(pi));
        if (!CreateProcessW(NULL, wcmd, NULL, NULL, TRUE, CREATE_NO_WINDOW, NULL, NULL, &si, &pi)) {
            CloseHandle(hf);
            l_wfree(wcmd); l_wfree(wout);
            return 127;
        }
        l_wfree(wcmd);
        l_wfree(wout);
        DWORD wr = WaitForSingleObject(pi.hProcess, timeout_ms);
        DWORD code = 1;
        if (wr == WAIT_TIMEOUT) {
            TerminateProcess(pi.hProcess, 124);
            WaitForSingleObject(pi.hProcess, 1000);
            code = 124;
        } else {
            GetExitCodeProcess(pi.hProcess, &code);
        }
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
        CloseHandle(hf);
        return (uint64_t)code;
    }
    if (n == 416) { /* stdin_ready(timeout_ms) -> 1 if data available or non-pipe, 0 on timeout */
        HANDLE h = GetStdHandle(STD_INPUT_HANDLE);
        if (h == NULL || h == INVALID_HANDLE_VALUE) return 0;
        if (GetFileType(h) != FILE_TYPE_PIPE) return 1;
        DWORD wait_ms = (DWORD)a1;
        DWORD elapsed = 0;
        for (;;) {
            DWORD avail = 0;
            if (!PeekNamedPipe(h, NULL, 0, NULL, &avail, NULL)) return 1; /* EOF/broken pipe -> let caller read */
            if (avail > 0) return 1;
            if (elapsed >= wait_ms) return 0;
            DWORD step = (wait_ms - elapsed) < 10 ? (wait_ms - elapsed) : 10;
            Sleep(step);
            elapsed += step;
        }
    }
    if (n == 417) { /* run_stdin_capture(cmd_utf8, in_buf, in_len) -> exit_code (124 on timeout); output in op 418 */
        WCHAR *wcmd = l_utf8_to_wide((const char *)(uintptr_t)a1);
        const char *in_buf = (const char *)(uintptr_t)a2;
        uint64_t in_len = a3;
        l_cap_len = 0;
        l_cap_buf[0] = 0;
        if (!wcmd) return 127;
        SECURITY_ATTRIBUTES sa;
        memset(&sa, 0, sizeof(sa));
        sa.nLength = sizeof(sa);
        sa.bInheritHandle = TRUE;
        HANDLE in_r = NULL, in_w = NULL, out_r = NULL, out_w = NULL;
        if (!CreatePipe(&in_r, &in_w, &sa, 0)) { l_wfree(wcmd); return 127; }
        SetHandleInformation(in_w, HANDLE_FLAG_INHERIT, 0);
        if (!CreatePipe(&out_r, &out_w, &sa, 0)) {
            CloseHandle(in_r); CloseHandle(in_w); l_wfree(wcmd); return 127;
        }
        SetHandleInformation(out_r, HANDLE_FLAG_INHERIT, 0);
        STARTUPINFOW si;
        PROCESS_INFORMATION pi;
        memset(&si, 0, sizeof(si));
        si.cb = sizeof(si);
        si.dwFlags = STARTF_USESTDHANDLES;
        si.hStdInput = in_r;
        si.hStdOutput = out_w;
        si.hStdError = out_w;
        memset(&pi, 0, sizeof(pi));
        if (!CreateProcessW(NULL, wcmd, NULL, NULL, TRUE, CREATE_NO_WINDOW, NULL, NULL, &si, &pi)) {
            CloseHandle(in_r); CloseHandle(in_w); CloseHandle(out_r); CloseHandle(out_w);
            l_wfree(wcmd); return 127;
        }
        l_wfree(wcmd);
        CloseHandle(in_r);
        CloseHandle(out_w);
        uint64_t sent = 0;
        while (sent < in_len) {
            DWORD chunk = (in_len - sent > 4096) ? 4096 : (DWORD)(in_len - sent);
            DWORD wrote = 0;
            if (!WriteFile(in_w, in_buf + sent, chunk, &wrote, NULL) || wrote == 0) break;
            sent += wrote;
        }
        CloseHandle(in_w);
        DWORD start = GetTickCount();
        DWORD code = 1;
        int done = 0;
        while (!done) {
            DWORD avail = 0;
            if (PeekNamedPipe(out_r, NULL, 0, NULL, &avail, NULL) && avail > 0) {
                char tmp[512];
                DWORD want = (avail > sizeof(tmp)) ? (DWORD)sizeof(tmp) : avail;
                DWORD got = 0;
                if (ReadFile(out_r, tmp, want, &got, NULL) && got > 0) {
                    uint64_t space = (sizeof(l_cap_buf) - 1) - l_cap_len;
                    uint64_t cp = (got < space) ? got : space;
                    if (cp > 0) {
                        memcpy(l_cap_buf + l_cap_len, tmp, (size_t)cp);
                        l_cap_len += cp;
                        l_cap_buf[l_cap_len] = 0;
                    }
                }
                continue;
            }
            DWORD wr = WaitForSingleObject(pi.hProcess, 10);
            if (wr == WAIT_OBJECT_0) {
                /* Drain remaining output */
                for (;;) {
                    DWORD av2 = 0, g2 = 0;
                    if (!PeekNamedPipe(out_r, NULL, 0, NULL, &av2, NULL) || av2 == 0) break;
                    char tmp[512];
                    DWORD w2 = (av2 > sizeof(tmp)) ? (DWORD)sizeof(tmp) : av2;
                    if (!ReadFile(out_r, tmp, w2, &g2, NULL) || g2 == 0) break;
                    uint64_t space = (sizeof(l_cap_buf) - 1) - l_cap_len;
                    uint64_t cp = (g2 < space) ? g2 : space;
                    if (cp > 0) {
                        memcpy(l_cap_buf + l_cap_len, tmp, (size_t)cp);
                        l_cap_len += cp;
                        l_cap_buf[l_cap_len] = 0;
                    }
                }
                GetExitCodeProcess(pi.hProcess, &code);
                done = 1;
            } else if ((DWORD)(GetTickCount() - start) >= 5000U) {
                TerminateProcess(pi.hProcess, 124);
                WaitForSingleObject(pi.hProcess, 1000);
                code = 124;
                done = 1;
            }
        }
        CloseHandle(out_r);
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
        return (uint64_t)code;
    }
    if (n == 418) { /* read_capture(dst_buf, cap) -> bytes_copied */
        char *dst = (char *)(uintptr_t)a1;
        uint64_t cap = a2;
        if (!dst || cap == 0) return 0;
        uint64_t cp = (l_cap_len < cap - 1) ? l_cap_len : cap - 1;
        if (cp > 0) memcpy(dst, l_cap_buf, (size_t)cp);
        dst[cp] = 0;
        return cp;
    }
    if (n == 420) { /* e2_check_mem(src_ptr, src_len, mod_dir_ptr) -> rc (or -38 if unlinked) */
#ifdef LARAS_HAVE_E2_LIB
        const char *src = (const char *)(uintptr_t)a1;
        uint64_t slen = a2;
        const char *mdir = (const char *)(uintptr_t)a3;
        l_cap_len = 0;
        l_cap_buf[0] = 0;
        int rc = laras_e2_check_buf(src, (size_t)slen, mdir, l_cap_buf, sizeof(l_cap_buf));
        l_cap_len = (uint64_t)strlen(l_cap_buf);
        return (uint64_t)(rc < 0 ? 1 : rc);
#else
        return (uint64_t)0 - 38;
#endif
    }
    if (n == 423) { /* listen_localhost(port) -> fd or -errno */
        if (a1 == 0 || a1 > 65535) return (uint64_t)0 - 22;
        if (l_wsa_init() != 0) return (uint64_t)0 - 5;
        SOCKET s = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
        if (s == INVALID_SOCKET) return l_wsa_errno();
        BOOL opt = TRUE;
        setsockopt(s, SOL_SOCKET, SO_REUSEADDR, (const char *)&opt, sizeof(opt));
        struct sockaddr_in addr;
        memset(&addr, 0, sizeof(addr));
        addr.sin_family = AF_INET;
        addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        addr.sin_port = htons((u_short)a1);
        if (bind(s, (struct sockaddr *)&addr, sizeof(addr)) == SOCKET_ERROR || listen(s, 16) == SOCKET_ERROR) {
            uint64_t err = l_wsa_errno();
            closesocket(s);
            return err;
        }
        int fd = _open_osfhandle((intptr_t)s, _O_BINARY);
        if (fd < 0) { closesocket(s); return (uint64_t)0 - 24; }
        return (uint64_t)fd;
    }
    if (n == 424) { /* accept_stream(listener_fd) -> fd or -errno */
        intptr_t h = _get_osfhandle((int)a1);
        if (h == -1) return (uint64_t)0 - 9;
        SOCKET s = (SOCKET)h;
        SOCKET c = accept(s, NULL, NULL);
        if (c == INVALID_SOCKET) return l_wsa_errno();
        int fd = _open_osfhandle((intptr_t)c, _O_BINARY);
        if (fd < 0) { closesocket(c); return (uint64_t)0 - 24; }
        return (uint64_t)fd;
    }
    if (n == 425) { /* receive_bytes(buf, fd, len) -> nbytes or -errno */
        char *buf = (char *)(uintptr_t)a1;
        intptr_t h = _get_osfhandle((int)a2);
        uint64_t len = a3;
        if (len == 0) return 0;
        if (!buf || h == -1) return (uint64_t)0 - 9;
        SOCKET s = (SOCKET)h;
        int wr = l_sock_wait(s, 0, 2000);
        if (wr == 0) return (uint64_t)0 - 110;
        if (wr < 0) return l_wsa_errno();
        int want = len > 65536 ? 65536 : (int)len;
        int got = recv(s, buf, want, 0);
        if (got == SOCKET_ERROR) return l_wsa_errno();
        return (uint64_t)got;
    }
    if (n == 426) { /* send_bytes(buf, fd, len) -> nbytes or -errno */
        const char *buf = (const char *)(uintptr_t)a1;
        intptr_t h = _get_osfhandle((int)a2);
        uint64_t len = a3;
        if (len == 0) return 0;
        if (!buf || h == -1) return (uint64_t)0 - 9;
        SOCKET s = (SOCKET)h;
        int wr = l_sock_wait(s, 1, 2000);
        if (wr == 0) return (uint64_t)0 - 110;
        if (wr < 0) return l_wsa_errno();
        int want = len > 65536 ? 65536 : (int)len;
        int sent = send(s, buf, want, 0);
        if (sent == SOCKET_ERROR) return l_wsa_errno();
        return (uint64_t)sent;
    }
    if (n == 427) { /* connect_localhost(port) -> fd or -errno */
        if (a1 == 0 || a1 > 65535) return (uint64_t)0 - 22;
        if (l_wsa_init() != 0) return (uint64_t)0 - 5;
        SOCKET s = socket(AF_INET, SOCK_STREAM, IPPROTO_TCP);
        if (s == INVALID_SOCKET) return l_wsa_errno();
        struct sockaddr_in addr;
        memset(&addr, 0, sizeof(addr));
        addr.sin_family = AF_INET;
        addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        addr.sin_port = htons((u_short)a1);
        if (connect(s, (struct sockaddr *)&addr, sizeof(addr)) == SOCKET_ERROR) {
            uint64_t err = l_wsa_errno();
            closesocket(s);
            return err;
        }
        int fd = _open_osfhandle((intptr_t)s, _O_BINARY);
        if (fd < 0) { closesocket(s); return (uint64_t)0 - 24; }
        return (uint64_t)fd;
    }
    return (uint64_t)0 - 38;
}
#else
#include <unistd.h>
#include <fcntl.h>
#include <stdio.h>
#include <signal.h>
#include <errno.h>
#include <sys/stat.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <sys/select.h>
#include <time.h>

/* Normalize the fractional second before converting to unsigned milliseconds. */
static uint64_t elapsed_millis(struct timespec start, struct timespec now) {
    time_t sec = now.tv_sec - start.tv_sec;
    long ns = now.tv_nsec - start.tv_nsec;
    if (ns < 0) {
        --sec;
        ns += 1000000000L;
    }
    return (uint64_t)sec * 1000ULL + (uint64_t)ns / 1000000ULL;
}

static void l_posix_sigint_handler(int sig) {
    (void)sig;
    l_sigint_seen = 1;
}

uint64_t l_host_op(uint64_t n, uint64_t a1, uint64_t a2, uint64_t a3) {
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
    if (n == 410) { /* check_alias(src, dst) -> 0 safe, 1 alias, 2 dst_is_dir, 3 err */
        const char *pa = (const char *)(uintptr_t)a1;
        const char *pb = (const char *)(uintptr_t)a2;
        struct stat sa, sb, lb;
        if (!pa || !pb || stat(pa, &sa) != 0) return 3;
        if (lstat(pb, &lb) != 0) {
            if (errno == ENOENT) return 0;
            return 3;
        }
        if (stat(pb, &sb) != 0) {
            /* dangling symlink or inaccessible destination: fail closed */
            return 1;
        }
        if (S_ISDIR(sb.st_mode)) return 2;
        if (sa.st_dev == sb.st_dev && sa.st_ino == sb.st_ino) return 1;
        return 0;
    }
    if (n == 411) { /* unique_id(buf, cap) -> len */
        char *out = (char *)(uintptr_t)a1;
        uint64_t cap = a2;
        if (!out || cap < 33) return 0;
        uint64_t seq = ++l_stage_seq;
        uint64_t pid = (uint64_t)getpid();
        uint64_t h1 = (pid << 32) ^ (uintptr_t)&seq;
        uint64_t h2 = seq * 11400714819323198485ULL;
        l_fmt_hex64(h1, out);
        l_fmt_hex64(h2, out + 16);
        out[32] = 0;
        return 32;
    }
    if (n == 412) { /* file_equal(path_a, path_b) -> 1 equal, 0 diff/err */
        const char *pa = (const char *)(uintptr_t)a1;
        const char *pb = (const char *)(uintptr_t)a2;
        struct stat sa, sb;
        if (!pa || !pb || stat(pa, &sa) != 0 || stat(pb, &sb) != 0) return 0;
        if (!S_ISREG(sa.st_mode) || !S_ISREG(sb.st_mode)) return 0;
        if (sa.st_size != sb.st_size) return 0;
        int fa = open(pa, O_RDONLY);
        int fb = open(pb, O_RDONLY);
        if (fa < 0 || fb < 0) {
            if (fa >= 0) close(fa);
            if (fb >= 0) close(fb);
            return 0;
        }
        uint8_t ba[4096], bb[4096];
        int eq = 1;
        for (;;) {
            ssize_t ra = read(fa, ba, sizeof(ba));
            ssize_t rb = read(fb, bb, sizeof(bb));
            if (ra < 0 || rb < 0 || ra != rb) { eq = 0; break; }
            if (ra == 0) break;
            if (memcmp(ba, bb, (size_t)ra) != 0) { eq = 0; break; }
        }
        close(fa); close(fb);
        return (uint64_t)eq;
    }
    if (n == 419) {
        struct timespec t;
        if (clock_gettime(CLOCK_MONOTONIC, &t) != 0) return 0;
        return (uint64_t)t.tv_sec * 1000000000ULL + (uint64_t)t.tv_nsec;
    }
    if (n == 421) { /* An unchanged Linux executable must still be runnable. */
        const char *path = (const char *)(uintptr_t)a1;
        struct stat st;
        return path && lstat(path, &st) == 0 && S_ISREG(st.st_mode)
            && access(path, X_OK) == 0;
    }
    if (n == 413) { /* atomic_replace_if_diff(tmp_path, dst_path) -> 0 replaced, 1 unchanged, 2 err */
        const char *pt = (const char *)(uintptr_t)a1;
        const char *pd = (const char *)(uintptr_t)a2;
        if ((!a3 || l_host_op(421, a2, 0, 0)) && l_host_op(412, a1, a2, 0) == 1) {
            unlink(pt);
            return 1;
        }
        /* Keep private source private. Refuse links and non-regular targets. */
        struct stat dst, tmp;
        int exists = lstat(pd, &dst) == 0;
        if ((!exists && errno != ENOENT) || (exists && !S_ISREG(dst.st_mode))) {
            unlink(pt);
            return 2;
        }
        if (exists) {
            int fd = open(pt, O_RDONLY | O_NOFOLLOW | O_NONBLOCK);
            int safe = fd >= 0 && fstat(fd, &tmp) == 0 && S_ISREG(tmp.st_mode)
                && tmp.st_nlink == 1 && tmp.st_uid == geteuid()
                && fchmod(fd, (dst.st_mode & 0777) | (a3 ? 0700 : 0)) == 0;
            if (fd >= 0 && close(fd) != 0) safe = 0;
            if (!safe) {
                unlink(pt);
                return 2;
            }
        }
        if (rename(pt, pd) != 0) {
            unlink(pt);
            return 2;
        }
        return 0;
    }
    if (n == 414) { /* read_stdin_byte() -> 0..255 byte, 256 EOF, 257 EINTR/SIGINT, 258 err */
        if (l_sigint_seen) { l_sigint_seen = 0; return 257; }
        uint8_t ch = 0;
        ssize_t k = read(0, &ch, 1);
        if (k == 1) return (uint64_t)ch;
        if (k == 0) return 256;
        if (errno == EINTR || l_sigint_seen) { l_sigint_seen = 0; return 257; }
        return 258;
    }
    if (n == 430) { /* read_file(path_buf, out_buf, cap) -> bytes_read */
        const char *path = (const char *)(uintptr_t)a1;
        char *out = (char *)(uintptr_t)a2;
        size_t cap = (size_t)a3;
        if (!path || !out || cap == 0) return 0;
        int fd = open(path, O_RDONLY | O_NOFOLLOW);
        if (fd < 0) return 0;
        ssize_t total = 0;
        while (total < (ssize_t)cap) {
            ssize_t k = read(fd, out + total, (size_t)(cap - total));
            if (k < 0) { if (errno == EINTR) continue; close(fd); return 0; }
            if (k == 0) break;
            total += k;
        }
        close(fd);
        return (uint64_t)total;
    }
    if (n == 431) { /* memfd_exec(elf_buf, elf_len, unused) -> child exit code, or 255 if unsupported/blocked */
#ifdef __linux__
        extern long syscall(long, ...);
        const uint8_t *buf = (const uint8_t *)(uintptr_t)a1;
        size_t len = (size_t)a2;
        if (!buf || len < 64) return 255;
        long mfd = syscall(319 /* SYS_memfd_create */, "laras_run", 1U /* MFD_CLOEXEC */);
        if (mfd < 0) return 255;
        size_t written = 0;
        while (written < len) {
            ssize_t k = write((int)mfd, buf + written, len - written);
            if (k < 0) { if (errno == EINTR) continue; close((int)mfd); return 255; }
            written += (size_t)k;
        }
        pid_t pid = fork();
        if (pid < 0) { close((int)mfd); return 255; }
        if (pid == 0) {
            char *const argv_mem[] = { "laras_run", NULL };
            extern char **environ;
            fexecve((int)mfd, argv_mem, environ);
            _exit(255);
        }
        close((int)mfd);
        int status = 0;
        while (waitpid(pid, &status, 0) < 0) {
            if (errno != EINTR) return 255;
        }
        if (WIFEXITED(status)) return (uint64_t)WEXITSTATUS(status);
        if (WIFSIGNALED(status)) return 128ULL + (uint64_t)WTERMSIG(status);
        return 255;
#else
        return 255;
#endif
    }
    if (n == 415) { /* run_capture(cmd_utf8, out_path_utf8, timeout_ms) -> exit_code (124 on timeout) */
        const char *cmd = (const char *)(uintptr_t)a1;
        const char *outp = (const char *)(uintptr_t)a2;
        if (!cmd || !outp) return 127;
        uint64_t timeout_ms = (a3 > 0) ? a3 : 5000ULL;
        pid_t pid = fork();
        if (pid < 0) return 127;
        if (pid == 0) {
            int fd = open(outp, O_WRONLY | O_CREAT | O_TRUNC, 0600);
            if (fd >= 0) {
                dup2(fd, 1);
                dup2(fd, 2);
                if (fd > 2) close(fd);
            }
            execl("/bin/sh", "/bin/sh", "-c", cmd, (char *)NULL);
            _exit(127);
        }
        struct timespec t0, now;
        clock_gettime(CLOCK_MONOTONIC, &t0);
        int st = 0;
        for (;;) {
            pid_t w = waitpid(pid, &st, WNOHANG);
            if (w == pid) break;
            if (w < 0) {
                if (errno == EINTR) continue;
                return 127;
            }
            clock_gettime(CLOCK_MONOTONIC, &now);
            uint64_t elapsed_ms = elapsed_millis(t0, now);
            if (elapsed_ms >= timeout_ms) {
                kill(pid, SIGKILL);
                waitpid(pid, &st, 0);
                return 124;
            }
            struct timespec sl = {0, 2000000L}; /* 2 ms */
            nanosleep(&sl, NULL);
        }
        if (WIFEXITED(st)) return (uint64_t)WEXITSTATUS(st);
        if (WIFSIGNALED(st)) return (uint64_t)(128 + WTERMSIG(st));
        return 127;
    }
    if (n == 416) { /* stdin_ready(timeout_ms) -> 1 if readable, 0 on timeout */
        fd_set rfds;
        FD_ZERO(&rfds);
        FD_SET(0, &rfds);
        struct timeval tv;
        tv.tv_sec = (long)(a1 / 1000ULL);
        tv.tv_usec = (long)((a1 % 1000ULL) * 1000ULL);
        int r = select(1, &rfds, NULL, NULL, &tv);
        return (r > 0) ? 1 : 0;
    }
    if (n == 417) { /* run_stdin_capture(cmd_utf8, in_buf, in_len) -> exit_code (124 on timeout); output in op 418 */
        const char *cmd = (const char *)(uintptr_t)a1;
        const char *in_buf = (const char *)(uintptr_t)a2;
        uint64_t in_len = a3;
        l_cap_len = 0;
        l_cap_buf[0] = 0;
        if (!cmd) return 127;
        int ip[2], op[2];
        if (pipe(ip) != 0) return 127;
        if (pipe(op) != 0) { close(ip[0]); close(ip[1]); return 127; }
        pid_t pid = fork();
        if (pid < 0) {
            close(ip[0]); close(ip[1]); close(op[0]); close(op[1]);
            return 127;
        }
        if (pid == 0) {
            dup2(ip[0], 0);
            dup2(op[1], 1);
            dup2(op[1], 2);
            close(ip[0]); close(ip[1]); close(op[0]); close(op[1]);
            execl("/bin/sh", "/bin/sh", "-c", cmd, (char *)NULL);
            _exit(127);
        }
        close(ip[0]);
        close(op[1]);
        uint64_t sent = 0;
        while (sent < in_len) {
            ssize_t w = write(ip[1], in_buf + sent, (size_t)(in_len - sent));
            if (w <= 0) {
                if (w < 0 && errno == EINTR) continue;
                break;
            }
            sent += (uint64_t)w;
        }
        close(ip[1]);
        int fl = fcntl(op[0], F_GETFL, 0);
        if (fl >= 0) fcntl(op[0], F_SETFL, fl | O_NONBLOCK);
        struct timespec t0, now;
        clock_gettime(CLOCK_MONOTONIC, &t0);
        int st = 0;
        int exited = 0;
        for (;;) {
            char tmp[512];
            ssize_t g = read(op[0], tmp, sizeof(tmp));
            if (g > 0) {
                uint64_t space = (sizeof(l_cap_buf) - 1) - l_cap_len;
                uint64_t cp = ((uint64_t)g < space) ? (uint64_t)g : space;
                if (cp > 0) {
                    memcpy(l_cap_buf + l_cap_len, tmp, (size_t)cp);
                    l_cap_len += cp;
                    l_cap_buf[l_cap_len] = 0;
                }
                continue;
            }
            if (!exited) {
                pid_t w = waitpid(pid, &st, WNOHANG);
                if (w == pid) exited = 1;
                else if (w < 0 && errno != EINTR) { close(op[0]); return 127; }
            } else {
                break;
            }
            clock_gettime(CLOCK_MONOTONIC, &now);
            uint64_t elapsed_ms = elapsed_millis(t0, now);
            if (elapsed_ms >= 5000ULL) {
                kill(pid, SIGKILL);
                waitpid(pid, &st, 0);
                close(op[0]);
                return 124;
            }
            struct timespec sl = {0, 2000000L};
            nanosleep(&sl, NULL);
        }
        close(op[0]);
        if (WIFEXITED(st)) return (uint64_t)WEXITSTATUS(st);
        if (WIFSIGNALED(st)) return (uint64_t)(128 + WTERMSIG(st));
        return 127;
    }
    if (n == 418) { /* read_capture(dst_buf, cap) -> bytes_copied */
        char *dst = (char *)(uintptr_t)a1;
        uint64_t cap = a2;
        if (!dst || cap == 0) return 0;
        uint64_t cp = (l_cap_len < cap - 1) ? l_cap_len : cap - 1;
        if (cp > 0) memcpy(dst, l_cap_buf, (size_t)cp);
        dst[cp] = 0;
        return cp;
    }
    if (n == 420) { /* e2_check_mem(src_ptr, src_len, mod_dir_ptr) -> rc (or -38 if unlinked) */
#ifdef LARAS_HAVE_E2_LIB
        const char *src = (const char *)(uintptr_t)a1;
        uint64_t slen = a2;
        const char *mdir = (const char *)(uintptr_t)a3;
        l_cap_len = 0;
        l_cap_buf[0] = 0;
        int rc = laras_e2_check_buf(src, (size_t)slen, mdir, l_cap_buf, sizeof(l_cap_buf));
        l_cap_len = (uint64_t)strlen(l_cap_buf);
        return (uint64_t)(rc < 0 ? 1 : rc);
#else
        return (uint64_t)0 - 38;
#endif
    }
    return (uint64_t)0 - 38;
}
#endif

