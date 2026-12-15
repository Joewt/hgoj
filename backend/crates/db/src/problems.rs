use crate::models::{DifficultyProgressItem, ProblemRow, ProblemStatsResponse, ProblemSummaryRow};
use crate::search::like_pattern;
use crate::taxonomy::{
    is_problem_favorited, load_banks_map, load_tags_for_problems, replace_problem_tags_tx,
};
use hgoj_domain::{
    ProblemSample, DIFFICULTY_EASY, DIFFICULTY_HARD, DIFFICULTY_INTRO, DIFFICULTY_MEDIUM,
    DIFFICULTY_UNRATED,
};
use sqlx::{PgPool, Postgres, Transaction};
use std::collections::BTreeMap;

pub struct CreateProblemInput<'a> {
    pub title: &'a str,
    pub statement_md: &'a str,
    pub input_md: &'a str,
    pub output_md: &'a str,
    pub sample_input: &'a str,
    pub sample_output: &'a str,
    pub samples: Option<&'a [ProblemSample]>,
    pub hint_md: &'a str,
    pub source: Option<&'a str>,
    pub difficulty: i16,
    pub bank_id: Option<i64>,
    pub tag_ids: &'a [i64],
    pub time_limit_ms: i32,
    pub memory_limit_kb: i32,
    pub is_special_judge: bool,
    pub is_visible: bool,
    pub created_by: Option<i64>,
}

pub struct UpdateProblemInput<'a> {
    pub title: Option<&'a str>,
    pub statement_md: Option<&'a str>,
    pub input_md: Option<&'a str>,
    pub output_md: Option<&'a str>,
    pub sample_input: Option<&'a str>,
    pub sample_output: Option<&'a str>,
    pub samples: Option<&'a [ProblemSample]>,
    pub hint_md: Option<&'a str>,
    pub source: Option<Option<&'a str>>,
    pub difficulty: Option<i16>,
    pub bank_id: Option<Option<i64>>,
    pub tag_ids: Option<&'a [i64]>,
    pub time_limit_ms: Option<i32>,
    pub memory_limit_kb: Option<i32>,
    pub is_special_judge: Option<bool>,
    pub is_visible: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct ProblemListFilter<'a> {
    pub include_hidden: bool,
    pub query: Option<&'a str>,
    pub bank_slug: Option<&'a str>,
    pub difficulties: Vec<i16>,
    pub tag_slugs: Vec<String>,
    pub tag_mode_or: bool,
    /// "todo" | "attempted" | "solved"
    pub status: Option<&'a str>,
    pub list_id: Option<i64>,
    pub favorite_only: bool,
    /// "id" | "difficulty" | "ac_rate" | "submissions" | "accepted"
    pub sort: &'a str,
    pub order_desc: bool,
    pub viewer_user_id: Option<i64>,
    pub created_by: Option<i64>,
    pub page: i64,
    pub page_size: i64,
}

pub struct BatchUpdateProblemsInput<'a> {
    pub problem_ids: &'a [i64],
    pub bank_id: Option<Option<i64>>,
    pub difficulty: Option<i16>,
    pub is_visible: Option<bool>,
    pub add_tag_ids: Option<&'a [i64]>,
    pub remove_tag_ids: Option<&'a [i64]>,
    pub replace_tag_ids: Option<&'a [i64]>,
}

fn build_order_clause(sort: &str, order_desc: bool) -> &'static str {
    match (sort, order_desc) {
        ("difficulty", false) => "p.difficulty ASC, p.id ASC",
        ("difficulty", true) => "p.difficulty DESC, p.id ASC",
        ("ac_rate", false) => {
            "CASE WHEN p.submission_count > 0 THEN p.accepted_count::float8 / p.submission_count::float8 ELSE 0.0 END ASC, p.id ASC"
        }
        ("ac_rate", true) => {
            "CASE WHEN p.submission_count > 0 THEN p.accepted_count::float8 / p.submission_count::float8 ELSE 0.0 END DESC, p.id ASC"
        }
        ("submissions", false) => "p.submission_count ASC, p.id ASC",
        ("submissions", true) => "p.submission_count DESC, p.id ASC",
        ("accepted", false) => "p.accepted_count ASC, p.id ASC",
        ("accepted", true) => "p.accepted_count DESC, p.id ASC",
        (_, true) => "p.id DESC",
        (_, false) => "p.id ASC",
    }
}

