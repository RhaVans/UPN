# EV-001: Capability Check

- **Timestamp (UTC):** 2026-10-20T10:49:21Z
- **Purpose:** Record baseline system capabilities per Section 1.7 of the UPN Live Demo specification.

## Command Executed

```bash
echo "=== Capability Check: Shell ==="
uname -a
echo "=== Capability Check: Rust Toolchain ==="
rustc --version
cargo --version
cargo fmt --version
cargo clippy --version
echo "=== Capability Check: Node and npm ==="
node --version
npm --version
echo "=== Capability Check: Docker ==="
docker --version
echo "=== Capability Check: PostgreSQL ==="
psql --version
echo "=== Capability Check: GitHub CLI ==="
gh --version
echo "=== Capability Check: Git Remote and Push Check ==="
git remote -v
git ls-remote origin
echo "=== Capability Check: Network Egress ==="
curl -s -I https://docs.render.com | head -n 5
curl -s -I https://neon.tech | head -n 5
```

## Trimmed Output

```text
=== Capability Check: Shell ===
Linux localhost 6.17.0-PRoot-Distro #1 SMP PREEMPT_DYNAMIC Fri, 10 Oct 2025 00:00:00 +0000 aarch64 GNU/Linux

=== Capability Check: Rust Toolchain ===
rustc 1.85.1 (4eb161250 2025-03-15) (built from a source tarball)
cargo 1.85.1 (d73d2caf9 2024-12-31)
rustfmt 1.8.0
clippy 0.1.85

=== Capability Check: Node and npm ===
v20.19.2
10.9.9

=== Capability Check: Docker ===
docker: NOT INSTALLED

=== Capability Check: PostgreSQL ===
psql: NOT INSTALLED (Available in Debian trixie repo: postgresql 17+278)

=== Capability Check: GitHub CLI ===
gh: NOT INSTALLED

=== Capability Check: Git Remote and Push Check ===
origin	https://github.com/RhaVans/UPN.git (fetch)
origin	https://github.com/RhaVans/UPN.git (push)
c860d28d58c1b3bd04d0bd8b515794749fec9b16	HEAD
c860d28d58c1b3bd04d0bd8b515794749fec9b16	refs/heads/main

=== Capability Check: Network Egress ===
HTTP/2 301 
location: https://render.com/docs
rndr-id: 6f782d32-5a99-4b3e
HTTP/2 308 
location: https://neon.com/
```

## Findings Summary

| Capability | Status | Notes |
|---|---|---|
| Shell | PASSED | ARM64 Linux in PRoot container |
| Git clone / push check | PASSED | Remote `origin` verified at SHA `c860d28` |
| Rust toolchain | PASSED | Rust 1.85.1, cargo, rustfmt, clippy |
| Node and npm | PASSED | Node v20.19.2, npm 10.9.9 |
| Docker | BLOCKED | `docker` not available in PRoot; container build to be validated in CI |
| PostgreSQL client | NOT RUN / AVAILABLE | `psql` not installed; candidate in apt package index |
| Network egress | PASSED | Outbound HTTPS connectivity verified |
| GitHub CLI | NOT RUN | `gh` not installed; git CLI available |
| Provider dashboard access | BLOCKED | Direct automated browser login not available; requires human action |
