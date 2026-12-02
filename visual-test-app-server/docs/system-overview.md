# System Overview

## Purpose

This project is a visual regression review system. It compares two sets of
Storybook screenshots, generates difference images where needed, and lets a
reviewer approve or reject changed stories.

## Scope boundaries

In the current version:

- Storybook screenshot capture is outside the system.
- Screenshot sets enter through the importer, from existing metadata and PNG
  files — public upload endpoints are deliberately not part of the API.
- Authentication, user accounts, permissions, and TLS termination are out of
  scope; the server is intended for loopback or a trusted network.

These boundaries are product decisions, not missing implementation details.

## System shape

```mermaid
flowchart LR
    client[frontend client]
    subgraph docker[Docker container]
        api[Axum HTTP API]
        worker[comparison worker]
        engine[pure comparison engine]
        api --> worker
        worker --> engine
    end
    db[(Supabase PostgreSQL)]
    s3[(Supabase Storage / S3)]

    client -->|HTTP| api
    api --> db
    worker --> db
    worker --> s3
    api --> s3
```

The API and the worker run in one server process. That keeps local development
and deployment simple; splitting them into separate services would be a scaling
decision, not a correctness requirement for this version. PostgreSQL and object
storage stay external as managed Supabase services — they are not part of the
container.

## Components

| Component | Responsibility |
| --- | --- |
| Frontend client | Browse the catalog, choose two screenshot sets, create and watch a comparison, inspect images, save review decisions. |
| Axum server | Validate requests, expose the HTTP API, own database and object-storage access, coordinate comparison jobs. |
| Comparison worker | Claim queued comparisons, download source images, invoke the engine, upload diff images, complete or fail jobs. |
| Comparison engine | Pure Rust image and story classification logic — no HTTP, async runtime, database, or storage dependency. |
| PostgreSQL | Projects, branches, screenshot-set metadata, stories, comparisons, comparison items, reviews. |
| S3-compatible object storage | Screenshot PNGs and generated diff PNGs. Supabase Storage is the current provider. |

## Rust workspace

```text
api/     shared request and response types; no I/O
engine/  pure classification and image comparison logic
server/  HTTP, configuration, database, object storage, importer, worker
```

Dependency direction is one-way only:

```text
server --> api
server --> engine
```

`api` and `engine` never depend on the server crate. `engine` is pure Rust: it
has no HTTP, async runtime, database, or storage dependency, which keeps the
comparison logic testable in isolation.

`api/src/lib.rs` is the client contract. It contains only self-contained
vocabulary types and their small inherent methods, so the client can copy the
file unchanged as its own server-API module. Contract tests live in
`api/tests/`, and the crate avoids dependencies a client could not reasonably
carry.

In the `server` crate, implementation lives in the library target; `main.rs` is
only the process entrypoint. Growth is handled with modules inside `server`,
not additional crates — the three-crate split is a deliberate structure, not a
starting point for further decomposition.

## Data ownership

PostgreSQL is the source of truth for what exists and what may be shown. Object
storage holds PNG bytes; an object existing in storage does not make it visible
unless the database state allows it.

Object keys are built from stable ids rather than display names, so renaming a
project, branch, or set never affects stored data.

Comparison rows copy the branch names, set names, viewport, threshold, and
project identity needed for display. Source screenshot sets can therefore be
deleted without deleting comparison history — the comparison summary marks
missing source sets instead of pretending they still exist.

## Main runtime flow

1. A screenshot-set archive or directory is imported.
2. The importer validates metadata and PNG files, uploads image bytes, and
   writes a ready screenshot-set record.
3. The client loads `/catalog` from the server.
4. The user selects a reference set, a test set, and enters a comparison name.
5. `POST /comparisons` validates the request and creates a queued comparison.
6. The worker claims one queued comparison at a time.
7. Story ids are classified before image bytes are compared.
8. Image pairs that require comparison are processed with bounded concurrency;
   CPU-bound decoding and diffing run on blocking threads.
9. Diff PNGs are uploaded under the comparison id.
10. The comparison becomes `ready` or `failed` in one database completion step.
11. The client polls the comparison and displays items only when it is ready.
12. Review decisions are saved separately for reviewable comparison items.

## Client/server split

The client owns interaction state and presentation. The server owns validation,
persistent state, image access, comparison execution, and review mutation.

The client never talks to Supabase directly — credentials exist only on the
server — and does not perform image diffing locally in the server-backed
workflow.