const FILTER_WHERE_CLAUSE: &str = r#"
    WHERE (
        $1
        OR p.is_visible = true
        OR (
            $12::bigint IS NOT NULL AND EXISTS (
                SELECT 1
                FROM homework_problems hp
                JOIN class_homeworks h ON h.id = hp.homework_id
                JOIN class_members cm ON cm.class_id = h.class_id
                WHERE hp.problem_id = p.id AND cm.user_id = $12
            )
        )
      )
      AND ($2::text IS NULL OR p.title ILIKE $2 OR COALESCE(p.source, '') ILIKE $2 OR CAST(p.id AS text) = $3)
      AND ($4::text IS NULL OR pb.slug = $4)
      AND ($5::smallint[] = '{}' OR p.difficulty = ANY($5))
      AND (
          $6::text[] = '{}'
          OR (
              $7 = true AND EXISTS (
                  SELECT 1 FROM problem_tags pt
                  JOIN tags t ON t.id = pt.tag_id
                  WHERE pt.problem_id = p.id AND t.slug = ANY($6)
              )
          )
          OR (
              $7 = false AND (
                  SELECT COUNT(DISTINCT t.slug)::int FROM problem_tags pt
                  JOIN tags t ON t.id = pt.tag_id
                  WHERE pt.problem_id = p.id AND t.slug = ANY($6)
              ) = $8
          )
      )
      AND (
          $9::text IS NULL
          OR ($9 = 'solved' AND ups.status = 'solved')
          OR ($9 = 'attempted' AND ups.status = 'attempted')
          OR ($9 = 'todo' AND ups.status IS NULL)
      )
      AND (
          $10::bigint IS NULL
          OR EXISTS (
              SELECT 1 FROM problem_list_items pli
              WHERE pli.list_id = $10 AND pli.problem_id = p.id
          )
      )
      AND (
          $11 = false
          OR (
              $12::bigint IS NOT NULL AND EXISTS (
                  SELECT 1
                  FROM problem_list_items fpli
                  JOIN problem_lists fpl ON fpl.id = fpli.list_id
                  WHERE fpl.owner_id = $12
                    AND fpl.is_default_favorite = true
                    AND fpli.problem_id = p.id
              )
          )
      )
      AND ($16::bigint IS NULL OR p.created_by = $16)
"#;

pub async fn list_problems(
    pool: &PgPool,
    filter: &ProblemListFilter<'_>,
) -> Result<(Vec<ProblemSummaryRow>, i64), sqlx::Error> {
    let offset = (filter.page - 1).max(0) * filter.page_size;
    let trimmed_q = filter.query.map(str::trim).filter(|s| !s.is_empty());
    let pattern = trimmed_q.map(like_pattern);
    let effective_status = if filter.viewer_user_id.is_some() {
        filter.status
    } else {
        None
    };
    let tag_count = filter.tag_slugs.len() as i32;

    let count_sql = format!(
        r#"
        SELECT COUNT(*)
        FROM problems p
        LEFT JOIN problem_banks pb ON pb.id = p.bank_id
        LEFT JOIN user_problem_status ups
            ON ups.problem_id = p.id AND ups.user_id = $12
        {FILTER_WHERE_CLAUSE}
        "#
    );

    let (total,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(count_sql.as_str()))
        .bind(filter.include_hidden)
        .bind(pattern.as_deref())
        .bind(trimmed_q)
        .bind(filter.bank_slug)
        .bind(&filter.difficulties)
        .bind(&filter.tag_slugs)
        .bind(filter.tag_mode_or)
        .bind(tag_count)
        .bind(effective_status)
        .bind(filter.list_id)
        .bind(filter.favorite_only)
        .bind(filter.viewer_user_id)
        .bind(None::<i64>)
        .bind(None::<i64>)
        .bind(None::<i64>)
        .bind(filter.created_by)
        .fetch_one(pool)
        .await?;

    let order_clause = build_order_clause(filter.sort, filter.order_desc);
    let list_sql = format!(
        r#"
        SELECT
            p.id,
            p.title,
            p.difficulty,
            p.bank_id,
            p.source,
            p.time_limit_ms,
            p.memory_limit_kb,
            p.is_special_judge,
            p.is_visible,
            p.test_case_count,
            p.accepted_count,
            p.submission_count,
            CASE
                WHEN $12::bigint IS NULL THEN 'none'
                WHEN ups.status = 'solved' THEN 'solved'
                WHEN ups.status = 'attempted' THEN 'attempted'
                ELSE 'none'
            END AS user_status,
            CASE
                WHEN $12::bigint IS NULL THEN false
                ELSE EXISTS (
                    SELECT 1
                    FROM problem_list_items fpli
                    JOIN problem_lists fpl ON fpl.id = fpli.list_id
                    WHERE fpl.owner_id = $12
                      AND fpl.is_default_favorite = true
                      AND fpli.problem_id = p.id
                )
            END AS is_favorited
        FROM problems p
        LEFT JOIN problem_banks pb ON pb.id = p.bank_id
        LEFT JOIN user_problem_status ups
            ON ups.problem_id = p.id AND ups.user_id = $12
        {FILTER_WHERE_CLAUSE}
        ORDER BY {order_clause}
        LIMIT $17 OFFSET $18
        "#
    );

    let mut items = sqlx::query_as::<_, ProblemSummaryRow>(sqlx::AssertSqlSafe(list_sql.as_str()))
        .bind(filter.include_hidden)
        .bind(pattern.as_deref())
        .bind(trimmed_q)
        .bind(filter.bank_slug)
        .bind(&filter.difficulties)
        .bind(&filter.tag_slugs)
        .bind(filter.tag_mode_or)
        .bind(tag_count)
        .bind(effective_status)
        .bind(filter.list_id)
        .bind(filter.favorite_only)
        .bind(filter.viewer_user_id)
        .bind(None::<i64>)
        .bind(None::<i64>)
        .bind(None::<i64>)
        .bind(filter.created_by)
        .bind(filter.page_size)
        .bind(offset)
        .fetch_all(pool)
        .await?;

    hydrate_problem_summaries(pool, &mut items).await?;
    Ok((items, total))
}

