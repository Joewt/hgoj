pub mod admin;
pub mod auth;
pub mod contests;
pub mod extras;
pub mod fps;
pub mod judges;
pub mod problem_lists;
pub mod problems;
pub mod runs;
pub mod submissions;
pub mod taxonomy_admin;

use crate::openapi::ApiDoc;
use crate::state::AppState;
use axum::extract::DefaultBodyLimit;
use axum::http::{header, HeaderValue};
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
            "/api/v1/admin/problems/{id}/spj",
            post(admin::admin_upload_spj),
        )
        .route(
            "/api/v1/admin/problems/import/fps",
            post(fps::admin_import_fps),
        )
        .layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES));

    let api_routes = Router::new()
        // System & Stats
        .route("/api/v1/health", get(auth::health))
        .route("/api/v1/site", get(auth::get_site))
        .route("/api/v1/languages", get(auth::get_languages))
        .route("/api/v1/stats/overview", get(extras::stats_overview))
        .route("/api/v1/stats/submissions", get(extras::stats_submissions))
        // Auth
        .route("/api/v1/auth/me", get(auth::auth_me))
        .route("/api/v1/auth/captcha", post(auth::create_captcha))
        .route("/api/v1/auth/email-code", post(auth::send_email_code))
        .route("/api/v1/auth/register", post(auth::register))
        .route("/api/v1/auth/login", post(auth::login))
        .route("/api/v1/auth/logout", post(auth::logout))
        .route("/api/v1/auth/password", patch(auth::change_password))
        // Users & Announcements
        .route("/api/v1/users/me", patch(extras::update_my_profile))
        .route("/api/v1/users/{id}", get(extras::get_public_user))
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
        .route("/api/v1/admin/users", get(extras::admin_list_users))
        .route(
            "/api/v1/admin/users/batch-generate",
            post(extras::admin_batch_generate_users),
        )
        .route("/api/v1/admin/users/{id}", patch(extras::admin_update_user))
        .route(
            "/api/v1/admin/users/{id}/reset-password",
            post(extras::admin_reset_user_password),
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
        .layer(DefaultBodyLimit::max(DEFAULT_BODY_BYTES));

    let openapi = ApiDoc::openapi();

    Router::new()
        .merge(api_routes)
        .merge(upload_routes)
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
        .with_state(state)
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ))
        .layer(TraceLayer::new_for_http())
}
