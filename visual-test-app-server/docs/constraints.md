# Constraints

This document collects technical constraints that look unusual — or even look
like mistakes — but exist for deliberate reasons. They are easy to "clean up"
accidentally and expensive to rediscover. Do not change them without owner
approval.

## Database

**Queries use runtime-checked SQLx, not compile-time macros.** The
`sqlx::query!` macros require a live database at compile time, which makes
offline development and CI unnecessarily fragile. Do not introduce them.

**Primary keys are `TEXT`.** This supports UUID strings now and legacy
string-id migration compatibility later. Do not "fix" them into UUID types.

**`ref_set_id` and `test_set_id` on comparisons are intentionally not foreign
keys.** A comparison must survive deletion of its source screenshot sets; see
[behavior.md](behavior.md) for the full deletion semantics.

**Use the Supabase session pooler on port `5432`**, or a direct connection.
The transaction pooler on port `6543` breaks SQLx prepared statements and
migration advisory locks, which need session-level state. Supabase direct
database hosts may be IPv6-only, so the session pooler is normally the
practical choice for IPv4-only networks.

## Object storage

**The Supabase Storage compatibility settings in `server/src/config.rs` are
deliberate:** forced path-style S3 addressing, normalized endpoint trailing
slash, checksum calculation/validation only when required. Removing any of
them breaks real Supabase Storage in non-obvious ways. Do not change them
without testing against the real service.

## API

**Error responses share one consistent JSON shape, including framework-level
errors.** Axum does not do this by default: 404, 405, and body-limit failures
required explicit handling. Any new route, extractor, or middleware must not
bypass the shared shape.

**Format conventions:** Rust struct fields are `snake_case`, JSON fields are
`camelCase`, timestamps serialize as RFC3339 UTC strings.