async fn hydrate_problem_summaries(
    pool: &PgPool,
    items: &mut [ProblemSummaryRow],
) -> Result<(), sqlx::Error> {
    if items.is_empty() {
        return Ok(());
    }
    let pids: Vec<i64> = items.iter().map(|i| i.id).collect();
    let mut bank_ids: Vec<i64> = items.iter().filter_map(|i| i.bank_id).collect();
    bank_ids.sort_unstable();
    bank_ids.dedup();

    let banks = load_banks_map(pool, &bank_ids).await?;
    let mut tags_map = load_tags_for_problems(pool, &pids).await?;

    for item in items {
        if let Some(bid) = item.bank_id {
            item.bank = banks.get(&bid).cloned();
        }
        item.tags = tags_map.remove(&item.id).unwrap_or_default();
    }
    Ok(())
}

async fn hydrate_problem_row(
    pool: &PgPool,
    row: &mut ProblemRow,
    viewer_user_id: Option<i64>,
) -> Result<(), sqlx::Error> {
    if let Some(bid) = row.bank_id {
        let banks = load_banks_map(pool, &[bid]).await?;
        row.bank = banks.get(&bid).cloned();
    }
    let mut tags_map = load_tags_for_problems(pool, &[row.id]).await?;
    row.tags = tags_map.remove(&row.id).unwrap_or_default();
    if let Some(uid) = viewer_user_id {
        row.is_favorited = is_problem_favorited(pool, uid, row.id).await?;
    }
    Ok(())
}

pub async fn pick_random_problem(
    pool: &PgPool,
    filter: &ProblemListFilter<'_>,
    exclude_solved: bool,
) -> Result<Option<i64>, sqlx::Error> {
    let trimmed_q = filter.query.map(str::trim).filter(|s| !s.is_empty());
    let pattern = trimmed_q.map(like_pattern);
    let effective_status = if filter.viewer_user_id.is_some() {
        filter.status
    } else {
        None
    };
    let tag_count = filter.tag_slugs.len() as i32;

    let sql = format!(
        r#"
        SELECT p.id
        FROM problems p
        LEFT JOIN problem_banks pb ON pb.id = p.bank_id
        LEFT JOIN user_problem_status ups
            ON ups.problem_id = p.id AND ups.user_id = $12
        {FILTER_WHERE_CLAUSE}
          AND (NOT $17 OR $12::bigint IS NULL OR ups.status IS DISTINCT FROM 'solved')
        ORDER BY random()
        LIMIT 1
        "#
    );

    let row: Option<(i64,)> = sqlx::query_as(sqlx::AssertSqlSafe(sql.as_str()))
        .bind(filter.include_hidden)
        .bind(pattern.as_deref())
        .bind(trimmed_q)
        .bind(filter.bank_slug)
        .bind(&filter.difficulties)
        .bind(&filter.tag_slugs)
        .bind(filter.tag_mode_or)
        .bind(tag_count)
        .bind(effective_status)
        .bind(filter.list_id)
        .bind(filter.favorite_only)
        .bind(filter.viewer_user_id)
        .bind(None::<i64>)
        .bind(None::<i64>)
        .bind(None::<i64>)
        .bind(filter.created_by)
        .bind(exclude_solved)
        .fetch_optional(pool)
        .await?;

    Ok(row.map(|(id,)| id))
}

pub async fn get_user_problem_stats(
    pool: &PgPool,
    bank_slug: Option<&str>,
    viewer_user_id: Option<i64>,
    include_hidden: bool,
) -> Result<ProblemStatsResponse, sqlx::Error> {
    let rows: Vec<(i16, i64, i64, i64)> = sqlx::query_as(
        r#"
        SELECT
            p.difficulty,
            COUNT(*)::bigint AS total,
            COUNT(*) FILTER (WHERE $2::bigint IS NOT NULL AND ups.status = 'solved')::bigint AS solved,
            COUNT(*) FILTER (WHERE $2::bigint IS NOT NULL AND ups.status = 'attempted')::bigint AS attempted
        FROM problems p
        LEFT JOIN problem_banks pb ON pb.id = p.bank_id
        LEFT JOIN user_problem_status ups
            ON ups.problem_id = p.id AND ups.user_id = $2
        WHERE ($3 OR p.is_visible = true)
          AND ($1::text IS NULL OR pb.slug = $1)
        GROUP BY p.difficulty
        ORDER BY p.difficulty ASC
        "#,
    )
    .bind(bank_slug)
    .bind(viewer_user_id)
    .bind(include_hidden)
    .fetch_all(pool)
    .await?;

    let mut buckets: BTreeMap<i16, DifficultyProgressItem> = BTreeMap::new();
    for d in [
        DIFFICULTY_UNRATED,
        DIFFICULTY_INTRO,
        DIFFICULTY_EASY,
        DIFFICULTY_MEDIUM,
        DIFFICULTY_HARD,
    ] {
        buckets.insert(
            d,
            DifficultyProgressItem {
                difficulty: d,
                total: 0,
                solved: 0,
                attempted: 0,
            },
        );
    }

    let mut total_problems = 0i64;
    let mut solved_total = 0i64;
    let mut attempted_total = 0i64;

    for (difficulty, total, solved, attempted) in rows {
        total_problems += total;
        solved_total += solved;
        attempted_total += attempted;
        let entry = buckets.entry(difficulty).or_insert(DifficultyProgressItem {
            difficulty,
            total: 0,
            solved: 0,
            attempted: 0,
        });
        entry.total += total;
        entry.solved += solved;
        entry.attempted += attempted;
    }

    Ok(ProblemStatsResponse {
        total_problems,
        solved_total,
        attempted_total,
        by_difficulty: buckets.into_values().collect(),
    })
}

