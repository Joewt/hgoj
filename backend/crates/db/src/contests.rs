use crate::models::{ProblemRow, UserRow};
use crate::search::like_pattern;
use chrono::{DateTime, Utc};
use hgoj_domain::{
    compute_scoreboard_pure, ContestRuleConfig, JudgeResult, MedalCutoffs, ScoreboardComputeParams,
    ScoreboardParticipantOverride, ScoreboardProblemMeta, ScoreboardProblemStat, ScoreboardRow,
    ScoreboardSubmissionInput, ScoringRule, SubmissionStatus, UserRole,
};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use sqlx::{PgPool, Postgres, Transaction};
use std::collections::{BTreeSet, HashMap};
use utoipa::ToSchema;

#[derive(Debug, Clone, sqlx::FromRow)]
struct ContestDbRow {
    id: i64,
    title: String,
    description_md: String,
    start_at: DateTime<Utc>,
    end_at: DateTime<Utc>,
    scoring_rule: ScoringRule,
    rule_config: Json<serde_json::Value>,
    is_public: bool,
    has_password: bool,
    freeze_minutes: i32,
    unfrozen_at: Option<DateTime<Utc>>,
    is_rated: bool,
    rating_calculated_at: Option<DateTime<Utc>>,
    points_granted_at: Option<DateTime<Utc>>,
    hide_other_submissions: bool,
    allowed_language_ids: Option<Vec<i16>>,
    is_visible: bool,
    created_by: Option<i64>,
    creator_nickname: Option<String>,
    problem_count: i64,
    created_at: DateTime<Utc>,
}

