-- HGOJ v3.1.0 migration: Problem Banks, 4-Level Sparse Difficulty, Two-Level Algorithm Tags,
-- Unified Problem Lists (Official / Course / Personal Favorites), and User Problem Status Aggregation.

CREATE EXTENSION IF NOT EXISTS pg_trgm;

-- 1. Problem Banks (题库分区)
CREATE TABLE IF NOT EXISTS problem_banks (
  id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  slug        text NOT NULL UNIQUE,
  name        text NOT NULL,
  description text NOT NULL DEFAULT '',
  sort_order  int  NOT NULL DEFAULT 0,
  is_visible  boolean NOT NULL DEFAULT true,
  created_at  timestamptz NOT NULL DEFAULT now()
);

INSERT INTO problem_banks (slug, name, description, sort_order) VALUES
  ('main',    '主题库',     '综合算法与数据结构练习题库', 10),
  ('intro',   '入门与课程', '编程入门、语法基础与课程实验题', 20),
  ('contest', '竞赛真题',   '校赛、蓝桥杯与算法竞赛归档真题', 30)
ON CONFLICT (slug) DO NOTHING;

-- 2. Extend problems with sparse difficulty & bank_id
ALTER TABLE problems
  ADD COLUMN IF NOT EXISTS difficulty smallint NOT NULL DEFAULT 0
    CHECK (difficulty BETWEEN 0 AND 1000),
  ADD COLUMN IF NOT EXISTS bank_id bigint REFERENCES problem_banks(id) ON DELETE SET NULL;

-- Backfill existing problems into default 'main' bank
UPDATE problems
SET bank_id = (SELECT id FROM problem_banks WHERE slug = 'main')
WHERE bank_id IS NULL;

CREATE INDEX IF NOT EXISTS problems_visible_bank_diff_idx
  ON problems (bank_id, difficulty, id ASC)
  WHERE is_visible = true;

CREATE INDEX IF NOT EXISTS problems_title_trgm_idx
  ON problems USING gin (title gin_trgm_ops);

CREATE INDEX IF NOT EXISTS problems_source_trgm_idx
  ON problems USING gin (source gin_trgm_ops)
  WHERE source IS NOT NULL;

-- 3. Algorithm / Topic Tags (两层扁平分组：group_name -> tag)
CREATE TABLE IF NOT EXISTS tags (
  id          bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  slug        text NOT NULL UNIQUE,
  name        text NOT NULL UNIQUE,
  group_name  text NOT NULL DEFAULT '其他',
  color       text NOT NULL DEFAULT '#64748b',
  sort_order  int  NOT NULL DEFAULT 0,
  created_at  timestamptz NOT NULL DEFAULT now()
);

INSERT INTO tags (slug, name, group_name, color, sort_order) VALUES
  -- 基础算法
  ('simulation',         '模拟',         '基础算法',   '#0284c7', 100),
  ('enumeration',        '枚举',         '基础算法',   '#0284c7', 105),
  ('sorting',            '排序',         '基础算法',   '#0284c7', 110),
  ('prefix-sum',         '前缀和',       '基础算法',   '#0284c7', 115),
  ('difference',         '差分',         '基础算法',   '#0284c7', 120),
  ('binary-search',      '二分',         '基础算法',   '#0284c7', 125),
  ('greedy',             '贪心',         '基础算法',   '#0284c7', 130),
  ('divide-and-conquer', '分治',         '基础算法',   '#0284c7', 135),
  ('two-pointers',       '双指针',       '基础算法',   '#0284c7', 140),
  ('high-precision',     '高精度',       '基础算法',   '#0284c7', 145),
  -- 数据结构
  ('stack',              '栈',           '数据结构',   '#0d9488', 200),
  ('monotonic-stack',    '单调栈',       '数据结构',   '#0d9488', 205),
  ('monotonic-queue',    '单调队列',     '数据结构',   '#0d9488', 210),
  ('dsu',                '并查集',       '数据结构',   '#0d9488', 215),
  ('fenwick-tree',       '树状数组',     '数据结构',   '#0d9488', 220),
  ('segment-tree',       '线段树',       '数据结构',   '#0d9488', 225),
  ('heap',               '堆/优先队列',  '数据结构',   '#0d9488', 230),
  ('hash-table',         '哈希表',       '数据结构',   '#0d9488', 235),
  -- 动态规划
  ('dp',                 '动态规划',     '动态规划',   '#7c3aed', 300),
  ('knapsack',           '背包 DP',      '动态规划',   '#7c3aed', 305),
  ('interval-dp',        '区间 DP',      '动态规划',   '#7c3aed', 310),
  ('sequence-dp',        '序列 DP',      '动态规划',   '#7c3aed', 315),
  ('string-dp',          '字符串 DP',    '动态规划',   '#7c3aed', 320),
  -- 搜索
  ('bfs',                'BFS',          '搜索',       '#d97706', 400),
  ('dfs',                'DFS',          '搜索',       '#d97706', 405),
  ('backtracking',       '回溯',         '搜索',       '#d97706', 410),
  -- 图论
  ('graph',              '图论',         '图论',       '#e11d48', 500),
  ('shortest-path',      '最短路',       '图论',       '#e11d48', 505),
  ('mst',                '最小生成树',   '图论',       '#e11d48', 510),
  ('topo-sort',          '拓扑排序',     '图论',       '#e11d48', 515),
  -- 数学与数论
  ('math',               '数学',         '数学与数论', '#2563eb', 600),
  ('number-theory',      '数论',         '数学与数论', '#2563eb', 605),
  ('prime-sieve',        '素数筛',       '数学与数论', '#2563eb', 610),
  ('fast-pow',           '快速幂',       '数学与数论', '#2563eb', 615),
  ('matrix',             '矩阵加速',     '数学与数论', '#2563eb', 620),
  -- 字符串与几何
  ('string',             '字符串',       '字符串与几何', '#16a34a', 700),
  ('kmp',                'KMP',          '字符串与几何', '#16a34a', 705),
  ('geometry',           '计算几何',     '字符串与几何', '#16a34a', 710)