pub async fn get_problem_by_id(
    pool: &PgPool,
    id: i64,
    include_hidden: bool,
) -> Result<Option<ProblemRow>, sqlx::Error> {
    get_problem_by_id_for_viewer(pool, id, include_hidden, None).await
}

/// Check whether a problem is currently attached to any running contest (`start_at <= now() <= end_at`).
pub async fn is_problem_in_active_contest(
    pool: &PgPool,
    problem_id: i64,
) -> Result<bool, sqlx::Error> {
    let (in_active,): (bool,) = sqlx::query_as(
        r#"
        SELECT EXISTS(
          SELECT 1
          FROM contest_problems cp
          JOIN contests c ON c.id = cp.contest_id
          WHERE cp.problem_id = $1
            AND c.start_at <= now()
            AND c.end_at >= now()
        )
        "#,
    )
    .bind(problem_id)
    .fetch_one(pool)
    .await?;
    Ok(in_active)
}

pub async fn get_problem_by_id_for_viewer(
    pool: &PgPool,
    id: i64,
    include_hidden: bool,
    viewer_user_id: Option<i64>,
) -> Result<Option<ProblemRow>, sqlx::Error> {
    let mut row = sqlx::query_as::<_, ProblemRow>(
        r#"
        SELECT
            id, title, statement_md, input_md, output_md, sample_input, sample_output, samples,
            hint_md, source, difficulty, bank_id, time_limit_ms, memory_limit_kb,
            is_special_judge, spj_type, spj_sha256, testdata_sha256, is_visible, solutions_locked,
            test_case_count, data_updated_at, accepted_count, submission_count,
            created_by, created_at, updated_at
        FROM problems
        WHERE id = $1
          AND (
            $2
            OR is_visible = true
            OR ($3::bigint IS NOT NULL AND created_by = $3)
            OR (
                $3::bigint IS NOT NULL AND EXISTS (
                    SELECT 1
                    FROM homework_problems hp
                    JOIN class_homeworks h ON h.id = hp.homework_id
                    JOIN class_members cm ON cm.class_id = h.class_id
                    WHERE hp.problem_id = problems.id AND cm.user_id = $3
                )
            )
          )
        "#,
    )
    .bind(id)
    .bind(include_hidden)
    .bind(viewer_user_id)
    .fetch_optional(pool)
    .await?;

    if let Some(ref mut problem) = row {
        hydrate_problem_row(pool, problem, viewer_user_id).await?;
    }
    Ok(row)
}

pub async fn create_problem(
    pool: &PgPool,
    input: CreateProblemInput<'_>,
) -> Result<ProblemRow, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let mut problem = create_problem_tx(&mut tx, input).await?;
    tx.commit().await?;
    hydrate_problem_row(pool, &mut problem, None).await?;
    Ok(problem)
}

