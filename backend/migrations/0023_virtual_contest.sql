-- v3.23.0 Virtual contest rounds: shared start, 15-minute join window, isolated submissions.

CREATE TABLE IF NOT EXISTS contest_virtual_rounds (
    id            bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    contest_id    bigint NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
    created_by    bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    start_at      timestamptz NOT NULL,
    end_at        timestamptz NOT NULL,
    join_deadline timestamptz NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    CHECK (end_at > start_at)
);

CREATE TABLE IF NOT EXISTS contest_virtual_members (
    round_id  bigint NOT NULL REFERENCES contest_virtual_rounds(id) ON DELETE CASCADE,
    user_id   bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    joined_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (round_id, user_id)
);

ALTER TABLE submissions
    ADD COLUMN IF NOT EXISTS virtual_round_id bigint
        REFERENCES contest_virtual_rounds(id) ON DELETE CASCADE;

CREATE INDEX IF NOT EXISTS submissions_virtual_round_idx
    ON submissions (virtual_round_id, id DESC) WHERE virtual_round_id IS NOT NULL;
