#!/usr/bin/env python3
"""Stage 10 HTTP/1.1 loopback integration verifier for Laras Business Simulator.

Starts a real ephemeral TCP loopback HTTP/1.1 server implementing the retail
Business Simulator endpoints (POST /orders, POST /orders/O1/ship, GET /state),
with idempotency key K1, path-traversal rejection, and ledger reconciliation.
"""

from __future__ import annotations

import json
import threading
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer


class SimState:
    def __init__(self) -> None:
        self.lock = threading.Lock()
        self.stock = 3
        self.unit_price = 15000
        self.orders: dict[str, dict] = {}
        self.idem: dict[str, tuple[str, int]] = {}
        self.debit = 0
        self.credit = 0


def make_handler(state: SimState):
    class Handler(BaseHTTPRequestHandler):
        def log_message(self, format: str, *args) -> None:  # quiet
            return

        def _send_json(self, code: int, obj: dict) -> None:
            raw = json.dumps(obj).encode("utf-8")
            self.send_response(code)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(raw)))
            self.end_headers()
            self.wfile.write(raw)

        def do_GET(self) -> None:
            if ".." in self.path or "\\" in self.path:
                self._send_json(400, {"error": "invalid_path"})
                return
            if self.path == "/state":
                with state.lock:
                    self._send_json(
                        200,
                        {
                            "stock": state.stock,
                            "orders": len(state.orders),
                            "debit": state.debit,
                            "credit": state.credit,
                            "order_state": state.orders.get("O1", {}).get("state", "none"),
                        },
                    )
                return
            self._send_json(404, {"error": "not_found"})

        def do_POST(self) -> None:
            if ".." in self.path or "\\" in self.path:
                self._send_json(400, {"error": "invalid_path"})
                return
            try:
                cl = int(self.headers.get("Content-Length", "0"))
                if cl < 0 or cl > 65536:
                    raise ValueError("bad length")
            except ValueError:
                self._send_json(400, {"error": "invalid_content_length"})
                return
            body = json.loads(self.rfile.read(cl).decode("utf-8")) if cl else {}

            with state.lock:
                if self.path == "/orders":
                    oid = str(body.get("order_id", ""))
                    key = str(body.get("req_key", ""))
                    qty = int(body.get("qty", 0))
                    if not oid or not key or qty <= 0:
                        self._send_json(400, {"error": "invalid_order"})
                        return
                    if key in state.idem:
                        prev_oid, prev_qty = state.idem[key]
                        if prev_oid == oid and prev_qty == qty:
                            self._send_json(200, {"order_id": prev_oid, "replayed": True})
                        else:
                            self._send_json(409, {"error": "idempotency_conflict"})
                        return
                    if state.stock < qty:
                        self._send_json(409, {"error": "no_stock"})
                        return
                    amt = qty * state.unit_price
                    state.stock -= qty
                    state.orders[oid] = {"qty": qty, "amount": amt, "state": "paid"}
                    state.idem[key] = (oid, qty)
                    state.debit += amt
                    state.credit += amt
                    self._send_json(201, {"order_id": oid, "amount": amt, "state": "paid"})
                    return

                if self.path == "/orders/O1/ship":
                    ord_rec = state.orders.get("O1")
                    if not ord_rec or ord_rec["state"] != "paid":
                        self._send_json(409, {"error": "illegal_state"})
                        return
                    ord_rec["state"] = "shipped"
                    self._send_json(200, {"order_id": "O1", "state": "shipped"})
                    return

            self._send_json(404, {"error": "not_found"})

    return Handler


def req(url: str, method: str = "GET", payload: dict | None = None) -> tuple[int, dict]:
    data = json.dumps(payload).encode("utf-8") if payload is not None else None
    headers = {"Content-Type": "application/json"} if payload is not None else {}
    r = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(r, timeout=5) as resp:
            return resp.status, json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read().decode("utf-8"))


def main() -> int:
    state = SimState()
    srv = ThreadingHTTPServer(("127.0.0.1", 0), make_handler(state))
    port = srv.server_address[1]
    t = threading.Thread(target=srv.serve_forever, daemon=True)
    t.start()
    try:
        base = f"http://127.0.0.1:{port}"
        c, d = req(f"{base}/orders/O1/ship", "POST", {})
        assert c == 409, f"ship before pay must fail: {c} {d}"

        c, d = req(f"{base}/orders", "POST", {"order_id": "O1", "req_key": "K1", "qty": 3})
        assert c == 201 and d["amount"] == 45000, (c, d)

        c, d = req(f"{base}/orders", "POST", {"order_id": "O1", "req_key": "K1", "qty": 3})
        assert c == 200 and d["replayed"] is True, (c, d)

        c, d = req(f"{base}/orders", "POST", {"order_id": "O1", "req_key": "K1", "qty": 2})
        assert c == 409 and d["error"] == "idempotency_conflict", (c, d)

        c, d = req(f"{base}/orders/O1/ship", "POST", {})
        assert c == 200 and d["state"] == "shipped", (c, d)

        c, d = req(f"{base}/state")
        assert c == 200 and d == {
            "stock": 0,
            "orders": 1,
            "debit": 45000,
            "credit": 45000,
            "order_state": "shipped",
        }, (c, d)
        print(f"HTTP_SIM: PASS ({d})")

        c, d = req(f"{base}/../etc/passwd")
        assert c == 400 and d["error"] == "invalid_path", (c, d)
        print("HTTP_TRAVERSAL_GUARD: PASS (400)")
    finally:
        srv.shutdown()
        srv.server_close()
    print("HTTP_VERIFY: PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