/// Insert a problem inside an existing transaction so callers can sync asset references atomically.
pub async fn create_problem_tx(
    tx: &mut Transaction<'_, Postgres>,
    input: CreateProblemInput<'_>,
) -> Result<ProblemRow, sqlx::Error> {
    let spj_type = if input.is_special_judge {
        "hustoj"
    } else {
        "none"
    };
    let resolved_bank_id = match input.bank_id {
        Some(id) => Some(id),
        None => {
            let row: Option<(i64,)> = sqlx::query_as(
                "SELECT id FROM problem_banks WHERE slug = 'main' ORDER BY id ASC LIMIT 1",
            )
            .fetch_optional(&mut **tx)
            .await?;
            row.map(|(id,)| id)
        }
    };

    let (resolved_samples, resolved_sample_in, resolved_sample_out) = match input.samples {
        Some(list) => {
            let (first_in, first_out) = list
                .first()
                .map(|s| (s.input.clone(), s.output.clone()))
                .unwrap_or_default();
            (list.to_vec(), first_in, first_out)
        }
        None => {
            let list = if !input.sample_input.is_empty() || !input.sample_output.is_empty() {
                vec![ProblemSample {
                    input: input.sample_input.to_string(),
                    output: input.sample_output.to_string(),
                    explanation: String::new(),
                }]
            } else {
                Vec::new()
            };
            (
                list,
                input.sample_input.to_string(),
                input.sample_output.to_string(),
            )
        }
    };
    let samples_json =
        serde_json::to_value(&resolved_samples).unwrap_or_else(|_| serde_json::json!([]));

    let problem = sqlx::query_as::<_, ProblemRow>(
        r#"
        INSERT INTO problems (
            title, statement_md, input_md, output_md, sample_input, sample_output, samples,
            hint_md, source, difficulty, bank_id, time_limit_ms, memory_limit_kb,
            is_special_judge, spj_type, is_visible, created_by
        )
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17)
        RETURNING
            id, title, statement_md, input_md, output_md, sample_input, sample_output, samples,
            hint_md, source, difficulty, bank_id, time_limit_ms, memory_limit_kb,
            is_special_judge, spj_type, spj_sha256, testdata_sha256, is_visible, solutions_locked,
            test_case_count, data_updated_at, accepted_count, submission_count,
            created_by, created_at, updated_at
        "#,
    )
    .bind(input.title)
    .bind(input.statement_md)
    .bind(input.input_md)
    .bind(input.output_md)
    .bind(&resolved_sample_in)
    .bind(&resolved_sample_out)
    .bind(samples_json)
    .bind(input.hint_md)
    .bind(input.source)
    .bind(input.difficulty)
    .bind(resolved_bank_id)
    .bind(input.time_limit_ms)
    .bind(input.memory_limit_kb)
    .bind(input.is_special_judge)
    .bind(spj_type)
    .bind(input.is_visible)
    .bind(input.created_by)
    .fetch_one(&mut **tx)
    .await?;

    if !input.tag_ids.is_empty() {
        replace_problem_tags_tx(tx, problem.id, input.tag_ids).await?;
    }
    Ok(problem)
}

pub async fn update_problem(
    pool: &PgPool,
    id: i64,
    input: UpdateProblemInput<'_>,
) -> Result<Option<ProblemRow>, sqlx::Error> {
    let Some(existing) = get_problem_by_id(pool, id, true).await? else {
        return Ok(None);
    };
    let mut tx = pool.begin().await?;
    let mut updated = update_problem_tx(&mut tx, id, input, &existing).await?;
    tx.commit().await?;
    if let Some(ref mut problem) = updated {
        hydrate_problem_row(pool, problem, None).await?;
    }
    Ok(updated)
}

/// Update a problem inside an existing transaction so callers can sync asset references atomically.
pub async fn update_problem_tx(
    tx: &mut Transaction<'_, Postgres>,
    id: i64,
    input: UpdateProblemInput<'_>,
    existing: &ProblemRow,
) -> Result<Option<ProblemRow>, sqlx::Error> {
    let source = match input.source {
        Some(v) => v.map(str::to_string),
        None => existing.source.clone(),
    };
    let bank_id = match input.bank_id {
        Some(v) => v,
        None => existing.bank_id,
    };

    let (resolved_samples, resolved_sample_in, resolved_sample_out) = match input.samples {
        Some(list) => {
            let (first_in, first_out) = list
                .first()
                .map(|s| (s.input.clone(), s.output.clone()))
                .unwrap_or_default();
            (list.to_vec(), first_in, first_out)
        }
        None if input.sample_input.is_some() || input.sample_output.is_some() => {
            let next_in = input
                .sample_input
                .unwrap_or(&existing.sample_input)
                .to_string();
            let next_out = input
                .sample_output
                .unwrap_or(&existing.sample_output)
                .to_string();
            let mut next_samples = existing.samples.clone();
            if next_samples.is_empty() {
                if !next_in.is_empty() || !next_out.is_empty() {
                    next_samples.push(ProblemSample {
                        input: next_in.clone(),
                        output: next_out.clone(),
                        explanation: String::new(),
                    });
                }
            } else {
                next_samples[0].input = next_in.clone();
                next_samples[0].output = next_out.clone();
            }
            (next_samples, next_in, next_out)
        }
        None => (
            existing.samples.clone(),
            existing.sample_input.clone(),
            existing.sample_output.clone(),
        ),
    };
    let samples_json =
        serde_json::to_value(&resolved_samples).unwrap_or_else(|_| serde_json::json!([]));

    let updated = sqlx::query_as::<_, ProblemRow>(
        r#"
        UPDATE problems
        SET
            title = $2,
            statement_md = $3,
            input_md = $4,
            output_md = $5,
            sample_input = $6,
            sample_output = $7,
            samples = $8,
            hint_md = $9,
            source = $10,
            difficulty = $11,
            bank_id = $12,
            time_limit_ms = $13,
            memory_limit_kb = $14,
            is_special_judge = $15,
            is_visible = $16,
            updated_at = now()
        WHERE id = $1
        RETURNING
            id, title, statement_md, input_md, output_md, sample_input, sample_output, samples,
            hint_md, source, difficulty, bank_id, time_limit_ms, memory_limit_kb,
            is_special_judge, spj_type, spj_sha256, testdata_sha256, is_visible, solutions_locked,
            test_case_count, data_updated_at, accepted_count, submission_count,
            created_by, created_at, updated_at
        "#,
    )
    .bind(id)
    .bind(input.title.unwrap_or(&existing.title))
    .bind(input.statement_md.unwrap_or(&existing.statement_md))
    .bind(input.input_md.unwrap_or(&existing.input_md))
    .bind(input.output_md.unwrap_or(&existing.output_md))
    .bind(&resolved_sample_in)
    .bind(&resolved_sample_out)
    .bind(samples_json)
    .bind(input.hint_md.unwrap_or(&existing.hint_md))
    .bind(source)
    .bind(input.difficulty.unwrap_or(existing.difficulty))
    .bind(bank_id)
    .bind(input.time_limit_ms.unwrap_or(existing.time_limit_ms))
    .bind(input.memory_limit_kb.unwrap_or(existing.memory_limit_kb))
    .bind(input.is_special_judge.unwrap_or(existing.is_special_judge))
    .bind(input.is_visible.unwrap_or(existing.is_visible))
    .fetch_optional(&mut **tx)
    .await?;

    if let Some(tag_ids) = input.tag_ids {
        replace_problem_tags_tx(tx, id, tag_ids).await?;
    }
    Ok(updated)
}

