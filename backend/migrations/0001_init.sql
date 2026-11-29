-- HGOJ v2 initial PostgreSQL schema (PostgreSQL 18)

CREATE EXTENSION IF NOT EXISTS citext;

CREATE TYPE user_role AS ENUM ('user', 'teacher', 'admin');
CREATE TYPE submission_status AS ENUM ('queued', 'judging', 'finished', 'failed');
CREATE TYPE judge_result AS ENUM (
  'accepted',
  'presentation_error',
  'wrong_answer',
  'time_limit_exceeded',
  'memory_limit_exceeded',
  'output_limit_exceeded',
  'runtime_error',
  'compile_error',
  'internal_error'
);
CREATE TYPE scoring_rule AS ENUM ('acm', 'oi');

CREATE TABLE users (
  id                   bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  username             citext NOT NULL UNIQUE,
  email                citext NOT NULL UNIQUE,
  password_hash        text   NOT NULL,
  nickname             text   NOT NULL,
  school               text,
  role                 user_role NOT NULL DEFAULT 'user',
  is_active            boolean  NOT NULL DEFAULT true,
  must_change_password boolean  NOT NULL DEFAULT false,
  created_at           timestamptz NOT NULL DEFAULT now(),
  last_login_at        timestamptz
);

CREATE TABLE sessions (
  id         text PRIMARY KEY,
  user_id    bigint REFERENCES users(id) ON DELETE CASCADE,
  csrf_token text NOT NULL,
  data       jsonb NOT NULL DEFAULT '{}'::jsonb,
  expires_at timestamptz NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX sessions_user_idx ON sessions (user_id) WHERE user_id IS NOT NULL;
CREATE INDEX sessions_expires_idx ON sessions (expires_at);

-- Language IDs preserve HUSTOJ/C oracle numbering
CREATE TABLE languages (
  id         smallint PRIMARY KEY,
  code       text NOT NULL UNIQUE,
  name       text NOT NULL,
  extension  text NOT NULL,
  enabled    boolean NOT NULL DEFAULT false,
  sort_order int NOT NULL DEFAULT 0
);

CREATE TABLE problems (
  id               bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  title            text NOT NULL,
  statement_md     text NOT NULL DEFAULT '',
  input_md         text NOT NULL DEFAULT '',
  output_md        text NOT NULL DEFAULT '',
  sample_input     text NOT NULL DEFAULT '',
  sample_output    text NOT NULL DEFAULT '',
  hint_md          text NOT NULL DEFAULT '',
  source           text,
  time_limit_ms    int NOT NULL CHECK (time_limit_ms BETWEEN 100 AND 300000),
  memory_limit_kb  int NOT NULL CHECK (memory_limit_kb BETWEEN 1024 AND 1048576),
  is_special_judge boolean NOT NULL DEFAULT false,
  spj_sha256       text,
  is_visible       boolean NOT NULL DEFAULT true,
  test_case_count  int NOT NULL DEFAULT 0,
  data_updated_at  timestamptz,
  accepted_count   int NOT NULL DEFAULT 0,
  submission_count int NOT NULL DEFAULT 0,
  created_by       bigint REFERENCES users(id) ON DELETE SET NULL,
  created_at       timestamptz NOT NULL DEFAULT now(),
  updated_at       timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX problems_list_idx ON problems (id DESC) WHERE is_visible;

CREATE TABLE contests (
  id             bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  title          text NOT NULL,
  description_md text NOT NULL DEFAULT '',
  start_at       timestamptz NOT NULL,
  end_at         timestamptz NOT NULL,
  scoring_rule   scoring_rule NOT NULL DEFAULT 'acm',
  is_public      boolean NOT NULL DEFAULT true,
  password_hash  text,
  is_visible     boolean NOT NULL DEFAULT true,
  created_by     bigint REFERENCES users(id) ON DELETE SET NULL,
  created_at     timestamptz NOT NULL DEFAULT now(),
  CHECK (end_at > start_at)
);
CREATE INDEX contests_list_idx ON contests (id DESC) WHERE is_visible;

CREATE TABLE contest_problems (
  contest_id bigint NOT NULL REFERENCES contests(id) ON DELETE CASCADE,
  problem_id bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
  label      text NOT NULL CHECK (length(label) BETWEEN 1 AND 3),
  ordinal    int  NOT NULL,
  PRIMARY KEY (contest_id, problem_id),
  UNIQUE (contest_id, label)
);

CREATE TABLE submissions (
  id               bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  user_id          bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  problem_id       bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
  contest_id       bigint REFERENCES contests(id) ON DELETE SET NULL,
  language_id      smallint NOT NULL REFERENCES languages(id),
  status           submission_status NOT NULL DEFAULT 'queued',
  result           judge_result,
  time_ms          int CHECK (time_ms >= 0),
  memory_kb        int CHECK (memory_kb >= 0),
  pass_rate        numeric(5,4) CHECK (pass_rate IS NULL OR (pass_rate >= 0 AND pass_rate <= 1)),
  code_length      int NOT NULL DEFAULT 0,
  ip               inet,
  judge_detail     jsonb NOT NULL DEFAULT '[]'::jsonb,
  compile_output   text,
  runtime_output   text,
  error_message    text,
  priority         smallint NOT NULL DEFAULT 0,
  judge_worker     text,
  judge_attempts   int NOT NULL DEFAULT 0,
  queued_at        timestamptz NOT NULL DEFAULT now(),
  judge_started_at timestamptz,
  judged_at        timestamptz,
  CHECK (status <> 'finished' OR result IS NOT NULL)
);
CREATE INDEX submissions_queue_idx ON submissions (priority DESC, id) WHERE status = 'queued';
CREATE INDEX submissions_judging_idx ON submissions (judge_started_at) WHERE status = 'judging';
CREATE INDEX submissions_user_idx ON submissions (user_id, id DESC);
CREATE INDEX submissions_problem_idx ON submissions (problem_id, id DESC);
CREATE INDEX submissions_contest_idx ON submissions (contest_id, id DESC) WHERE contest_id IS NOT NULL;

CREATE TABLE submission_sources (
  submission_id bigint PRIMARY KEY REFERENCES submissions(id) ON DELETE CASCADE,
  source        text NOT NULL
);

CREATE TABLE announcements (
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  author_id    bigint REFERENCES users(id) ON DELETE SET NULL,
  title        text NOT NULL,
  content_md   text NOT NULL,
  is_pinned    boolean NOT NULL DEFAULT false,
  is_visible   boolean NOT NULL DEFAULT true,
  published_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE settings (
  key        text PRIMARY KEY,
  value      jsonb NOT NULL,
  updated_at timestamptz NOT NULL DEFAULT now()
);

INSERT INTO languages (id, code, name, extension, enabled, sort_order) VALUES
  (0,  'c',         'C',           'c',    false, 10),
  (1,  'cpp',       'C++',         'cc',   true,  20),
  (2,  'pascal',    'Pascal',      'pas',  false, 30),
  (3,  'java',      'Java',        'java', true,  40),
  (4,  'ruby',      'Ruby',        'rb',   false, 50),
  (5,  'bash',      'Bash',        'sh',   false, 60),
  (6,  'python',    'Python',      'py',   true,  70),
  (7,  'php',       'PHP',         'php',  false, 80),
  (8,  'perl',      'Perl',        'pl',   false, 90),
  (9,  'csharp',    'C#',          'cs',   false, 100),
  (10, 'objc',      'Objective-C', 'm',    false, 110),
  (11, 'freebasic', 'FreeBasic',   'bas',  false, 120),
  (12, 'scheme',    'Scheme',      'scm',  false, 130),
  (13, 'clang',     'Clang',       'c',    false, 140),
  (14, 'clangpp',   'Clang++',     'cc',   false, 150),
  (15, 'lua',       'Lua',         'lua',  false, 160),
  (16, 'nodejs',    'Node.js',     'js',   false, 170),
  (17, 'go',        'Go',          'go',   true,  180),
  (18, 'sql',       'SQL',         'sql',  false, 190),
  (19, 'fortran',   'Fortran',     'f95',  false, 200),
  (20, 'octave',    'Octave',      'm',    false, 210);

INSERT INTO settings (key, value) VALUES
  ('site.name', '"HGOJ"'::jsonb),
  ('site.registration_enabled', 'true'::jsonb),
  ('site.captcha_enabled', 'true'::jsonb);
