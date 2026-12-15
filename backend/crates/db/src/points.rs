use crate::contests::{compute_scoreboard, get_contest_by_id};
use crate::search::like_pattern;
use crate::submissions::FinishedSubmissionMeta;
use chrono::{DateTime, Utc};
use hgoj_domain::{
    business_day_window_utc, evaluate_capabilities, growth_level_for, AppError,
    ContestVisibilityState, GrowthLevelInfo, MedalKind, PointReason, PointsCapabilities,
    PointsConfig, ScoringRule, UserRole,
};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use std::collections::BTreeMap;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct PointLedgerItem {
    pub id: i64,
    pub user_id: i64,
    pub delta_balance: i32,
    pub delta_lifetime: i32,
    pub balance_after: i32,
    pub lifetime_after: i32,
    pub reason: PointReason,
    pub ref_type: Option<String>,
    pub ref_id: Option<i64>,
    pub note: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow, ToSchema)]
pub struct AdminPointLedgerItem {
    pub id: i64,
    pub user_id: i64,
    pub username: String,
    pub nickname: String,
    pub delta_balance: i32,
    pub delta_lifetime: i32,
    pub balance_after: i32,
    pub lifetime_after: i32,
    pub reason: PointReason,
    pub ref_type: Option<String>,
    pub ref_id: Option<i64>,
    pub operator_id: Option<i64>,
    pub operator_username: Option<String>,
    pub note: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MyPointsSummaryResponse {
    pub enabled: bool,
    pub points_balance: i32,
    pub lifetime_points: i32,
    pub growth_level: GrowthLevelInfo,
    pub today_practice_earned: i32,
    pub daily_practice_cap: i32,
    pub daily_bonus_claimed: bool,
    pub daily_first_ac_bonus: i32,
    pub capabilities: PointsCapabilities,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AdminAdjustMode {
    /// Increase both balance and lifetime points (e.g. bonus / activity reward)
    Grant,
    /// Deduct balance only without affecting lifetime points (e.g. redemption / spend)
    Spend,
    /// Deduct both balance and lifetime points (e.g. cheating penalty)
    Penalty,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GrantContestPointsResponse {
    pub contest_id: i64,
    pub rewarded_users: usize,
    pub total_points_granted: i64,
    pub granted_at: DateTime<Utc>,
}

/// Per-user merged award summary returned alongside `GrantContestPointsResponse` for notifications.
#[derive(Debug, Clone)]
pub struct ContestUserPointAward {
    pub user_id: i64,
    pub total_points: i32,
}

#[derive(Debug, Clone)]
pub struct GrantContestPointsOutcome {
    pub response: GrantContestPointsResponse,
    pub contest_title: String,
    pub awards: Vec<ContestUserPointAward>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ClawbackPointsResponse {
    pub user_id: i64,
    pub clawed_balance: i32,
    pub clawed_lifetime: i32,
    pub balance_after: i32,
    pub lifetime_after: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BackfillPointsResponse {
    pub affected_users: usize,
    pub awarded_entries: usize,
    pub total_points_granted: i64,
}

pub struct LedgerEntryInput<'a> {
    pub user_id: i64,
    pub delta_balance: i32,
    pub delta_lifetime: i32,
    pub reason: PointReason,
    pub ref_type: Option<&'a str>,
    pub ref_id: Option<i64>,
    pub idempotency_key: Option<&'a str>,
    pub operator_id: Option<i64>,
    pub note: &'a str,
    pub strict_balance_check: bool,
}

pub struct AppliedLedgerResult {
    pub ledger_id: i64,
    pub delta_balance: i32,
    pub delta_lifetime: i32,
    pub balance_after: i32,
    pub lifetime_after: i32,
}

pub async fn get_points_config(pool: &PgPool) -> Result<PointsConfig, sqlx::Error> {
    let row: Option<(serde_json::Value,)> =
        sqlx::query_as("SELECT value FROM settings WHERE key = 'site.points_config'")
            .fetch_optional(pool)
            .await?;
    Ok(match row {
        Some((val,)) => PointsConfig::from_json_with_defaults(&val),
        None => PointsConfig::default(),
    })
}

pub async fn update_points_config(
    pool: &PgPool,
    cfg: &PointsConfig,
) -> Result<PointsConfig, sqlx::Error> {
    let val = serde_json::to_value(cfg).unwrap_or_else(|_| serde_json::json!({}));
    sqlx::query(
        r#"
        INSERT INTO settings (key, value, updated_at)
        VALUES ('site.points_config', $1, now())
        ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value, updated_at = now()
        "#,
    )
    .bind(val)
    .execute(pool)
    .await?;
    get_points_config(pool).await
}

/// Core atomic ledger primitive: acquires row lock on `users`, enforces idempotency key & balance rules,
/// appends an immutable row to `point_ledger`, and updates `users.{points_balance, lifetime_points}`.
pub async fn apply_ledger_entry_tx(
    tx: &mut Transaction<'_, Postgres>,
    input: LedgerEntryInput<'_>,
) -> Result<Option<AppliedLedgerResult>, AppError> {
    let user_bal: Option<(i32, i32)> = sqlx::query_as(
        "SELECT points_balance, lifetime_points FROM users WHERE id = $1 FOR UPDATE",
    )
    .bind(input.user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| AppError::Internal(format!("lock user balance: {e}")))?;

    let (cur_bal, cur_life) = user_bal.ok_or_else(|| AppError::not_found("目标用户不存在"))?;

    if input.strict_balance_check && cur_bal + input.delta_balance < 0 {
        return Err(AppError::bad_request(
            "insufficient_points",
            "可用积分余额不足",
        ));
    }

    let new_bal = (cur_bal + input.delta_balance).max(0);
    let new_life = (cur_life + input.delta_lifetime).max(0);
    let actual_db = new_bal - cur_bal;
    let actual_dl = new_life - cur_life;

    if actual_db == 0 && actual_dl == 0 {
        return Ok(None);
    }

    let inserted: Option<(i64,)> = sqlx::query_as(
        r#"
        INSERT INTO point_ledger (
            user_id, delta_balance, delta_lifetime, balance_after, lifetime_after,
            reason, ref_type, ref_id, idempotency_key, operator_id, note
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        ON CONFLICT (idempotency_key) DO NOTHING
        RETURNING id
        "#,
    )
    .bind(input.user_id)
    .bind(actual_db)
    .bind(actual_dl)
    .bind(new_bal)
    .bind(new_life)
    .bind(input.reason)
    .bind(input.ref_type)
    .bind(input.ref_id)
    .bind(input.idempotency_key)
    .bind(input.operator_id)
    .bind(input.note.trim())
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| AppError::Internal(format!("insert point ledger: {e}")))?;

    let Some((ledger_id,)) = inserted else {
        return Ok(None);
    };

    sqlx::query("UPDATE users SET points_balance = $2, lifetime_points = $3 WHERE id = $1")
        .bind(input.user_id)
        .bind(new_bal)
        .bind(new_life)
        .execute(&mut **tx)
        .await
        .map_err(|e| AppError::Internal(format!("update user points: {e}")))?;

    Ok(Some(AppliedLedgerResult {
        ledger_id,
        delta_balance: actual_db,
        delta_lifetime: actual_dl,
        balance_after: new_bal,
        lifetime_after: new_life,
    }))
}

/// Fault-isolated post-AC points hook called from `judge_hub.rs` after `finish_submission` commits.
/// Enforces visible-problem check, traditional OI hidden-feedback guard, daily practice cap,
/// lifetime first-AC idempotency, and UTC+8 daily first-AC bonus.
pub async fn award_submission_ac_points(
    pool: &PgPool,
    meta: &FinishedSubmissionMeta,
    submission_id: i64,
) -> Result<(), AppError> {
    if meta.virtual_round_id.is_some() {
        return Ok(());
    }
    let cfg = get_points_config(pool)
        .await
        .map_err(|e| AppError::Internal(format!("load points config: {e}")))?;
    if !cfg.enabled {
        return Ok(());
    }

    let prob: Option<(bool, i16)> =
        sqlx::query_as("SELECT is_visible, difficulty FROM problems WHERE id = $1")
            .bind(meta.problem_id)
            .fetch_optional(pool)
            .await
            .map_err(|e| AppError::Internal(format!("load problem visibility: {e}")))?;
    let Some((is_visible, difficulty)) = prob else {
        return Ok(());
    };
    if !is_visible {
        return Ok(());
    }

    let now = Utc::now();
    // Anti-side-channel guardrail: do NOT award immediate AC points while a Traditional OI contest
    // is hiding judge feedback, otherwise contestants could inspect their ledger to infer AC.
    if let Some(cid) = meta.contest_id {
        if let Some(contest) = get_contest_by_id(pool, cid, true, None)
            .await
            .map_err(|e| AppError::Internal(format!("load contest for points guard: {e}")))?
        {
            let vis = ContestVisibilityState::evaluate(
                contest.scoring_rule,
                &contest.rule_config,
                contest.start_at,
                contest.end_at,
                contest.freeze_minutes,
                contest.unfrozen_at,
                now,
            );
            if vis.is_oi_feedback_hidden {
                return Ok(());
            }
        }
    }

    let (day_label, day_start_utc) = business_day_window_utc(now);
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(format!("points tx begin: {e}")))?;

    // Lock user row upfront so daily cap computation is strictly serialized per user.
    let _: Option<(i32,)> =
        sqlx::query_as("SELECT points_balance FROM users WHERE id = $1 FOR UPDATE")
            .bind(meta.user_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| AppError::Internal(format!("lock user for ac points: {e}")))?;

    if meta.newly_solved && cfg.daily_practice_cap > 0 {
        let base_pts = cfg.points_for_difficulty(difficulty);
        if base_pts > 0 {
            let (today_earned,): (i64,) = sqlx::query_as(
                r#"
                SELECT COALESCE(SUM(delta_balance), 0)::bigint
                FROM point_ledger
                WHERE user_id = $1
                  AND reason = 'problem_first_ac'
                  AND created_at >= $2
                "#,
            )
            .bind(meta.user_id)
            .bind(day_start_utc)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| AppError::Internal(format!("query today practice earned: {e}")))?;

            let remaining = (cfg.daily_practice_cap as i64 - today_earned).max(0) as i32;
            let award = base_pts.min(remaining);
            if award > 0 {
                let idem_key = format!("first_ac:{}:{}", meta.user_id, meta.problem_id);
                let _ = apply_ledger_entry_tx(
                    &mut tx,
                    LedgerEntryInput {
                        user_id: meta.user_id,
                        delta_balance: award,
                        delta_lifetime: award,
                        reason: PointReason::ProblemFirstAc,
                        ref_type: Some("problem"),
                        ref_id: Some(meta.problem_id),
                        idempotency_key: Some(&idem_key),
                        operator_id: None,
                        note: "",
                        strict_balance_check: false,
                    },
                )
                .await?;
            }
        }
    }

    if cfg.daily_first_ac_bonus > 0 {
        let daily_key = format!("daily_ac:{}:{}", meta.user_id, day_label);
        let _ = apply_ledger_entry_tx(
            &mut tx,
            LedgerEntryInput {
                user_id: meta.user_id,
                delta_balance: cfg.daily_first_ac_bonus,
                delta_lifetime: cfg.daily_first_ac_bonus,
                reason: PointReason::DailyFirstAc,
                ref_type: Some("submission"),
                ref_id: Some(submission_id),
                idempotency_key: Some(&daily_key),
                operator_id: None,
                note: &day_label,
                strict_balance_check: false,
            },
        )
        .await?;
    }

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(format!("points tx commit: {e}")))?;
    Ok(())
}

pub async fn get_user_points_summary(
    pool: &PgPool,
    user_id: i64,
    role: UserRole,
) -> Result<MyPointsSummaryResponse, AppError> {
    let cfg = get_points_config(pool)
        .await
        .map_err(|e| AppError::Internal(format!("load points config: {e}")))?;
    let site = crate::settings::get_site_settings(pool)
        .await
        .map_err(|e| AppError::Internal(format!("load site settings: {e}")))?;
    let user_row: Option<(i32, i32, bool)> = sqlx::query_as(
        "SELECT points_balance, lifetime_points, email_verified FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("load user points: {e}")))?;
    let (points_balance, lifetime_points, email_verified) =
        user_row.ok_or_else(|| AppError::not_found("用户不存在"))?;

    let (day_label, day_start_utc) = business_day_window_utc(Utc::now());
    let (today_earned,): (i64,) = sqlx::query_as(
        r#"
        SELECT COALESCE(SUM(delta_balance), 0)::bigint
        FROM point_ledger
        WHERE user_id = $1
          AND reason = 'problem_first_ac'
          AND created_at >= $2
        "#,
    )
    .bind(user_id)
    .bind(day_start_utc)
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::Internal(format!("load today earned: {e}")))?;

    let daily_key = format!("daily_ac:{}:{}", user_id, day_label);
    let (daily_bonus_claimed,): (bool,) =
        sqlx::query_as("SELECT EXISTS(SELECT 1 FROM point_ledger WHERE idempotency_key = $1)")
            .bind(&daily_key)
            .fetch_one(pool)
            .await
            .map_err(|e| AppError::Internal(format!("check daily bonus: {e}")))?;

    let email_restricted =
        site.email_verification_required && !email_verified && !role.is_teacher_or_admin();

    Ok(MyPointsSummaryResponse {
        enabled: cfg.enabled,
        points_balance,
        lifetime_points,
        growth_level: growth_level_for(lifetime_points),
        today_practice_earned: today_earned as i32,
        daily_practice_cap: cfg.daily_practice_cap,
        daily_bonus_claimed,
        daily_first_ac_bonus: cfg.daily_first_ac_bonus,
        capabilities: evaluate_capabilities(&cfg, lifetime_points, role)
            .with_email_restriction(email_restricted),
    })
}

pub async fn list_user_point_ledger(
    pool: &PgPool,
    user_id: i64,
    reason: Option<PointReason>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<PointLedgerItem>, i64), sqlx::Error> {
    let offset = (page - 1).max(0) * page_size;
    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM point_ledger
        WHERE user_id = $1
          AND ($2::point_reason IS NULL OR reason = $2)
        "#,
    )
    .bind(user_id)
    .bind(reason)
    .fetch_one(pool)
    .await?;

