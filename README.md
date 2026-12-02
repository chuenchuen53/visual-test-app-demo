# Visual Regression Review System

A visual regression testing system for ui screenshots, inspired by
Chromatic. A team captures screenshot sets of their ui library; the
system compares a test set against a reference set, classifies every story
as `same`, `diff`, `added`, `removed`, or `skip`, renders diff images, and
supports a review workflow for the differences.

Because it is a team tool rather than a personal one, the system is built
around a central server: results, reviews, and history live in shared storage
so that everyone on a project looks at the same comparisons and review
decisions — which is why this is a client–server system rather than a purely
local application.

## Repository layout

```text
visual-test-app-server/   Axum server: REST API, comparison engine, worker
visual-test-app/          gpui-kit desktop client for the review workflow
demo.mov                  screen recording of the working system
```

## Running the system

See the README in each project:

- [visual-test-app-server](visual-test-app-server/README.md) — setup,
  environment, Docker
- [visual-test-app](visual-test-app/README.md) — build and run

`demo.mov` shows the working workflow end to end.

## Documentation map

- `visual-test-app-server/docs/` — system architecture, behavior contract,
  technical constraints
- `visual-test-app/docs/` — client architecture, behavior, constraints
