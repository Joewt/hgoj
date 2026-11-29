CREATE DATABASE IF NOT EXISTS jol;
USE jol;

CREATE TABLE IF NOT EXISTS users (
  user_id VARCHAR(48) PRIMARY KEY,
  email VARCHAR(100),
  submit INT DEFAULT 0,
  solved INT DEFAULT 0,
  defunct CHAR(1) DEFAULT 'N',
  ip VARCHAR(46) DEFAULT '',
  accesstime DATETIME,
  volume INT DEFAULT 1,
  language INT DEFAULT 1,
  password VARCHAR(32),
  reg_time DATETIME,
  nick VARCHAR(100) NOT NULL DEFAULT '',
  school VARCHAR(100) DEFAULT ''
);

CREATE TABLE IF NOT EXISTS problem (
  problem_id INT AUTO_INCREMENT PRIMARY KEY,
  title VARCHAR(200) NOT NULL DEFAULT '',
  description TEXT,
  input TEXT,
  output TEXT,
  sample_input TEXT,
  sample_output TEXT,
  spj CHAR(1) NOT NULL DEFAULT '0',
  hint TEXT,
  source VARCHAR(100),
  in_date DATETIME,
  time_limit INT NOT NULL DEFAULT 1,
  memory_limit INT NOT NULL DEFAULT 128,
  defunct CHAR(1) NOT NULL DEFAULT 'N',
  accepted INT DEFAULT 0,
  submit INT DEFAULT 0,
  solved INT DEFAULT 0
);

CREATE TABLE IF NOT EXISTS solution (
  solution_id INT AUTO_INCREMENT PRIMARY KEY,
  problem_id INT NOT NULL DEFAULT 0,
  user_id VARCHAR(48) NOT NULL,
  nick VARCHAR(100) NOT NULL DEFAULT '',
  time INT NOT NULL DEFAULT 0,
  memory INT NOT NULL DEFAULT 0,
  in_date DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP,
  result SMALLINT NOT NULL DEFAULT 0,
  language INT UNSIGNED NOT NULL DEFAULT 0,
  ip CHAR(46) NOT NULL DEFAULT '',
  contest_id INT DEFAULT 0,
  valid TINYINT NOT NULL DEFAULT 1,
  num TINYINT NOT NULL DEFAULT -1,
  code_length INT NOT NULL DEFAULT 0,
  judgetime TIMESTAMP NULL DEFAULT CURRENT_TIMESTAMP,
  pass_rate DECIMAL(3,2) UNSIGNED NOT NULL DEFAULT 0.00,
  lint_error INT UNSIGNED NOT NULL DEFAULT 0,
  judger CHAR(16) NOT NULL DEFAULT 'LOCAL'
);

CREATE TABLE IF NOT EXISTS source_code (
  solution_id INT PRIMARY KEY,
  source TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS compileinfo (
  solution_id INT PRIMARY KEY,
  error TEXT
);

CREATE TABLE IF NOT EXISTS runtimeinfo (
  solution_id INT PRIMARY KEY,
  error TEXT
);

CREATE TABLE IF NOT EXISTS sim (
  s_id INT PRIMARY KEY,
  sim_s_id INT,
  sim INT
);

CREATE TABLE IF NOT EXISTS contest_problem (
  problem_id INT NOT NULL DEFAULT 0,
  contest_id INT,
  title CHAR(200) NOT NULL DEFAULT '',
  num INT NOT NULL DEFAULT 0,
  c_accepted INT DEFAULT 0,
  c_submit INT DEFAULT 0
);

CREATE TABLE IF NOT EXISTS custominput (
  solution_id INT PRIMARY KEY,
  input_text TEXT
);

INSERT IGNORE INTO users (user_id, nick) VALUES ('oracle', 'Oracle User');
