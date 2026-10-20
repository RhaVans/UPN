# Engineering Playbook: Security Review & Hardening

> Grounded in `secure-software-engineering` and `security-review` skill guidelines.

---

## 1. Trust Boundaries

- **Boundary 1 (API Ingress):** Untrusted HTTP clients. Mitigated by localhost loopback binding, JSON schema validation, input limits, and strict status mapping.
- **Boundary 2 (Provider Ingress):** Webhooks from payment gateways. Mitigated by constant-time HMAC-SHA256, replay window checks, event ID deduplication, and dead-letter queue routing for malformed payloads.
- **Boundary 3 (Persistence):** SQLite database. Mitigated by parameterized queries, WAL mode, foreign key enforcement, and database immutability triggers.

## 2. Hard Prohibitions

- Never log secrets, private keys, or credentials.
- Never use IEEE 754 floating-point numbers for money.
- Never guess provider outcomes after a timeout.
- Never deploy to production or process real customer funds under sandbox mode.
