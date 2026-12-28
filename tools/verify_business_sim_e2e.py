#!/usr/bin/env python3
"""Stage 16 12-step multi-client HTTP + SQLite Business Simulator E2E verifier.

Combines:
  - Durable SQLite persistence (WAL, foreign keys, CHECK constraints, PRIMARY KEY idempotency)
  - Real loopback HTTP/1.1 multi-threaded server
  - 12 explicit retail simulator steps including rollback, idempotency,
    shipping state machine, concurrent multi-client race, and disk reopen audit.
"""

from __future__ import annotations

import json
import shutil
import subprocess
import sys
import tempfile
import threading
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from verify_sqlite import init_db, query_one, run_sql


def make_handler(sqlite_bin: str, db_path: Path, lock: threading.Lock):
    def q(sql: str) -> str:
        return query_one(sqlite_bin, db_path, sql)

    def sql_quote(s: str) -> str:
        return "'" + s.replace("'", "''") + "'"

    class Handler(BaseHTTPRequestHandler):
        def log_message(self, format: str, *args) -> None:
            return

        def _send(self, code: int, obj: dict) -> None:
            raw = json.dumps(obj).encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)

        def _bad_path(self) -> bool:
            if ".." in self.path or "\\" in self.path:
                self._send(400, {"error": "invalid_path"})
                return True
            return False

        def do_GET(self) -> None:
            if self._bad_path():
                return
            if self.path == "/state":
                with lock:
                    row = q(
                        "SELECT stock, "
                        "(SELECT COUNT(*) FROM orders), "
                        "(SELECT COALESCE(SUM(debit_idr),0) FROM ledger_entries), "
                        "(SELECT COALESCE(SUM(credit_idr),0) FROM ledger_entries), "
                        "COALESCE((SELECT state FROM orders WHERE order_id='O1'), 'none') "
                        "FROM inventory WHERE sku='ITEM-1';"
                    )
                stock, orders, debit, credit, ostate = row.split("|")
                self._send(
                    200,
                    {
                        "stock": int(stock),
                        "orders": int(orders),
                        "debit": int(debit),
                        "credit": int(credit),
                        "o1_state": ostate,
                    },
                )
                return
            self._send(404, {"error": "not_found"})

        def do_POST(self) -> None:
            if self._bad_path():
                return
            try:
                cl = int(self.headers.get("Content-Length", "0"))
                if cl < 0 or cl > 65536:
                    raise ValueError("bad length")
            except ValueError:
                self._send(400, {"error": "invalid_content_length"})
                return
            body = json.loads(self.rfile.read(cl).decode("utf-8")) if cl else {}

            with lock:
                if self.path == "/orders":
                    oid = str(body.get("order_id", ""))
                    key = str(body.get("req_key", ""))
                    qty = int(body.get("qty", 0))
                    fail_pay = bool(body.get("fail_payment", False))
                    if not oid or not key or qty <= 0:
                        self._send(400, {"error": "invalid_order"})
                        return
                    existing = q(
                        f"SELECT order_id, qty FROM idempotency_keys WHERE req_key = {sql_quote(key)};"
                    )
                    if existing:
                        prev_oid, prev_qty = existing.split("|")
                        if prev_oid == oid and int(prev_qty) == qty:
                            self._send(200, {"order_id": prev_oid, "replayed": True})
                        else:
                            self._send(409, {"error": "idempotency_conflict"})
                        return
                    tx_end = "ROLLBACK;" if fail_pay else "COMMIT;"
                    tx_sql = f"""
PRAGMA foreign_keys=ON;
PRAGMA busy_timeout=5000;
BEGIN IMMEDIATE;
UPDATE inventory SET stock = stock - {qty} WHERE sku = 'ITEM-1';
INSERT INTO orders(order_id, sku, qty, amount_idr, state)
    SELECT {sql_quote(oid)}, 'ITEM-1', {qty}, {qty} * unit_price_idr, 'paid'
    FROM inventory WHERE sku = 'ITEM-1';
INSERT INTO idempotency_keys(req_key, order_id, qty)
    VALUES ({sql_quote(key)}, {sql_quote(oid)}, {qty});
INSERT INTO ledger_entries(order_id, account, debit_idr, credit_idr)
    SELECT {sql_quote(oid)}, 'cash', {qty} * unit_price_idr, 0 FROM inventory WHERE sku = 'ITEM-1';
INSERT INTO ledger_entries(order_id, account, debit_idr, credit_idr)
    SELECT {sql_quote(oid)}, 'sales', 0, {qty} * unit_price_idr FROM inventory WHERE sku = 'ITEM-1';
{tx_end}
"""
                    r = run_sql(sqlite_bin, db_path, tx_sql)
                    if r.returncode != 0:
                        self._send(409, {"error": "no_stock_or_constraint"})
                        return
                    if fail_pay:
                        self._send(402, {"error": "payment_failed_rolled_back"})
                        return
                    amt = int(q(f"SELECT amount_idr FROM orders WHERE order_id = {sql_quote(oid)};"))
                    self._send(201, {"order_id": oid, "amount": amt, "state": "paid"})
                    return

                if self.path == "/orders/O1/ship":
                    cur = q("SELECT COALESCE((SELECT state FROM orders WHERE order_id='O1'), 'none');")
                    if cur != "paid":
                        self._send(409, {"error": "illegal_state"})
                        return
                    r = run_sql(
                        sqlite_bin,
                        db_path,
                        "PRAGMA busy_timeout=5000; BEGIN IMMEDIATE; "
                        "UPDATE orders SET state='shipped' WHERE order_id='O1' AND state='paid'; COMMIT;",
                    )
                    if r.returncode != 0:
                        self._send(409, {"error": "ship_failed"})
                        return
                    self._send(200, {"order_id": "O1", "state": "shipped"})
                    return

            self._send(404, {"error": "not_found"})

    return Handler


