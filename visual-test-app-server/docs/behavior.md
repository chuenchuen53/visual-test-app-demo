# Behavior

## Scope

This document records the system's required behavior: the rules a future change
must preserve unless the product decision changes deliberately. It does not
describe every implementation detail.

## Screenshot sets

A screenshot set has one of two states:

| State | Meaning |
| --- | --- |
| `uploading` | Reserved for incomplete ingestion. |
| `ready` | Metadata is complete and its images may be served. |

Current ingestion uses the local importer rather than public upload endpoints:

```bash
cargo run -p visual-test-app-server --bin import-screenshots -- \
  [--dry-run] [--skip-existing] <zip-or-directory>...
```

`--dry-run` validates and reports without writing anything. `--skip-existing`
makes reruns idempotent for sets already imported. The importer reads input
images into memory and is not sized for large-scale ingestion: the current
limits are 50 MiB per PNG and 512 MiB total across one invocation.

The importer:

- discovers `metadata.json` files in directories or zip archives
- requires each normal story to have its sibling PNG
- permits a story marked as a story error to have no image
- validates ids, labels, story text, duplicate story ids, PNG signatures, and size limits
- preserves legacy set ids and creation timestamps
- creates missing projects and branches
- uploads image objects before writing the ready database record

A ready screenshot set is treated as immutable. Its stories and image bytes are
not edited in place. Deletion removes database metadata first, then removes the
matching object prefix best-effort.

Screenshot images are served only for stories in a ready set that have image
bytes recorded.

## Comparison creation

`POST /comparisons` accepts a comparison only when all of these hold:

- the trimmed comparison name is not empty and is within the server limit
- reference and test set ids are present after trimming
- the two screenshot sets are different
- both screenshot sets exist
- both screenshot sets are ready
- both screenshot sets belong to the same project

A valid request creates the comparison in `queued` state and returns `202`.
The client does not wait for completion inside the create request.

The comparison row stores display copies of branch names, set names, and the
test set's viewport. The two sets are not required to share the same viewport;
the stored copy is simply what the test set declared. This makes comparison
history stable even when source sets are later deleted.

The row also stores the comparison threshold, but that value is informational
only: the worker always uses the engine constant and the API never returns the
stored value. If a source set is deleted before or during worker execution,
the job cannot truthfully compare it and fails instead of inventing a result.
Once the comparison is ready, deleting a source set does not remove the stored
result; the summary reports that the source set is missing.

## Comparison lifecycle

| State | Meaning |
| --- | --- |
| `queued` | The comparison has been validated and is waiting for the worker. |
| `running` | The worker has claimed it. |
| `ready` | Classification is complete and diff images for `diff` items may be served. |
| `failed` | The comparison could not complete; the error is stored on the comparison. |

Comparison items are exposed only for a ready comparison. Diff images are also
visible only after the comparison becomes ready, in the same transition that
sets the comparison to `ready`.

Once a comparison is ready, its items and images do not change. Reviews are the
only later mutation.

When the server starts, comparisons left in `running` are returned to the queue.
This treats a process restart as an interrupted job rather than a completed one.

## Story classification

Classification uses story ids from both sets and then image bytes only where a
pair requires comparison.

| Condition | Result |
| --- | --- |
| Story exists only in the test set | `added` |
| Story exists only in the reference set | `removed` |
| Common story is skipped in the test set | `skip` |
| Common story lacks recorded image bytes on at least one side | `same` |
| Common images are identical within the comparison tolerance | `same` |
| Common images differ beyond the comparison tolerance | `diff` and a diff PNG is produced |

The comparison tolerance is `5.0`, passed to the diff library as `0.05`.
Mismatched image dimensions are padded before comparison.

A missing or undecodable image is not treated as a visual difference. The pair
becomes `same` and no diff PNG is written for it. This is a deliberate product
decision: an image that cannot be compared is not evidence of a visual change,
and treating the pair as `same` keeps the classification rules simple instead
of adding a special error state for broken captures.

Classification does not consider the story-error flag at all. It looks only at
`skip`, whether image bytes were recorded, and whether those bytes decode. A
story-error story that still has a PNG is compared normally; the flag only
allows the importer to accept a story that has no image.

Infrastructure failures are different from unusable image content. Database
errors, object-storage transport errors, or an object that should exist but is
missing fail the comparison job.

## Worker rules

The worker processes one comparison at a time within the server process. Image
pairs inside that comparison may use bounded concurrency for storage I/O.
PNG decoding and diff generation run on blocking threads rather than mixing
CPU-heavy work directly into async tasks.

If a comparison fails, partial comparison objects are removed best-effort. If
the comparison row is deleted while work is still running, completion treats the
missing row as cancellation and cleans the comparison prefix best-effort.

## Reviews

Only these comparison item kinds are reviewable:

- `diff`
- `added`
- `removed`

`same` and `skip` items cannot be reviewed.

A review exists only for a ready comparison. Saving a review replaces the
`rejected` flag and comment together and refreshes `updatedAt`. Clearing a
review deletes the review row.

The product meaning is:

| Stored state | Product meaning |
| --- | --- |
| no review row | pending |
| `rejected = false` | approved |
| `rejected = true` | rejected |

The client therefore presents three states to the user even though the server
stores only a boolean plus the absence/presence of a row.

Review comments may be empty but are limited in length.

## Deletion rules

Deleting data has two phases:

1. commit the metadata deletion in PostgreSQL
2. delete related object-storage prefixes best-effort

This order keeps the database authoritative. A failed object cleanup is logged
but does not make the metadata deletion appear to fail.

Deleting a screenshot set or branch does not delete comparisons that used those
sets. Their summaries continue to exist and report the source sets as missing.

Deleting a project removes its comparisons, screenshot sets, and branches in
one database transaction, then cleans both screenshot and comparison object
prefixes best-effort.
