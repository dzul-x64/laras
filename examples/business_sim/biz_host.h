/* Minimal OS/DB host shim for the Laras Business Simulator HTTP server (ops 401..430).
 *
 * Pure POSIX socket + libsqlite3 glue only: contains ZERO HTTP routing, ZERO JSON logic,
 * ZERO idempotency, ZERO state-machine, and ZERO ledger business logic (all product logic
 * lives in examples/business_sim/server.laras).
 */
#ifndef LARAS_BIZ_HOST_H
#define LARAS_BIZ_HOST_H

#include <stdint.h>
#include <stddef.h>
#include <string.h>
#include <stdlib.h>
#include <stdio.h>
#include <unistd.h>
#include <fcntl.h>
#include <errno.h>
#include <signal.h>
#include <sys/socket.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <sqlite3.h>

static sqlite3 *g_biz_db = NULL;
static volatile sig_atomic_t g_biz_stop = 0;

static void l_biz_sigterm(int sig) {
    (void)sig;
    g_biz_stop = 1;
}

static uint64_t l_host_op(uint64_t n, uint64_t a1, uint64_t a2, uint64_t a3) {
    if (n == 401) { /* getpid() */
        return (uint64_t)getpid();
    }
    if (n == 402) { /* install_sigterm() */
        signal(SIGTERM, l_biz_sigterm);
        signal(SIGINT, l_biz_sigterm);
        return 0;
    }
    if (n == 403) { /* stop_requested() */
        return (uint64_t)g_biz_stop;
    }
    if (n == 410) { /* db_open(path_utf8) -> 0 ok, else err */
        const char *path = (const char *)(uintptr_t)a1;
        if (!path) return 1;
        if (g_biz_db) { sqlite3_close(g_biz_db); g_biz_db = NULL; }
        int rc = sqlite3_open(path, &g_biz_db);
        if (rc != SQLITE_OK) {
            if (g_biz_db) { sqlite3_close(g_biz_db); g_biz_db = NULL; }
            return (uint64_t)rc;
        }
        sqlite3_busy_timeout(g_biz_db, 5000);
        return 0;
    }
    if (n == 411) { /* db_close() */
        if (g_biz_db) { sqlite3_close(g_biz_db); g_biz_db = NULL; }
        return 0;
    }
    if (n == 412) { /* db_exec(sql_utf8) -> 0 ok, else sqlite rc */
        if (!g_biz_db) return 1;
        const char *sql = (const char *)(uintptr_t)a1;
        if (!sql) return 1;
        char *errmsg = NULL;
        int rc = sqlite3_exec(g_biz_db, sql, NULL, NULL, &errmsg);
        if (errmsg) sqlite3_free(errmsg);
        return (uint64_t)rc;
    }
    if (n == 413) { /* db_query_cell(sql_utf8, out_buf, cap) -> len (or 0 if no row/null) */
        if (!g_biz_db) return 0;
        const char *sql = (const char *)(uintptr_t)a1;
        char *out = (char *)(uintptr_t)a2;
        uint64_t cap = a3;
        if (!sql || !out || cap == 0) return 0;
        out[0] = 0;
        sqlite3_stmt *st = NULL;
        int rc = sqlite3_prepare_v2(g_biz_db, sql, -1, &st, NULL);
        if (rc != SQLITE_OK || !st) return 0;
        uint64_t nbytes = 0;
        if (sqlite3_step(st) == SQLITE_ROW) {
            int ncols = sqlite3_column_count(st);
            for (int c = 0; c < ncols; c++) {
                if (c > 0 && nbytes + 1 < cap) out[nbytes++] = '|';
                const unsigned char *txt = sqlite3_column_text(st, c);
                if (txt) {
                    size_t ln = strlen((const char *)txt);
                    if (nbytes + ln + 1 > cap) ln = cap - 1 - nbytes;
                    memcpy(out + nbytes, txt, ln);
                    nbytes += ln;
                }
            }
            out[nbytes] = 0;
        }
        sqlite3_finalize(st);
        return nbytes;
    }
    if (n == 420) { /* tcp_listen(port) -> fd or 0 on error */
        int port = (int)a1;
        int fd = socket(AF_INET, SOCK_STREAM, 0);
        if (fd < 0) return 0;
        int one = 1;
        setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &one, sizeof(one));
        struct sockaddr_in addr;
        memset(&addr, 0, sizeof(addr));
        addr.sin_family = AF_INET;
        addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        addr.sin_port = htons((uint16_t)port);
        if (bind(fd, (struct sockaddr *)&addr, sizeof(addr)) != 0) {
            close(fd);
            return 0;
        }
        if (listen(fd, 64) != 0) {
            close(fd);
            return 0;
        }
        return (uint64_t)fd;
    }
    if (n == 421) { /* tcp_accept(lfd) -> cfd or 0 on error/stop */
        int lfd = (int)a1;
        struct sockaddr_in cli;
        socklen_t clen = sizeof(cli);
        int cfd = accept(lfd, (struct sockaddr *)&cli, &clen);
        if (cfd < 0) return 0;
        return (uint64_t)cfd;
    }
    if (n == 422) { /* tcp_read(cfd, buf, cap) -> bytes or 0 */
        int cfd = (int)a1;
        char *buf = (char *)(uintptr_t)a2;
        size_t cap = (size_t)a3;
        ssize_t r = read(cfd, buf, cap);
        if (r <= 0) return 0;
        return (uint64_t)r;
    }
    if (n == 423) { /* tcp_write(cfd, buf, len) -> bytes written */
        int cfd = (int)a1;
        const char *buf = (const char *)(uintptr_t)a2;
        size_t total = (size_t)a3;
        size_t off = 0;
        while (off < total) {
            ssize_t w = write(cfd, buf + off, total - off);
            if (w <= 0) break;
            off += (size_t)w;
        }
        return (uint64_t)off;
    }
    if (n == 424) { /* tcp_close(fd) */
        int fd = (int)a1;
        if (fd > 2) close(fd);
        return 0;
    }
    return (uint64_t)0 - 38;
}

#endif /* LARAS_BIZ_HOST_H */
