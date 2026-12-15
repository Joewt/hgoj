-- v3.23.0 In-contest clarifications with public/private visibility.

CREATE TABLE IF NOT EXISTS contest_clarifications (
    id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    contest_id   bigint NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
    problem_id   bigint REFERENCES problems(id) ON DELETE SET NULL,
    label        text,
    asker_id     bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    question_md  text   NOT NULL,
    answer_md    text,
    answered_by  bigint REFERENCES users(id) ON DELETE SET NULL,
    answered_at  timestamptz,
    is_private   boolean NOT NULL DEFAULT false,
    is_withdrawn boolean NOT NULL DEFAULT false,
    created_at   timestamptz NOT NULL DEFAULT now(),
    updated_at   timestamptz NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS contest_clarifications_contest_idx
    ON contest_clarifications (contest_id, id DESC);

CREATE INDEX IF NOT EXISTS contest_clarifications_problem_idx
    ON contest_clarifications (contest_id, problem_id);
