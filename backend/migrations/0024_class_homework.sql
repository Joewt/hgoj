-- v3.23.0 Teaching classes, rosters and homework assignments.

CREATE TABLE IF NOT EXISTS class_groups (
    id            bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    slug          citext NOT NULL UNIQUE,
    name          text NOT NULL,
    description   text NOT NULL DEFAULT '',
    owner_id      bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    invite_code   text NOT NULL UNIQUE,
    is_archived   boolean NOT NULL DEFAULT false,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS class_members (
    class_id   bigint NOT NULL REFERENCES class_groups(id) ON DELETE CASCADE,
    user_id    bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    student_no text,
    real_name  text,
    joined_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (class_id, user_id)
);

CREATE UNIQUE INDEX IF NOT EXISTS class_members_student_no_idx
    ON class_members (class_id, student_no) WHERE student_no IS NOT NULL;

CREATE TABLE IF NOT EXISTS class_co_teachers (
    class_id bigint NOT NULL REFERENCES class_groups(id) ON DELETE CASCADE,
    user_id  bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    added_by bigint REFERENCES users(id) ON DELETE SET NULL,
    added_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (class_id, user_id)
);

CREATE TABLE IF NOT EXISTS class_invite_links (
    id         bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    class_id   bigint NOT NULL REFERENCES class_groups(id) ON DELETE CASCADE,
    token      text NOT NULL UNIQUE,
    expires_at timestamptz,
    max_uses   int,
    used_count int NOT NULL DEFAULT 0,
    created_by bigint REFERENCES users(id) ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS class_homeworks (
    id             bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    class_id       bigint NOT NULL REFERENCES class_groups(id) ON DELETE CASCADE,
    title          text NOT NULL,
    description_md text NOT NULL DEFAULT '',
    start_at       timestamptz NOT NULL,
    due_at         timestamptz NOT NULL,
    allow_late     boolean NOT NULL DEFAULT true,
    created_by     bigint REFERENCES users(id) ON DELETE SET NULL,
    created_at     timestamptz NOT NULL DEFAULT now(),
    updated_at     timestamptz NOT NULL DEFAULT now(),
    CHECK (due_at > start_at)
);

CREATE TABLE IF NOT EXISTS homework_problems (
    homework_id bigint NOT NULL REFERENCES class_homeworks(id) ON DELETE CASCADE,
    problem_id  bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
    ordinal     int NOT NULL DEFAULT 0,
    points      int NOT NULL DEFAULT 100 CHECK (points > 0),
    PRIMARY KEY (homework_id, problem_id)
);

CREATE TABLE IF NOT EXISTS homework_extensions (
    homework_id     bigint NOT NULL REFERENCES class_homeworks(id) ON DELETE CASCADE,
    user_id         bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    extended_due_at timestamptz NOT NULL,
    note            text,
    created_by      bigint REFERENCES users(id) ON DELETE SET NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (homework_id, user_id)
);

ALTER TABLE submissions
    ADD COLUMN IF NOT EXISTS homework_id bigint
        REFERENCES class_homeworks(id) ON DELETE SET NULL;

CREATE INDEX IF NOT EXISTS submissions_homework_idx
    ON submissions (homework_id, user_id, problem_id)
    WHERE homework_id IS NOT NULL;

CREATE INDEX IF NOT EXISTS homework_problems_problem_idx
    ON homework_problems (problem_id);

ALTER TABLE users
    ADD COLUMN IF NOT EXISTS owning_class_id bigint
        REFERENCES class_groups(id) ON DELETE SET NULL;