ON CONFLICT (slug) DO NOTHING;

CREATE TABLE IF NOT EXISTS problem_tags (
  problem_id bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
  tag_id     bigint NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
  PRIMARY KEY (problem_id, tag_id)
);
CREATE INDEX IF NOT EXISTS problem_tags_tag_idx ON problem_tags (tag_id, problem_id);

-- 4. Unified Problem Lists (官方专题 / 课程题单 / 个人收藏夹与自定义题单)
DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'problem_list_kind') THEN
    CREATE TYPE problem_list_kind AS ENUM ('official', 'course', 'personal');
  END IF;
  IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'problem_list_visibility') THEN
    CREATE TYPE problem_list_visibility AS ENUM ('public', 'unlisted', 'private');
  END IF;
END $$;

CREATE TABLE IF NOT EXISTS problem_lists (
  id                  bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  slug                text UNIQUE,
  title               text NOT NULL,
  description         text NOT NULL DEFAULT '',
  kind                problem_list_kind NOT NULL DEFAULT 'personal',
  visibility          problem_list_visibility NOT NULL DEFAULT 'private',
  owner_id            bigint REFERENCES users(id) ON DELETE CASCADE,
  is_default_favorite boolean NOT NULL DEFAULT false,
  is_featured         boolean NOT NULL DEFAULT false,
  cover_theme         text NOT NULL DEFAULT 'blue',
  sort_order          int  NOT NULL DEFAULT 0,
  created_at          timestamptz NOT NULL DEFAULT now(),
  updated_at          timestamptz NOT NULL DEFAULT now(),
  CHECK (kind <> 'personal' OR owner_id IS NOT NULL),
  CHECK (NOT is_default_favorite OR kind = 'personal')
);

CREATE UNIQUE INDEX IF NOT EXISTS problem_lists_user_default_fav_uidx
  ON problem_lists (owner_id)
  WHERE is_default_favorite = true;

CREATE INDEX IF NOT EXISTS problem_lists_kind_featured_idx
  ON problem_lists (kind, is_featured DESC, sort_order ASC, id ASC);

CREATE INDEX IF NOT EXISTS problem_lists_owner_idx
  ON problem_lists (owner_id, id DESC)
  WHERE owner_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS problem_list_items (
  list_id       bigint NOT NULL REFERENCES problem_lists(id) ON DELETE CASCADE,
  problem_id    bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
  ordinal       int    NOT NULL DEFAULT 0,
  section_title text,
  note          text,
  added_at      timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (list_id, problem_id)
);
CREATE INDEX IF NOT EXISTS problem_list_items_order_idx
  ON problem_list_items (list_id, ordinal ASC, added_at ASC);
CREATE INDEX IF NOT EXISTS problem_list_items_problem_idx
  ON problem_list_items (problem_id);

-- 5. User Problem Status Aggregation (高速状态筛选与进度统计)
DO $$
BEGIN
  IF NOT EXISTS (SELECT 1 FROM pg_type WHERE typname = 'user_problem_solve_status') THEN
    CREATE TYPE user_problem_solve_status AS ENUM ('attempted', 'solved');
  END IF;
END $$;

CREATE TABLE IF NOT EXISTS user_problem_status (
  user_id           bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  problem_id        bigint NOT NULL REFERENCES problems(id) ON DELETE CASCADE,
  status            user_problem_solve_status NOT NULL,
  attempt_count     int NOT NULL DEFAULT 1 CHECK (attempt_count >= 1),
  first_ac_at       timestamptz,
  last_submitted_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (user_id, problem_id)
);

CREATE INDEX IF NOT EXISTS user_problem_status_user_status_idx
  ON user_problem_status (user_id, status, problem_id);

-- Backfill from existing submissions
INSERT INTO user_problem_status (user_id, problem_id, status, attempt_count, first_ac_at, last_submitted_at)
SELECT
  s.user_id,
  s.problem_id,
  CASE WHEN bool_or(s.result = 'accepted') THEN 'solved'::user_problem_solve_status
       ELSE 'attempted'::user_problem_solve_status
  END AS status,
  COUNT(*)::int AS attempt_count,
  MIN(COALESCE(s.judged_at, s.queued_at)) FILTER (WHERE s.result = 'accepted') AS first_ac_at,
  MAX(s.queued_at) AS last_submitted_at
FROM submissions s
GROUP BY s.user_id, s.problem_id
ON CONFLICT (user_id, problem_id) DO NOTHING;
