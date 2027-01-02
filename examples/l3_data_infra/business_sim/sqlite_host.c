// Native ABI bridge for one complete transaction per invocation.
// Build with cc sqlite_host.c -lsqlite3 -o laras-sqlite-host.
#include <stdio.h>
#include <sqlite3.h>
static int row(void *unused, int n, char **values, char **columns) {
    (void)unused;
    (void)columns;
    for (int i = 0; i < n; ++i) {
        if (i) putchar('|');
        if (values[i]) fputs(values[i], stdout);
    }
    return ferror(stdout);
}
int main(void) {
    char path[1024], sql[16385];
    if (!fgets(path, sizeof path, stdin)) return 1;
    size_t n = 0;
    while (path[n] && path[n] != '\n') ++n;
    if (!n || path[n] != '\n') return 1;
    path[n] = 0;
    size_t len = fread(sql, 1, sizeof sql, stdin);
    if (!len || len >= sizeof sql || ferror(stdin)) return 1;
    sql[len] = 0;
    sqlite3 *db = NULL;
    int rc = sqlite3_open(path, &db);
    if (!rc) rc = sqlite3_busy_timeout(db, 5000);
    if (!rc) rc = sqlite3_exec(db, "PRAGMA foreign_keys=ON", NULL, NULL, NULL);
    if (!rc) rc = sqlite3_exec(db, sql, row, NULL, NULL);
    if (db) sqlite3_close(db);
    return rc || fflush(stdout);
}
