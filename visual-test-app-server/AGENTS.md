# Visual Test App Server

A production-shaped Axum server for the visual-test-app system. It stores
projects, branches, screenshot sets, screenshot PNGs, comparisons, diff PNGs,
and reviews. The frontend client talks only to this server; the client never
talks to Supabase directly.

## Scope

This file states the rules for changing this repository. Do not change API
shapes, domain behavior, or invariants without asking the owner first.

The frontend client lives in a separate repository. Do not modify it as part
of server work; client changes are a separate task and must be explicitly
requested.

Do not build these without being asked: accounts, permissions, presigned URLs,
websockets, screenshot capture, additional data migration/import tools,
threshold controls, renaming APIs, or extra client features.

Never commit or print credential values — not in code, logs, tests, chat, or
error messages.

## Documentation

Detailed system knowledge lives in `docs/`:

- `docs/system-overview.md` — components, data ownership, runtime flow
- `docs/behavior.md` — the behavior contract: screenshot-set ingestion,
  comparison lifecycle, classification rules, worker behavior, reviews,
  deletion semantics
- `docs/constraints.md` — non-obvious technical constraints: database,
  object-storage, API, and deployment decisions that must not be "cleaned up"

Read `docs/behavior.md` before changing anything about comparison
classification, the worker, reviews, or deletion. Read `docs/constraints.md`
before changing database access, migrations, object storage, error handling,
or configuration. Their rules are contractual: do not change what they
describe without owner approval.

When a change alters behavior, lifecycle rules, or architecture, update the
matching doc in the same change. If this file and a doc ever disagree, treat
it as a bug: fix the documentation instead of silently picking one.

## Crate boundaries

The workspace layout, dependency direction, and crate boundary rules are
architectural contract, documented in `docs/system-overview.md`. Do not
violate the dependency rules, add crates, or collapse the split without asking
the owner.

## Screenshot-set import

Client upload is intentionally absent in this development phase. The public
create/upload/finalize screenshot-set HTTP endpoints were removed at the
owner's request and must not be re-added casually. New screenshot sets enter
the system only through the importer; its command, flags, limits, and
validation rules are documented in `docs/behavior.md`. The importer is a
temporary owner-approved simplification, not the final client-upload design.

## Required checks

After every code change, these must pass with zero warnings before reporting
the change as done:

```bash
cargo fmt
cargo clippy --all-targets -- -D warnings
```

Do not silence warnings with `#[allow]` unless the owner explicitly approves.
Fix the cause instead.

Before reporting a behavior change as complete, also run:

```bash
cargo test
```

Some integration tests use the real configured Supabase project when `.env` is
present. They must continue to skip cleanly when `DATABASE_URL` or the S3
variables are absent. Never make credentials required for the offline test
suite to compile and pass.

Use a disposable/test Supabase project and bucket for integration testing, not
a production database or bucket. Tests create uniquely named rows and objects
and normally clean them up; if an interrupted test leaves uniquely named test
artifacts behind, clean up only those artifacts.

## Writing style

Follow `docs/writing-style.md` for every change: thinking before coding,
simplicity first, surgical changes, duplication, error handling, and comments.