    let items = sqlx::query_as::<_, PointLedgerItem>(
        r#"
        SELECT
            id, user_id, delta_balance, delta_lifetime, balance_after, lifetime_after,
            reason, ref_type, ref_id, note, created_at
        FROM point_ledger
        WHERE user_id = $1
          AND ($2::point_reason IS NULL OR reason = $2)
        ORDER BY created_at DESC, id DESC
        LIMIT $3 OFFSET $4
        "#,
    )
    .bind(user_id)
    .bind(reason)
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok((items, total))
}

pub async fn admin_list_point_ledger(
    pool: &PgPool,
    user_id: Option<i64>,
    q: Option<&str>,
    reason: Option<PointReason>,
    page: i64,
    page_size: i64,
) -> Result<(Vec<AdminPointLedgerItem>, i64), sqlx::Error> {
    let offset = (page - 1).max(0) * page_size;
    let pattern = q.map(str::trim).filter(|s| !s.is_empty()).map(like_pattern);

    let (total,): (i64,) = sqlx::query_as(
        r#"
        SELECT COUNT(*)
        FROM point_ledger pl
        JOIN users u ON u.id = pl.user_id
        WHERE ($1::bigint IS NULL OR pl.user_id = $1)
          AND ($2::point_reason IS NULL OR pl.reason = $2)
          AND (
              $3::text IS NULL
              OR u.username::text ILIKE $3
              OR u.nickname ILIKE $3
              OR pl.note ILIKE $3
          )
        "#,
    )
    .bind(user_id)
    .bind(reason)
    .bind(pattern.as_deref())
    .fetch_one(pool)
    .await?;

    let items = sqlx::query_as::<_, AdminPointLedgerItem>(
        r#"
        SELECT
            pl.id,
            pl.user_id,
            u.username::text AS username,
            u.nickname,
            pl.delta_balance,
            pl.delta_lifetime,
            pl.balance_after,
            pl.lifetime_after,
            pl.reason,
            pl.ref_type,
            pl.ref_id,
            pl.operator_id,
            op.username::text AS operator_username,
            pl.note,
            pl.created_at
        FROM point_ledger pl
        JOIN users u ON u.id = pl.user_id
        LEFT JOIN users op ON op.id = pl.operator_id
        WHERE ($1::bigint IS NULL OR pl.user_id = $1)
          AND ($2::point_reason IS NULL OR pl.reason = $2)
          AND (
              $3::text IS NULL
              OR u.username::text ILIKE $3
              OR u.nickname ILIKE $3
              OR pl.note ILIKE $3
          )
        ORDER BY pl.created_at DESC, pl.id DESC
        LIMIT $4 OFFSET $5
        "#,
    )
    .bind(user_id)
    .bind(reason)
    .bind(pattern.as_deref())
    .bind(page_size)
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok((items, total))
}

