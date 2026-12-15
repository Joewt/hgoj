-- v3.23.0 Model solutions and asynchronous testdata regeneration jobs.

CREATE TABLE IF NOT EXISTS problem_model_solutions (
    problem_id    bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
    tag           text   NOT NULL,
    language_id   smallint NOT NULL REFERENCES languages(id),
    source        text   NOT NULL,
    source_sha256 text   NOT NULL,
    is_primary    boolean NOT NULL DEFAULT false,
    updated_by    bigint REFERENCES users(id) ON DELETE SET NULL,
    updated_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (problem_id, tag)
);

CREATE TABLE IF NOT EXISTS testdata_regen_jobs (
    id               bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    problem_id       bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
    input_name       text   NOT NULL,
    language_id      smallint NOT NULL REFERENCES languages(id),
    source           text   NOT NULL,
    source_sha256    text   NOT NULL,
    testdata_sha256  text,
    status           text   NOT NULL DEFAULT 'queued',
    result           judge_result,
    time_ms          int,
    memory_kb        int,
    output           text,
    error_message    text,
    dispatch_token   text,
    judge_worker     text,
    api_instance_id  text,
    judge_attempts   int NOT NULL DEFAULT 0,
    created_by       bigint REFERENCES users(id) ON DELETE SET NULL,
    created_at       timestamptz NOT NULL DEFAULT now(),
    started_at       timestamptz,
    finished_at      timestamptz
);

CREATE INDEX IF NOT EXISTS testdata_regen_jobs_queue_idx
    ON testdata_regen_jobs (status, id) WHERE status = 'queued';

ALTER TABLE submissions
    ADD COLUMN IF NOT EXISTS testdata_sha256 text;
