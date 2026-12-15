pub mod admin;
pub mod admin_dashboard;
pub mod assets;
pub mod audit;
pub mod auth;
pub mod avatars;
pub mod clarifications;
pub mod classes;
pub mod comments;
pub mod contests;
pub mod device_auth;
pub mod extras;
pub mod fps;
pub mod import_zip;
pub mod importer;

pub mod judges;
pub mod notifications;
pub mod packages;
pub mod passkeys;
pub mod points;
pub mod problem_lists;
pub mod problems;
pub mod ranklist;
pub mod runs;
pub mod solutions;
pub mod storage_admin;
pub mod submissions;
pub mod taxonomy_admin;
pub mod virtual_contests;

use crate::openapi::ApiDoc;
use crate::state::AppState;
use axum::extract::DefaultBodyLimit;
use axum::http::{header, HeaderValue};
use axum::middleware;
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;
use utoipa::OpenApi;
use utoipa_scalar::{Scalar, Servable};

const MAX_UPLOAD_BYTES: usize = 64 * 1024 * 1024;
const DEFAULT_BODY_BYTES: usize = 2 * 1024 * 1024;

pub fn build_router(state: AppState) -> Router {
    let upload_routes = Router::new()
        .route(
            "/api/v1/admin/problems/{id}/testdata",
            get(admin::admin_get_testdata).post(admin::admin_upload_testdata),
        )
        .route(
            "/api/v1/admin/problems/{id}/testdata/files/{name}",
            get(admin::admin_get_testdata_file)
                .put(admin::admin_put_testdata_file)
                .delete(admin::admin_delete_testdata_file),
        )
        .route(
            "/api/v1/admin/problems/{id}/testdata/files/{name}/regenerate",
            post(admin::admin_regenerate_testdata),
        )
        .route(
            "/api/v1/admin/problems/{id}/regen-jobs",
            get(admin::admin_list_regen_jobs),
        )
        .route(
            "/api/v1/admin/problems/{id}/regen-jobs/{job_id}/apply",
            post(admin::admin_apply_regen_job),
        )
        .route(
            "/api/v1/admin/problems/{id}/model-solutions",
            get(admin::admin_list_model_solutions),
        )
        .route(
            "/api/v1/admin/problems/{id}/model-solutions/{tag}",
            put(admin::admin_put_model_solution).delete(admin::admin_delete_model_solution),
        )
        .route(
            "/api/v1/admin/problems/{id}/spj",
            post(admin::admin_upload_spj),
        )
        .route(
            "/api/v1/admin/problems/{id}/subtasks",
            get(admin::admin_get_subtasks).put(admin::admin_put_subtasks),
        )
        .route(
            "/api/v1/admin/problems/import/fps",
            post(fps::admin_import_fps),
        )
        .route(
            "/api/v1/admin/problems/import/preview",
            post(importer::admin_import_preview),
        )
        .route(
            "/api/v1/admin/problems/import/apply",
            post(importer::admin_import_apply),
        )
        .layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES));

    let asset_upload_routes = Router::new()
        .route("/api/v1/assets", post(assets::upload_asset))
        .layer(DefaultBodyLimit::max(assets::UPLOAD_BODY_LIMIT));

    let avatar_upload_routes = Router::new()
        .route("/api/v1/users/me/avatar", post(avatars::upload_my_avatar))
        .layer(DefaultBodyLimit::max(avatars::AVATAR_UPLOAD_BODY_LIMIT));

    let package_routes = Router::new()
        .route(
            "/api/v1/admin/problems/import/package",
            post(packages::admin_import_package),
        )
        .layer(DefaultBodyLimit::max(
            hgoj_domain::PACKAGE_MAX_BYTES + 8 * 1024 * 1024,
        ));

    let direct_origins: Vec<axum::http::HeaderValue> = std::env::var("PACKAGE_DIRECT_ORIGINS")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse().ok())
        .collect();
    let direct_cors = if direct_origins.iter().any(|v| v == "*") {
        tower_http::cors::CorsLayer::new()
            .allow_origin(tower_http::cors::Any)
            .allow_methods([axum::http::Method::GET, axum::http::Method::POST])
            .allow_headers([
                axum::http::header::AUTHORIZATION,
                axum::http::header::CONTENT_TYPE,
            ])
            .expose_headers([axum::http::header::CONTENT_DISPOSITION])
    } else if direct_origins.is_empty() {
        tower_http::cors::CorsLayer::new()
    } else {
        tower_http::cors::CorsLayer::new()
            .allow_origin(direct_origins)
            .allow_methods([axum::http::Method::GET, axum::http::Method::POST])
            .allow_headers([
                axum::http::header::AUTHORIZATION,
                axum::http::header::CONTENT_TYPE,
            ])
            .expose_headers([axum::http::header::CONTENT_DISPOSITION])
    };
    let direct_routes = Router::new()
        .route(
            "/api/v1/package/import",
            post(packages::direct_import_package),
        )
        .route(
            "/api/v1/package/export/{ticket}",
            get(packages::direct_export_package),
        )
        .layer(direct_cors)
        .layer(DefaultBodyLimit::max(
            hgoj_domain::PACKAGE_MAX_BYTES + 8 * 1024 * 1024,
        ));

    let api_routes = Router::new()
        // Assets
        .route("/api/v1/assets/config", get(assets::asset_config))
        .route(
            "/api/v1/assets/{public_id}",
            get(assets::get_asset).delete(assets::delete_asset),
        )
        .route(
            "/api/v1/assets/{public_id}/thumb",
            get(assets::get_asset_thumb),
        )
        .route(
            "/api/v1/assets/{public_id}/restore",
            post(assets::restore_asset),
        )
        .route("/api/v1/contests/{id}/assets", get(assets::contest_assets))
        // Avatars
        .route(
            "/api/v1/users/me/avatar",
            get(avatars::get_my_avatar).delete(avatars::delete_my_avatar),
        )
        .route(
            "/api/v1/users/me/avatar/pending",
            delete(avatars::cancel_my_pending_avatar),
        )
        .route("/api/v1/admin/avatars", get(avatars::admin_list_avatars))
        .route(
            "/api/v1/admin/avatars/pending-count",
            get(avatars::admin_pending_avatar_count),
        )
        .route(
            "/api/v1/admin/avatars/{public_id}/approve",
            post(avatars::admin_approve_avatar),
        )
        .route(
            "/api/v1/admin/avatars/{public_id}/reject",
            post(avatars::admin_reject_avatar),
        )
        .route(
            "/api/v1/admin/users/{id}/avatar",
            delete(avatars::admin_reset_user_avatar),
        )
        // Admin asset library
        .route("/api/v1/admin/assets", get(assets::admin_list_assets))
        .route("/api/v1/admin/assets/usage", get(assets::admin_asset_usage))
        .route(
            "/api/v1/admin/assets/batch-delete",
            post(assets::admin_batch_delete),
        )
        .route(
            "/api/v1/admin/assets/batch-restore",
            post(assets::admin_batch_restore),
        )
        .route(
            "/api/v1/admin/assets/batch-purge",
            post(assets::admin_batch_purge),
        )
        .route(
            "/api/v1/admin/assets/{public_id}/references",
            get(assets::admin_asset_references),
        )
        .route(
            "/api/v1/admin/assets/{public_id}/purge",
            delete(assets::admin_purge_asset),
        )
        // Storage settings & migrations
        .route(
            "/api/v1/admin/storage",
            get(storage_admin::admin_get_storage).put(storage_admin::admin_update_storage),
        )
        .route(
            "/api/v1/admin/storage/test",
            post(storage_admin::admin_test_storage),
        )
        .route(
            "/api/v1/admin/storage/rotate-keys",
            post(storage_admin::admin_rotate_storage_keys),
        )
        .route(
            "/api/v1/admin/storage/migrations",
            get(storage_admin::admin_list_migrations).post(storage_admin::admin_create_migration),
        )
        .route(
            "/api/v1/admin/storage/migrations/{id}",
            get(storage_admin::admin_get_migration),
        )
        .route(
            "/api/v1/admin/storage/migrations/{id}/cancel",
            post(storage_admin::admin_cancel_migration),
        )
        // Package tickets & export
        .route(
            "/api/v1/admin/problems/import/package/ticket",
            post(packages::admin_import_package_ticket),
        )
        .route(
            "/api/v1/admin/problems/{id}/export/package",
            get(packages::admin_export_package),
        )
        .route(
            "/api/v1/admin/problems/{id}/export/package/ticket",
            post(packages::admin_export_package_ticket),
        )
        // System & Stats
        .route("/api/v1/health", get(auth::health))
        .route("/api/v1/site", get(auth::get_site))
        .route("/api/v1/languages", get(auth::get_languages))
        .route("/api/v1/stats/overview", get(extras::stats_overview))
        .route("/api/v1/stats/submissions", get(extras::stats_submissions))
        .route("/api/v1/stats/home", get(extras::home_stats))
        // Auth
        .route("/api/v1/auth/me", get(auth::auth_me))
        .route("/api/v1/auth/captcha", post(auth::create_captcha))
        .route("/api/v1/auth/email-code", post(auth::send_email_code))
        .route("/api/v1/auth/verify-email", post(auth::verify_email))
        .route(
            "/api/v1/auth/password-reset",
            post(auth::confirm_password_reset),
        )
        .route("/api/v1/auth/register", post(auth::register))
        .route("/api/v1/auth/login", post(auth::login))
        .route("/api/v1/auth/logout", post(auth::logout))
        .route("/api/v1/auth/password", patch(auth::change_password))
        .route("/api/v1/auth/change-email", post(auth::change_email))
        .route("/api/v1/auth/sessions", get(auth::list_my_sessions))
        .route(
            "/api/v1/auth/sessions/revoke-others",
            post(auth::revoke_other_sessions),
        )
        .route(
            "/api/v1/auth/sessions/{public_id}",
            delete(auth::revoke_my_session),
        )
        // Device Authorization (Desktop client browser sign-in)
        .route(
            "/api/v1/auth/device/start",
            post(device_auth::start_device_auth),
        )
        .route(
            "/api/v1/auth/device/approve",
            post(device_auth::approve_device_auth),
        )
        .route(
            "/api/v1/auth/device/token",
            post(device_auth::exchange_device_token),
        )
        // Passkeys (WebAuthn / FIDO2)
        .route(
            "/api/v1/auth/passkeys/bind-ticket",
            post(passkeys::create_passkey_bind_ticket),
        )
        .route(
            "/api/v1/auth/passkeys/register/start",
            post(passkeys::start_passkey_register),
        )
        .route(
            "/api/v1/auth/passkeys/register/finish",
            post(passkeys::finish_passkey_register),
        )
        .route(
            "/api/v1/auth/passkeys/login/start",
            post(passkeys::start_passkey_login),
        )
        .route(
            "/api/v1/auth/passkeys/login/finish",
            post(passkeys::finish_passkey_login),
        )
        .route("/api/v1/auth/passkeys", get(passkeys::list_my_passkeys))
        .route(
            "/api/v1/auth/passkeys/{id}",
            patch(passkeys::rename_my_passkey).delete(passkeys::delete_my_passkey),
        )
        // Users, Ranklist & Announcements
        .route("/api/v1/users/me", patch(extras::update_my_profile))
        .route("/api/v1/users/{id}", get(extras::get_public_user))
        .route(
            "/api/v1/users/{id}/activity",
            get(extras::get_user_activity),
        )
        .route(
            "/api/v1/users/{id}/rating-history",
            get(ranklist::get_public_user_rating_history),
        )
        .route(
            "/api/v1/ranklist/practice",
            get(ranklist::get_practice_ranklist),
        )
        .route(
            "/api/v1/ranklist/rating",
            get(ranklist::get_rating_ranklist),
        )
        // Points (self-service)
        .route("/api/v1/points/me", get(points::get_my_points_summary))
        .route("/api/v1/points/ledger", get(points::get_my_point_ledger))
        // Notifications (self-service)
        .route(
            "/api/v1/notifications/unread-count",
            get(notifications::get_unread_count),
        )
        .route(
            "/api/v1/notifications",
            get(notifications::list_my_notifications),
        )
        .route(
            "/api/v1/notifications/read-all",
            post(notifications::mark_all_read),
        )
        .route(
            "/api/v1/notifications/{id}/read",
            post(notifications::mark_one_read),
        )
        .route(
            "/api/v1/notifications/{id}",
            delete(notifications::delete_one_notification),
        )
        // Problem Solutions & Point Tipping
        .route(
            "/api/v1/solutions/config",
            get(solutions::get_public_solution_config),
        )
        .route("/api/v1/solutions/me", get(solutions::get_my_solutions))
        .route(
            "/api/v1/problems/{id}/solutions",
            get(solutions::list_solutions_for_problem).post(solutions::post_solution_for_problem),
        )
        .route(
            "/api/v1/solutions/{id}",
            get(solutions::get_solution_by_id)
                .patch(solutions::patch_solution_by_id)
                .delete(solutions::delete_solution_by_id),
        )
        .route(
            "/api/v1/solutions/{id}/like",
            post(solutions::like_solution_route),
        )
        .route(
            "/api/v1/solutions/{id}/report",
            post(solutions::report_solution_route),
        )
        .route(
            "/api/v1/solutions/{id}/tip",
            post(solutions::tip_solution_route),
        )
        .route(
            "/api/v1/solutions/{id}/tips",
            get(solutions::list_solution_tips_route),
        )
        // Comments (public / authenticated / moderation)
        .route(
            "/api/v1/comments",
            get(comments::list_comments).post(comments::post_comment),
        )
        .route(
            "/api/v1/discussion-channels",
            get(comments::public_discussion_channels),
        )
        .route("/api/v1/comments/feed", get(comments::comment_feed))
        .route("/api/v1/comments/me", get(comments::my_comments))
        .route(
            "/api/v1/comments/me/replies",
            get(comments::my_received_replies),
        )
        .route(
            "/api/v1/comments/target-lock",
            patch(comments::set_comment_target_lock),
        )
        .route(
            "/api/v1/comments/{id}",
            patch(comments::patch_comment).delete(comments::delete_comment),
        )
        .route(
            "/api/v1/comments/{id}/replies",
            get(comments::get_comment_replies),
        )
        .route("/api/v1/comments/{id}/like", post(comments::like_comment))
        .route(
            "/api/v1/comments/{id}/report",
            post(comments::report_comment_route),
        )
        .route("/api/v1/comments/{id}/pin", post(comments::pin_comment))
        .route(
            "/api/v1/announcements",
            get(extras::list_public_announcements),
        )
        .route(
            "/api/v1/announcements/{id}",
            get(extras::get_public_announcement),
        )
        // Problems, Taxonomy & Problem Lists
        .route("/api/v1/problems", get(problems::list_public_problems))
        .route(
            "/api/v1/problems/random",
            get(problems::pick_random_public_problem),
        )
        .route(
            "/api/v1/problems/stats",
            get(problems::get_public_problem_stats),
        )
        .route("/api/v1/problems/{id}", get(problems::get_public_problem))
        .route(
            "/api/v1/problems/{id}/favorite",
            post(problem_lists::favorite_problem_route)
                .delete(problem_lists::unfavorite_problem_route),
        )
        .route(
            "/api/v1/problems/{id}/lists",
            get(problem_lists::get_my_problem_list_memberships),
        )
        .route(
            "/api/v1/problem-banks",
            get(problems::list_public_problem_banks),
        )
        .route("/api/v1/tags", get(problems::list_public_tags))
        .route(
            "/api/v1/problem-lists",
            get(problem_lists::list_problem_lists_route)
                .post(problem_lists::create_problem_list_route),
        )
        .route(
            "/api/v1/problem-lists/{id}",
            get(problem_lists::get_problem_list_route)
                .patch(problem_lists::update_problem_list_route)
                .delete(problem_lists::delete_problem_list_route),
        )
        .route(
            "/api/v1/problem-lists/{id}/items",
            post(problem_lists::add_problem_list_items_route),
        )
        .route(
            "/api/v1/problem-lists/{id}/items/order",
            put(problem_lists::reorder_problem_list_items_route),
        )
        .route(
            "/api/v1/problem-lists/{id}/items/{problem_id}",
            delete(problem_lists::remove_problem_list_item_route),
        )
        // Custom Input Self-Test Runs
        .route("/api/v1/runs", post(runs::create_run))
        .route("/api/v1/runs/{id}", get(runs::get_run))
        .route("/api/v1/runs/{id}/events", get(runs::custom_run_events))
        // Internal Judge Control Plane (Bearer token auth)
        .route("/api/v1/internal/judge/ws", get(judges::judge_ws))
        .route(
            "/api/v1/internal/problems/{id}/testdata",
            get(judges::internal_download_testdata),
        )
        // Classes & homework
        .route(
            "/api/v1/classes",
            get(classes::list_my_classes).post(classes::create_class_route),
        )
        .route("/api/v1/classes/join", post(classes::join_class_route))
        .route(
            "/api/v1/classes/join/{token}",
            post(classes::join_class_by_token_route),
        )
        .route(
            "/api/v1/classes/{id}",
            get(classes::get_class_route)
                .patch(classes::update_class_route)
                .delete(classes::delete_class_route),
        )
        .route(
            "/api/v1/classes/{id}/members",
            get(classes::list_members_route),
        )
        .route(
            "/api/v1/classes/{id}/members/import/preview",
            post(classes::import_members_preview_route),
        )
        .route(
            "/api/v1/classes/{id}/members/import",
            post(classes::import_members_route),
        )
        .route(
            "/api/v1/classes/{id}/members/{user_id}",
            patch(classes::update_member_route).delete(classes::remove_member_route),
        )
        .route(
            "/api/v1/classes/{id}/invite/reset",
            post(classes::reset_invite_code_route),
        )
        .route(
            "/api/v1/classes/{id}/invite-links",
            get(classes::list_invite_links_route).post(classes::create_invite_link_route),
        )
        .route(
            "/api/v1/classes/{id}/invite-links/{link_id}",
            delete(classes::revoke_invite_link_route),
        )
        .route(
            "/api/v1/classes/{id}/co-teachers",
            get(classes::list_co_teachers_route).post(classes::add_co_teacher_route),
        )
        .route(
            "/api/v1/classes/{id}/co-teachers/{user_id}",
            delete(classes::remove_co_teacher_route),
        )
        .route(
            "/api/v1/classes/{id}/homeworks",
            get(classes::list_homeworks_route).post(classes::create_homework_route),
        )
        .route(
            "/api/v1/classes/{id}/homeworks/{hid}",
            get(classes::get_homework_route)
                .patch(classes::update_homework_route)
                .delete(classes::delete_homework_route),
        )
        .route(
            "/api/v1/classes/{id}/homeworks/{hid}/problems",
            get(classes::list_homework_problems_route).put(classes::set_homework_problems_route),
        )
        .route(
            "/api/v1/classes/{id}/homeworks/{hid}/extensions/{user_id}",
            put(classes::set_extension_route).delete(classes::delete_extension_route),
        )
        .route(
            "/api/v1/classes/{id}/homeworks/{hid}/matrix",
            get(classes::homework_matrix_route),
        )
        .route(
            "/api/v1/classes/{id}/export.csv",
            get(classes::export_class_csv_route),
        )
        .route(
            "/api/v1/classes/{id}/homeworks/{hid}/export.csv",
            get(classes::export_homework_csv_route),
        )
        // Contests
        .route("/api/v1/contests", get(contests::list_public_contests))
        .route("/api/v1/contests/{id}", get(contests::get_public_contest))
        .route(
            "/api/v1/contests/{id}/join",
            post(contests::join_private_contest),
        )
        .route(
            "/api/v1/contests/{id}/problems",
            get(contests::get_contest_problems),
        )
        .route(
            "/api/v1/contests/{id}/problems/{label}",
            get(contests::get_contest_problem_detail),
        )
        .route(
            "/api/v1/contests/{id}/scoreboard",
            get(contests::get_contest_scoreboard),
        )
        .route(
            "/api/v1/contests/{id}/scoreboard/export",
            get(contests::export_contest_scoreboard_csv),
        )
        .route(
            "/api/v1/contests/{id}/submissions",
            get(contests::get_contest_submissions),
        )
        .route(
            "/api/v1/contests/{id}/clarifications",
            get(clarifications::list_contest_clarifications)
                .post(clarifications::create_contest_clarification),
        )
        .route(
            "/api/v1/contests/{id}/clarifications/events",
            get(clarifications::contest_clarification_events),
        )
        .route(
            "/api/v1/contests/{id}/clarifications/{cid}",
            patch(clarifications::update_contest_clarification),
        )
        .route(
            "/api/v1/contests/{id}/virtual",
            get(virtual_contests::list_contest_virtual_rounds)
                .post(virtual_contests::create_contest_virtual_round),
        )
        .route(
            "/api/v1/contests/{id}/virtual/{round_id}/join",
            post(virtual_contests::join_contest_virtual_round),
        )
        .route(
            "/api/v1/contests/{id}/virtual/{round_id}/scoreboard",
            get(virtual_contests::get_virtual_round_scoreboard),
        )
        // Submissions & SSE
        .route(
            "/api/v1/submissions",
            get(submissions::list_submissions).post(submissions::create_submission),
        )
        .route("/api/v1/submissions/{id}", get(submissions::get_submission))
        .route(
            "/api/v1/submissions/{id}/source",
            get(submissions::get_source),
        )
        .route(
            "/api/v1/submissions/{id}/events",
            get(submissions::submission_events),
        )
        // Admin (and Teacher for own contests / plagiarism)
        .route(
            "/api/v1/admin/problems",
            get(admin::admin_list_problems).post(admin::admin_create_problem),
        )
        .route(
            "/api/v1/admin/problems/batch",
            post(taxonomy_admin::admin_batch_update_problems),
        )
        .route(
            "/api/v1/admin/problems/{id}",
            patch(admin::admin_update_problem).delete(admin::admin_delete_problem),
        )
        .route(
            "/api/v1/admin/problem-banks",
            get(taxonomy_admin::admin_list_problem_banks)
                .post(taxonomy_admin::admin_create_problem_bank),
        )
        .route(
            "/api/v1/admin/problem-banks/{id}",
            patch(taxonomy_admin::admin_update_problem_bank)
                .delete(taxonomy_admin::admin_delete_problem_bank),
        )
        .route(
            "/api/v1/admin/tags",
            get(taxonomy_admin::admin_list_tags).post(taxonomy_admin::admin_create_tag),
        )
        .route(
            "/api/v1/admin/tags/{id}",
            patch(taxonomy_admin::admin_update_tag).delete(taxonomy_admin::admin_delete_tag),
        )
        .route(
            "/api/v1/admin/problems/{id}/testdata/download",
            get(admin::admin_download_testdata),
        )
        .route(
            "/api/v1/admin/problems/{id}/export/fps",
            get(fps::admin_export_fps),
        )
        .route(
            "/api/v1/admin/overview",
            get(admin_dashboard::admin_overview),
        )
        .route("/api/v1/admin/rejudge", post(admin::admin_rejudge))
        .route("/api/v1/admin/plagiarism", get(runs::admin_list_plagiarism))
        .route(
            "/api/v1/admin/judges/overview",
            get(judges::admin_judges_overview),
        )
        .route(
            "/api/v1/admin/judges/events",
            get(judges::admin_judges_events),
        )
        .route(
            "/api/v1/admin/judges/{node_id}/drain",
            post(judges::admin_drain_judge),
        )
        .route(
            "/api/v1/admin/judges/{node_id}/disconnect",
            post(judges::admin_disconnect_judge),
        )
        .route(
            "/api/v1/admin/judges/{node_id}",
            delete(judges::admin_delete_judge),
        )
        .route(
            "/api/v1/admin/judge-tokens",
            get(judges::admin_list_judge_tokens).post(judges::admin_create_judge_token),
        )
        .route(
            "/api/v1/admin/judge-tokens/{id}",
            delete(judges::admin_revoke_judge_token),
        )
        .route("/api/v1/admin/languages", get(admin::admin_list_languages))
        .route(
            "/api/v1/admin/languages/{id}",
            patch(admin::admin_update_language),
        )
        .route(
            "/api/v1/admin/contests",
            get(contests::admin_list_contests).post(contests::admin_create_contest),
        )
        .route(
            "/api/v1/admin/contests/{id}",
            patch(contests::admin_update_contest).delete(contests::admin_delete_contest),
        )
        .route(
            "/api/v1/admin/contests/{id}/problems",
            put(contests::admin_set_contest_problems),
        )
        .route(
            "/api/v1/admin/contests/{id}/unfreeze",
            post(contests::admin_unfreeze_contest),
        )
        .route(
            "/api/v1/admin/contests/{id}/refreeze",
            post(contests::admin_refreeze_contest),
        )
        .route(
            "/api/v1/admin/contests/{id}/calculate-rating",
            post(contests::admin_calculate_contest_rating),
        )
        .route(
            "/api/v1/admin/contests/{id}/grant-points",
            post(points::admin_grant_contest_points),
        )
        .route(
            "/api/v1/admin/contests/{id}/participants",
            get(contests::admin_list_contest_participants),
        )
        .route(
            "/api/v1/admin/contests/{id}/participants/{user_id}",
            put(contests::admin_upsert_contest_participant)
                .delete(contests::admin_delete_contest_participant),
        )
        .route("/api/v1/admin/users", get(extras::admin_list_users))
        .route(
            "/api/v1/admin/users/batch-generate",
            post(extras::admin_batch_generate_users),
        )
        .route(
            "/api/v1/admin/users/{id}",
            get(extras::admin_get_user_detail).patch(extras::admin_update_user),
        )
        .route(
            "/api/v1/admin/users/{id}/problem-lists",
            get(extras::admin_list_user_problem_lists),
        )
        .route(
            "/api/v1/admin/users/{id}/reset-password",
            post(extras::admin_reset_user_password),
        )
        .route(
            "/api/v1/admin/users/{id}/passkeys",
            get(passkeys::admin_list_user_passkeys).delete(passkeys::admin_clear_user_passkeys),
        )
        .route(
            "/api/v1/admin/users/{id}/passkeys/{passkey_id}",
            delete(passkeys::admin_delete_user_passkey),
        )
        .route(
            "/api/v1/admin/announcements",
            get(extras::admin_list_announcements).post(extras::admin_create_announcement),
        )
        .route(
            "/api/v1/admin/announcements/{id}",
            patch(extras::admin_update_announcement).delete(extras::admin_delete_announcement),
        )
        .route(
            "/api/v1/admin/settings",
            get(extras::admin_get_settings).patch(extras::admin_update_settings),
        )
        .route(
            "/api/v1/admin/email-logs",
            get(extras::admin_list_email_logs),
        )
        .route(
            "/api/v1/admin/audit-logs",
            get(audit::admin_list_audit_logs),
        )
        .route(
            "/api/v1/admin/audit-logs/facets",
            get(audit::admin_audit_facets),
        )
        .route(
            "/api/v1/admin/audit-logs/export",
            get(audit::admin_export_audit_logs_csv),
        )
        .route(
            "/api/v1/admin/audit-logs/prune",
            post(audit::admin_prune_audit_logs),
        )
        .route(
            "/api/v1/admin/points/config",
            get(points::admin_get_points_config).patch(points::admin_update_points_config),
        )
        .route(
            "/api/v1/admin/points/ledger",
            get(points::admin_get_point_ledger),
        )
        .route(
            "/api/v1/admin/points/adjust",
            post(points::admin_adjust_points),
        )
        .route(
            "/api/v1/admin/points/clawback/problem",
            post(points::admin_clawback_problem_points),
        )
        .route(
            "/api/v1/admin/points/clawback/contest",
            post(points::admin_clawback_contest_points),
        )
        .route(
            "/api/v1/admin/points/backfill",
            post(points::admin_backfill_points),
        )
        .route(
            "/api/v1/admin/comments/config",
            get(comments::admin_get_comment_config).patch(comments::admin_update_comment_config),
        )
        .route(
            "/api/v1/admin/comments",
            get(comments::admin_list_comments_route),
        )
        .route(
            "/api/v1/admin/comments/summary",
            get(comments::admin_comment_summary),
        )
        .route(
            "/api/v1/admin/comments/batch-moderate",
            post(comments::admin_batch_moderate),
        )
        .route(
            "/api/v1/admin/comments/{id}",
            get(comments::admin_comment_detail),
        )
        .route(
            "/api/v1/admin/comments/{id}/moderate",
            post(comments::admin_moderate_comment_route),
        )
        .route(
            "/api/v1/admin/discussion-channels",
            get(comments::admin_discussion_channels)
                .post(comments::admin_create_discussion_channel),
        )
        .route(
            "/api/v1/admin/discussion-channels/{id}",
            patch(comments::admin_update_discussion_channel),
        )
        .route(
            "/api/v1/admin/comments/batch-delete",
            post(comments::admin_batch_delete_comments_route),
        )
        .route(
            "/api/v1/admin/comments/sensitive-words",
            get(comments::admin_list_sensitive_words).post(comments::admin_add_sensitive_words),
        )
        .route(
            "/api/v1/admin/comments/sensitive-words/{id}",
            patch(comments::admin_update_sensitive_word)
                .delete(comments::admin_delete_sensitive_word),
        )
        .route(
            "/api/v1/admin/comments/mutes",
            get(comments::admin_list_muted_users).post(comments::admin_mute_user),
        )
        .route(
            "/api/v1/admin/comments/mutes/{user_id}/unmute",
            post(comments::admin_unmute_user),
        )
        // Admin Solutions governance
        .route(
            "/api/v1/admin/solutions/config",
            get(solutions::admin_get_solution_config)
                .patch(solutions::admin_update_solution_config),
        )
        .route(
            "/api/v1/admin/solutions/summary",
            get(solutions::admin_get_solution_summary),
        )
        .route(
            "/api/v1/admin/solutions",
            get(solutions::admin_list_solutions_route),
        )
        .route(
            "/api/v1/admin/solutions/{id}",
            get(solutions::admin_get_solution_detail_route),
        )
        .route(
            "/api/v1/admin/solutions/{id}/moderate",
            post(solutions::admin_moderate_solution_route),
        )
        .route(
            "/api/v1/admin/problems/{id}/solutions-lock",
            patch(solutions::admin_set_problem_solutions_lock),
        )
        .layer(DefaultBodyLimit::max(DEFAULT_BODY_BYTES));

    let openapi = ApiDoc::openapi();
    let audit_state = state.clone();

    Router::new()
        .merge(api_routes)
        .merge(upload_routes)
        .merge(asset_upload_routes)
        .merge(avatar_upload_routes)
        .merge(package_routes)
        .merge(direct_routes)
        .route(
            "/api/openapi.json",
            get({
                let doc = openapi.clone();
                move || {
                    let doc = doc.clone();
                    async move { Json(doc) }
                }
            }),
        )
        .merge(Scalar::with_url("/api/docs", openapi))
        .layer(middleware::from_fn_with_state(
            audit_state,
            crate::audit::audit_middleware,
        ))
        .with_state(state)
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::REFERRER_POLICY,
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ))
        .layer(
            TraceLayer::new_for_http().make_span_with(|request: &axum::http::Request<_>| {
                let raw_path = request.uri().path();
                // Redact one-shot export ticket plaintext from HTTP trace logs.
                let logged_uri = if raw_path.starts_with("/api/v1/package/export/") {
                    "/api/v1/package/export/<redacted>"
                } else {
                    raw_path
                };
                tracing::info_span!(
                    "http_request",
                    method = %request.method(),
                    uri = %logged_uri,
                )
            }),
        )
}