pub async fn admin_adjust_user_points(
    pool: &PgPool,
    user_id: i64,
    mode: AdminAdjustMode,
    amount: i32,
    note: &str,
    operator_id: i64,
) -> Result<AdminPointLedgerItem, AppError> {
    if !(1..=100_000).contains(&amount) {
        return Err(AppError::validation("调账分值须在 1 到 100000 之间", None));
    }
    let clean_note = note.trim();
    if clean_note.is_empty() || clean_note.chars().count() > 200 {
        return Err(AppError::validation(
            "调账原因不能为空且不超过 200 字符",
            None,
        ));
    }

    let (delta_balance, delta_lifetime, reason, strict) = match mode {
        AdminAdjustMode::Grant => (amount, amount, PointReason::AdminGrant, false),
        AdminAdjustMode::Spend => (-amount, 0, PointReason::AdminSpend, true),
        AdminAdjustMode::Penalty => (-amount, -amount, PointReason::AdminPenalty, false),
    };

    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(format!("adjust tx begin: {e}")))?;

    let applied = apply_ledger_entry_tx(
        &mut tx,
        LedgerEntryInput {
            user_id,
            delta_balance,
            delta_lifetime,
            reason,
            ref_type: Some("admin"),
            ref_id: None,
            idempotency_key: None,
            operator_id: Some(operator_id),
            note: clean_note,
            strict_balance_check: strict,
        },
    )
    .await?
    .ok_or_else(|| {
        AppError::bad_request(
            "nothing_to_clawback",
            "目标用户余额与成长值均为 0，无可扣减积分",
        )
    })?;

    let row = sqlx::query_as::<_, AdminPointLedgerItem>(
        r#"
        SELECT
            pl.id,
            pl.user_id,
            u.username::text AS username,
            u.nickname,
            pl.delta_balance,
            pl.delta_lifetime,
            pl.balance_after,
            pl.lifetime_after,
            pl.reason,
            pl.ref_type,
            pl.ref_id,
            pl.operator_id,
            op.username::text AS operator_username,
            pl.note,
            pl.created_at
        FROM point_ledger pl
        JOIN users u ON u.id = pl.user_id
        LEFT JOIN users op ON op.id = pl.operator_id
        WHERE pl.id = $1
        "#,
    )
    .bind(applied.ledger_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("load adjusted ledger row: {e}")))?;

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(format!("adjust tx commit: {e}")))?;

    Ok(row)
}

