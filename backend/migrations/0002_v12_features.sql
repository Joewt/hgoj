-- HGOJ v1.2 migration: Testlib SPJ type, Contest Exam Mode, Custom Runs, and SIM Plagiarism

-- 1. Problem SPJ type (none | hustoj | testlib)
ALTER TABLE problems
  ADD COLUMN IF NOT EXISTS spj_type text NOT NULL DEFAULT 'none'
  CHECK (spj_type IN ('none', 'hustoj', 'testlib'));

UPDATE problems
SET spj_type = 'hustoj'
WHERE is_special_judge = true AND spj_type = 'none';

-- 2. Contest Exam Mode & anti-cheat controls
ALTER TABLE contests
  ADD COLUMN IF NOT EXISTS freeze_minutes int NOT NULL DEFAULT 0 CHECK (freeze_minutes >= 0),
  ADD COLUMN IF NOT EXISTS hide_other_submissions boolean NOT NULL DEFAULT false,
  ADD COLUMN IF NOT EXISTS allowed_language_ids smallint[];

-- 3. Online Custom Input Runs (self-test queue)
CREATE TABLE IF NOT EXISTS custom_runs (
  id             bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  user_id        bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  language_id    smallint NOT NULL REFERENCES languages(id),
  source         text NOT NULL,
  input_text     text NOT NULL DEFAULT '',
  status         submission_status NOT NULL DEFAULT 'queued',
  result         judge_result,
  time_ms        int CHECK (time_ms >= 0),
  memory_kb      int CHECK (memory_kb >= 0),
  stdout_text    text,
  stderr_text    text,
  compile_output text,
  error_message  text,
  judge_worker   text,
  created_at     timestamptz NOT NULL DEFAULT now(),
  started_at     timestamptz,
  finished_at    timestamptz
);
CREATE INDEX IF NOT EXISTS custom_runs_queue_idx ON custom_runs (id ASC) WHERE status = 'queued';
CREATE INDEX IF NOT EXISTS custom_runs_user_idx ON custom_runs (user_id, id DESC);

-- 4. Code Plagiarism / Similarity Detection (SIM)
CREATE TABLE IF NOT EXISTS submission_similarities (
  submission_id         bigint NOT NULL REFERENCES submissions(id) ON DELETE CASCADE,
  matched_submission_id bigint NOT NULL REFERENCES submissions(id) ON DELETE CASCADE,
  problem_id            bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
  contest_id            bigint REFERENCES contests(id) ON DELETE CASCADE,
  similarity_pct        smallint NOT NULL CHECK (similarity_pct BETWEEN 0 AND 100),
  created_at            timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (submission_id, matched_submission_id),
  CHECK (submission_id <> matched_submission_id)
);
CREATE INDEX IF NOT EXISTS sub_sim_problem_idx ON submission_similarities (problem_id, similarity_pct DESC);
CREATE INDEX IF NOT EXISTS sub_sim_contest_idx ON submission_similarities (contest_id, similarity_pct DESC) WHERE contest_id IS NOT NULL;
