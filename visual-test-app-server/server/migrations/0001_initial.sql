CREATE TABLE projects (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE,
    created_at  TIMESTAMPTZ NOT NULL
);

CREATE TABLE branches (
    id          TEXT PRIMARY KEY,
    project_id  TEXT NOT NULL REFERENCES projects(id),
    name        TEXT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL,
    UNIQUE (project_id, name)
);

CREATE TABLE screenshot_sets (
    id           TEXT PRIMARY KEY,
    project_id   TEXT NOT NULL REFERENCES projects(id),
    branch_id    TEXT NOT NULL REFERENCES branches(id),
    name         TEXT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL,
    viewport_w   INTEGER NOT NULL CHECK (viewport_w >= 0),
    viewport_h   INTEGER NOT NULL CHECK (viewport_h >= 0),
    size_bytes   BIGINT NOT NULL DEFAULT 0,
    status       TEXT NOT NULL CHECK (status IN ('uploading', 'ready'))
);

CREATE TABLE stories (
    screenshot_set_id TEXT NOT NULL REFERENCES screenshot_sets(id) ON DELETE CASCADE,
    story_id          TEXT NOT NULL,
    title             TEXT NOT NULL,
    name              TEXT NOT NULL,
    tags_json         TEXT NOT NULL,
    story_err         BOOLEAN NOT NULL,
    skip              BOOLEAN NOT NULL,
    byte_size         BIGINT,
    PRIMARY KEY (screenshot_set_id, story_id)
);

CREATE TABLE comparisons (
    id               TEXT PRIMARY KEY,
    project_id       TEXT NOT NULL REFERENCES projects(id),
    name             TEXT NOT NULL,
    created_at       TIMESTAMPTZ NOT NULL,
    finished_at      TIMESTAMPTZ,
    ref_set_id       TEXT NOT NULL,
    ref_branch_name  TEXT NOT NULL,
    ref_set_name     TEXT NOT NULL,
    test_set_id      TEXT NOT NULL,
    test_branch_name TEXT NOT NULL,
    test_set_name    TEXT NOT NULL,
    viewport_w       INTEGER NOT NULL CHECK (viewport_w >= 0),
    viewport_h       INTEGER NOT NULL CHECK (viewport_h >= 0),
    threshold        DOUBLE PRECISION NOT NULL,
    status           TEXT NOT NULL CHECK (status IN ('queued', 'running', 'ready', 'failed')),
    error            TEXT
);

CREATE TABLE comparison_items (
    comparison_id TEXT NOT NULL REFERENCES comparisons(id) ON DELETE CASCADE,
    story_id      TEXT NOT NULL,
    title         TEXT NOT NULL,
    name          TEXT NOT NULL,
    tags_json     TEXT NOT NULL,
    kind          TEXT NOT NULL CHECK (kind IN ('same', 'added', 'removed', 'diff', 'skip')),
    PRIMARY KEY (comparison_id, story_id)
);

CREATE TABLE reviews (
    comparison_id TEXT NOT NULL,
    story_id      TEXT NOT NULL,
    rejected      BOOLEAN NOT NULL,
    comment       TEXT NOT NULL,
    updated_at    TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (comparison_id, story_id),
    FOREIGN KEY (comparison_id, story_id)
        REFERENCES comparison_items(comparison_id, story_id) ON DELETE CASCADE
);

CREATE INDEX idx_screenshot_sets_project_id ON screenshot_sets(project_id);
CREATE INDEX idx_screenshot_sets_branch_id ON screenshot_sets(branch_id);
CREATE INDEX idx_comparisons_project_id ON comparisons(project_id);
CREATE INDEX idx_comparisons_status_created_at ON comparisons(status, created_at);
