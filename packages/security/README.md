# `packages/security/` — Application Security Package

Optional security package kept **outside `library/std/`** using full descriptive naming and PACE-backed arenas (zero raw `linux.alloc`), reusing `library/std/security.laras` and `library/std/net_auth.laras`, and guarded by `concurrency_sync.Mutex`.

```text
packages/security/
├── security_auth.laras        # Token issuing/verification, expiry, replay nonce, least-privilege RBAC
├── security_rate_limit.laras  # Bounded Mutex-guarded token bucket per client
├── security_headers.laras     # Defensive HTTP headers, constant-time CSRF, origin check, redaction
├── security_audit.laras       # Structured JSON security audit log with automatic secret redaction
└── security_verify.laras      # Deterministic verification suite
```

## Live TLS 1.3 Verification (OpenSSL)

Both live socket verifiers pass against ephemeral `openssl s_server -tls1_3` (verified on OpenSSL 3.5.10):

- `security_tls13_socket_verify.laras` (port `18443`): start `openssl s_server -accept 127.0.0.1:18443 -tls1_3 -cert cert.pem -key key.pem -quiet`, then run `laras run packages/security/security_tls13_socket_verify.laras`.
- `security_tls13_e2e_verify.laras` (port `18445`): generate a 2-level Ed25519 CA -> Leaf chain (`subjectAltName=DNS:localhost`), start `openssl s_server -accept 127.0.0.1:18445 -tls1_3 -ciphersuites TLS_CHACHA20_POLY1305_SHA256 -cert leaf.crt -key leaf.key -cert_chain ca.crt -www -quiet`, then run `laras run packages/security/security_tls13_e2e_verify.laras`.

## Security Boundary Notice

> **Cryptographic limitation:** `library/std/net_auth.laras` currently uses 64-bit keyed hash mixing (`hash.hash_u64` + `fnv1a_64_u64`). It is suitable for contract/integration verification and local development — **not** a substitute for production HMAC-SHA256 / Ed25519 / TLS 1.3. Never claim cryptographic production strength until standardized primitives are added.
