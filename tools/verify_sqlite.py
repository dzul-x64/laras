#!/usr/bin/env python3
"""Stage 11 SQLite transactional persistence verifier for Laras Business Simulator.

Uses the real `sqlite3` CLI (works on native Windows and Linux/WSL Debian) to
verify durable ACID transactions, rollback, idempotency, shipping state
transitions, double-entry ledger reconciliation, and concurrent writer safety.
"""

from __future__ import annotations

import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path


SCHEMA_SQL = """
PRAGMA journal_mode=WAL;
PRAGMA foreign_keys=ON;
PRAGMA busy_timeout=5000;

CREATE TABLE inventory (
    sku TEXT PRIMARY KEY,
    stock INTEGER NOT NULL CHECK (stock >= 0),
    unit_price_idr INTEGER NOT NULL CHECK (unit_price_idr > 0)
);

CREATE TABLE orders (
    order_id TEXT PRIMARY KEY,
    sku TEXT NOT NULL REFERENCES inventory(sku),
    qty INTEGER NOT NULL CHECK (qty > 0),
    amount_idr INTEGER NOT NULL CHECK (amount_idr > 0),
    state TEXT NOT NULL CHECK (state IN ('paid', 'shipped'))
);

CREATE TABLE idempotency_keys (
    req_key TEXT PRIMARY KEY,
    order_id TEXT NOT NULL REFERENCES orders(order_id),
    qty INTEGER NOT NULL CHECK (qty > 0)
);

CREATE TABLE ledger_entries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    order_id TEXT NOT NULL REFERENCES orders(order_id),
    account TEXT NOT NULL,
    debit_idr INTEGER NOT NULL CHECK (debit_idr >= 0),
    credit_idr INTEGER NOT NULL CHECK (credit_idr >= 0)
);
"""


def run_sql(sqlite_bin: str, db: Path, sql: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sqlite_bin, "-bail", "-batch", str(db)],
        input=sql,
        text=True,
        capture_output=True,
    )


def query_one(sqlite_bin: str, db: Path, sql: str) -> str:
    r = subprocess.run(
        [sqlite_bin, "-bail", "-batch", "-cmd", ".timeout 5000", str(db)],
        input=sql + "\n",
        text=True,
        capture_output=True,
    )
    if r.returncode != 0:
        raise RuntimeError(f"query failed: {r.stderr.strip()} | sql={sql}")
    return r.stdout.strip()


def init_db(sqlite_bin: str, db: Path, stock: int, price: int = 15000) -> None:
    sql = SCHEMA_SQL + f"\nINSERT INTO inventory(sku, stock, unit_price_idr) VALUES ('ITEM-1', {stock}, {price});\n"
    r = run_sql(sqlite_bin, db, sql)
    if r.returncode != 0:
        raise RuntimeError(f"init_db failed: {r.stderr.strip()}")


def place_and_pay_sql(order_id: str, req_key: str, qty: int, fail_payment: bool = False) -> str:
    post_tx = "ROLLBACK;" if fail_payment else "COMMIT;"
    return f"""
PRAGMA foreign_keys=ON;
PRAGMA busy_timeout=5000;
BEGIN IMMEDIATE;
UPDATE inventory SET stock = stock - {qty} WHERE sku = 'ITEM-1';
INSERT INTO orders(order_id, sku, qty, amount_idr, state)
    SELECT '{order_id}', 'ITEM-1', {qty}, {qty} * unit_price_idr, 'paid'
    FROM inventory WHERE sku = 'ITEM-1';
INSERT INTO idempotency_keys(req_key, order_id, qty) VALUES ('{req_key}', '{order_id}', {qty});
INSERT INTO ledger_entries(order_id, account, debit_idr, credit_idr)
    SELECT '{order_id}', 'cash', {qty} * unit_price_idr, 0 FROM inventory WHERE sku = 'ITEM-1';
INSERT INTO ledger_entries(order_id, account, debit_idr, credit_idr)
    SELECT '{order_id}', 'sales', 0, {qty} * unit_price_idr FROM inventory WHERE sku = 'ITEM-1';
{post_tx}
"""


