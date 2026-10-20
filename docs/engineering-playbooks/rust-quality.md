# Engineering Playbook: Rust Quality & Hardening

> Grounded in `rust-hardening` and `rust-review` skill guidelines.

---

## 1. Zero-Warning & Zero-Clippy Policy

All code in non-test targets must compile with zero warnings and pass strict clippy checks:

```toml
[lints.rust]
warnings = "deny"
unsafe_code = "deny"

[lints.clippy]
all = { level = "deny", priority = -1 }
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
arithmetic_side_effects = "deny"
```

## 2. Arithmetic Safety

- **No Silent Overflows:** Never use raw operators `+`, `-`, `*` on dynamic integers without checked bounds.
- **Checked Arithmetic:** Use `.checked_add()`, `.checked_sub()`, `.checked_mul()`, or `.saturating_add()`.
- **Date/Time Arithmetic:** Use `.checked_add_signed()` on `DateTime<Utc>`.

## 3. Panic & Error Propagation

- Functions must return `Result<T, TypedError>`.
- Panicking helpers (`unwrap()`, `expect()`, `panic!()`) are forbidden in production code.
- Test files (`tests/`) may use `unwrap()` and `expect()` for assertions via `#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]`.