/// Idempotently grant participation + medal points for an ended, unfrozen contest (Admin only).
pub async fn grant_contest_points(
    pool: &PgPool,
    contest_id: i64,
    operator_id: i64,
) -> Result<GrantContestPointsResponse, AppError> {
    Ok(
        grant_contest_points_with_awards(pool, contest_id, operator_id)
            .await?
            .response,
    )
}

/// Same as `grant_contest_points`, additionally returning merged per-user award totals for notifications.
pub async fn grant_contest_points_with_awards(
    pool: &PgPool,
    contest_id: i64,
    operator_id: i64,
) -> Result<GrantContestPointsOutcome, AppError> {
    let cfg = get_points_config(pool)
        .await
        .map_err(|e| AppError::Internal(format!("load points config: {e}")))?;
    if !cfg.enabled {
        return Err(AppError::bad_request(
            "points_disabled",
            "全站积分系统已关闭，请先在积分管理中开启",
        ));
    }

    let contest = get_contest_by_id(pool, contest_id, true, None)
        .await
        .map_err(|e| AppError::Internal(format!("load contest: {e}")))?
        .ok_or_else(|| AppError::not_found("比赛不存在"))?;

    let now = Utc::now();
    if now <= contest.end_at {
        return Err(AppError::bad_request(
            "contest_not_ended",
            "比赛尚未结束，暂不可发放竞赛积分",
        ));
    }
    let vis = ContestVisibilityState::evaluate(
        contest.scoring_rule,
        &contest.rule_config,
        contest.start_at,
        contest.end_at,
        contest.freeze_minutes,
        contest.unfrozen_at,
        now,
    );
    if vis.is_contest_frozen {
        return Err(AppError::bad_request(
            "contest_still_frozen",
            "该比赛仍处于封榜状态，请先解榜后再发放竞赛积分",
        ));
    }

    let board = compute_scoreboard(pool, &contest, true, false)
        .await
        .map_err(|e| AppError::Internal(format!("compute scoreboard for points: {e}")))?;

    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(format!("grant contest points tx begin: {e}")))?;

    let mut rewarded_users: usize = 0;
    let mut total_points_granted: i64 = 0;
    let mut awards: Vec<ContestUserPointAward> = Vec::new();

    for row in &board.rows {
        if row.is_starred || row.is_disqualified || row.rank <= 0 {
            continue;
        }
        let has_positive = match contest.scoring_rule {
            ScoringRule::Acm => row.solved_count > 0,
            ScoringRule::Leetcode | ScoringRule::Oi => {
                row.total_score > 0.0 || row.solved_count > 0
            }
        };
        if !has_positive {
            continue;
        }

        let mut user_total: i32 = 0;
        if cfg.contest_participation_bonus > 0 {
            let key = format!("contest_participate:{}:{}", contest_id, row.user_id);
            if let Some(res) = apply_ledger_entry_tx(
                &mut tx,
                LedgerEntryInput {
                    user_id: row.user_id,
                    delta_balance: cfg.contest_participation_bonus,
                    delta_lifetime: cfg.contest_participation_bonus,
                    reason: PointReason::ContestParticipation,
                    ref_type: Some("contest"),
                    ref_id: Some(contest_id),
                    idempotency_key: Some(&key),
                    operator_id: Some(operator_id),
                    note: &contest.title,
                    strict_balance_check: false,
                },
            )
            .await?
            {
                user_total += res.delta_balance;
                total_points_granted += res.delta_balance as i64;
            }
        }

        let medal_bonus = match row.medal {
            Some(MedalKind::Gold) => cfg.contest_gold_bonus,
            Some(MedalKind::Silver) => cfg.contest_silver_bonus,
            Some(MedalKind::Bronze) => cfg.contest_bronze_bonus,
            None => 0,
        };
        if medal_bonus > 0 {
            let key = format!("contest_medal:{}:{}", contest_id, row.user_id);
            let medal_note = format!("{} ({:?})", contest.title, row.medal.unwrap());
            if let Some(res) = apply_ledger_entry_tx(
                &mut tx,
                LedgerEntryInput {
                    user_id: row.user_id,
                    delta_balance: medal_bonus,
                    delta_lifetime: medal_bonus,
                    reason: PointReason::ContestMedal,
                    ref_type: Some("contest"),
                    ref_id: Some(contest_id),
                    idempotency_key: Some(&key),
                    operator_id: Some(operator_id),
                    note: &medal_note,
                    strict_balance_check: false,
                },
            )
            .await?
            {
                user_total += res.delta_balance;
                total_points_granted += res.delta_balance as i64;
            }
        }

        if user_total > 0 {
            rewarded_users += 1;
            awards.push(ContestUserPointAward {
                user_id: row.user_id,
                total_points: user_total,
            });
        }
    }

    sqlx::query("UPDATE contests SET points_granted_at = $2 WHERE id = $1")
        .bind(contest_id)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(|e| AppError::Internal(format!("mark contest points_granted_at: {e}")))?;

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(format!("grant contest points tx commit: {e}")))?;

    Ok(GrantContestPointsOutcome {
        response: GrantContestPointsResponse {
            contest_id,
            rewarded_users,
            total_points_granted,
            granted_at: now,
        },
        contest_title: contest.title,
        awards,
    })
}