def main() -> int:
    sqlite_bin = sys.argv[1] if len(sys.argv) > 1 else shutil.which("sqlite3")
    if not sqlite_bin:
        print("SQLITE_MISSING", file=sys.stderr)
        return 2

    ver = subprocess.run([sqlite_bin, "--version"], capture_output=True, text=True, check=True).stdout.strip()
    print(f"SQLITE_BIN={sqlite_bin} VERSION={ver.split()[0]}")

    with tempfile.TemporaryDirectory(prefix="laras_sqlite_") as td:
        work = Path(td)

        # 1. Baseline O1 + shipping + idempotency + disk reopen reconciliation
        db1 = work / "sim_main.db"
        init_db(sqlite_bin, db1, stock=3, price=15000)

        r = run_sql(sqlite_bin, db1, place_and_pay_sql("O1", "K1", 3, fail_payment=False))
        assert r.returncode == 0, f"O1 commit failed: {r.stderr}"

        # Duplicate idempotency key rejected by PRIMARY KEY constraint
        r_dup = run_sql(sqlite_bin, db1, place_and_pay_sql("O2", "K1", 2, fail_payment=False))
        assert r_dup.returncode != 0, "Conflicting K1 replay must be rejected"

        # Ship O1 without double-decrementing stock
        r_ship = run_sql(
            sqlite_bin,
            db1,
            "PRAGMA busy_timeout=5000; BEGIN IMMEDIATE; "
            "UPDATE orders SET state = 'shipped' WHERE order_id = 'O1' AND state = 'paid'; COMMIT;",
        )
        assert r_ship.returncode == 0, f"ship failed: {r_ship.stderr}"

        # Reopen from disk and reconcile
        row = query_one(
            sqlite_bin,
            db1,
            "SELECT i.stock, o.state, o.amount_idr, "
            "(SELECT COALESCE(SUM(debit_idr),0) FROM ledger_entries), "
            "(SELECT COALESCE(SUM(credit_idr),0) FROM ledger_entries), "
            "(SELECT COUNT(*) FROM orders) "
            "FROM inventory i JOIN orders o ON o.sku = i.sku WHERE i.sku = 'ITEM-1';",
        )
        assert row == "0|shipped|45000|45000|45000|1", f"unexpected main state: {row}"
        print(f"MAIN_RECONCILE: PASS ({row})")

        # 2. Payment failure rollback
        db2 = work / "sim_rollback.db"
        init_db(sqlite_bin, db2, stock=3, price=15000)
        r_rb = run_sql(sqlite_bin, db2, place_and_pay_sql("O1", "K_RB", 3, fail_payment=True))
        assert r_rb.returncode == 0, f"rollback tx failed: {r_rb.stderr}"
        rb_row = query_one(
            sqlite_bin,
            db2,
            "SELECT stock, (SELECT COUNT(*) FROM orders), "
            "(SELECT COALESCE(SUM(debit_idr),0) FROM ledger_entries), "
            "(SELECT COALESCE(SUM(credit_idr),0) FROM ledger_entries) "
            "FROM inventory WHERE sku = 'ITEM-1';",
        )
        assert rb_row == "3|0|0|0", f"unexpected rollback state: {rb_row}"
        print(f"ROLLBACK_CHECK: PASS ({rb_row})")

        # 3. Real concurrent writer contention (stock=1, two OS processes)
        db3 = work / "sim_race.db"
        init_db(sqlite_bin, db3, stock=1, price=15000)

        def worker(idx: int) -> int:
            return run_sql(sqlite_bin, db3, place_and_pay_sql(f"OR{idx}", f"KR{idx}", 1, fail_payment=False)).returncode

        with ThreadPoolExecutor(max_workers=2) as ex:
            rcs = list(ex.map(worker, [1, 2]))
        assert sorted(rcs)[0] == 0 and sorted(rcs)[1] != 0, f"expected 1 commit + 1 reject, got {rcs}"
        race_row = query_one(
            sqlite_bin,
            db3,
            "SELECT stock, (SELECT COUNT(*) FROM orders), "
            "(SELECT COALESCE(SUM(debit_idr),0) FROM ledger_entries), "
            "(SELECT COALESCE(SUM(credit_idr),0) FROM ledger_entries) "
            "FROM inventory WHERE sku = 'ITEM-1';",
        )
        assert race_row == "0|1|15000|15000", f"unexpected race state: {race_row}"
        print(f"CONCURRENT_RACE: PASS (rcs={rcs}, state={race_row})")

    print("SQLITE_VERIFY: PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
