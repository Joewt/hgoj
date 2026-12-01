use crate::models::{ProblemRow, UserRow};
use chrono::{DateTime, Duration, Utc};
use hgoj_domain::{JudgeResult, ScoringRule};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::collections::{BTreeMap, HashMap};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ContestRow {
    pub id: i64,
    pub title: String,
    pub description_md: String,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub scoring_rule: ScoringRule,
    pub is_public: bool,
    pub has_password: bool,
    pub freeze_minutes: i32,
    pub hide_other_submissions: bool,
    pub allowed_language_ids: Option<Vec<i16>>,
    pub is_visible: bool,
    pub created_by: Option<i64>,
    pub creator_nickname: Option<String>,
    pub problem_count: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ContestProblemRow {
    pub contest_id: i64,
    pub problem_id: i64,
    pub label: String,
    pub ordinal: i32,
    pub title: String,
    pub time_limit_ms: i32,
    pub memory_limit_kb: i32,
    pub is_special_judge: bool,
    pub accepted_count: i64,
    pub submission_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ContestProblemAssignment {
    pub problem_id: i64,
    pub label: String,
    pub ordinal: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScoreboardProblemCell {
    pub label: String,
    pub problem_id: i64,
    pub solved: bool,
    pub first_blood: bool,
    pub ac_time_min: Option<i64>,
    pub wrong_attempts: i32,
    pub score: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScoreboardRow {
    pub rank: i32,
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub school: Option<String>,
    pub solved_count: i32,
    pub penalty_min: i64,
    pub total_score: f64,
    pub problems: Vec<ScoreboardProblemCell>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScoreboardResponse {
    pub contest_id: i64,
    pub scoring_rule: ScoringRule,
    pub is_frozen: bool,
    pub server_time: DateTime<Utc>,
    pub problems: Vec<ContestProblemRow>,
    pub rows: Vec<ScoreboardRow>,
}

pub struct CreateContestInput<'a> {
    pub title: &'a str,
    pub description_md: &'a str,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub scoring_rule: ScoringRule,
    pub is_public: bool,
    pub password_hash: Option<&'a str>,
    pub freeze_minutes: i32,
    pub hide_other_submissions: bool,
    pub allowed_language_ids: Option<&'a [i16]>,
    pub is_visible: bool,
    pub created_by: i64,
}

pub struct UpdateContestInput<'a> {
    pub title: Option<&'a str>,
    pub description_md: Option<&'a str>,
    pub start_at: Option<DateTime<Utc>>,
    pub end_at: Option<DateTime<Utc>>,
    pub scoring_rule: Option<ScoringRule>,
    pub is_public: Option<bool>,
    pub password_hash: Option<Option<&'a str>>,
    pub freeze_minutes: Option<i32>,
    pub hide_other_submissions: Option<bool>,
    pub allowed_language_ids: Option<Option<&'a [i16]>>,
    pub is_visible: Option<bool>,
}

pub async fn list_contests(
    pool: &PgPool,
    include_hidden: bool,
    only_created_by: Option<i64>,
    query: Option<&str>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<ContestRow>, i64), sqlx::Error> {
    let offset = (page - 1).max(0) * page_size;
    let trimmed_q = query.map(str::trim).filter(|s| !s.is_empty());
    let pattern = trimmed_q.map(|q| format!("%{}%", q));
    let exact_id = trimmed_q.and_then(|q| {
        q.trim_start_matches(['#', 'C', 'c'])
            .parse::<i64>()
            .ok()
            .filter(|&id| id > 0)
    });

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM contests c
        WHERE ($1 OR c.is_visible = true)
          AND ($2::bigint IS NULL OR c.created_by = $2)
          AND (
              $3::text IS NULL
              OR c.title ILIKE $3
              OR ($4::bigint IS NOT NULL AND c.id = $4)
          )
        "#,
    )
    .bind(include_hidden)
    .bind(only_created_by)
    .bind(pattern.as_deref())
    .bind(exact_id)
    .fetch_one(pool)
    .await?;

    let items = sqlx::query_as::<_, ContestRow>(
        r#"
        SELECT
            c.id,
            c.title,
            c.description_md,
            c.start_at,
            c.end_at,
            c.scoring_rule,
            c.is_public,
            (c.password_hash IS NOT NULL AND c.password_hash <> '') AS has_password,
            c.freeze_minutes,
            c.hide_other_submissions,
            c.allowed_language_ids,
            c.is_visible,
            c.created_by,
            u.nickname AS creator_nickname,
            (SELECT COUNT(*) FROM contest_problems cp WHERE cp.contest_id = c.id) AS problem_count,
            c.created_at
        FROM contests c
        LEFT JOIN users u ON u.id = c.created_by
        WHERE ($1 OR c.is_visible = true)
          AND ($2::bigint IS NULL OR c.created_by = $2)
          AND (
              $3::text IS NULL
              OR c.title ILIKE $3
              OR ($4::bigint IS NOT NULL AND c.id = $4)
          )
        ORDER BY c.start_at DESC, c.id DESC
        LIMIT $5 OFFSET $6
        "#,
    )
    .bind(include_hidden)
    .bind(only_created_by)
    .bind(pattern.as_deref())
    .bind(exact_id)
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok((items, total))
}

pub async fn get_contest_by_id(
    pool: &PgPool,
    id: i64,
    include_hidden: bool,
    viewer_id: Option<i64>,
) -> Result<Option<ContestRow>, sqlx::Error> {
    sqlx::query_as::<_, ContestRow>(
        r#"
        SELECT
            c.id,
            c.title,
            c.description_md,
            c.start_at,
            c.end_at,
            c.scoring_rule,
            c.is_public,
            (c.password_hash IS NOT NULL AND c.password_hash <> '') AS has_password,
            c.freeze_minutes,
            c.hide_other_submissions,
            c.allowed_language_ids,
            c.is_visible,
            c.created_by,
            u.nickname AS creator_nickname,
            (SELECT COUNT(*) FROM contest_problems cp WHERE cp.contest_id = c.id) AS problem_count,
            c.created_at
        FROM contests c
        LEFT JOIN users u ON u.id = c.created_by
        WHERE c.id = $1
          AND ($2 OR c.is_visible = true OR ($3::bigint IS NOT NULL AND c.created_by = $3))
        "#,
    )
    .bind(id)
    .bind(include_hidden)
    .bind(viewer_id)
    .fetch_optional(pool)
    .await
}

pub async fn get_contest_password_hash(
    pool: &PgPool,
    id: i64,
) -> Result<Option<String>, sqlx::Error> {
    let row: Option<(Option<String>,)> =
        sqlx::query_as("SELECT password_hash FROM contests WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(row.and_then(|(h,)| h))
}

pub async fn create_contest(
    pool: &PgPool,
    input: CreateContestInput<'_>,
) -> Result<ContestRow, sqlx::Error> {
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO contests (
            title, description_md, start_at, end_at, scoring_rule, is_public,
            password_hash, freeze_minutes, hide_other_submissions, allowed_language_ids,
            is_visible, created_by
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
        RETURNING id
        "#,
    )
    .bind(input.title)
    .bind(input.description_md)
    .bind(input.start_at)
    .bind(input.end_at)
    .bind(input.scoring_rule)
    .bind(input.is_public)
    .bind(input.password_hash)
    .bind(input.freeze_minutes)
    .bind(input.hide_other_submissions)
    .bind(input.allowed_language_ids)
    .bind(input.is_visible)
    .bind(input.created_by)
    .fetch_one(pool)
    .await?;

    get_contest_by_id(pool, id, true, None)
        .await?
        .ok_or(sqlx::Error::RowNotFound)
}

pub async fn update_contest(
    pool: &PgPool,
    id: i64,
    input: UpdateContestInput<'_>,
) -> Result<Option<ContestRow>, sqlx::Error> {
    let Some(existing) = get_contest_by_id(pool, id, true, None).await? else {
        return Ok(None);
    };
    let existing_pwd = get_contest_password_hash(pool, id).await?;
    let next_pwd = match input.password_hash {
        Some(v) => v.map(str::to_string),
        None => existing_pwd,
    };
    let next_langs = match input.allowed_language_ids {
        Some(v) => v.map(|s| s.to_vec()),
        None => existing.allowed_language_ids.clone(),
    };

    sqlx::query(
        r#"
        UPDATE contests
        SET
            title = $2,
            description_md = $3,
            start_at = $4,
            end_at = $5,
            scoring_rule = $6,
            is_public = $7,
            password_hash = $8,
            freeze_minutes = $9,
            hide_other_submissions = $10,
            allowed_language_ids = $11,
            is_visible = $12
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(input.title.unwrap_or(&existing.title))
    .bind(input.description_md.unwrap_or(&existing.description_md))
    .bind(input.start_at.unwrap_or(existing.start_at))
    .bind(input.end_at.unwrap_or(existing.end_at))
    .bind(input.scoring_rule.unwrap_or(existing.scoring_rule))
    .bind(input.is_public.unwrap_or(existing.is_public))
    .bind(next_pwd)
    .bind(input.freeze_minutes.unwrap_or(existing.freeze_minutes))
    .bind(
        input
            .hide_other_submissions
            .unwrap_or(existing.hide_other_submissions),
    )
    .bind(next_langs)
    .bind(input.is_visible.unwrap_or(existing.is_visible))
    .execute(pool)
    .await?;

    get_contest_by_id(pool, id, true, None).await
}

pub async fn delete_contest(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM contests WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn list_contest_problems(
    pool: &PgPool,
    contest_id: i64,
) -> Result<Vec<ContestProblemRow>, sqlx::Error> {
    sqlx::query_as::<_, ContestProblemRow>(
        r#"
        SELECT
            cp.contest_id,
            cp.problem_id,
            cp.label,
            cp.ordinal,
            p.title,
            p.time_limit_ms,
            p.memory_limit_kb,
            p.is_special_judge,
            (SELECT COUNT(*) FROM submissions s WHERE s.contest_id = cp.contest_id AND s.problem_id = cp.problem_id AND s.result = 'accepted') AS accepted_count,
            (SELECT COUNT(*) FROM submissions s WHERE s.contest_id = cp.contest_id AND s.problem_id = cp.problem_id) AS submission_count
        FROM contest_problems cp
        JOIN problems p ON p.id = cp.problem_id
        WHERE cp.contest_id = $1
        ORDER BY cp.ordinal ASC, cp.label ASC
        "#,
    )
    .bind(contest_id)
    .fetch_all(pool)
    .await
}

pub async fn get_contest_problem_by_label(
    pool: &PgPool,
    contest_id: i64,
    label: &str,
) -> Result<Option<(ContestProblemRow, ProblemRow)>, sqlx::Error> {
    let cp = sqlx::query_as::<_, ContestProblemRow>(
        r#"
        SELECT
            cp.contest_id,
            cp.problem_id,
            cp.label,
            cp.ordinal,
            p.title,
            p.time_limit_ms,
            p.memory_limit_kb,
            p.is_special_judge,
            (SELECT COUNT(*) FROM submissions s WHERE s.contest_id = cp.contest_id AND s.problem_id = cp.problem_id AND s.result = 'accepted') AS accepted_count,
            (SELECT COUNT(*) FROM submissions s WHERE s.contest_id = cp.contest_id AND s.problem_id = cp.problem_id) AS submission_count
        FROM contest_problems cp
        JOIN problems p ON p.id = cp.problem_id
        WHERE cp.contest_id = $1 AND upper(cp.label) = upper($2)
        "#,
    )
    .bind(contest_id)
    .bind(label)
    .fetch_optional(pool)
    .await?;

    let Some(cp) = cp else {
        return Ok(None);
    };

    let problem = crate::problems::get_problem_by_id(pool, cp.problem_id, true)
        .await?
        .ok_or(sqlx::Error::RowNotFound)?;

    Ok(Some((cp, problem)))
}

pub async fn is_problem_in_contest(
    pool: &PgPool,
    contest_id: i64,
    problem_id: i64,
) -> Result<bool, sqlx::Error> {
    let (exists,): (bool,) = sqlx::query_as(
        "SELECT EXISTS(SELECT 1 FROM contest_problems WHERE contest_id = $1 AND problem_id = $2)",
    )
    .bind(contest_id)
    .bind(problem_id)
    .fetch_one(pool)
    .await?;
    Ok(exists)
}

pub async fn replace_contest_problems(
    pool: &PgPool,
    contest_id: i64,
    items: &[ContestProblemAssignment],
) -> Result<Vec<ContestProblemRow>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("DELETE FROM contest_problems WHERE contest_id = $1")
        .bind(contest_id)
        .execute(&mut *tx)
        .await?;

    for item in items {
        sqlx::query(
            r#"
            INSERT INTO contest_problems (contest_id, problem_id, label, ordinal)
            VALUES ($1, $2, upper($3), $4)
            "#,
        )
        .bind(contest_id)
        .bind(item.problem_id)
        .bind(item.label.trim())
        .bind(item.ordinal)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    list_contest_problems(pool, contest_id).await
}

#[derive(Debug, sqlx::FromRow)]
struct ContestSubAggRow {
    user_id: i64,
    username: String,
    nickname: String,
    school: Option<String>,
    problem_id: i64,
    result: JudgeResult,
    pass_rate: Option<f64>,
    queued_at: DateTime<Utc>,
}

/// Compute ACM / OI contest scoreboard in O(N), respecting `freeze_minutes` for non-managers.
pub async fn compute_scoreboard(
    pool: &PgPool,
    contest: &ContestRow,
    viewer_is_manager: bool,
) -> Result<ScoreboardResponse, sqlx::Error> {
    let problems = list_contest_problems(pool, contest.id).await?;
    let problem_index: HashMap<i64, usize> = problems
        .iter()
        .enumerate()
        .map(|(idx, p)| (p.problem_id, idx))
        .collect();

    let now = Utc::now();
    let freeze_at = contest.end_at - Duration::minutes(contest.freeze_minutes as i64);
    let is_frozen = !viewer_is_manager
        && contest.freeze_minutes > 0
        && now >= freeze_at
        && now <= contest.end_at;
    let cutoff_time = if is_frozen { freeze_at } else { contest.end_at };

    let subs = sqlx::query_as::<_, ContestSubAggRow>(
        r#"
        SELECT
            s.user_id,
            u.username::text AS username,
            u.nickname,
            u.school,
            s.problem_id,
            s.result,
            s.pass_rate::float8 AS pass_rate,
            s.queued_at
        FROM submissions s
        JOIN users u ON u.id = s.user_id
        WHERE s.contest_id = $1
          AND s.status = 'finished'
          AND s.result IS NOT NULL
          AND s.queued_at >= $2
          AND s.queued_at <= $3
        ORDER BY s.queued_at ASC, s.id ASC
        "#,
    )
    .bind(contest.id)
    .bind(contest.start_at)
    .bind(cutoff_time)
    .fetch_all(pool)
    .await?;

    struct UserAcc {
        username: String,
        nickname: String,
        school: Option<String>,
        cells: Vec<ScoreboardProblemCell>,
    }

    let mut users: BTreeMap<i64, UserAcc> = BTreeMap::new();
    let mut first_blood_seen: HashMap<i64, i64> = HashMap::new();

    for sub in subs {
        let Some(&p_idx) = problem_index.get(&sub.problem_id) else {
            continue;
        };

        let entry = users.entry(sub.user_id).or_insert_with(|| UserAcc {
            username: sub.username.clone(),
            nickname: sub.nickname.clone(),
            school: sub.school.clone(),
            cells: problems
                .iter()
                .map(|p| ScoreboardProblemCell {
                    label: p.label.clone(),
                    problem_id: p.problem_id,
                    solved: false,
                    first_blood: false,
                    ac_time_min: None,
                    wrong_attempts: 0,
                    score: None,
                })
                .collect(),
        });

        let cell = &mut entry.cells[p_idx];
        match contest.scoring_rule {
            ScoringRule::Acm => {
                if cell.solved {
                    continue;
                }
                if sub.result == JudgeResult::Accepted {
                    cell.solved = true;
                    let mins = (sub.queued_at - contest.start_at).num_minutes().max(0);
                    cell.ac_time_min = Some(mins);
                    if let std::collections::hash_map::Entry::Vacant(slot) =
                        first_blood_seen.entry(sub.problem_id)
                    {
                        slot.insert(sub.user_id);
                        cell.first_blood = true;
                    }
                } else if !matches!(
                    sub.result,
                    JudgeResult::CompileError | JudgeResult::InternalError
                ) {
                    cell.wrong_attempts += 1;
                }
            }
            ScoringRule::Oi => {
                let s = if sub.result == JudgeResult::Accepted {
                    100.0
                } else {
                    (sub.pass_rate.unwrap_or(0.0) * 100.0).clamp(0.0, 100.0)
                };
                if cell.score.map(|prev| s > prev).unwrap_or(true) {
                    cell.score = Some(s);
                }
                if sub.result == JudgeResult::Accepted {
                    cell.solved = true;
                }
            }
        }
    }

    let mut rows: Vec<ScoreboardRow> = users
        .into_iter()
        .map(|(user_id, acc)| {
            let solved_count = acc.cells.iter().filter(|c| c.solved).count() as i32;
            let penalty_min: i64 = acc
                .cells
                .iter()
                .filter(|c| c.solved)
                .map(|c| c.ac_time_min.unwrap_or(0) + (c.wrong_attempts as i64) * 20)
                .sum();
            let total_score: f64 = acc.cells.iter().filter_map(|c| c.score).sum();

            ScoreboardRow {
                rank: 0,
                user_id,
                username: acc.username,
                nickname: acc.nickname,
                school: acc.school,
                solved_count,
                penalty_min,
                total_score,
                problems: acc.cells,
            }
        })
        .collect();

    match contest.scoring_rule {
        ScoringRule::Acm => {
            rows.sort_by(|a, b| {
                b.solved_count
                    .cmp(&a.solved_count)
                    .then_with(|| a.penalty_min.cmp(&b.penalty_min))
                    .then_with(|| a.user_id.cmp(&b.user_id))
            });
        }
        ScoringRule::Oi => {
            rows.sort_by(|a, b| {
                b.total_score
                    .partial_cmp(&a.total_score)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| b.solved_count.cmp(&a.solved_count))
                    .then_with(|| a.user_id.cmp(&b.user_id))
            });
        }
    }

    for (idx, row) in rows.iter_mut().enumerate() {
        row.rank = (idx + 1) as i32;
    }

    Ok(ScoreboardResponse {
        contest_id: contest.id,
        scoring_rule: contest.scoring_rule,
        is_frozen,
        server_time: now,
        problems,
        rows,
    })
}

pub fn can_manage_contest(contest: &ContestRow, user: &UserRow) -> bool {
    if user.role.is_admin() {
        return true;
    }
    user.role == hgoj_domain::UserRole::Teacher && contest.created_by == Some(user.id)
}