impl ContestDbRow {
    fn into_row(self) -> ContestRow {
        let rule_config =
            ContestRuleConfig::from_json_with_defaults(self.scoring_rule, &self.rule_config.0);
        ContestRow {
            id: self.id,
            title: self.title,
            description_md: self.description_md,
            start_at: self.start_at,
            end_at: self.end_at,
            scoring_rule: self.scoring_rule,
            rule_config,
            is_public: self.is_public,
            has_password: self.has_password,
            freeze_minutes: self.freeze_minutes,
            unfrozen_at: self.unfrozen_at,
            is_rated: self.is_rated,
            rating_calculated_at: self.rating_calculated_at,
            points_granted_at: self.points_granted_at,
            hide_other_submissions: self.hide_other_submissions,
            allowed_language_ids: self.allowed_language_ids,
            is_visible: self.is_visible,
            created_by: self.created_by,
            creator_nickname: self.creator_nickname,
            problem_count: self.problem_count,
            created_at: self.created_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ContestRow {
    pub id: i64,
    pub title: String,
    pub description_md: String,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub scoring_rule: ScoringRule,
    pub rule_config: ContestRuleConfig,
    pub is_public: bool,
    pub has_password: bool,
    pub freeze_minutes: i32,
    pub unfrozen_at: Option<DateTime<Utc>>,
    pub is_rated: bool,
    pub rating_calculated_at: Option<DateTime<Utc>>,
    pub points_granted_at: Option<DateTime<Utc>>,
    pub hide_other_submissions: bool,
    pub allowed_language_ids: Option<Vec<i16>>,
    pub is_visible: bool,
    pub created_by: Option<i64>,
    pub creator_nickname: Option<String>,
    pub problem_count: i64,
    pub created_at: DateTime<Utc>,
}

/// Compact contest snapshot for the home page spotlight (no description payload).
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct HomeContestSpotlight {
    pub id: i64,
    pub title: String,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub scoring_rule: ScoringRule,
    pub is_rated: bool,
    pub problem_count: i64,
}

/// Pick the single contest to surface on the home page:
/// running contest first, then the soonest upcoming one, finally the most recently ended one.
pub async fn get_home_contest_spotlight(
    pool: &PgPool,
) -> Result<Option<HomeContestSpotlight>, sqlx::Error> {
    sqlx::query_as::<_, HomeContestSpotlight>(
        r#"
        SELECT
            c.id,
            c.title,
            c.start_at,
            c.end_at,
            c.scoring_rule,
            c.is_rated,
            (SELECT COUNT(*) FROM contest_problems cp WHERE cp.contest_id = c.id) AS problem_count
        FROM contests c
        WHERE c.is_visible = true
        ORDER BY
            CASE
                WHEN now() BETWEEN c.start_at AND c.end_at THEN 0
                WHEN c.start_at > now() THEN 1
                ELSE 2
            END,
            CASE WHEN c.start_at > now() THEN c.start_at END ASC NULLS LAST,
            c.end_at DESC,
            c.id DESC
        LIMIT 1
        "#,
    )
    .fetch_optional(pool)
    .await
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ContestProblemRow {
    pub contest_id: i64,
    pub problem_id: i64,
    pub label: String,
    pub ordinal: i32,
    pub score: i32,
    pub balloon_color: Option<String>,
    pub title: String,
    pub time_limit_ms: i32,
    pub memory_limit_kb: i32,
    pub is_special_judge: bool,
    pub accepted_count: i64,
    pub submission_count: i64,
}

fn default_problem_score() -> i32 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ContestProblemAssignment {
    pub problem_id: i64,
    pub label: String,
    pub ordinal: i32,
    #[serde(default = "default_problem_score")]
    pub score: i32,
    #[serde(default)]
    pub balloon_color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct ContestParticipantRow {
    pub contest_id: i64,
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub school: Option<String>,
    pub is_starred: bool,
    pub is_disqualified: bool,
    pub remark: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ScoreboardResponse {
    pub contest_id: i64,
    pub scoring_rule: ScoringRule,
    pub rule_config: ContestRuleConfig,
    pub is_frozen: bool,
    pub scoreboard_hidden: bool,
    pub freeze_at: Option<DateTime<Utc>>,
    pub unfrozen_at: Option<DateTime<Utc>>,
    pub is_manager_live_view: bool,
    pub server_time: DateTime<Utc>,
    pub total_official_count: i32,
    pub medal_cutoffs: Option<MedalCutoffs>,
    pub problems: Vec<ContestProblemRow>,
    pub problem_stats: Vec<ScoreboardProblemStat>,
    pub rows: Vec<ScoreboardRow>,
    pub my_row: Option<ScoreboardRow>,
    pub schools: Vec<String>,
}

pub struct CreateContestInput<'a> {
    pub title: &'a str,
    pub description_md: &'a str,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub scoring_rule: ScoringRule,
    pub rule_config: &'a ContestRuleConfig,
    pub is_public: bool,
    pub password_hash: Option<&'a str>,
    pub freeze_minutes: i32,
    pub is_rated: bool,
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
    pub rule_config: Option<&'a ContestRuleConfig>,
    pub is_public: Option<bool>,
    pub password_hash: Option<Option<&'a str>>,
    pub freeze_minutes: Option<i32>,
    pub is_rated: Option<bool>,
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
    let pattern = trimmed_q.map(like_pattern);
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

    let rows = sqlx::query_as::<_, ContestDbRow>(
        r#"
        SELECT
            c.id,
            c.title,
            c.description_md,
            c.start_at,
            c.end_at,
            c.scoring_rule,
            c.rule_config,
            c.is_public,
            (c.password_hash IS NOT NULL AND c.password_hash <> '') AS has_password,
            c.freeze_minutes,
            c.unfrozen_at,
            c.is_rated,
            c.rating_calculated_at,
            c.points_granted_at,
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

    Ok((
        rows.into_iter().map(ContestDbRow::into_row).collect(),
        total,
    ))
}

pub async fn get_contest_by_id(
    pool: &PgPool,
    id: i64,
    include_hidden: bool,
    viewer_id: Option<i64>,
) -> Result<Option<ContestRow>, sqlx::Error> {
    let row = sqlx::query_as::<_, ContestDbRow>(
        r#"
        SELECT
            c.id,
            c.title,
            c.description_md,
            c.start_at,
            c.end_at,
            c.scoring_rule,
            c.rule_config,
            c.is_public,
            (c.password_hash IS NOT NULL AND c.password_hash <> '') AS has_password,
            c.freeze_minutes,
            c.unfrozen_at,
            c.is_rated,
            c.rating_calculated_at,
            c.points_granted_at,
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
    .await?;

    Ok(row.map(ContestDbRow::into_row))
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
    let rule_json =
        serde_json::to_value(input.rule_config).unwrap_or_else(|_| serde_json::json!({}));
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO contests (
            title, description_md, start_at, end_at, scoring_rule, rule_config, is_public,
            password_hash, freeze_minutes, is_rated, hide_other_submissions, allowed_language_ids,
            is_visible, created_by
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
        RETURNING id
        "#,
    )
    .bind(input.title)
    .bind(input.description_md)
    .bind(input.start_at)
    .bind(input.end_at)
    .bind(input.scoring_rule)
    .bind(Json(rule_json))
    .bind(input.is_public)
    .bind(input.password_hash)
    .bind(input.freeze_minutes)
    .bind(input.is_rated)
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
    let next_rule = input.scoring_rule.unwrap_or(existing.scoring_rule);
    let next_rule_config = input.rule_config.unwrap_or(&existing.rule_config);
    let rule_json =
        serde_json::to_value(next_rule_config).unwrap_or_else(|_| serde_json::json!({}));

    sqlx::query(
        r#"
        UPDATE contests
        SET
            title = $2,
            description_md = $3,
            start_at = $4,
            end_at = $5,
            scoring_rule = $6,
            rule_config = $7,
            is_public = $8,
            password_hash = $9,
            freeze_minutes = $10,
            is_rated = $11,
            hide_other_submissions = $12,
            allowed_language_ids = $13,
            is_visible = $14
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(input.title.unwrap_or(&existing.title))
    .bind(input.description_md.unwrap_or(&existing.description_md))
    .bind(input.start_at.unwrap_or(existing.start_at))
    .bind(input.end_at.unwrap_or(existing.end_at))
    .bind(next_rule)
    .bind(Json(rule_json))
    .bind(input.is_public.unwrap_or(existing.is_public))
    .bind(next_pwd)
    .bind(input.freeze_minutes.unwrap_or(existing.freeze_minutes))
    .bind(input.is_rated.unwrap_or(existing.is_rated))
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

pub async fn set_contest_unfrozen_at(
    pool: &PgPool,
    id: i64,
    unfrozen_at: Option<DateTime<Utc>>,
) -> Result<Option<ContestRow>, sqlx::Error> {
    let res = sqlx::query("UPDATE contests SET unfrozen_at = $2 WHERE id = $1")
        .bind(id)
        .bind(unfrozen_at)
        .execute(pool)
        .await?;
    if res.rows_affected() == 0 {
        return Ok(None);
    }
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
            cp.score,
            cp.balloon_color,
            p.title,
            p.time_limit_ms,
            p.memory_limit_kb,
            p.is_special_judge,
            (SELECT COUNT(*) FROM submissions s WHERE s.contest_id = cp.contest_id AND s.problem_id = cp.problem_id AND s.result = 'accepted' AND s.virtual_round_id IS NULL) AS accepted_count,
            (SELECT COUNT(*) FROM submissions s WHERE s.contest_id = cp.contest_id AND s.problem_id = cp.problem_id AND s.virtual_round_id IS NULL) AS submission_count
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
            cp.score,
            cp.balloon_color,
            p.title,
            p.time_limit_ms,
            p.memory_limit_kb,
            p.is_special_judge,
            (SELECT COUNT(*) FROM submissions s WHERE s.contest_id = cp.contest_id AND s.problem_id = cp.problem_id AND s.result = 'accepted' AND s.virtual_round_id IS NULL) AS accepted_count,
            (SELECT COUNT(*) FROM submissions s WHERE s.contest_id = cp.contest_id AND s.problem_id = cp.problem_id AND s.virtual_round_id IS NULL) AS submission_count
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
        let color = item
            .balloon_color
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        sqlx::query(
            r#"
            INSERT INTO contest_problems (contest_id, problem_id, label, ordinal, score, balloon_color)
            VALUES ($1, $2, upper($3), $4, $5, $6)
            "#,
        )
        .bind(contest_id)
        .bind(item.problem_id)
        .bind(item.label.trim())
        .bind(item.ordinal)
        .bind(item.score)
        .bind(color)
        .execute(&mut *tx)
        .await?;
    }

    tx.commit().await?;
    list_contest_problems(pool, contest_id).await
}

pub async fn list_contest_participants(
    pool: &PgPool,
    contest_id: i64,
) -> Result<Vec<ContestParticipantRow>, sqlx::Error> {
    sqlx::query_as::<_, ContestParticipantRow>(
        r#"
        SELECT
            cp.contest_id,
            cp.user_id,
            u.username::text AS username,
            u.nickname,
            u.school,
            cp.is_starred,
            cp.is_disqualified,
            cp.remark,
            cp.updated_at
        FROM contest_participants cp
        JOIN users u ON u.id = cp.user_id
        WHERE cp.contest_id = $1
        ORDER BY cp.updated_at DESC, cp.user_id ASC
        "#,
    )
    .bind(contest_id)
    .fetch_all(pool)
    .await
}

pub async fn upsert_contest_participant(
    pool: &PgPool,
    contest_id: i64,
    user_id: i64,
    is_starred: bool,
    is_disqualified: bool,
    remark: &str,
    updated_by: i64,
) -> Result<ContestParticipantRow, sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO contest_participants (
            contest_id, user_id, is_starred, is_disqualified, remark, updated_by, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, now())
        ON CONFLICT (contest_id, user_id) DO UPDATE
        SET
            is_starred = EXCLUDED.is_starred,
            is_disqualified = EXCLUDED.is_disqualified,
            remark = EXCLUDED.remark,
            updated_by = EXCLUDED.updated_by,
            updated_at = now()
        "#,
    )
    .bind(contest_id)
    .bind(user_id)
    .bind(is_starred)
    .bind(is_disqualified)
    .bind(remark.trim())
    .bind(updated_by)
    .execute(pool)
    .await?;

    sqlx::query_as::<_, ContestParticipantRow>(
        r#"
        SELECT
            cp.contest_id,
            cp.user_id,
            u.username::text AS username,
            u.nickname,
            u.school,
            cp.is_starred,
            cp.is_disqualified,
            cp.remark,
            cp.updated_at
        FROM contest_participants cp
        JOIN users u ON u.id = cp.user_id
        WHERE cp.contest_id = $1 AND cp.user_id = $2
        "#,
    )
    .bind(contest_id)
    .bind(user_id)
    .fetch_one(pool)
    .await
}

pub async fn delete_contest_participant(
    pool: &PgPool,
    contest_id: i64,
    user_id: i64,
) -> Result<bool, sqlx::Error> {
    let res =
        sqlx::query("DELETE FROM contest_participants WHERE contest_id = $1 AND user_id = $2")
            .bind(contest_id)
            .bind(user_id)
            .execute(pool)
            .await?;
    Ok(res.rows_affected() > 0)
}

#[derive(Debug, sqlx::FromRow)]
struct ContestSubAggRow {
    user_id: i64,
    username: String,
    nickname: String,
    school: Option<String>,
    user_role: UserRole,
    problem_id: i64,
    status: SubmissionStatus,
    result: Option<JudgeResult>,
    pass_rate: Option<f64>,
    score: Option<f64>,
    score_max: Option<i32>,
    queued_at: DateTime<Utc>,
}

/// Compute full unfiltered contest scoreboard using the pure ranking engine in `hgoj-domain`.
pub async fn compute_scoreboard(
    pool: &PgPool,
    contest: &ContestRow,
    viewer_is_manager: bool,
    preview_frozen: bool,
) -> Result<ScoreboardResponse, sqlx::Error> {
    compute_scoreboard_window(
        pool,
        contest,
        viewer_is_manager,
        preview_frozen,
        contest.start_at,
        contest.end_at,
        None,
    )
    .await
}

/// Compute a scoreboard for an explicit window. `virtual_round_id = Some(id)` restricts
/// submissions to that virtual round; `None` excludes every virtual submission.
#[allow(clippy::too_many_arguments)]
pub async fn compute_scoreboard_window(
    pool: &PgPool,
    contest: &ContestRow,
    viewer_is_manager: bool,
    preview_frozen: bool,
    window_start: DateTime<Utc>,
    window_end: DateTime<Utc>,
    virtual_round_id: Option<i64>,
) -> Result<ScoreboardResponse, sqlx::Error> {
    let problems = list_contest_problems(pool, contest.id).await?;
    let overrides: HashMap<i64, ScoreboardParticipantOverride> = if virtual_round_id.is_some() {
        HashMap::new()
    } else {
        list_contest_participants(pool, contest.id)
            .await?
            .into_iter()
            .map(|p| {
                (
                    p.user_id,
                    ScoreboardParticipantOverride {
                        is_starred: p.is_starred,
                        is_disqualified: p.is_disqualified,
                        remark: p.remark,
                    },
                )
            })
            .collect()
    };

    let raw_subs = sqlx::query_as::<_, ContestSubAggRow>(
        r#"
        SELECT
            s.user_id,
            u.username::text AS username,
            u.nickname,
            u.school,
            u.role AS user_role,
            s.problem_id,
            s.status,
            s.result,
            s.pass_rate::float8 AS pass_rate,
            s.score::float8 AS score,
            s.score_max,
            s.queued_at
        FROM submissions s
        JOIN users u ON u.id = s.user_id
        WHERE s.contest_id = $1
          AND s.status <> 'failed'
          AND s.virtual_round_id IS NOT DISTINCT FROM $4
          AND s.queued_at >= $2
          AND s.queued_at <= $3
        ORDER BY s.queued_at ASC, s.id ASC
        "#,
    )
    .bind(contest.id)
    .bind(window_start)
    .bind(window_end)
    .bind(virtual_round_id)
    .fetch_all(pool)
    .await?;

    let prob_metas: Vec<ScoreboardProblemMeta> = problems
        .iter()
        .map(|p| ScoreboardProblemMeta {
            problem_id: p.problem_id,
            label: p.label.clone(),
            score: p.score,
        })
        .collect();

    let sub_inputs: Vec<ScoreboardSubmissionInput> = raw_subs
        .into_iter()
        .map(|s| ScoreboardSubmissionInput {
            user_id: s.user_id,
            username: s.username,
            nickname: s.nickname,
            school: s.school,
            user_role: s.user_role,
            problem_id: s.problem_id,
            status: s.status,
            result: s.result,
            pass_rate: s.pass_rate,
            score: s.score,
            score_max: s.score_max,
            queued_at: s.queued_at,
        })
        .collect();

    let now = Utc::now();
    let is_virtual = virtual_round_id.is_some();
    let effective_unfrozen_at = if is_virtual {
        (now > window_end).then_some(window_end)
    } else {
        contest.unfrozen_at
    };
    let out = compute_scoreboard_pure(&ScoreboardComputeParams {
        scoring_rule: contest.scoring_rule,
        rule_config: &contest.rule_config,
        start_at: window_start,
        end_at: window_end,
        freeze_minutes: contest.freeze_minutes,
        unfrozen_at: effective_unfrozen_at,
        created_by: contest.created_by,
        now,
        viewer_is_manager,
        preview_frozen,
        is_virtual,
        problems: &prob_metas,
        overrides: &overrides,
        submissions: &sub_inputs,
    });

    let schools: Vec<String> = out
        .rows
        .iter()
        .filter(|r| !r.is_disqualified)
        .filter_map(|r| r.school.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .map(str::to_string)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    Ok(ScoreboardResponse {
        contest_id: contest.id,
        scoring_rule: contest.scoring_rule,
        rule_config: contest.rule_config.clone(),
        is_frozen: out.is_frozen,
        scoreboard_hidden: out.scoreboard_hidden,
        freeze_at: out.freeze_at,
        unfrozen_at: effective_unfrozen_at,
        is_manager_live_view: out.is_manager_live_view,
        server_time: now,
        total_official_count: out.total_official_count,
        medal_cutoffs: out.medal_cutoffs,
        problems,
        problem_stats: out.problem_stats,
        rows: out.rows,
        my_row: None,
        schools,
    })
}

/// Apply viewer-specific extraction (`my_row`) and optional search/school/official-only filters in memory.
pub fn apply_scoreboard_filters(
    mut board: ScoreboardResponse,
    viewer_user_id: Option<i64>,
    q: Option<&str>,
    school: Option<&str>,
    official_only: bool,
) -> ScoreboardResponse {
    board.my_row =
        viewer_user_id.and_then(|uid| board.rows.iter().find(|r| r.user_id == uid).cloned());

    let q_lower = q
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase());
    let school_trimmed = school.map(str::trim).filter(|s| !s.is_empty());

    if q_lower.is_some() || school_trimmed.is_some() || official_only {
        board.rows.retain(|row| {
            if official_only && (row.is_starred || row.is_disqualified) {
                return false;
            }
            if let Some(target_school) = school_trimmed {
                let row_school = row.school.as_deref().map(str::trim).unwrap_or("");
                if !row_school.eq_ignore_ascii_case(target_school) {
                    return false;
                }
            }
            if let Some(ref kw) = q_lower {
                let in_user = row.username.to_lowercase().contains(kw);
                let in_nick = row.nickname.to_lowercase().contains(kw);
                let in_school = row
                    .school
                    .as_deref()
                    .map(|s| s.to_lowercase().contains(kw))
                    .unwrap_or(false);
                if !in_user && !in_nick && !in_school {
                    return false;
                }
            }
            true
        });
    }

    board
}

pub fn can_manage_contest(contest: &ContestRow, user: &UserRow) -> bool {
    if user.role.is_admin() {
        return true;
    }
    user.role == UserRole::Teacher && contest.created_by == Some(user.id)
}

/// Insert a contest inside an existing transaction (for atomic asset reference sync).
pub async fn create_contest_tx(
    tx: &mut Transaction<'_, Postgres>,
    input: CreateContestInput<'_>,
) -> Result<i64, sqlx::Error> {
    let rule_json =
        serde_json::to_value(input.rule_config).unwrap_or_else(|_| serde_json::json!({}));
    let (id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO contests (
            title, description_md, start_at, end_at, scoring_rule, rule_config, is_public,
            password_hash, freeze_minutes, is_rated, hide_other_submissions, allowed_language_ids,
            is_visible, created_by
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
        RETURNING id
        "#,
    )
    .bind(input.title)
    .bind(input.description_md)
    .bind(input.start_at)
    .bind(input.end_at)
    .bind(input.scoring_rule)
    .bind(Json(rule_json))
    .bind(input.is_public)
    .bind(input.password_hash)
    .bind(input.freeze_minutes)
    .bind(input.is_rated)
    .bind(input.hide_other_submissions)
    .bind(input.allowed_language_ids)
    .bind(input.is_visible)
    .bind(input.created_by)
    .fetch_one(&mut **tx)
    .await?;
    Ok(id)
}

pub async fn get_contest_by_id_tx(
    tx: &mut Transaction<'_, Postgres>,
    id: i64,
) -> Result<Option<ContestRow>, sqlx::Error> {
    let row = sqlx::query_as::<_, ContestDbRow>(
        r#"
        SELECT
            c.id, c.title, c.description_md, c.start_at, c.end_at, c.scoring_rule, c.rule_config,
            c.is_public, (c.password_hash IS NOT NULL) AS has_password, c.freeze_minutes,
            c.unfrozen_at, c.is_rated, c.rating_calculated_at, c.points_granted_at,
            c.hide_other_submissions, c.allowed_language_ids, c.is_visible, c.created_by,
            u.nickname AS creator_nickname,
            (SELECT COUNT(*)::bigint FROM contest_problems cp WHERE cp.contest_id = c.id) AS problem_count,
            c.created_at
        FROM contests c
        LEFT JOIN users u ON u.id = c.created_by
        WHERE c.id = $1
        "#,
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row.map(ContestDbRow::into_row))
}

/// Update a contest inside an existing transaction (for atomic asset reference sync).
pub async fn update_contest_tx(
    tx: &mut Transaction<'_, Postgres>,
    id: i64,
    input: UpdateContestInput<'_>,
) -> Result<Option<ContestRow>, sqlx::Error> {
    let Some(existing) = get_contest_by_id_tx(tx, id).await? else {
        return Ok(None);
    };
    let existing_pwd: Option<String> =
        sqlx::query_scalar("SELECT password_hash FROM contests WHERE id = $1")
            .bind(id)
            .fetch_optional(&mut **tx)
            .await?
            .flatten();
    let next_pwd = match input.password_hash {
        Some(v) => v.map(str::to_string),
        None => existing_pwd,
    };
    let next_langs = match input.allowed_language_ids {
        Some(v) => v.map(|s| s.to_vec()),
        None => existing.allowed_language_ids.clone(),
    };
    let next_rule = input.scoring_rule.unwrap_or(existing.scoring_rule);
    let next_rule_config = input.rule_config.unwrap_or(&existing.rule_config);
    let rule_json =
        serde_json::to_value(next_rule_config).unwrap_or_else(|_| serde_json::json!({}));

    sqlx::query(
        r#"
        UPDATE contests
        SET
            title = $2,
            description_md = $3,
            start_at = $4,
            end_at = $5,
            scoring_rule = $6,
            rule_config = $7,
            is_public = $8,
            password_hash = $9,
            freeze_minutes = $10,
            is_rated = $11,
            hide_other_submissions = $12,
            allowed_language_ids = $13,
            is_visible = $14
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(input.title.unwrap_or(&existing.title))
    .bind(input.description_md.unwrap_or(&existing.description_md))
    .bind(input.start_at.unwrap_or(existing.start_at))
    .bind(input.end_at.unwrap_or(existing.end_at))
    .bind(next_rule)
    .bind(Json(rule_json))
    .bind(input.is_public.unwrap_or(existing.is_public))
    .bind(next_pwd)
    .bind(input.freeze_minutes.unwrap_or(existing.freeze_minutes))
    .bind(input.is_rated.unwrap_or(existing.is_rated))
    .bind(
        input
            .hide_other_submissions
            .unwrap_or(existing.hide_other_submissions),
    )
    .bind(next_langs)
    .bind(input.is_visible.unwrap_or(existing.is_visible))
    .execute(&mut **tx)
    .await?;
    get_contest_by_id_tx(tx, id).await
}

pub async fn delete_contest_tx(
    tx: &mut Transaction<'_, Postgres>,
    id: i64,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM contests WHERE id = $1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(res.rows_affected() > 0)
}