pub async fn clawback_problem_ac_points(
    pool: &PgPool,
    user_id: i64,
    problem_id: i64,
    extra_penalty: i32,
    note: &str,
    operator_id: i64,
) -> Result<ClawbackPointsResponse, AppError> {
    if !(0..=10_000).contains(&extra_penalty) {
        return Err(AppError::validation(
            "追加惩罚分值须在 0 到 10000 之间",
            None,
        ));
    }
    let orig_key = format!("first_ac:{}:{}", user_id, problem_id);
    let claw_key = format!("clawback:first_ac:{}:{}", user_id, problem_id);

    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(format!("clawback tx begin: {e}")))?;

    let (already_done,): (bool,) =
        sqlx::query_as("SELECT EXISTS(SELECT 1 FROM point_ledger WHERE idempotency_key = $1)")
            .bind(&claw_key)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| AppError::Internal(format!("check clawback key: {e}")))?;
    if already_done {
        return Err(AppError::Conflict {
            code: "already_clawed_back",
            message: "该用户该题的积分已被追回，请勿重复操作".into(),
        });
    }

    let orig_pts: Option<(i32,)> =
        sqlx::query_as("SELECT delta_balance FROM point_ledger WHERE idempotency_key = $1")
            .bind(&orig_key)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|e| AppError::Internal(format!("find orig first_ac: {e}")))?;
    let total_deduct = orig_pts.map(|(v,)| v.max(0)).unwrap_or(0) + extra_penalty;
    if total_deduct <= 0 {
        return Err(AppError::bad_request(
            "nothing_to_clawback",
            "该用户未在该题获得过积分且未设置追加惩罚分",
        ));
    }

    let final_note = if note.trim().is_empty() {
        format!("Problem #{} plagiarism clawback", problem_id)
    } else {
        note.trim().to_string()
    };

    let res = apply_ledger_entry_tx(
        &mut tx,
        LedgerEntryInput {
            user_id,
            delta_balance: -total_deduct,
            delta_lifetime: -total_deduct,
            reason: PointReason::PlagiarismClawback,
            ref_type: Some("problem"),
            ref_id: Some(problem_id),
            idempotency_key: Some(&claw_key),
            operator_id: Some(operator_id),
            note: &final_note,
            strict_balance_check: false,
        },
    )
    .await?
    .ok_or_else(|| {
        AppError::bad_request(
            "nothing_to_clawback",
            "目标用户余额与成长值均为 0，无可追回积分",
        )
    })?;

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(format!("clawback tx commit: {e}")))?;

    Ok(ClawbackPointsResponse {
        user_id,
        clawed_balance: -res.delta_balance,
        clawed_lifetime: -res.delta_lifetime,
        balance_after: res.balance_after,
        lifetime_after: res.lifetime_after,
    })
}