pub async fn batch_update_problems(
    pool: &PgPool,
    input: BatchUpdateProblemsInput<'_>,
) -> Result<u64, sqlx::Error> {
    if input.problem_ids.is_empty() {
        return Ok(0);
    }
    let mut tx = pool.begin().await?;

    let existing_ids: Vec<(i64,)> = sqlx::query_as("SELECT id FROM problems WHERE id = ANY($1)")
        .bind(input.problem_ids)
        .fetch_all(&mut *tx)
        .await?;
    let valid_ids: Vec<i64> = existing_ids.into_iter().map(|(id,)| id).collect();
    if valid_ids.is_empty() {
        tx.commit().await?;
        return Ok(0);
    }

    if let Some(bank_id) = input.bank_id {
        sqlx::query("UPDATE problems SET bank_id = $2, updated_at = now() WHERE id = ANY($1)")
            .bind(&valid_ids)
            .bind(bank_id)
            .execute(&mut *tx)
            .await?;
    }

    if let Some(difficulty) = input.difficulty {
        sqlx::query("UPDATE problems SET difficulty = $2, updated_at = now() WHERE id = ANY($1)")
            .bind(&valid_ids)
            .bind(difficulty)
            .execute(&mut *tx)
            .await?;
    }

    if let Some(is_visible) = input.is_visible {
        sqlx::query("UPDATE problems SET is_visible = $2, updated_at = now() WHERE id = ANY($1)")
            .bind(&valid_ids)
            .bind(is_visible)
            .execute(&mut *tx)
            .await?;
    }

    if let Some(replace_tags) = input.replace_tag_ids {
        sqlx::query("DELETE FROM problem_tags WHERE problem_id = ANY($1)")
            .bind(&valid_ids)
            .execute(&mut *tx)
            .await?;
        if !replace_tags.is_empty() {
            sqlx::query(
                r#"
                INSERT INTO problem_tags (problem_id, tag_id)
                SELECT p_id, t_id
                FROM unnest($1::bigint[]) AS p_id
                CROSS JOIN unnest($2::bigint[]) AS t_id
                ON CONFLICT DO NOTHING
                "#,
            )
            .bind(&valid_ids)
            .bind(replace_tags)
            .execute(&mut *tx)
            .await?;
        }
    } else {
        if let Some(add_tags) = input.add_tag_ids {
            if !add_tags.is_empty() {
                sqlx::query(
                    r#"
                    INSERT INTO problem_tags (problem_id, tag_id)
                    SELECT p_id, t_id
                    FROM unnest($1::bigint[]) AS p_id
                    CROSS JOIN unnest($2::bigint[]) AS t_id
                    ON CONFLICT DO NOTHING
                    "#,
                )
                .bind(&valid_ids)
                .bind(add_tags)
                .execute(&mut *tx)
                .await?;
            }
        }
        if let Some(remove_tags) = input.remove_tag_ids {
            if !remove_tags.is_empty() {
                sqlx::query(
                    "DELETE FROM problem_tags WHERE problem_id = ANY($1) AND tag_id = ANY($2)",
                )
                .bind(&valid_ids)
                .bind(remove_tags)
                .execute(&mut *tx)
                .await?;
            }
        }
    }

    tx.commit().await?;
    Ok(valid_ids.len() as u64)
}

pub async fn delete_problem(pool: &PgPool, id: i64) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM problems WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn count_problem_submissions(pool: &PgPool, problem_id: i64) -> Result<i64, sqlx::Error> {
    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM submissions WHERE problem_id = $1")
        .bind(problem_id)
        .fetch_one(pool)
        .await?;
    Ok(count)
}

