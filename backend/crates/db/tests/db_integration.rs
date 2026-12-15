//! PostgreSQL 18 integration tests for `hgoj-db`.
//!
//! Requires `TEST_DATABASE_URL` (e.g. `postgres://hgoj:hgoj@127.0.0.1:55432/hgoj_test`).
//! If unset and `CI_REQUIRE_INTEGRATION` is not set, tests skip cleanly so local offline
//! `cargo test --workspace` continues to pass without Docker.

use chrono::{Duration, Utc};
use hgoj_db::admin_overview::get_admin_overview;
use hgoj_db::announcements::{
    create_announcement, delete_announcement, get_announcement_by_id, list_announcements,
    update_announcement,
};
use hgoj_db::audit::{
    get_audit_log_facets, insert_audit_event, list_audit_categories, list_audit_logs,
    prune_audit_logs, AuditLogFilter,
};
use hgoj_db::comments::{
    admin_batch_moderate_comments, admin_list_comments, create_comment, get_comment_config,
    inspect_comment_target, set_target_comments_locked, AdminCommentsFilter, CreateCommentInput,
    ModerateCommentAction,
};
use hgoj_db::custom_runs::{
    claim_next_custom_run, create_custom_run, finish_custom_run, get_custom_run,
    has_queued_custom_runs, requeue_custom_run_by_token, FinishCustomRunInput,
};
use hgoj_db::device_auth::{
    approve_device_auth_request, create_device_auth_request, find_device_auth_by_user_code,
    poll_and_consume_device_auth, purge_stale_device_auth_requests, ApproveDeviceAuthOutcome,
    ConsumeDeviceAuthOutcome, CreateDeviceAuthInput,
};
use hgoj_db::discussions::{
    create_discussion_channel, get_admin_comment_detail, get_admin_comment_summary,
    get_my_comment_summary, list_discussion_channels, list_my_comments, list_public_comment_feed,
    list_received_replies, update_discussion_channel, CreateDiscussionChannelInput,
    MyCommentStatusFilter, UpdateDiscussionChannelInput,
};
use hgoj_db::email_logs::{insert_email_send_log, list_email_send_logs, InsertEmailSendLog};
use hgoj_db::judges::{
    create_judge_token, delete_offline_judge_node, get_judge_node, get_queue_depth,
    increment_judge_node_stats, list_judge_nodes, list_judge_tokens, mark_judge_node_offline,
    revoke_judge_token, set_judge_node_draining, upsert_judge_node_online, verify_judge_token_hash,
};
use hgoj_db::passkeys::{
    count_user_passkeys, create_passkey, delete_all_user_passkeys, delete_user_passkey,
    find_passkey_by_credential_id, list_user_passkeys, rename_user_passkey, CreatePasskeyInput,
};
use hgoj_db::plagiarism::{
    fetch_candidate_ac_sources, list_plagiarism_matches, upsert_similarity_match,
};
use hgoj_db::points::{
    admin_adjust_user_points, award_submission_ac_points, clawback_problem_ac_points,
    get_user_points_summary, list_user_point_ledger, AdminAdjustMode,
};
use hgoj_db::problem_lists::{
    add_items_to_list, create_problem_list, delete_problem_list, get_problem_list_detail,
    list_problem_lists, remove_item_from_list, reorder_list_items, set_problem_favorite,
    CreateProblemListInput, ProblemListItemUpsert,
};
use hgoj_db::problems::{
    batch_update_problems, create_problem, delete_problem, get_problem_by_id,
    get_user_problem_stats, list_problems, pick_random_problem, recalculate_problem_counts,
    update_problem, update_testdata_metadata, BatchUpdateProblemsInput, CreateProblemInput,
    ProblemListFilter, UpdateProblemInput,
};
use hgoj_db::profile::{get_user_activity_days, get_user_language_stats};
use hgoj_db::sessions::{
    consume_captcha, create_session, delete_all_user_sessions, delete_session, find_valid_session,
    grant_contest_access, rotate_session_for_user, save_captcha, session_has_contest_access,
    StoredCaptcha,
};
use hgoj_db::settings::{
    get_language_by_id, get_site_settings, get_stats_overview, list_languages, update_language,
    update_site_settings,
};
use hgoj_db::submissions::{
    claim_next_submission, create_submission, fail_submission, finish_submission,
    get_submission_detail, get_submission_source, has_queued_submissions, list_submissions,
    rejudge_by_scope, requeue_submission_by_token, CreateSubmissionInput, FinishSubmissionInput,
    ListSubmissionsFilter,
};
use hgoj_db::taxonomy::{
    create_problem_bank, create_tag, delete_problem_bank, delete_tag, list_problem_banks,
    list_tags, update_problem_bank, update_tag, CreateProblemBankInput, CreateTagInput,
    UpdateProblemBankInput, UpdateTagInput,
};
use hgoj_db::users::{
    create_user, exists_by_email, exists_by_username, find_by_id, find_by_login,
    get_admin_user_list_row, list_admin_users, touch_last_login, update_password,
    update_user_admin, update_user_profile, AdminUserListFilter, CreateUserInput,
};
use hgoj_domain::{
    AdminCommentSort, AuditActor, AuditCategory, AuditEvent, AuditOutcome, AuditRequestContext,
    AuditSeverity, AuditTarget, AvatarProvider, CaptchaProvider, CommentFeedScope, CommentFeedSort,
    CommentStatus, CommentTargetType, JudgeCaseDetail, JudgeNodeStatus, JudgeResult,
    ProblemListKind, ProblemListVisibility, SubmissionStatus, UserProblemSolveStatus, UserRole,
};
use sqlx::PgPool;
use uuid::Uuid;

async fn test_pool() -> Option<PgPool> {
    let url = match std::env::var("TEST_DATABASE_URL") {
        Ok(u) if !u.trim().is_empty() => u,
        _ => {
            if std::env::var("CI_REQUIRE_INTEGRATION").ok().as_deref() == Some("1") {
                panic!("CI_REQUIRE_INTEGRATION=1 but TEST_DATABASE_URL is not set");
            }
            eprintln!("skipping db_integration test: TEST_DATABASE_URL not set");
            return None;
        }
    };
    let pool = hgoj_db::connect_pool(&url, 8)
        .await
        .expect("connect to TEST_DATABASE_URL");
    hgoj_db::run_migrations(&pool)
        .await
        .expect("run migrations");
    Some(pool)
}

fn uniq(prefix: &str) -> String {
    format!("{}_{}", prefix, &Uuid::new_v4().simple().to_string()[..10])
}

async fn make_user(pool: &PgPool, prefix: &str, role: UserRole) -> hgoj_db::models::UserRow {
    let u = uniq(prefix);
    let email = format!("{u}@test.hgoj.local");
    create_user(
        pool,
        CreateUserInput {
            username: &u,
            email: &email,
            email_verified: true,
            password_hash: "fake-hash-for-db-test",
            nickname: &u,
            school: Some("HGOJ Test Lab"),
            role,
        },
    )
    .await
    .expect("create user")
}