pub async fn clawback_contest_points(
    pool: &PgPool,
    contest_id: i64,
    user_id: i64,
    extra_penalty: i32,
    note: &str,
    operator_id: i64,
) -> Result<ClawbackPointsResponse, AppError> {
    if !(0..=10_000).contains(&extra_penalty) {
        return Err(AppError::validation(
            "追加惩罚分值须在 0 到 10000 之间",
            None,
        ));
    }
    let part_key = format!("contest_participate:{}:{}", contest_id, user_id);
    let medal_key = format!("contest_medal:{}:{}", contest_id, user_id);
    let claw_key = format!("clawback:contest:{}:{}", contest_id, user_id);

    let mut tx = pool
        .begin()
        .await
        .map_err(|e| AppError::Internal(format!("contest clawback tx begin: {e}")))?;

    let (already_done,): (bool,) =
        sqlx::query_as("SELECT EXISTS(SELECT 1 FROM point_ledger WHERE idempotency_key = $1)")
            .bind(&claw_key)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| AppError::Internal(format!("check contest clawback key: {e}")))?;
    if already_done {
        return Err(AppError::Conflict {
            code: "already_clawed_back",
            message: "该用户本场比赛的积分已被追回".into(),
        });
    }

    let (orig_sum,): (i64,) = sqlx::query_as(
        "SELECT COALESCE(SUM(delta_balance), 0)::bigint FROM point_ledger WHERE idempotency_key IN ($1, $2)",
    )
    .bind(&part_key)
    .bind(&medal_key)
    .fetch_one(&mut *tx)
    .await
    .map_err(|e| AppError::Internal(format!("sum contest orig points: {e}")))?;

    let total_deduct = (orig_sum.max(0) as i32) + extra_penalty;
    if total_deduct <= 0 {
        return Err(AppError::bad_request(
            "nothing_to_clawback",
            "该用户未在本场比赛获得过积分且未设置追加惩罚分",
        ));
    }

    let final_note = if note.trim().is_empty() {
        format!("Contest #{} DQ clawback", contest_id)
    } else {
        note.trim().to_string()
    };

    let res = apply_ledger_entry_tx(
        &mut tx,
        LedgerEntryInput {
            user_id,
            delta_balance: -total_deduct,
            delta_lifetime: -total_deduct,
            reason: PointReason::ContestDqClawback,
            ref_type: Some("contest"),
            ref_id: Some(contest_id),
            idempotency_key: Some(&claw_key),
            operator_id: Some(operator_id),
            note: &final_note,
            strict_balance_check: false,
        },
    )
    .await?
    .ok_or_else(|| {
        AppError::bad_request(
            "nothing_to_clawback",
            "目标用户余额与成长值均为 0，无可追回积分",
        )
    })?;

    tx.commit()
        .await
        .map_err(|e| AppError::Internal(format!("contest clawback tx commit: {e}")))?;

    Ok(ClawbackPointsResponse {
        user_id,
        clawed_balance: -res.delta_balance,
        clawed_lifetime: -res.delta_lifetime,
        balance_after: res.balance_after,
        lifetime_after: res.lifetime_after,
    })
}

