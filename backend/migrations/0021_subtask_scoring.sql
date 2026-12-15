-- v3.23.0 Subtask scoring: per-group points, explicit case assignment, and
-- partial-score persistence on submissions.

ALTER TYPE judge_result ADD VALUE IF NOT EXISTS 'partially_accepted';

CREATE TABLE IF NOT EXISTS problem_subtasks (
    problem_id  bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
    key         text   NOT NULL,
    ordinal     int    NOT NULL DEFAULT 0,
    points      int    NOT NULL CHECK (points > 0),
    depends_on  text[] NOT NULL DEFAULT '{}',
    PRIMARY KEY (problem_id, key)
);

CREATE TABLE IF NOT EXISTS problem_subtask_cases (
    problem_id   bigint NOT NULL,
    subtask_key  text   NOT NULL,
    case_name    text   NOT NULL,
    PRIMARY KEY (problem_id, case_name),
    FOREIGN KEY (problem_id, subtask_key)
        REFERENCES problem_subtasks (problem_id, key) ON DELETE CASCADE
);

ALTER TABLE submissions
    ADD COLUMN IF NOT EXISTS score           numeric(7, 2),
    ADD COLUMN IF NOT EXISTS score_max       int,
    ADD COLUMN IF NOT EXISTS subtask_scores  jsonb;