#[tokio::test]
async fn migrations_seed_languages_and_site_settings_roundtrip() {
    let Some(pool) = test_pool().await else {
        return;
    };

    let langs = list_languages(&pool, false).await.unwrap();
    // All 6 languages including Rust (21) should exist after migration 0014
    assert!(langs.iter().any(|l| l.id == 0 && l.code == "c"));
    assert!(langs.iter().any(|l| l.id == 1 && l.code == "cpp"));
    assert!(langs.iter().any(|l| l.id == 3 && l.code == "java"));
    assert!(langs.iter().any(|l| l.id == 6 && l.code == "python"));
    assert!(langs.iter().any(|l| l.id == 17 && l.code == "go"));
    assert!(langs.iter().any(|l| l.id == 21 && l.code == "rust"));

    let rust_lang = get_language_by_id(&pool, 21).await.unwrap().unwrap();
    assert_eq!(rust_lang.code, "rust");
    let toggled = update_language(&pool, 21, Some(true), None).await.unwrap();
    assert!(toggled.unwrap().enabled);

    let orig = get_site_settings(&pool).await.unwrap();
    let updated = update_site_settings(
        &pool,
        Some("HGOJ Integration Test"),
        Some(orig.registration_enabled),
        Some(CaptchaProvider::None),
        Some(false),
        None,
        Some(AvatarProvider::Cravatar),
        None,
        None,
    )
    .await
    .unwrap();
    assert_eq!(updated.name, "HGOJ Integration Test");
    assert_eq!(updated.captcha_provider, CaptchaProvider::None);

    // Restore original site name
    update_site_settings(
        &pool,
        Some(&orig.name),
        None,
        None,
        None,
        None,
        None,
        None,
        None,
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn users_sessions_captcha_and_passkeys_lifecycle() {
    let Some(pool) = test_pool().await else {
        return;
    };

    let user = make_user(&pool, "usr", UserRole::User).await;
    assert!(exists_by_username(&pool, &user.username).await.unwrap());
    assert!(exists_by_email(&pool, &user.email).await.unwrap());
    assert_eq!(
        find_by_id(&pool, user.id).await.unwrap().unwrap().id,
        user.id
    );
    assert_eq!(
        find_by_login(&pool, &user.email).await.unwrap().unwrap().id,
        user.id
    );

    touch_last_login(&pool, user.id).await.unwrap();
    update_password(&pool, user.id, "new-hash", true)
        .await
        .unwrap();
    let updated_u = update_user_profile(
        &pool,
        user.id,
        "Nick Updated",
        Some("CS Dept"),
        Some("Hello bio"),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(updated_u.nickname, "Nick Updated");
    assert_eq!(updated_u.bio.as_deref(), Some("Hello bio"));

    let admin_updated = update_user_admin(
        &pool,
        user.id,
        Some(UserRole::Teacher),
        Some(true),
        None,
        Some(true),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(admin_updated.role, UserRole::Teacher);

    let (admin_rows, total) = list_admin_users(
        &pool,
        &AdminUserListFilter {
            q: Some(&user.username),
            role: Some(UserRole::Teacher),
            active: Some(true),
            email_verified: Some(true),
            sort: "lifetime",
            desc: true,
            page: 1,
            page_size: 20,
        },
    )
    .await
    .unwrap();
    assert_eq!(total, 1);
    assert_eq!(admin_rows[0].id, user.id);
    assert!(get_admin_user_list_row(&pool, user.id)
        .await
        .unwrap()
        .is_some());

    // Sessions, rotation, captcha, contest grant
    let anon = create_session(&pool, None).await.unwrap();
    assert!(find_valid_session(&pool, &anon.id).await.unwrap().is_some());

    let cap = StoredCaptcha {
        captcha_id: "cap-1".into(),
        answer: "AB12".into(),
        expires_at: Utc::now() + Duration::minutes(5),
    };
    save_captcha(&pool, &anon.id, &cap).await.unwrap();
    let consumed = consume_captcha(&pool, &anon.id).await.unwrap().unwrap();
    assert_eq!(consumed.answer, "AB12");
    // Captcha is single-use
    assert!(consume_captcha(&pool, &anon.id).await.unwrap().is_none());

    let authed = rotate_session_for_user(&pool, Some(&anon.id), user.id)
        .await
        .unwrap();
    assert!(find_valid_session(&pool, &anon.id).await.unwrap().is_none());
    assert_eq!(authed.user_id, Some(user.id));

    grant_contest_access(&pool, &authed.id, 999).await.unwrap();
    let reloaded = find_valid_session(&pool, &authed.id)
        .await
        .unwrap()
        .unwrap();
    assert!(session_has_contest_access(&reloaded, 999));
    assert!(!session_has_contest_access(&reloaded, 1000));

    delete_session(&pool, &authed.id).await.unwrap();
    assert!(find_valid_session(&pool, &authed.id)
        .await
        .unwrap()
        .is_none());
    delete_all_user_sessions(&pool, user.id).await.unwrap();

    // Passkeys CRUD
    let cred_id = uniq("cred");
    let pk = create_passkey(
        &pool,
        CreatePasskeyInput {
            user_id: user.id,
            credential_id: &cred_id,
            passkey_json: &serde_json::json!({"cred": "mock"}),
            name: "MacBook Touch ID",
            aaguid: Some("fbfc3007-154e-4ecc-8c0b-6e020557d7bd"),
            provider_name: "iCloud Keychain",
            backup_eligible: true,
            backup_state: true,
            transports: &["internal".to_string()],
            device_os: "macOS",
            device_browser: "Safari",
            created_ip: Some("127.0.0.1"),
        },
    )
    .await
    .unwrap();
    assert_eq!(count_user_passkeys(&pool, user.id).await.unwrap(), 1);
    assert_eq!(list_user_passkeys(&pool, user.id).await.unwrap().len(), 1);
    assert!(find_passkey_by_credential_id(&pool, &cred_id)
        .await
        .unwrap()
        .is_some());
    let renamed = rename_user_passkey(&pool, pk.id, user.id, "Work Mac")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(renamed.name, "Work Mac");
    assert!(delete_user_passkey(&pool, pk.id, user.id).await.unwrap());
    assert_eq!(delete_all_user_passkeys(&pool, user.id).await.unwrap(), 0);
}

#[tokio::test]
async fn problems_taxonomy_lists_submissions_rejudge_consistency_and_points() {
    let Some(pool) = test_pool().await else {
        return;
    };

    let admin = make_user(&pool, "adm", UserRole::Admin).await;
    let student = make_user(&pool, "stu", UserRole::User).await;
    let student2 = make_user(&pool, "stu2", UserRole::User).await;

    // Taxonomy: bank + tag
    let bank_slug = uniq("bank");
    let bank = create_problem_bank(
        &pool,
        CreateProblemBankInput {
            slug: &bank_slug,
            name: "Test Bank",
            description: "Bank desc",
            sort_order: 10,
            is_visible: true,
        },
    )
    .await
    .unwrap();
    let tag_slug = uniq("tag");
    let tag_name = uniq("DP");
    let tag_renamed = uniq("DynProg");
    let tag = create_tag(
        &pool,
        CreateTagInput {
            slug: &tag_slug,
            name: &tag_name,
            group_name: "algorithm",
            color: "#2563eb",
            sort_order: 1,
        },
    )
    .await
    .unwrap();

    assert!(list_problem_banks(&pool, true, true)
        .await
        .unwrap()
        .iter()
        .any(|b| b.id == bank.id));
    assert!(list_tags(&pool, None, true)
        .await
        .unwrap()
        .iter()
        .any(|t| t.id == tag.id));

    update_problem_bank(
        &pool,
        bank.id,
        UpdateProblemBankInput {
            slug: None,
            name: Some("Test Bank Renamed"),
            description: None,
            sort_order: None,
            is_visible: None,
        },
    )
    .await
    .unwrap();
    update_tag(
        &pool,
        tag.id,
        UpdateTagInput {
            slug: None,
            name: Some(&tag_renamed),
            group_name: None,
            color: None,
            sort_order: None,
        },
    )
    .await
    .unwrap();

    // Visible + hidden problems (Guardrail #1: hidden problem anti-leak!)
    let pub_title = uniq("PublicProb");
    let hid_title = uniq("HiddenProb");
    let p_pub = create_problem(
        &pool,
        CreateProblemInput {
            title: &pub_title,
            statement_md: "Sum two numbers",
            input_md: "a b",
            output_md: "a+b",
            sample_input: "1 2\n",
            sample_output: "3\n",
            samples: None,
            hint_md: "",
            source: Some("UnitTest"),
            difficulty: 200,
            bank_id: Some(bank.id),
            tag_ids: &[tag.id],
            time_limit_ms: 1000,
            memory_limit_kb: 65536,
            is_special_judge: false,
            is_visible: true,
            created_by: Some(admin.id),
        },
    )
    .await
    .unwrap();

    let p_hid = create_problem(
        &pool,
        CreateProblemInput {
            title: &hid_title,
            statement_md: "Secret contest problem",
            input_md: "",
            output_md: "",
            sample_input: "",
            sample_output: "",
            samples: None,
            hint_md: "",
            source: None,
            difficulty: 400,
            bank_id: Some(bank.id),
            tag_ids: &[tag.id],
            time_limit_ms: 1000,
            memory_limit_kb: 65536,
            is_special_judge: false,
            is_visible: false,
            created_by: Some(admin.id),
        },
    )
    .await
    .unwrap();

    update_testdata_metadata(&pool, p_pub.id, 3, Some("deadbeef"))
        .await
        .unwrap();

    // Public list & get MUST NOT see hidden problem
    assert!(get_problem_by_id(&pool, p_hid.id, false)
        .await
        .unwrap()
        .is_none());
    assert!(get_problem_by_id(&pool, p_hid.id, true)
        .await
        .unwrap()
        .is_some());

    let pub_filter = ProblemListFilter {
        include_hidden: false,
        query: None,
        bank_slug: Some(&bank_slug),
        difficulties: vec![200],
        tag_slugs: vec![tag_slug.clone()],
        tag_mode_or: false,
        status: None,
        list_id: None,
        favorite_only: false,
        sort: "id",
        order_desc: false,
        created_by: None,
        viewer_user_id: Some(student.id),
        page: 1,
        page_size: 20,
    };
    let (pub_items, pub_total) = list_problems(&pool, &pub_filter).await.unwrap();
    assert_eq!(pub_total, 1);
    assert_eq!(pub_items[0].id, p_pub.id);

    // Random pick within bank MUST return only visible problem
    let rand_filter = ProblemListFilter {
        include_hidden: false,
        query: None,
        bank_slug: Some(&bank_slug),
        difficulties: vec![],
        tag_slugs: vec![],
        tag_mode_or: false,
        status: None,
        list_id: None,
        favorite_only: false,
        sort: "id",
        order_desc: false,
        created_by: None,
        viewer_user_id: Some(student.id),
        page: 1,
        page_size: 20,
    };
    let picked = pick_random_problem(&pool, &rand_filter, false)
        .await
        .unwrap();
    assert_eq!(picked, Some(p_pub.id));

    // Problem list containing both p_pub and p_hid hides p_hid from non-admin
    let list_id = create_problem_list(
        &pool,
        CreateProblemListInput {
            slug: None,
            title: &uniq("List"),
            description: "desc",
            kind: ProblemListKind::Official,
            visibility: ProblemListVisibility::Public,
            owner_id: Some(admin.id),
            is_featured: false,
            cover_theme: "blue",
            sort_order: 1,
        },
    )
    .await
    .unwrap();
    add_items_to_list(
        &pool,
        list_id,
        &[
            ProblemListItemUpsert {
                problem_id: p_pub.id,
                ordinal: Some(1),
                section_title: None,
                note: None,
            },
            ProblemListItemUpsert {
                problem_id: p_hid.id,
                ordinal: Some(2),
                section_title: None,
                note: None,
            },
        ],
    )
    .await
    .unwrap();
    let detail_non_admin = get_problem_list_detail(&pool, list_id, Some(student.id), false)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(detail_non_admin.items.len(), 1);
    assert_eq!(detail_non_admin.items[0].problem_id, p_pub.id);

    let detail_admin = get_problem_list_detail(&pool, list_id, Some(admin.id), true)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(detail_admin.items.len(), 2);

    reorder_list_items(
        &pool,
        list_id,
        &[
            ProblemListItemUpsert {
                problem_id: p_hid.id,
                ordinal: Some(1),
                section_title: None,
                note: None,
            },
            ProblemListItemUpsert {
                problem_id: p_pub.id,
                ordinal: Some(2),
                section_title: None,
                note: None,
            },
        ],
    )
    .await
    .unwrap();
    remove_item_from_list(&pool, list_id, p_hid.id)
        .await
        .unwrap();
    assert!(!list_problem_lists(
        &pool,
        Some(ProblemListKind::Official),
        false,
        false,
        Some(student.id),
        false,
    )
    .await
    .unwrap()
    .is_empty());
    set_problem_favorite(&pool, student.id, p_pub.id, true)
        .await
        .unwrap();

    // Drain any queued submissions left by earlier tests so FIFO claim is deterministic
    sqlx::query("UPDATE submissions SET status = 'failed' WHERE status = 'queued'")
        .execute(&pool)
        .await
        .unwrap();

    // Submission lifecycle + AC -> Rejudge -> WA downgrade consistency (Guardrail #6!)
    let sid = create_submission(
        &pool,
        CreateSubmissionInput {
            user_id: student.id,
            problem_id: p_pub.id,
            contest_id: None,
            language_id: 1,
            source: "#include <iostream>\nint main(){int a,b;std::cin>>a>>b;std::cout<<a+b;}\n",
            ip: Some("127.0.0.1"),
            priority: 10,
            virtual_round_id: None,
            homework_id: None,
        },
    )
    .await
    .unwrap();
    assert!(has_queued_submissions(&pool).await.unwrap());
    assert!(get_submission_source(&pool, sid)
        .await
        .unwrap()
        .unwrap()
        .contains("iostream"));

    let tok1 = uniq("dtok");
    let claimed = claim_next_submission(&pool, "node-test-1", "api-1", &tok1, &[0, 1, 6, 21], &[])
        .await
        .unwrap()
        .expect("should claim submission");
    assert_eq!(claimed.id, sid);

    // Requeue then reclaim
    assert!(requeue_submission_by_token(&pool, sid, &tok1)
        .await
        .unwrap());
    let tok2 = uniq("dtok");
    let claimed2 = claim_next_submission(&pool, "node-test-1", "api-1", &tok2, &[1], &[p_pub.id])
        .await
        .unwrap()
        .expect("reclaim submission");
    assert_eq!(claimed2.id, sid);

    // Stale fencing token must be ignored
    assert!(finish_submission(
        &pool,
        FinishSubmissionInput {
            submission_id: sid,
            problem_id: p_pub.id,
            result: JudgeResult::Accepted,
            time_ms: 10,
            memory_kb: 1024,
            pass_rate: Some(1.0),
            judge_detail: vec![],
            score: 0.0,
            score_max: 0,
            subtask_scores: vec![],
            compile_output: None,
            runtime_output: None,
            error_message: None,
        },
        "stale-token"
    )
    .await
    .unwrap()
    .is_none());

    // Valid fencing token finishes as AC
    let meta = finish_submission(
        &pool,
        FinishSubmissionInput {
            submission_id: sid,
            problem_id: p_pub.id,
            result: JudgeResult::Accepted,
            time_ms: 12,
            memory_kb: 2048,
            pass_rate: Some(1.0),
            judge_detail: vec![JudgeCaseDetail {
                case: "01".into(),
                result: JudgeResult::Accepted,
                time_ms: 12,
                memory_kb: 2048,
                subtask: None,
                points: None,
                max_points: None,
            }],
            score: 100.0,
            score_max: 100,
            subtask_scores: vec![],
            compile_output: None,
            runtime_output: None,
            error_message: None,
        },
        &tok2,
    )
    .await
    .unwrap()
    .expect("finish AC");
    assert!(meta.newly_solved);

    let p_after_ac = get_problem_by_id(&pool, p_pub.id, true)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(p_after_ac.submission_count, 1);
    assert_eq!(p_after_ac.accepted_count, 1);

    let stats_after_ac = get_user_problem_stats(&pool, Some(&bank_slug), Some(student.id), false)
        .await
        .unwrap();
    assert_eq!(stats_after_ac.solved_total, 1);
    assert_eq!(stats_after_ac.total_problems, 1);

    // Points idempotency: awarding AC points twice must only credit once
    award_submission_ac_points(&pool, &meta, sid).await.unwrap();
    let sum1 = get_user_points_summary(&pool, student.id, UserRole::User)
        .await
        .unwrap();
    assert!(sum1.lifetime_points > 0);
    award_submission_ac_points(&pool, &meta, sid).await.unwrap();
    let sum2 = get_user_points_summary(&pool, student.id, UserRole::User)
        .await
        .unwrap();
    assert_eq!(
        sum1.lifetime_points, sum2.lifetime_points,
        "duplicate AC award must be idempotent"
    );

    // Admin adjust & clawback
    admin_adjust_user_points(
        &pool,
        student.id,
        AdminAdjustMode::Grant,
        50,
        "bonus",
        admin.id,
    )
    .await
    .unwrap();
    let (_, ledger_total) = list_user_point_ledger(&pool, student.id, None, 1, 20)
        .await
        .unwrap();
    assert!(ledger_total >= 2);

    let clawback = clawback_problem_ac_points(&pool, student.id, p_pub.id, 0, "bad data", admin.id)
        .await
        .unwrap();
    assert!(clawback.clawed_balance > 0);

    // Plagiarism upsert & list
    let sid2 = create_submission(
        &pool,
        CreateSubmissionInput {
            user_id: student2.id,
            problem_id: p_pub.id,
            contest_id: None,
            language_id: 1,
            source: "#include <iostream>\nint main(){int x,y;std::cin>>x>>y;std::cout<<x+y;}\n",
            ip: None,
            priority: 10,
            virtual_round_id: None,
            homework_id: None,
        },
    )
    .await
    .unwrap();
    let tok3 = uniq("dtok");
    let _ = claim_next_submission(&pool, "node-test-1", "api-1", &tok3, &[1], &[])
        .await
        .unwrap()
        .unwrap();
    finish_submission(
        &pool,
        FinishSubmissionInput {
            submission_id: sid2,
            problem_id: p_pub.id,
            result: JudgeResult::Accepted,
            time_ms: 10,
            memory_kb: 1024,
            pass_rate: Some(1.0),
            judge_detail: vec![],
            score: 0.0,
            score_max: 0,
            subtask_scores: vec![],
            compile_output: None,
            runtime_output: None,
            error_message: None,
        },
        &tok3,
    )
    .await
    .unwrap();

    let cands = fetch_candidate_ac_sources(&pool, sid2, student2.id, p_pub.id, None, 50)
        .await
        .unwrap();
    assert!(cands.iter().any(|c| c.submission_id == sid));
    upsert_similarity_match(&pool, sid2, sid, p_pub.id, None, 98)
        .await
        .unwrap();
    let matches = list_plagiarism_matches(&pool, Some(p_pub.id), None, 80, 20)
        .await
        .unwrap();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].similarity_pct, 98);

    // Rejudge submission #1 and downgrade AC -> WA: counts + user_problem_status MUST reconcile!
    let rejudged = rejudge_by_scope(&pool, "submission", sid).await.unwrap();
    assert_eq!(rejudged, 1);
    let tok_re = uniq("dtok");
    let claimed_re = claim_next_submission(&pool, "node-test-1", "api-1", &tok_re, &[1], &[])
        .await
        .unwrap()
        .unwrap();
    assert_eq!(claimed_re.id, sid);
    finish_submission(
        &pool,
        FinishSubmissionInput {
            submission_id: sid,
            problem_id: p_pub.id,
            result: JudgeResult::WrongAnswer,
            time_ms: 15,
            memory_kb: 2048,
            pass_rate: Some(0.0),
            judge_detail: vec![],
            score: 0.0,
            score_max: 0,
            subtask_scores: vec![],
            compile_output: None,
            runtime_output: None,
            error_message: None,
        },
        &tok_re,
    )
    .await
    .unwrap();

    recalculate_problem_counts(&pool, p_pub.id).await.unwrap();
    let p_after_wa = get_problem_by_id(&pool, p_pub.id, true)
        .await
        .unwrap()
        .unwrap();
    // Only student2's submission remains AC
    assert_eq!(p_after_wa.accepted_count, 1);
    assert_eq!(p_after_wa.submission_count, 2);

    // Verify student1's solve status downgraded from Solved -> Attempted
    let (status_row,): (UserProblemSolveStatus,) = sqlx::query_as(
        "SELECT status FROM user_problem_status WHERE user_id = $1 AND problem_id = $2",
    )
    .bind(student.id)
    .bind(p_pub.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(status_row, UserProblemSolveStatus::Attempted);

    // Submission detail & list filtering
    let detail = get_submission_detail(&pool, sid).await.unwrap().unwrap();
    assert_eq!(detail.status, SubmissionStatus::Finished);
    assert_eq!(detail.result, Some(JudgeResult::WrongAnswer));

    let (subs, sub_total) = list_submissions(
        &pool,
        ListSubmissionsFilter {
            include_hidden_problems: false,
            viewer_user_id: Some(student.id),
            user_id: Some(student.id),
            username: None,
            problem_id: Some(p_pub.id),
            contest_id: None,
            language_id: Some(1),
            status: Some(SubmissionStatus::Finished),
            result: Some(JudgeResult::WrongAnswer),
            query: None,
            virtual_round_id: None,
            page: 1,
            page_size: 20,
        },
    )
    .await
    .unwrap();
    assert_eq!(sub_total, 1);
    assert_eq!(subs[0].id, sid);

    // Fail submission test
    let sid_fail = create_submission(
        &pool,
        CreateSubmissionInput {
            user_id: student.id,
            problem_id: p_pub.id,
            contest_id: None,
            language_id: 1,
            source: "bad",
            ip: None,
            priority: 10,
            virtual_round_id: None,
            homework_id: None,
        },
    )
    .await
    .unwrap();
    let tok_fail = uniq("dtok");
    let _ = claim_next_submission(&pool, "node-test-1", "api-1", &tok_fail, &[1], &[])
        .await
        .unwrap()
        .unwrap();
    fail_submission(&pool, sid_fail, Some(&tok_fail), "sandbox crash")
        .await
        .unwrap();
    let failed_row = get_submission_detail(&pool, sid_fail)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(failed_row.status, SubmissionStatus::Failed);

    // Profile activity & language stats
    let now = Utc::now();
    let days = get_user_activity_days(
        &pool,
        student.id,
        now - Duration::days(30),
        now + Duration::days(1),
        "Asia/Shanghai",
        false,
    )
    .await
    .unwrap();
    assert!(!days.is_empty());
    let lstats = get_user_language_stats(&pool, student2.id, false, 10)
        .await
        .unwrap();
    assert!(!lstats.is_empty());

    // Batch update + problem update + cleanup
    let affected = batch_update_problems(
        &pool,
        BatchUpdateProblemsInput {
            problem_ids: &[p_hid.id],
            bank_id: Some(Some(bank.id)),
            difficulty: Some(300),
            is_visible: Some(false),
            add_tag_ids: None,
            remove_tag_ids: None,
            replace_tag_ids: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(affected, 1);

    update_problem(
        &pool,
        p_hid.id,
        UpdateProblemInput {
            title: Some("Hidden Updated"),
            statement_md: None,
            input_md: None,
            output_md: None,
            sample_input: None,
            sample_output: None,
            samples: None,
            hint_md: None,
            source: None,
            difficulty: None,
            bank_id: None,
            tag_ids: None,
            time_limit_ms: None,
            memory_limit_kb: None,
            is_special_judge: None,
            is_visible: None,
        },
    )
    .await
    .unwrap();

    assert!(delete_problem_list(&pool, list_id).await.unwrap());
    assert!(delete_problem(&pool, p_hid.id).await.unwrap());
    assert!(delete_tag(&pool, tag.id).await.unwrap());
    let _ = delete_problem_bank(&pool, bank.id).await;
}

#[tokio::test]
async fn judges_custom_runs_announcements_email_logs_and_admin_overview() {
    let Some(pool) = test_pool().await else {
        return;
    };

    let admin = make_user(&pool, "ops", UserRole::Admin).await;

    // Judge tokens & nodes
    let tok_hash = uniq("hash");
    let tok = create_judge_token(
        &pool,
        "test-cluster",
        "hgoj_test",
        &tok_hash,
        Some(admin.id),
    )
    .await
    .unwrap();
    assert!(verify_judge_token_hash(&pool, &tok_hash).await.unwrap());
    assert!(list_judge_tokens(&pool)
        .await
        .unwrap()
        .iter()
        .any(|t| t.id == tok.id));
    assert!(revoke_judge_token(&pool, tok.id).await.unwrap());
    assert!(!verify_judge_token_hash(&pool, &tok_hash).await.unwrap());

    let node_id = uniq("judge");
    upsert_judge_node_online(
        &pool,
        &node_id,
        "Judge Test Node",
        "localhost",
        Some("127.0.0.1"),
        "3.13.0",
        "api-test-1",
        4,
        &[0, 1, 6, 21],
    )
    .await
    .unwrap();
    set_judge_node_draining(&pool, &node_id, true)
        .await
        .unwrap();
    increment_judge_node_stats(&pool, &node_id, 1, 0)
        .await
        .unwrap();
    let node = get_judge_node(&pool, &node_id).await.unwrap().unwrap();
    assert_eq!(node.status, JudgeNodeStatus::Draining);
    assert_eq!(node.total_completed, 1);
    assert!(list_judge_nodes(&pool)
        .await
        .unwrap()
        .iter()
        .any(|n| n.node_id == node_id));
    mark_judge_node_offline(&pool, &node_id, Some("api-test-1"))
        .await
        .unwrap();
    assert!(delete_offline_judge_node(&pool, &node_id).await.unwrap());

    // Drain any queued custom runs left by earlier tests so FIFO claim is deterministic
    sqlx::query("UPDATE custom_runs SET status = 'failed' WHERE status = 'queued'")
        .execute(&pool)
        .await
        .unwrap();

    // Custom runs
    let run_id = create_custom_run(&pool, admin.id, 6, "print(42)", "")
        .await
        .unwrap();
    assert!(has_queued_custom_runs(&pool).await.unwrap());
    let rtok1 = uniq("rtok");
    let cr = claim_next_custom_run(&pool, "node-x", "api-1", &rtok1, &[6])
        .await
        .unwrap()
        .expect("claim custom run");
    assert_eq!(cr.id, run_id);
    assert!(requeue_custom_run_by_token(&pool, run_id, &rtok1)
        .await
        .unwrap());
    let rtok2 = uniq("rtok");
    let cr2 = claim_next_custom_run(&pool, "node-x", "api-1", &rtok2, &[6])
        .await
        .unwrap()
        .unwrap();
    assert_eq!(cr2.id, run_id);
    assert!(finish_custom_run(
        &pool,
        FinishCustomRunInput {
            id: run_id,
            result: JudgeResult::Accepted,
            time_ms: 5,
            memory_kb: 1024,
            stdout_text: Some("42\n".into()),
            stderr_text: None,
            compile_output: None,
            error_message: None,
        },
        &rtok2
    )
    .await
    .unwrap()
    .is_some());
    let run_row = get_custom_run(&pool, run_id).await.unwrap().unwrap();
    assert_eq!(run_row.stdout_text.as_deref(), Some("42\n"));

    // Announcements CRUD
    let ann = create_announcement(&pool, admin.id, "Maintenance", "Body text", true, true)
        .await
        .unwrap();
    assert_eq!(
        get_announcement_by_id(&pool, ann.id, false)
            .await
            .unwrap()
            .unwrap()
            .title,
        "Maintenance"
    );
    let _ = update_announcement(&pool, ann.id, Some("Updated"), None, Some(false), None)
        .await
        .unwrap();
    assert!(!list_announcements(&pool, true, 1, 10)
        .await
        .unwrap()
        .0
        .is_empty());
    assert!(delete_announcement(&pool, ann.id).await.unwrap());

    // Email logs
    insert_email_send_log(
        &pool,
        InsertEmailSendLog {
            email_masked: "o***@test.hgoj.local",
            email_domain: "test.hgoj.local",
            purpose: "verify_email",
            provider_id: "console",
            provider_kind: "console",
            status: "sent",
            provider_msg_id: Some("msg-1"),
            error_message: None,
            client_ip: Some("127.0.0.1"),
        },
    )
    .await
    .unwrap();
    let (elogs, etotal) = list_email_send_logs(
        &pool,
        Some("sent"),
        Some("console"),
        Some("verify_email"),
        1,
        10,
    )
    .await
    .unwrap();
    assert!(etotal >= 1);
    assert!(!elogs.is_empty());

    // Queue depth, overview stats, admin overview
    let _q = get_queue_depth(&pool).await.unwrap();
    let _st = get_stats_overview(&pool).await.unwrap();
    let ov = get_admin_overview(&pool).await.unwrap();
    assert_eq!(ov.level_distribution.len(), 7);
    assert_eq!(ov.trend.len(), 14);
    assert!(ov.users.total >= 1);
}

#[allow(clippy::too_many_arguments)]
async fn disc_comment(
    pool: &PgPool,
    target_type: CommentTargetType,
    target_id: i64,
    author_id: i64,
    parent_id: Option<i64>,
    status: CommentStatus,
    content: &str,
    spoiler: bool,
) -> i64 {
    create_comment(
        pool,
        CreateCommentInput {
            target_type,
            target_id,
            parent_id,
            author_id,
            content_md: content,
            content_hash: &uniq("h"),
            contains_spoiler: spoiler,
            status,
            client_ip: "10.1.2.3",
            matched_rules: &[],
        },
    )
    .await
    .unwrap()
}

async fn reply_count(pool: &PgPool, id: i64) -> i32 {
    let (n,): (i32,) = sqlx::query_as("SELECT reply_count FROM comments WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap();
    n
}

#[tokio::test]
async fn global_discussions_feed_personal_and_admin_flow() {
    let Some(pool) = test_pool().await else {
        return;
    };
    let admin = make_user(&pool, "disc_admin", UserRole::Admin).await;
    let u1 = make_user(&pool, "disc_u1", UserRole::User).await;
    let u2 = make_user(&pool, "disc_u2", UserRole::User).await;
    let cfg = get_comment_config(&pool).await.unwrap();
    let token = uniq("discfeed");
    let slug = format!("t-{}", &Uuid::new_v4().simple().to_string()[..10]);
    let channel = create_discussion_channel(
        &pool,
        &CreateDiscussionChannelInput {
            slug,
            name: format!("{token}频道"),
            name_en: "Test Channel".into(),
            description: String::new(),
            description_en: String::new(),
            accent: "blue".into(),
            sort_order: 50,
            is_visible: true,
            comments_locked: false,
        },
    )
    .await
    .unwrap();

    let channels = list_discussion_channels(&pool, false).await.unwrap();
    assert!(channels
        .iter()
        .any(|c| c.id == channel.id && c.comment_count == 0));

    let root_content = format!("{token} hello **world**");
    let root_id = disc_comment(
        &pool,
        CommentTargetType::Global,
        channel.id,
        u1.id,
        None,
        CommentStatus::Published,
        &root_content,
        false,
    )
    .await;
    let reply_id = disc_comment(
        &pool,
        CommentTargetType::Global,
        channel.id,
        u2.id,
        Some(root_id),
        CommentStatus::Published,
        &format!("{token} reply"),
        false,
    )
    .await;
    let spoiler_id = disc_comment(
        &pool,
        CommentTargetType::Global,
        channel.id,
        u1.id,
        None,
        CommentStatus::Published,
        &format!("{token} spoiler body"),
        true,
    )
    .await;

    let state = inspect_comment_target(
        &pool,
        &cfg,
        CommentTargetType::Global,
        channel.id,
        Some(u1.id),
        Some(UserRole::User),
        false,
    )
    .await
    .unwrap();
    assert!(state.exists && state.visible && !state.locked && !state.can_manage);
    set_target_comments_locked(&pool, CommentTargetType::Global, channel.id, true)
        .await
        .unwrap();
    let locked = inspect_comment_target(
        &pool,
        &cfg,
        CommentTargetType::Global,
        channel.id,
        Some(u1.id),
        Some(UserRole::User),
        false,
    )
    .await
    .unwrap();
    assert!(locked.locked);
    set_target_comments_locked(&pool, CommentTargetType::Global, channel.id, false)
        .await
        .unwrap();

    let (items, total) = list_public_comment_feed(
        &pool,
        CommentFeedScope::All,
        CommentFeedSort::Newest,
        Some(&token),
        1,
        20,
        AvatarProvider::Cravatar,
        true,
    )
    .await
    .unwrap();
    assert_eq!(total, 2);
    let item = items.iter().find(|i| i.id == root_id).unwrap();
    assert_eq!(item.target_title, format!("{token}频道"));
    assert!(item.excerpt.contains("hello"));
    assert!(!item.excerpt.contains("**"));
    assert!(item.author.avatar_url.is_some());
    let spoiler = items.iter().find(|i| i.id == spoiler_id).unwrap();
    assert!(spoiler.contains_spoiler && spoiler.excerpt.is_empty());

    let (mine, mine_total) = list_my_comments(
        &pool,
        u1.id,
        MyCommentStatusFilter::All,
        Some(CommentTargetType::Global),
        Some(&token),
        1,
        20,
        UserRole::User,
        false,
        &cfg,
    )
    .await
    .unwrap();
    assert_eq!(mine_total, 2);
    assert!(mine
        .iter()
        .all(|m| m.target_accessible && m.target_title.is_some()));
    let summary = get_my_comment_summary(&pool, u1.id, true).await.unwrap();
    assert_eq!(summary.total_comments, 2);
    assert_eq!(summary.received_replies_count, 1);

    let (replies, replies_total) =
        list_received_replies(&pool, u1.id, 1, 20, AvatarProvider::None, true)
            .await
            .unwrap();
    assert_eq!(replies_total, 1);
    assert_eq!(replies[0].id, reply_id);
    assert!(replies[0].quoted_excerpt.contains("hello"));

    update_discussion_channel(
        &pool,
        channel.id,
        &UpdateDiscussionChannelInput {
            is_visible: Some(false),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let (hidden_feed, _) = list_public_comment_feed(
        &pool,
        CommentFeedScope::All,
        CommentFeedSort::Newest,
        Some(&token),
        1,
        20,
        AvatarProvider::None,
        true,
    )
    .await
    .unwrap();
    assert!(hidden_feed.is_empty());
    let (hidden_mine, _) = list_my_comments(
        &pool,
        u1.id,
        MyCommentStatusFilter::All,
        Some(CommentTargetType::Global),
        Some(&token),
        1,
        20,
        UserRole::User,
        false,
        &cfg,
    )
    .await
    .unwrap();
    assert!(hidden_mine
        .iter()
        .all(|m| !m.target_accessible && m.target_title.is_none()));
    let (hidden_replies, _) =
        list_received_replies(&pool, u1.id, 1, 20, AvatarProvider::None, true)
            .await
            .unwrap();
    assert!(hidden_replies.is_empty());
    update_discussion_channel(
        &pool,
        channel.id,
        &UpdateDiscussionChannelInput {
            is_visible: Some(true),
            ..Default::default()
        },
    )
    .await
    .unwrap();

    let detail = get_admin_comment_detail(&pool, root_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(detail.content_md, root_content);
    assert!(detail.reports.is_empty());
    let admin_summary = get_admin_comment_summary(&pool, &cfg).await.unwrap();
    assert!(admin_summary.actionable_count >= 0);

    let (admin_rows, _) = admin_list_comments(
        &pool,
        AdminCommentsFilter {
            status: None,
            has_open_reports: None,
            target_type: Some(CommentTargetType::Global),
            target_id: Some(channel.id),
            author_id: None,
            client_ip: None,
            q: Some(&token),
            only_actionable: Some(false),
            sort: AdminCommentSort::Newest,
            page: 1,
            page_size: 50,
        },
    )
    .await
    .unwrap();
    let admin_root = admin_rows.iter().find(|r| r.id == root_id).unwrap();
    assert_eq!(
        admin_root.target_title.as_deref(),
        Some(format!("{token}频道").as_str())
    );
    assert!(admin_root.content_excerpt.contains("hello"));

    let before = reply_count(&pool, root_id).await;
    let pending_reply = disc_comment(
        &pool,
        CommentTargetType::Global,
        channel.id,
        u2.id,
        Some(root_id),
        CommentStatus::PendingReview,
        &format!("{token} pending reply"),
        false,
    )
    .await;
    let approved = admin_batch_moderate_comments(
        &pool,
        admin.id,
        &[pending_reply],
        ModerateCommentAction::Approve,
        "ok",
    )
    .await
    .unwrap();
    assert_eq!(approved.approved_count, 1);
    assert_eq!(reply_count(&pool, root_id).await, before + 1);
    let approved_again = admin_batch_moderate_comments(
        &pool,
        admin.id,
        &[pending_reply],
        ModerateCommentAction::Approve,
        "ok",
    )
    .await
    .unwrap();
    assert_eq!(approved_again.approved_count, 0);
    assert_eq!(reply_count(&pool, root_id).await, before + 1);
    let deleted = admin_batch_moderate_comments(
        &pool,
        admin.id,
        &[pending_reply],
        ModerateCommentAction::Delete,
        "spam",
    )
    .await
    .unwrap();
    assert_eq!(deleted.deleted_count, 1);
    assert_eq!(reply_count(&pool, root_id).await, before);
    let deleted_again = admin_batch_moderate_comments(
        &pool,
        admin.id,
        &[pending_reply],
        ModerateCommentAction::Delete,
        "spam",
    )
    .await
    .unwrap();
    assert_eq!(deleted_again.deleted_count, 0);

    // Problem target: visible -> shown; hidden -> excluded.
    let (problem_id,): (i64,) = sqlx::query_as(
        "INSERT INTO problems (title, time_limit_ms, memory_limit_kb) VALUES ($1, 1000, 262144) RETURNING id",
    )
    .bind(format!("{token} problem"))
    .fetch_one(&pool)
    .await
    .unwrap();
    disc_comment(
        &pool,
        CommentTargetType::Problem,
        problem_id,
        u1.id,
        None,
        CommentStatus::Published,
        &format!("{token} problem comment"),
        false,
    )
    .await;
    let (problem_feed, _) = list_public_comment_feed(
        &pool,
        CommentFeedScope::Problem,
        CommentFeedSort::Newest,
        Some(&token),
        1,
        20,
        AvatarProvider::None,
        true,
    )
    .await
    .unwrap();
    assert!(problem_feed.iter().any(|i| i.target_id == problem_id));
    sqlx::query("UPDATE problems SET is_visible = false WHERE id = $1")
        .bind(problem_id)
        .execute(&pool)
        .await
        .unwrap();
    let (hidden_problem_feed, _) = list_public_comment_feed(
        &pool,
        CommentFeedScope::Problem,
        CommentFeedSort::Newest,
        Some(&token),
        1,
        20,
        AvatarProvider::None,
        true,
    )
    .await
    .unwrap();
    assert!(hidden_problem_feed.is_empty());

    // Contest target: ended/public -> shown; private/password/frozen -> excluded.
    let (contest_id,): (i64,) = sqlx::query_as(
        "INSERT INTO contests (title, start_at, end_at, is_public, is_visible) VALUES ($1, now() - interval '2 days', now() - interval '1 day', true, true) RETURNING id",
    )
    .bind(format!("{token} contest"))
    .fetch_one(&pool)
    .await
    .unwrap();
    disc_comment(
        &pool,
        CommentTargetType::Contest,
        contest_id,
        u1.id,
        None,
        CommentStatus::Published,
        &format!("{token} contest comment"),
        false,
    )
    .await;
    let (contest_feed, _) = list_public_comment_feed(
        &pool,
        CommentFeedScope::Contest,
        CommentFeedSort::Newest,
        Some(&token),
        1,
        20,
        AvatarProvider::None,
        true,
    )
    .await
    .unwrap();
    assert!(contest_feed.iter().any(|i| i.target_id == contest_id));
    for sql in [
        "UPDATE contests SET is_public = false WHERE id = $1",
        "UPDATE contests SET is_public = true, password_hash = 'x' WHERE id = $1",
        "UPDATE contests SET password_hash = NULL, rule_config = '{\"freeze_after_end\": true}'::jsonb WHERE id = $1",
    ] {
        sqlx::query(sql).bind(contest_id).execute(&pool).await.unwrap();
        let (feed, _) = list_public_comment_feed(
            &pool,
            CommentFeedScope::Contest,
            CommentFeedSort::Newest,
            Some(&token),
            1,
            20,
            AvatarProvider::None,
            true,
        )
        .await
        .unwrap();
        assert!(feed.is_empty(), "contest comment leaked for: {sql}");
    }
    sqlx::query("UPDATE contests SET unfrozen_at = now() WHERE id = $1")
        .bind(contest_id)
        .execute(&pool)
        .await
        .unwrap();
    let (unfrozen_feed, _) = list_public_comment_feed(
        &pool,
        CommentFeedScope::Contest,
        CommentFeedSort::Newest,
        Some(&token),
        1,
        20,
        AvatarProvider::None,
        true,
    )
    .await
    .unwrap();
    assert!(unfrozen_feed.iter().any(|i| i.target_id == contest_id));

    // Active contest locks problem comments only when the config flag is on.
    let (active_contest,): (i64,) = sqlx::query_as(
        "INSERT INTO contests (title, start_at, end_at, is_public, is_visible) VALUES ($1, now() - interval '1 hour', now() + interval '1 hour', true, true) RETURNING id",
    )
    .bind(format!("{token} active contest"))
    .fetch_one(&pool)
    .await
    .unwrap();
    let (active_problem,): (i64,) = sqlx::query_as(
        "INSERT INTO problems (title, time_limit_ms, memory_limit_kb) VALUES ($1, 1000, 262144) RETURNING id",
    )
    .bind(format!("{token} active problem"))
    .fetch_one(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO contest_problems (contest_id, problem_id, label, ordinal) VALUES ($1, $2, 'A', 1)")
        .bind(active_contest)
        .bind(active_problem)
        .execute(&pool)
        .await
        .unwrap();
    disc_comment(
        &pool,
        CommentTargetType::Problem,
        active_problem,
        u1.id,
        None,
        CommentStatus::Published,
        &format!("{token} active contest problem comment"),
        false,
    )
    .await;
    let (locked_feed, _) = list_public_comment_feed(
        &pool,
        CommentFeedScope::Problem,
        CommentFeedSort::Newest,
        Some(&token),
        1,
        20,
        AvatarProvider::None,
        true,
    )
    .await
    .unwrap();
    assert!(!locked_feed.iter().any(|i| i.target_id == active_problem));
    let (unlocked_feed, _) = list_public_comment_feed(
        &pool,
        CommentFeedScope::Problem,
        CommentFeedSort::Newest,
        Some(&token),
        1,
        20,
        AvatarProvider::None,
        false,
    )
    .await
    .unwrap();
    assert!(unlocked_feed.iter().any(|i| i.target_id == active_problem));
}

#[tokio::test]
async fn device_auth_lifecycle_single_use_and_expiration() {
    let Some(pool) = test_pool().await else {
        return;
    };
    let user = make_user(&pool, "devauth", UserRole::User).await;
    let hash_hex = format!(
        "{:064x}",
        Uuid::new_v4().as_u128() ^ (Uuid::new_v4().as_u128() >> 1)
    );
    let user_code = format!(
        "{}-{}",
        Uuid::new_v4().simple().to_string()[..4].to_uppercase(),
        Uuid::new_v4().simple().to_string()[4..8].to_uppercase()
    );

    let created = create_device_auth_request(
        &pool,
        &CreateDeviceAuthInput {
            device_code_hash: hash_hex.clone(),
            user_code: user_code.clone(),
            client_name: "HGOJ Desktop (macOS)".into(),
            ip_address: "127.0.0.1".into(),
            expires_at: Utc::now() + Duration::minutes(10),
        },
    )
    .await
    .expect("create device auth request");
    assert_eq!(created.status, "pending");
    assert!(find_device_auth_by_user_code(&pool, &user_code)
        .await
        .unwrap()
        .is_some());

    // Pending before approval
    assert!(matches!(
        poll_and_consume_device_auth(&pool, &hash_hex)
            .await
            .unwrap(),
        ConsumeDeviceAuthOutcome::Pending
    ));

    // Approve once succeeds; second approval is rejected
    match approve_device_auth_request(&pool, &user_code, user.id)
        .await
        .unwrap()
    {
        ApproveDeviceAuthOutcome::Approved(row) => {
            assert_eq!(row.status, "approved");
            assert_eq!(row.user_id, Some(user.id));
        }
        other => panic!("expected Approved, got {other:?}"),
    }
    assert!(matches!(
        approve_device_auth_request(&pool, &user_code, user.id)
            .await
            .unwrap(),
        ApproveDeviceAuthOutcome::AlreadyProcessed
    ));

    // Consume once succeeds; second consumption is rejected
    match poll_and_consume_device_auth(&pool, &hash_hex)
        .await
        .unwrap()
    {
        ConsumeDeviceAuthOutcome::Consumed(row) => {
            assert_eq!(row.status, "consumed");
            assert_eq!(row.user_id, Some(user.id));
            assert!(row.consumed_at.is_some());
        }
        other => panic!("expected Consumed, got {other:?}"),
    }
    assert!(matches!(
        poll_and_consume_device_auth(&pool, &hash_hex)
            .await
            .unwrap(),
        ConsumeDeviceAuthOutcome::AlreadyConsumed
    ));

    // Expired request cannot be approved or consumed
    let exp_hash = format!("{:064x}", Uuid::new_v4().as_u128());
    let exp_code = format!(
        "{}-{}",
        Uuid::new_v4().simple().to_string()[..4].to_uppercase(),
        Uuid::new_v4().simple().to_string()[4..8].to_uppercase()
    );
    create_device_auth_request(
        &pool,
        &CreateDeviceAuthInput {
            device_code_hash: exp_hash.clone(),
            user_code: exp_code.clone(),
            client_name: "Expired Desktop".into(),
            ip_address: "127.0.0.1".into(),
            expires_at: Utc::now() - Duration::hours(2),
        },
    )
    .await
    .unwrap();
    assert!(matches!(
        approve_device_auth_request(&pool, &exp_code, user.id)
            .await
            .unwrap(),
        ApproveDeviceAuthOutcome::Expired
    ));
    assert!(matches!(
        poll_and_consume_device_auth(&pool, &exp_hash)
            .await
            .unwrap(),
        ConsumeDeviceAuthOutcome::Expired
    ));
    let purged = purge_stale_device_auth_requests(&pool).await.unwrap();
    assert!(purged >= 1);
}

#[tokio::test]
async fn audit_logs_support_filters_facets_and_retention() {
    let Some(pool) = test_pool().await else {
        return;
    };

    let admin = make_user(&pool, "audit_admin", UserRole::Admin).await;
    let marker = uniq("audit");

    let mut success = AuditEvent::new(
        AuditCategory::Admin,
        format!("{marker}_create"),
        "create",
        AuditOutcome::Success,
        AuditSeverity::Info,
    )
    .with_actor(AuditActor::user(admin.id, admin.username.clone(), "admin"))
    .with_target(AuditTarget::new("marker", marker.clone()).with_label("Marker Target"))
    .with_details(serde_json::json!({ "path_params": { "id": marker } }));
    success.request = Some(AuditRequestContext {
        method: "POST".into(),
        path: "/api/v1/admin/markers".into(),
        route: "/api/v1/admin/markers".into(),
        status_code: 201,
        client_ip: "203.0.113.9".into(),
        user_agent: "hgoj-test/1.0".into(),
        duration_ms: Some(7),
        request_id: "req-audit-1".into(),
    });
    insert_audit_event(&pool, &success).await.unwrap();

    let mut denied = AuditEvent::new(
        AuditCategory::Auth,
        format!("{marker}_login"),
        "login",
        AuditOutcome::Denied,
        AuditSeverity::Warning,
    )
    .with_reason("invalid_credentials")
    .with_details(serde_json::json!({ "identifier": "a***@example.com" }));
    denied.request = Some(AuditRequestContext {
        method: "POST".into(),
        path: "/api/v1/auth/login".into(),
        route: "/api/v1/auth/login".into(),
        status_code: 401,
        client_ip: "203.0.113.10".into(),
        user_agent: "hgoj-test/1.0".into(),
        duration_ms: Some(3),
        request_id: "req-audit-2".into(),
    });
    insert_audit_event(&pool, &denied).await.unwrap();

    let success_action = format!("{marker}_create");
    let (rows, total) = list_audit_logs(
        &pool,
        AuditLogFilter {
            action: Some(&success_action),
            max_page_size: None,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(total, 1);
    assert_eq!(rows[0].actor_username, admin.username);
    assert_eq!(rows[0].actor_role, "admin");
    assert_eq!(rows[0].target_label, "Marker Target");
    assert_eq!(rows[0].status_code, 201);
    assert_eq!(rows[0].details["path_params"]["id"], marker);

    // Numeric actor filter must match actor_user_id even when username does not contain the ID.
    let admin_id_str = admin.id.to_string();
    let (by_id_rows, by_id_total) = list_audit_logs(
        &pool,
        AuditLogFilter {
            actor: Some(&admin_id_str),
            action: Some(&success_action),
            max_page_size: None,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(by_id_total, 1);
    assert_eq!(by_id_rows[0].actor_user_id, Some(admin.id));

    let (denied_rows, denied_total) = list_audit_logs(
        &pool,
        AuditLogFilter {
            category: Some("auth"),
            outcome: Some("denied"),
            q: Some(&marker),
            max_page_size: None,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(denied_total, 1);
    assert_eq!(denied_rows[0].reason, "invalid_credentials");
    assert_eq!(denied_rows[0].outcome, "denied");

    let facets = get_audit_log_facets(&pool).await.unwrap();
    assert!(facets
        .actions
        .iter()
        .any(|item| item.value == success_action));
    assert!(facets.categories.iter().any(|item| item.value == "admin"));
    assert!(facets.sources.iter().any(|item| item.value == "web"));

    let categories = list_audit_categories(&pool).await.unwrap();
    assert!(categories.iter().any(|category| category == "admin"));
    assert!(categories.iter().any(|category| category == "auth"));

    // Verify the generic model accepts a future event source/category without a migration.
    let future = AuditEvent::new(
        AuditCategory::System,
        format!("{marker}_system_event"),
        "system_event",
        AuditOutcome::Failure,
        AuditSeverity::Critical,
    )
    .with_source(hgoj_domain::AuditSource::Judge)
    .with_actor(AuditActor::judge("node-1"));
    insert_audit_event(&pool, &future).await.unwrap();
    let future_action = format!("{marker}_system_event");
    let (future_rows, future_total) = list_audit_logs(
        &pool,
        AuditLogFilter {
            source: Some("judge"),
            action: Some(&future_action),
            max_page_size: None,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(future_total, 1);
    assert_eq!(future_rows[0].actor_kind, "judge");

    // Backdate the admin row and prune only the admin category.
    sqlx::query("UPDATE audit_logs SET created_at = now() - interval '10 days' WHERE action = $1")
        .bind(&success_action)
        .execute(&pool)
        .await
        .unwrap();
    let removed = prune_audit_logs(&pool, 5, Some("admin"), None)
        .await
        .unwrap();
    assert!(removed >= 1);
    let (_, remaining) = list_audit_logs(
        &pool,
        AuditLogFilter {
            action: Some(&success_action),
            max_page_size: None,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(remaining, 0);
}

#[tokio::test]
async fn v3_18_solutions_notifications_samples_and_sessions() {
    let Some(pool) = test_pool().await else {
        return;
    };

    use hgoj_db::notifications::{
        count_unread_notifications, create_notification, delete_notification, list_notifications,
        mark_all_notifications_read, mark_notification_read, prune_old_notifications,
        CreateNotificationInput,
    };
    use hgoj_db::points::{admin_adjust_user_points, AdminAdjustMode};
    use hgoj_db::sessions::{
        delete_other_user_sessions, delete_session_by_public_id, list_user_sessions,
        rotate_session_for_user_with_meta, RevokeSessionOutcome,
    };
    use hgoj_db::solutions::{
        admin_get_solution_detail, admin_moderate_solution, admin_solution_summary,
        create_solution, get_solution_config, get_solution_detail, list_problem_solutions,
        tip_solution, toggle_solution_like, update_solution, CreateSolutionInput,
    };
    use hgoj_domain::{
        notification_kind, AvatarProvider, CommentStatus, ProblemSample, SessionMeta,
        SolutionModerationAction, SolutionSort,
    };

    let admin = create_user(
        &pool,
        CreateUserInput {
            username: &uniq("adm18"),
            email: &format!("{}@example.com", uniq("adm18")),
            email_verified: true,
            password_hash: "hash",
            nickname: "Admin18",
            school: None,
            role: UserRole::Admin,
        },
    )
    .await
    .unwrap();
    let author = create_user(
        &pool,
        CreateUserInput {
            username: &uniq("auth18"),
            email: &format!("{}@example.com", uniq("auth18")),
            email_verified: true,
            password_hash: "hash",
            nickname: "Author18",
            school: None,
            role: UserRole::User,
        },
    )
    .await
    .unwrap();
    let tipper = create_user(
        &pool,
        CreateUserInput {
            username: &uniq("tip18"),
            email: &format!("{}@example.com", uniq("tip18")),
            email_verified: true,
            password_hash: "hash",
            nickname: "Tipper18",
            school: None,
            role: UserRole::User,
        },
    )
    .await
    .unwrap();

    // 1. Multi-samples creation & legacy sync
    let multi = vec![
        ProblemSample {
            input: "1 2\n".into(),
            output: "3\n".into(),
            explanation: "1+2=3".into(),
        },
        ProblemSample {
            input: "10 20\n".into(),
            output: "30\n".into(),
            explanation: String::new(),
        },
    ];
    let prob = create_problem(
        &pool,
        CreateProblemInput {
            title: &uniq("MultiSampleProb"),
            statement_md: "desc",
            input_md: "in",
            output_md: "out",
            sample_input: "",
            sample_output: "",
            samples: Some(&multi),
            hint_md: "",
            source: None,
            difficulty: 100,
            bank_id: None,
            tag_ids: &[],
            time_limit_ms: 1000,
            memory_limit_kb: 65536,
            is_special_judge: false,
            is_visible: true,
            created_by: Some(admin.id),
        },
    )
    .await
    .unwrap();
    assert_eq!(prob.samples.len(), 2);
    assert_eq!(prob.sample_input, "1 2\n");
    assert_eq!(prob.sample_output, "3\n");

    // 2. Active sessions listing & strict ownership revocation
    let s1 = rotate_session_for_user_with_meta(
        &pool,
        None,
        tipper.id,
        &SessionMeta::from_request(
            Some("10.0.0.1"),
            Some("Chrome/131 Mac OS X"),
            "password",
            false,
        ),
    )
    .await
    .unwrap();
    let s2 = rotate_session_for_user_with_meta(
        &pool,
        None,
        tipper.id,
        &SessionMeta::from_request(
            Some("10.0.0.2"),
            Some("HGOJDesktop/3.18 Windows"),
            "device_auth",
            true,
        ),
    )
    .await
    .unwrap();
    let sessions = list_user_sessions(&pool, tipper.id).await.unwrap();
    assert_eq!(sessions.len(), 2);
    // Cannot revoke own current session
    assert_eq!(
        delete_session_by_public_id(&pool, s1.public_id, tipper.id, &s1.id)
            .await
            .unwrap(),
        RevokeSessionOutcome::CannotRevokeCurrent
    );
    // Another user cannot revoke tipper's session (IDOR protection)
    assert_eq!(
        delete_session_by_public_id(&pool, s2.public_id, author.id, "other")
            .await
            .unwrap(),
        RevokeSessionOutcome::NotFound
    );
    // Owner can revoke other session
    assert_eq!(
        delete_session_by_public_id(&pool, s2.public_id, tipper.id, &s1.id)
            .await
            .unwrap(),
        RevokeSessionOutcome::Revoked
    );
    let _s3 = rotate_session_for_user_with_meta(&pool, None, tipper.id, &SessionMeta::default())
        .await
        .unwrap();
    assert_eq!(
        delete_other_user_sessions(&pool, tipper.id, &s1.id)
            .await
            .unwrap(),
        1
    );

    // 3. Notifications dedupe, read, read-all, delete & prune
    let n1 = create_notification(
        &pool,
        CreateNotificationInput {
            user_id: author.id,
            kind: notification_kind::SOLUTION_TIPPED,
            i18n_key: "notifications.events.solutionTipped",
            payload: serde_json::json!({"amount": 10}),
            actor_id: Some(tipper.id),
            actor_nickname: &tipper.nickname,
            actor_avatar_url: None,
            link_path: Some("/problems/1?tab=solutions"),
            dedupe_key: Some("tip:1"),
        },
    )
    .await
    .unwrap()
    .unwrap();
    // Dedupe key prevents duplicate insert
    let dup = create_notification(
        &pool,
        CreateNotificationInput {
            user_id: author.id,
            kind: notification_kind::SOLUTION_TIPPED,
            i18n_key: "notifications.events.solutionTipped",
            payload: serde_json::json!({"amount": 10}),
            actor_id: Some(tipper.id),
            actor_nickname: &tipper.nickname,
            actor_avatar_url: None,
            link_path: Some("https://evil.example"),
            dedupe_key: Some("tip:1"),
        },
    )
    .await
    .unwrap();
    assert!(dup.is_none());
    assert_eq!(
        count_unread_notifications(&pool, author.id).await.unwrap(),
        1
    );
    let (n_items, n_total) = list_notifications(&pool, author.id, true, None, 1, 10)
        .await
        .unwrap();
    assert_eq!(n_total, 1);
    assert_eq!(n_items[0].id, n1);
    assert!(mark_notification_read(&pool, author.id, n1).await.unwrap());
    assert_eq!(
        count_unread_notifications(&pool, author.id).await.unwrap(),
        0
    );
    assert_eq!(
        mark_all_notifications_read(&pool, author.id, None)
            .await
            .unwrap(),
        0
    );
    assert!(delete_notification(&pool, author.id, n1).await.unwrap());
    let _ = prune_old_notifications(&pool, 90).await.unwrap();

    // 4. Solutions CRUD, self-like forbidden, tipping dual-track & idempotency
    let sol_id = create_solution(
        &pool,
        CreateSolutionInput {
            problem_id: prob.id,
            author_id: author.id,
            language_id: Some(1),
            title: "C++ O(1) Solution",
            summary: "Direct sum",
            content_md: "Simply read a and b and output a + b in constant time.",
            content_hash: "hash18",
            status: CommentStatus::Published,
            client_ip: "127.0.0.1",
            matched_rules: &[],
        },
    )
    .await
    .unwrap();

    // Self-like rejected
    assert!(toggle_solution_like(&pool, sol_id, author.id, false)
        .await
        .is_err());
    let (liked, cnt) = toggle_solution_like(&pool, sol_id, tipper.id, false)
        .await
        .unwrap();
    assert!(liked && cnt == 1);

    // Grant tipper 100 balance & lifetime points
    admin_adjust_user_points(
        &pool,
        tipper.id,
        AdminAdjustMode::Grant,
        100,
        "test grant",
        admin.id,
    )
    .await
    .unwrap();
    let sol_cfg = get_solution_config(&pool).await.unwrap();

    // Self-tip rejected
    assert!(
        tip_solution(&pool, sol_id, author.id, 10, "", None, &sol_cfg, false)
            .await
            .is_err()
    );

    // Valid tip with idempotency key
    let t1 = tip_solution(
        &pool,
        sol_id,
        tipper.id,
        20,
        "Great!",
        Some("req-1"),
        &sol_cfg,
        false,
    )
    .await
    .unwrap();
    assert!(!t1.idempotent_replay);
    assert_eq!(t1.tipper_balance_after, 80);
    assert_eq!(t1.solution_tip_count, 1);
    assert_eq!(t1.solution_tip_user_count, 1);
    assert_eq!(t1.solution_tip_points_total, 20);

    // Replay same key & same params succeeds without double charge
    let t1_replay = tip_solution(
        &pool,
        sol_id,
        tipper.id,
        20,
        "Great!",
        Some("req-1"),
        &sol_cfg,
        false,
    )
    .await
    .unwrap();
    assert!(t1_replay.idempotent_replay);
    assert_eq!(t1_replay.tip_id, t1.tip_id);

    // Replay same key with different amount conflicts
    assert!(tip_solution(
        &pool,
        sol_id,
        tipper.id,
        30,
        "",
        Some("req-1"),
        &sol_cfg,
        false
    )
    .await
    .is_err());

    // Second tip by same tipper increases tip_count to 2 while distinct tip_user_count remains 1
    let t2 = tip_solution(
        &pool,
        sol_id,
        tipper.id,
        10,
        "Again!",
        Some("req-2"),
        &sol_cfg,
        false,
    )
    .await
    .unwrap();
    assert_eq!(t2.solution_tip_count, 2);
    assert_eq!(t2.solution_tip_user_count, 1);
    assert_eq!(t2.solution_tip_points_total, 30);

    // Verify dual-track invariant: tipper lifetime unchanged (100), author lifetime unchanged (0) while balance increased (+30)
    let tipper_after = find_by_id(&pool, tipper.id).await.unwrap().unwrap();
    let author_after = find_by_id(&pool, author.id).await.unwrap().unwrap();
    assert_eq!(tipper_after.points_balance, 70);
    assert_eq!(tipper_after.lifetime_points, 100);
    assert_eq!(author_after.points_balance, 30);
    assert_eq!(author_after.lifetime_points, 0);

    // Admin feature & detail check
    let mod_out = admin_moderate_solution(
        &pool,
        sol_id,
        SolutionModerationAction::Feature,
        admin.id,
        "excellent",
    )
    .await
    .unwrap();
    assert!(mod_out.is_featured);
    assert!(!mod_out.was_featured);
    let mod_again = admin_moderate_solution(
        &pool,
        sol_id,
        SolutionModerationAction::Feature,
        admin.id,
        "excellent",
    )
    .await
    .unwrap();
    assert!(mod_again.was_featured);
    assert!(mod_again.is_featured);
    let summary = admin_solution_summary(&pool).await.unwrap();
    assert!(summary.featured_total >= 1);
    let detail = admin_get_solution_detail(&pool, sol_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(detail.item.tip_points_total, 30);

    let (pub_list, pub_total) = list_problem_solutions(
        &pool,
        prob.id,
        None,
        true,
        SolutionSort::Recommended,
        Some(tipper.id),
        false,
        AvatarProvider::None,
        1,
        10,
    )
    .await
    .unwrap();
    assert_eq!(pub_total, 1);
    assert_eq!(pub_list[0].tip_user_count, 1);

    let pub_detail =
        get_solution_detail(&pool, sol_id, Some(tipper.id), false, AvatarProvider::None)
            .await
            .unwrap();
    assert_eq!(pub_detail.recent_tips.len(), 2);

    // Editing must not un-hide a reported solution or auto-approve a pending one.
    sqlx::query("UPDATE solutions SET status = 'hidden_by_reports' WHERE id = $1")
        .bind(sol_id)
        .execute(&pool)
        .await
        .unwrap();
    update_solution(
        &pool,
        sol_id,
        author.id,
        false,
        false,
        Some(1),
        "C++ O(1) Solution",
        "Direct sum",
        "Simply read a and b and output a + b. This is still the same solution.",
        "hash18b",
        true,
        &[],
    )
    .await
    .unwrap();
    let (status,): (CommentStatus,) = sqlx::query_as("SELECT status FROM solutions WHERE id = $1")
        .bind(sol_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, CommentStatus::HiddenByReports);

    sqlx::query("UPDATE solutions SET status = 'pending_review' WHERE id = $1")
        .bind(sol_id)
        .execute(&pool)
        .await
        .unwrap();
    update_solution(
        &pool,
        sol_id,
        author.id,
        false,
        false,
        Some(1),
        "C++ O(1) Solution",
        "Direct sum",
        "Updated content that is clean and long enough for review.",
        "hash18c",
        true,
        &[],
    )
    .await
    .unwrap();
    let (status,): (CommentStatus,) = sqlx::query_as("SELECT status FROM solutions WHERE id = $1")
        .bind(sol_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, CommentStatus::PendingReview);

    // Clearing a language is persisted as NULL.
    update_solution(
        &pool,
        sol_id,
        author.id,
        false,
        false,
        None,
        "C++ O(1) Solution",
        "Direct sum",
        "Updated content that is clean and long enough for review.",
        "hash18d",
        false,
        &[],
    )
    .await
    .unwrap();
    let (lang,): (Option<i16>,) = sqlx::query_as("SELECT language_id FROM solutions WHERE id = $1")
        .bind(sol_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(lang, None);
}

#[tokio::test]
async fn v3_19_asset_library_avatars_and_migration_jobs() {
    let Some(pool) = test_pool().await else {
        return;
    };
    let suffix = &Uuid::new_v4().simple().to_string()[..8];
    let user = make_user(&pool, &format!("asset{suffix}"), UserRole::Admin).await;

    fn leaked(value: String) -> &'static str {
        Box::leak(value.into_boxed_str())
    }
    let new_asset = |name: &'static str,
                     scope: hgoj_domain::AssetScope,
                     status: hgoj_domain::AssetReviewStatus| {
        hgoj_db::assets::NewAsset {
            kind: hgoj_domain::AssetKind::Image,
            mime: "image/png",
            ext: "png",
            original_name: name,
            object_key: leaked(format!("2026/12/{}.png", Uuid::new_v4())),
            storage_backend: hgoj_domain::StorageBackend::Local,
            size_bytes: 1234,
            width: Some(10),
            height: Some(10),
            sha256: leaked(format!("{:x}", 42u8)),
            scope_type: scope,
            scope_id: Some(user.id),
            review_status: status,
            uploaded_by: Some(user.id),
        }
    };

    // Internal id and public id are independent; public ids are UUIDv4 and unique.
    let first = hgoj_db::assets::insert_asset(
        &pool,
        &new_asset(
            "first.png",
            hgoj_domain::AssetScope::Problem,
            hgoj_domain::AssetReviewStatus::Approved,
        ),
    )
    .await
    .unwrap();
    let second = hgoj_db::assets::insert_asset(
        &pool,
        &new_asset(
            "second.png",
            hgoj_domain::AssetScope::Problem,
            hgoj_domain::AssetReviewStatus::Approved,
        ),
    )
    .await
    .unwrap();
    assert_ne!(first.id, second.id);
    assert_ne!(first.public_id, second.public_id);
    assert_eq!(first.public_id.get_version_num(), 4);
    assert!(
        hgoj_db::assets::find_asset_by_public_id(&pool, first.public_id)
            .await
            .unwrap()
            .is_some()
    );

    // Variants, explicit references and reference-protection counters.
    hgoj_db::assets::insert_variant(
        &pool,
        first.id,
        &hgoj_db::assets::NewVariant {
            variant: "thumb",
            mime: "image/webp",
            object_key: &format!("2026/12/{}.thumb.webp", Uuid::new_v4()),
            storage_backend: hgoj_domain::StorageBackend::Local,
            size_bytes: 99,
            width: Some(5),
            height: Some(5),
        },
    )
    .await
    .unwrap();
    assert_eq!(
        hgoj_db::assets::list_variants(&pool, first.id)
            .await
            .unwrap()
            .len(),
        1
    );

    let mut tx = pool.begin().await.unwrap();
    hgoj_db::assets::insert_reference_tx(&mut tx, first.id, "problem", 424242, "statement_md")
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert_eq!(
        hgoj_db::assets::count_references(&pool, first.id)
            .await
            .unwrap(),
        1
    );

    // Trash → restore → soft-deleted visibility → purge.
    assert!(
        hgoj_db::assets::soft_delete_asset(&pool, second.public_id, Some(user.id))
            .await
            .unwrap()
            .unwrap()
            .deleted_at
            .is_some()
    );
    assert!(hgoj_db::assets::restore_asset(&pool, second.public_id)
        .await
        .unwrap()
        .unwrap()
        .deleted_at
        .is_none());

    let usage = hgoj_db::assets::usage_summary(&pool, 0).await.unwrap();
    assert!(usage.total_bytes >= 2468);

    // Assets referenced by a target are enumerable for package export.
    let referenced = hgoj_db::assets::assets_for_target(&pool, "problem", 424242)
        .await
        .unwrap();
    assert_eq!(referenced.len(), 1);
    assert_eq!(referenced[0].public_id, first.public_id);

    // Only one pending avatar per user is allowed by the partial unique index.
    let pending = hgoj_db::assets::insert_asset(
        &pool,
        &new_asset(
            "avatar.webp",
            hgoj_domain::AssetScope::Avatar,
            hgoj_domain::AssetReviewStatus::Pending,
        ),
    )
    .await
    .unwrap();
    let duplicate = hgoj_db::assets::insert_asset(
        &pool,
        &new_asset(
            "avatar2.webp",
            hgoj_domain::AssetScope::Avatar,
            hgoj_domain::AssetReviewStatus::Pending,
        ),
    )
    .await;
    assert!(
        duplicate.is_err(),
        "pending avatar partial index must reject duplicates"
    );

    let mut tx = pool.begin().await.unwrap();
    hgoj_db::assets::approve_avatar_tx(&mut tx, pending.id, user.id)
        .await
        .unwrap();
    hgoj_db::users::set_user_avatar_tx(&mut tx, user.id, pending.id, pending.public_id)
        .await
        .unwrap();
    hgoj_db::assets::insert_reference_tx(&mut tx, pending.id, "user", user.id, "avatar")
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let refreshed = hgoj_db::users::find_by_id(&pool, user.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(refreshed.avatar_asset_id, Some(pending.id));
    assert_eq!(refreshed.avatar_asset_public_id, Some(pending.public_id));
    assert_eq!(
        hgoj_db::assets::count_pending_avatars(&pool).await.unwrap(),
        0
    );

    // Migration jobs record a target and can be canceled before completion.
    let job = hgoj_db::assets::create_migration_job(
        &pool,
        hgoj_domain::StorageBackend::S3,
        Some(user.id),
    )
    .await
    .unwrap();
    assert_eq!(job.status, "pending");
    let canceled = hgoj_db::assets::cancel_migration_job(&pool, job.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(canceled.status, "canceled");

    // Cleanup: remove references then purge both original assets.
    let mut tx = pool.begin().await.unwrap();
    hgoj_db::assets::delete_references_for_target_tx(&mut tx, "problem", 424242)
        .await
        .unwrap();
    hgoj_db::assets::delete_references_for_target_tx(&mut tx, "user", user.id)
        .await
        .unwrap();
    hgoj_db::users::clear_user_avatar_tx(&mut tx, user.id)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert!(hgoj_db::assets::purge_asset_row(&pool, first.id)
        .await
        .unwrap());
    assert!(hgoj_db::assets::purge_asset_row(&pool, second.id)
        .await
        .unwrap());
    assert!(hgoj_db::assets::purge_asset_row(&pool, pending.id)
        .await
        .unwrap());
}

#[tokio::test]
async fn subtask_partial_score_is_not_accepted_and_rejudge_downgrades() {
    let Some(pool) = test_pool().await else {
        return;
    };
    let student = make_user(&pool, "subtask_student", UserRole::User).await;
    let problem = create_problem(
        &pool,
        CreateProblemInput {
            title: "Subtask partial score",
            statement_md: "sum",
            input_md: "",
            output_md: "",
            sample_input: "1 2",
            sample_output: "3",
            samples: None,
            hint_md: "",
            source: None,
            difficulty: 100,
            bank_id: None,
            tag_ids: &[],
            time_limit_ms: 1000,
            memory_limit_kb: 65536,
            is_special_judge: false,
            is_visible: true,
            created_by: Some(student.id),
        },
    )
    .await
    .unwrap();

    // Clean queued jobs from earlier tests so this test claims its own submission.
    sqlx::query("UPDATE submissions SET status = 'failed' WHERE status = 'queued'")
        .execute(&pool)
        .await
        .unwrap();

    let sid = create_submission(
        &pool,
        CreateSubmissionInput {
            user_id: student.id,
            problem_id: problem.id,
            contest_id: None,
            language_id: 1,
            source: "int main(){}",
            ip: None,
            priority: 10,
            virtual_round_id: None,
            homework_id: None,
        },
    )
    .await
    .unwrap();

    let finish = |result: JudgeResult, score: f64| FinishSubmissionInput {
        submission_id: sid,
        problem_id: problem.id,
        result,
        time_ms: 10,
        memory_kb: 1024,
        pass_rate: Some(score / 100.0),
        judge_detail: vec![],
        score,
        score_max: 100,
        subtask_scores: vec![],
        compile_output: None,
        runtime_output: None,
        error_message: None,
    };

    let tok = uniq("subtask_tok");
    claim_next_submission(&pool, "node-subtask", "api-subtask", &tok, &[1], &[])
        .await
        .unwrap()
        .expect("claim");
    finish_submission(&pool, finish(JudgeResult::PartiallyAccepted, 60.0), &tok)
        .await
        .unwrap()
        .expect("finish partial");

    let row = get_problem_by_id(&pool, problem.id, true)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.accepted_count, 0, "partial score must not count as AC");
    let status: (UserProblemSolveStatus,) = sqlx::query_as(
        "SELECT status FROM user_problem_status WHERE user_id = $1 AND problem_id = $2",
    )
    .bind(student.id)
    .bind(problem.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(status.0, UserProblemSolveStatus::Attempted);

    // Rejudge as full score -> AC.
    rejudge_by_scope(&pool, "submission", sid).await.unwrap();
    let tok2 = uniq("subtask_tok");
    claim_next_submission(&pool, "node-subtask", "api-subtask", &tok2, &[1], &[])
        .await
        .unwrap()
        .expect("claim 2");
    finish_submission(&pool, finish(JudgeResult::Accepted, 100.0), &tok2)
        .await
        .unwrap()
        .expect("finish full");
    let row = get_problem_by_id(&pool, problem.id, true)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.accepted_count, 1);

    // Rejudge down to partial -> accepted_count and user status must downgrade.
    rejudge_by_scope(&pool, "submission", sid).await.unwrap();
    let tok3 = uniq("subtask_tok");
    claim_next_submission(&pool, "node-subtask", "api-subtask", &tok3, &[1], &[])
        .await
        .unwrap()
        .expect("claim 3");
    finish_submission(&pool, finish(JudgeResult::PartiallyAccepted, 30.0), &tok3)
        .await
        .unwrap()
        .expect("finish partial again");
    let row = get_problem_by_id(&pool, problem.id, true)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.accepted_count, 0);
    let status: (UserProblemSolveStatus,) = sqlx::query_as(
        "SELECT status FROM user_problem_status WHERE user_id = $1 AND problem_id = $2",
    )
    .bind(student.id)
    .bind(problem.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(status.0, UserProblemSolveStatus::Attempted);
}