/// Idempotently backfill first-AC points for historical solved visible problems (Admin only).
pub async fn backfill_historical_ac_points(
    pool: &PgPool,
    operator_id: i64,
) -> Result<BackfillPointsResponse, AppError> {
    let cfg = get_points_config(pool)
        .await
        .map_err(|e| AppError::Internal(format!("load points config: {e}")))?;

    let rows: Vec<(i64, i64, i16)> = sqlx::query_as(
        r#"
        SELECT ups.user_id, ups.problem_id, p.difficulty
        FROM user_problem_status ups
        JOIN problems p ON p.id = ups.problem_id
        JOIN users u ON u.id = ups.user_id
        WHERE ups.status = 'solved'
          AND p.is_visible = true
          AND u.is_active = true
          AND NOT EXISTS (
              SELECT 1 FROM point_ledger pl
              WHERE pl.idempotency_key = ('first_ac:' || ups.user_id::text || ':' || ups.problem_id::text)
          )
        ORDER BY ups.user_id ASC, ups.problem_id ASC
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Internal(format!("load backfill candidates: {e}")))?;

    let mut by_user: BTreeMap<i64, Vec<(i64, i16)>> = BTreeMap::new();
    for (uid, pid, diff) in rows {
        by_user.entry(uid).or_default().push((pid, diff));
    }

    let mut affected_users: usize = 0;
    let mut awarded_entries: usize = 0;
    let mut total_points_granted: i64 = 0;

    for (uid, probs) in by_user {
        let mut tx = pool
            .begin()
            .await
            .map_err(|e| AppError::Internal(format!("backfill tx begin: {e}")))?;
        let mut user_got = false;
        for (pid, diff) in probs {
            let pts = cfg.points_for_difficulty(diff);
            if pts <= 0 {
                continue;
            }
            let key = format!("first_ac:{}:{}", uid, pid);
            if let Some(res) = apply_ledger_entry_tx(
                &mut tx,
                LedgerEntryInput {
                    user_id: uid,
                    delta_balance: pts,
                    delta_lifetime: pts,
                    reason: PointReason::HistoricalBackfill,
                    ref_type: Some("problem"),
                    ref_id: Some(pid),
                    idempotency_key: Some(&key),
                    operator_id: Some(operator_id),
                    note: "Historical AC backfill",
                    strict_balance_check: false,
                },
            )
            .await?
            {
                user_got = true;
                awarded_entries += 1;
                total_points_granted += res.delta_balance as i64;
            }
        }
        tx.commit()
            .await
            .map_err(|e| AppError::Internal(format!("backfill tx commit: {e}")))?;
        if user_got {
            affected_users += 1;
        }
    }

    Ok(BackfillPointsResponse {
        affected_users,
        awarded_entries,
        total_points_granted,
    })
}