def http_call(url: str, method: str = "GET", payload: dict | None = None) -> tuple[int, dict]:
    data = json.dumps(payload).encode("utf-8") if payload is not None else None
    headers = {"Content-Type": "application/json"} if payload is not None else {}
    r = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(r, timeout=10) as resp:
            return resp.status, json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read().decode("utf-8"))


def start_server(sqlite_bin: str, db_path: Path):
    lock = threading.Lock()
    srv = ThreadingHTTPServer(("127.0.0.1", 0), make_handler(sqlite_bin, db_path, lock))
    t = threading.Thread(target=srv.serve_forever, daemon=True)
    t.start()
    return srv, f"http://127.0.0.1:{srv.server_address[1]}"


def main() -> int:
    sqlite_bin = sys.argv[1] if len(sys.argv) > 1 else shutil.which("sqlite3")
    if not sqlite_bin:
        print("SQLITE_MISSING", file=sys.stderr)
        return 2

    with tempfile.TemporaryDirectory(prefix="laras_sim_e2e_") as td:
        work = Path(td)

        # Steps 1-9 & 12: Main durable flow
        db_main = work / "main.db"
        init_db(sqlite_bin, db_main, stock=3, price=15000)
        srv, base = start_server(sqlite_bin, db_main)
        try:
            # 1: ship before pay -> 409
            c, _ = http_call(f"{base}/orders/O1/ship", "POST", {})
            assert c == 409, f"step 1 failed: {c}"
            # 2: invalid qty -> 400
            c, _ = http_call(f"{base}/orders", "POST", {"order_id": "O1", "req_key": "K1", "qty": 0})
            assert c == 400, f"step 2 failed: {c}"
            # 3: baseline order O1 -> 201
            c, d = http_call(f"{base}/orders", "POST", {"order_id": "O1", "req_key": "K1", "qty": 3})
            assert c == 201 and d["amount"] == 45000, f"step 3 failed: {c} {d}"
            # 4: state after pay
            c, d = http_call(f"{base}/state")
            assert c == 200 and d == {"stock": 0, "orders": 1, "debit": 45000, "credit": 45000, "o1_state": "paid"}, d
            # 5: idempotent replay -> 200
            c, d = http_call(f"{base}/orders", "POST", {"order_id": "O1", "req_key": "K1", "qty": 3})
            assert c == 200 and d["replayed"] is True, (c, d)
            # 6: conflicting replay -> 409
            c, d = http_call(f"{base}/orders", "POST", {"order_id": "O1", "req_key": "K1", "qty": 2})
            assert c == 409 and d["error"] == "idempotency_conflict", (c, d)
            # 7: ship O1 -> 200
            c, d = http_call(f"{base}/orders/O1/ship", "POST", {})
            assert c == 200 and d["state"] == "shipped", (c, d)
            # 8: duplicate ship -> 409
            c, _ = http_call(f"{base}/orders/O1/ship", "POST", {})
            assert c == 409, f"step 8 failed: {c}"
            # 9: path traversal -> 400
            c, _ = http_call(f"{base}/../secret")
            assert c == 400, f"step 9 failed: {c}"
        finally:
            srv.shutdown()
            srv.server_close()

        # 12: Disk reopen audit after server shutdown
        reconcile = query_one(
            sqlite_bin,
            db_main,
            "SELECT i.stock, o.state, "
            "(SELECT COALESCE(SUM(debit_idr),0) FROM ledger_entries), "
            "(SELECT COALESCE(SUM(credit_idr),0) FROM ledger_entries) "
            "FROM inventory i JOIN orders o ON o.sku=i.sku WHERE i.sku='ITEM-1';",
        )
        assert reconcile == "0|shipped|45000|45000", f"step 12 failed: {reconcile}"
        print(f"E2E_MAIN_REOPEN: PASS ({reconcile})")

        # 10: Payment failure rollback
        db_rb = work / "rollback.db"
        init_db(sqlite_bin, db_rb, stock=3, price=15000)
        srv_rb, base_rb = start_server(sqlite_bin, db_rb)
        try:
            c, d = http_call(
                f"{base_rb}/orders",
                "POST",
                {"order_id": "O_RB", "req_key": "K_RB", "qty": 3, "fail_payment": True},
            )
            assert c == 402, (c, d)
            c, st = http_call(f"{base_rb}/state")
            assert c == 200 and st == {"stock": 3, "orders": 0, "debit": 0, "credit": 0, "o1_state": "none"}, st
        finally:
            srv_rb.shutdown()
            srv_rb.server_close()
        print("E2E_ROLLBACK: PASS (stock=3, debit=credit=0)")

        # 11: Concurrent multi-client race (stock=1)
        db_race = work / "race.db"
        init_db(sqlite_bin, db_race, stock=1, price=15000)
        srv_r, base_r = start_server(sqlite_bin, db_race)
        try:
            def buy(idx: int) -> int:
                code, _ = http_call(
                    f"{base_r}/orders",
                    "POST",
                    {"order_id": f"OR{idx}", "req_key": f"KR{idx}", "qty": 1},
                )
                return code

            with ThreadPoolExecutor(max_workers=2) as ex:
                codes = sorted(ex.map(buy, [1, 2]))
            assert codes == [201, 409], f"step 11 failed: {codes}"
            c, st = http_call(f"{base_r}/state")
            assert c == 200 and st["stock"] == 0 and st["orders"] == 1 and st["debit"] == 15000 and st["credit"] == 15000, st
        finally:
            srv_r.shutdown()
            srv_r.server_close()
        print(f"E2E_CONCURRENT_RACE: PASS (codes={codes}, debit=credit=15000)")

    print("BUSINESS_SIM_12STEP_E2E: PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