pub async fn update_testdata_metadata(
    pool: &PgPool,
    problem_id: i64,
    test_case_count: i32,
    testdata_sha256: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE problems
        SET
            test_case_count = $2,
            testdata_sha256 = COALESCE($3, testdata_sha256),
            data_updated_at = now(),
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(problem_id)
    .bind(test_case_count)
    .bind(testdata_sha256)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn update_spj_metadata(
    pool: &PgPool,
    problem_id: i64,
    spj_type: &str,
    spj_sha256: &str,
    testdata_sha256: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE problems
        SET
            is_special_judge = true,
            spj_type = $2,
            spj_sha256 = $3,
            testdata_sha256 = COALESCE($4, testdata_sha256),
            data_updated_at = now(),
            updated_at = now()
        WHERE id = $1
        "#,
    )
    .bind(problem_id)
    .bind(spj_type)
    .bind(spj_sha256)
    .bind(testdata_sha256)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn update_problem_testdata_sha256(
    pool: &PgPool,
    problem_id: i64,
    testdata_sha256: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE problems SET testdata_sha256 = $2 WHERE id = $1")
        .bind(problem_id)
        .bind(testdata_sha256)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn recalculate_problem_counts(pool: &PgPool, problem_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE problems p
        SET
            submission_count = (SELECT COUNT(*)::int FROM submissions s WHERE s.problem_id = p.id AND s.virtual_round_id IS NULL),
            accepted_count = (SELECT COUNT(*)::int FROM submissions s WHERE s.problem_id = p.id AND s.result = 'accepted' AND s.virtual_round_id IS NULL)
        WHERE p.id = $1
        "#,
    )
    .bind(problem_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn recalculate_all_problem_counts(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE problems p
        SET
            submission_count = COALESCE(agg.sub_cnt, 0),
            accepted_count = COALESCE(agg.ac_cnt, 0)
        FROM (
            SELECT
                problem_id,
                COUNT(*) FILTER (WHERE virtual_round_id IS NULL)::int AS sub_cnt,
                COUNT(*) FILTER (WHERE result = 'accepted' AND virtual_round_id IS NULL)::int AS ac_cnt
            FROM submissions
            GROUP BY problem_id
        ) agg
        WHERE p.id = agg.problem_id
          AND (p.submission_count <> agg.sub_cnt OR p.accepted_count <> agg.ac_cnt)
        "#,
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn delete_problem_tx(
    tx: &mut Transaction<'_, Postgres>,
    id: i64,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query("DELETE FROM problems WHERE id = $1")
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(res.rows_affected() > 0)
}

#[derive(Debug, Clone)]
pub struct SubtaskConfigEntry {
    pub key: String,
    pub points: i32,
    pub depends_on: Vec<String>,
    pub cases: Vec<String>,
}

/// Load the configured subtask groups (ordered) with their assigned case names.
pub async fn get_problem_subtasks(
    pool: &PgPool,
    problem_id: i64,
) -> Result<Vec<SubtaskConfigEntry>, sqlx::Error> {
    let rows: Vec<(String, i32, Vec<String>)> = sqlx::query_as(
        "SELECT key, points, depends_on FROM problem_subtasks WHERE problem_id = $1 ORDER BY ordinal ASC, key ASC",
    )
    .bind(problem_id)
    .fetch_all(pool)
    .await?;
    let cases: Vec<(String, String)> = sqlx::query_as(
        "SELECT subtask_key, case_name FROM problem_subtask_cases WHERE problem_id = $1 ORDER BY case_name ASC",
    )
    .bind(problem_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(key, points, depends_on)| SubtaskConfigEntry {
            cases: cases
                .iter()
                .filter(|(sub, _)| *sub == key)
                .map(|(_, name)| name.clone())
                .collect(),
            key,
            points,
            depends_on,
        })
        .collect())
}

/// Validate a subtask configuration before persisting it.
pub fn validate_subtasks(
    entries: &[SubtaskConfigEntry],
    testdata_cases: &[String],
) -> Result<(), hgoj_domain::AppError> {
    if entries.is_empty() {
        return Ok(());
    }
    let mut keys = std::collections::BTreeSet::new();
    let mut assigned = std::collections::BTreeSet::new();
    for entry in entries {
        let key = entry.key.trim();
        if key.is_empty() {
            return Err(hgoj_domain::AppError::validation(
                "子任务 key 不能为空",
                None,
            ));
        }
        if !keys.insert(key.to_string()) {
            return Err(hgoj_domain::AppError::validation(
                format!("子任务 key 重复：{key}"),
                None,
            ));
        }
        if entry.points <= 0 {
            return Err(hgoj_domain::AppError::validation(
                format!("子任务 {key} 的分值必须大于 0"),
                None,
            ));
        }
        if entry.cases.is_empty() {
            return Err(hgoj_domain::AppError::validation(
                format!("子任务 {key} 至少需要一个测试用例"),
                None,
            ));
        }
        for case in &entry.cases {
            if !assigned.insert(case.clone()) {
                return Err(hgoj_domain::AppError::validation(
                    format!("测试用例 {case} 被多个子任务重复引用"),
                    None,
                ));
            }
            if !testdata_cases.iter().any(|c| c == case) {
                return Err(hgoj_domain::AppError::validation(
                    format!("测试用例 {case} 不存在于当前测资目录"),
                    None,
                ));
            }
        }
        for dep in &entry.depends_on {
            if dep == key {
                return Err(hgoj_domain::AppError::validation(
                    format!("子任务 {key} 不能依赖自身"),
                    None,
                ));
            }
            if !entries.iter().any(|e| e.key == *dep) {
                return Err(hgoj_domain::AppError::validation(
                    format!("子任务 {key} 依赖了不存在的子任务 {dep}"),
                    None,
                ));
            }
        }
    }

    // Kahn topological sort: any remaining node means a dependency cycle.
    let mut indegree: std::collections::BTreeMap<&str, usize> = entries
        .iter()
        .map(|e| {
            let unique_deps: std::collections::BTreeSet<&str> =
                e.depends_on.iter().map(|s| s.as_str()).collect();
            (e.key.as_str(), unique_deps.len())
        })
        .collect();
    let mut queue: std::collections::VecDeque<&str> = entries
        .iter()
        .filter(|e| e.depends_on.is_empty())
        .map(|e| e.key.as_str())
        .collect();
    let mut visited = 0usize;
    while let Some(key) = queue.pop_front() {
        visited += 1;
        for entry in entries {
            if entry.depends_on.iter().any(|d| d == key) {
                if let Some(v) = indegree.get_mut(entry.key.as_str()) {
                    *v = v.saturating_sub(1);
                    if *v == 0 {
                        queue.push_back(entry.key.as_str());
                    }
                }
            }
        }
    }
    if visited != entries.len() {
        return Err(hgoj_domain::AppError::validation("子任务依赖存在环", None));
    }

    for case in testdata_cases {
        if !assigned.contains(case) {
            return Err(hgoj_domain::AppError::validation(
                format!("测试用例 {case} 未归属任何子任务"),
                None,
            ));
        }
    }
    Ok(())
}

/// Replace all subtask groups for a problem in one transaction.
pub async fn save_problem_subtasks(
    pool: &PgPool,
    problem_id: i64,
    entries: &[SubtaskConfigEntry],
    testdata_cases: &[String],
) -> Result<(), hgoj_domain::AppError> {
    validate_subtasks(entries, testdata_cases)?;
    let mut tx = pool
        .begin()
        .await
        .map_err(|e| hgoj_domain::AppError::Internal(format!("db tx begin: {e}")))?;
    sqlx::query("DELETE FROM problem_subtasks WHERE problem_id = $1")
        .bind(problem_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| hgoj_domain::AppError::Internal(format!("db delete subtasks: {e}")))?;
    for entry in entries {
        sqlx::query(
            "INSERT INTO problem_subtasks (problem_id, key, ordinal, points, depends_on) VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(problem_id)
        .bind(entry.key.trim())
        .bind(entries.iter().position(|e| e.key == entry.key).unwrap_or(0) as i32)
        .bind(entry.points)
        .bind(&entry.depends_on)
        .execute(&mut *tx)
        .await
        .map_err(|e| hgoj_domain::AppError::Internal(format!("db insert subtask: {e}")))?;
        for case in &entry.cases {
            sqlx::query(
                "INSERT INTO problem_subtask_cases (problem_id, subtask_key, case_name) VALUES ($1, $2, $3)",
            )
            .bind(problem_id)
            .bind(entry.key.trim())
            .bind(case)
            .execute(&mut *tx)
            .await
            .map_err(|e| hgoj_domain::AppError::Internal(format!("db insert subtask case: {e}")))?;
        }
    }
    tx.commit()
        .await
        .map_err(|e| hgoj_domain::AppError::Internal(format!("db tx commit: {e}")))?;
    Ok(())
}

#[cfg(test)]
mod subtask_tests {
    use super::*;

    fn e(key: &str, points: i32, deps: &[&str], cases: &[&str]) -> SubtaskConfigEntry {
        SubtaskConfigEntry {
            key: key.into(),
            points,
            depends_on: deps.iter().map(|s| s.to_string()).collect(),
            cases: cases.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn validates_points_cases_and_coverage() {
        let cases = vec!["a.1".to_string(), "a.2".to_string()];
        assert!(validate_subtasks(&[], &cases).is_ok());
        assert!(validate_subtasks(&[e("a", 0, &[], &["a.1", "a.2"])], &cases).is_err());
        assert!(validate_subtasks(&[e("a", 10, &[], &["a.1"])], &cases).is_err());
        assert!(validate_subtasks(&[e("a", 10, &[], &["a.1", "a.2"])], &cases).is_ok());
        assert!(validate_subtasks(&[e("a", 10, &[], &["missing"])], &cases).is_err());
    }

    #[test]
    fn rejects_duplicate_or_self_dependency_and_cycles() {
        let cases = vec!["a.1".to_string(), "a.2".to_string()];
        assert!(validate_subtasks(&[e("a", 10, &["a"], &["a.1", "a.2"])], &cases).is_err());
        assert!(validate_subtasks(
            &[e("a", 10, &[], &["a.1"]), e("a", 5, &[], &["a.2"])],
            &cases
        )
        .is_err());
        assert!(validate_subtasks(
            &[e("a", 10, &["b"], &["a.1"]), e("b", 10, &["a"], &["a.2"]),],
            &cases
        )
        .is_err());
        assert!(validate_subtasks(
            &[e("a", 10, &[], &["a.1"]), e("b", 10, &["a"], &["a.2"]),],
            &cases
        )
        .is_ok());
    }
}
