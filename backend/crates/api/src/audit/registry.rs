//! Static action registry for HTTP-originated admin audit events.
//!
//! Adding a new admin mutation only requires adding one entry here. Routes that are missed
//! still fall back to a generic `resource + method` action so no operation is ever invisible.

use axum::http::Method;
use hgoj_domain::{AuditCategory, AuditSeverity};

#[derive(Debug, Clone, Copy)]
pub struct AuditActionSpec {
    pub method: &'static str,
    pub route: &'static str,
    pub action: &'static str,
    pub operation: &'static str,
    pub target_type: &'static str,
    pub category: AuditCategory,
    pub severity: AuditSeverity,
}

/// Resolved action metadata. Owned so unknown routes can participate in the same pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAction {
    pub action: String,
    pub operation: String,
    pub target_type: String,
    pub category: AuditCategory,
    pub severity: AuditSeverity,
    pub registered: bool,
}

impl From<&AuditActionSpec> for ResolvedAction {
    fn from(spec: &AuditActionSpec) -> Self {
        Self {
            action: spec.action.to_string(),
            operation: spec.operation.to_string(),
            target_type: spec.target_type.to_string(),
            category: spec.category,
            severity: spec.severity,
            registered: true,
        }
    }
}

macro_rules! spec {
    ($method:literal, $route:literal, $action:literal, $operation:literal, $target:literal, $severity:expr) => {
        AuditActionSpec {
            method: $method,
            route: $route,
            action: $action,
            operation: $operation,
            target_type: $target,
            category: AuditCategory::Admin,
            severity: $severity,
        }
    };
}

pub const ADMIN_ACTIONS: &[AuditActionSpec] = &[
    // Problems, testdata and special judge data
    spec!(
        "POST",
        "/api/v1/admin/problems",
        "problem_create",
        "create",
        "problem",
        AuditSeverity::Info
    ),
    spec!(
        "POST",
        "/api/v1/admin/problems/batch",
        "problem_batch_update",
        "batch_update",
        "problem",
        AuditSeverity::Warning
    ),
    spec!(
        "PATCH",
        "/api/v1/admin/problems/{id}",
        "problem_update",
        "update",
        "problem",
        AuditSeverity::Info
    ),
    spec!(
        "DELETE",
        "/api/v1/admin/problems/{id}",
        "problem_delete",
        "delete",
        "problem",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/problems/{id}/testdata",
        "problem_testdata_upload",
        "testdata_upload",
        "problem",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/problems/{id}/spj",
        "problem_spj_upload",
        "spj_upload",
        "problem",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/problems/import/fps",
        "problem_import_fps",
        "import_fps",
        "problem",
        AuditSeverity::Warning
    ),
    spec!(
        "PUT",
        "/api/v1/admin/problems/{id}/subtasks",
        "problem_subtasks_update",
        "update_subtasks",
        "problem",
        AuditSeverity::Warning
    ),
    spec!(
        "PUT",
        "/api/v1/admin/problems/{id}/testdata/files/{name}",
        "problem_testdata_file_upsert",
        "testdata_file_upsert",
        "problem",
        AuditSeverity::Warning
    ),
    spec!(
        "DELETE",
        "/api/v1/admin/problems/{id}/testdata/files/{name}",
        "problem_testdata_file_delete",
        "testdata_file_delete",
        "problem",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/problems/{id}/testdata/files/{name}/regenerate",
        "problem_testdata_regen",
        "testdata_regen",
        "problem",
        AuditSeverity::Info
    ),
    spec!(
        "POST",
        "/api/v1/admin/problems/{id}/regen-jobs/{job_id}/apply",
        "problem_testdata_regen_apply",
        "testdata_regen_apply",
        "problem",
        AuditSeverity::Warning
    ),
    spec!(
        "PUT",
        "/api/v1/admin/problems/{id}/model-solutions/{tag}",
        "problem_model_solution_upsert",
        "model_solution_upsert",
        "problem",
        AuditSeverity::Info
    ),
    spec!(
        "DELETE",
        "/api/v1/admin/problems/{id}/model-solutions/{tag}",
        "problem_model_solution_delete",
        "model_solution_delete",
        "problem",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/problems/import/preview",
        "problem_import_preview",
        "import_preview",
        "problem",
        AuditSeverity::Info
    ),
    spec!(
        "POST",
        "/api/v1/admin/problems/import/apply",
        "problem_import_apply",
        "import_apply",
        "problem",
        AuditSeverity::Warning
    ),
    // Teaching classes and homeworks (v3.23.0)
    spec!(
        "POST",
        "/api/v1/classes",
        "class_create",
        "create",
        "class",
        AuditSeverity::Info
    ),
    spec!(
        "PATCH",
        "/api/v1/classes/{id}",
        "class_update",
        "update",
        "class",
        AuditSeverity::Info
    ),
    spec!(
        "DELETE",
        "/api/v1/classes/{id}",
        "class_delete",
        "delete",
        "class",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/classes/{id}/invite/reset",
        "class_invite_code_reset",
        "reset_invite_code",
        "class",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/classes/{id}/invite-links",
        "class_invite_link_create",
        "create_invite_link",
        "class",
        AuditSeverity::Info
    ),
    spec!(
        "DELETE",
        "/api/v1/classes/{id}/invite-links/{link_id}",
        "class_invite_link_revoke",
        "revoke_invite_link",
        "class",
        AuditSeverity::Warning
    ),
    spec!(
        "PATCH",
        "/api/v1/classes/{id}/members/{user_id}",
        "class_member_update",
        "update_member",
        "class",
        AuditSeverity::Info
    ),
    spec!(
        "DELETE",
        "/api/v1/classes/{id}/members/{user_id}",
        "class_member_remove",
        "remove_member",
        "class",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/classes/{id}/members/import/preview",
        "class_members_import_preview",
        "import_preview",
        "class",
        AuditSeverity::Info
    ),
    spec!(
        "POST",
        "/api/v1/classes/{id}/members/import",
        "class_members_import",
        "import_members",
        "class",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/classes/{id}/co-teachers",
        "class_co_teacher_add",
        "add_co_teacher",
        "class",
        AuditSeverity::Warning
    ),
    spec!(
        "DELETE",
        "/api/v1/classes/{id}/co-teachers/{user_id}",
        "class_co_teacher_remove",
        "remove_co_teacher",
        "class",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/classes/{id}/homeworks",
        "homework_create",
        "create",
        "homework",
        AuditSeverity::Info
    ),
    spec!(
        "PATCH",
        "/api/v1/classes/{id}/homeworks/{hid}",
        "homework_update",
        "update",
        "homework",
        AuditSeverity::Info
    ),
    spec!(
        "DELETE",
        "/api/v1/classes/{id}/homeworks/{hid}",
        "homework_delete",
        "delete",
        "homework",
        AuditSeverity::Warning
    ),
    spec!(
        "PUT",
        "/api/v1/classes/{id}/homeworks/{hid}/problems",
        "homework_problems_set",
        "set_problems",
        "homework",
        AuditSeverity::Info
    ),
    spec!(
        "PUT",
        "/api/v1/classes/{id}/homeworks/{hid}/extensions/{user_id}",
        "homework_extension_set",
        "set_extension",
        "homework",
        AuditSeverity::Info
    ),
    spec!(
        "DELETE",
        "/api/v1/classes/{id}/homeworks/{hid}/extensions/{user_id}",
        "homework_extension_delete",
        "delete_extension",
        "homework",
        AuditSeverity::Info
    ),
    // Banks and tags
    spec!(
        "POST",
        "/api/v1/admin/problem-banks",
        "problem_bank_create",
        "create",
        "problem_bank",
        AuditSeverity::Info
    ),
    spec!(
        "PATCH",
        "/api/v1/admin/problem-banks/{id}",
        "problem_bank_update",
        "update",
        "problem_bank",
        AuditSeverity::Info
    ),
    spec!(
        "DELETE",
        "/api/v1/admin/problem-banks/{id}",
        "problem_bank_delete",
        "delete",
        "problem_bank",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/tags",
        "tag_create",
        "create",
        "tag",
        AuditSeverity::Info
    ),
    spec!(
        "PATCH",
        "/api/v1/admin/tags/{id}",
        "tag_update",
        "update",
        "tag",
        AuditSeverity::Info
    ),
    spec!(
        "DELETE",
        "/api/v1/admin/tags/{id}",
        "tag_delete",
        "delete",
        "tag",
        AuditSeverity::Warning
    ),
    // Judging control plane
    spec!(
        "POST",
        "/api/v1/admin/rejudge",
        "submission_rejudge",
        "rejudge",
        "submission",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/judges/{node_id}/drain",
        "judge_drain",
        "drain",
        "judge_node",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/judges/{node_id}/disconnect",
        "judge_disconnect",
        "disconnect",
        "judge_node",
        AuditSeverity::Warning
    ),
    spec!(
        "DELETE",
        "/api/v1/admin/judges/{node_id}",
        "judge_delete",
        "delete",
        "judge_node",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/judge-tokens",
        "judge_token_create",
        "create",
        "judge_token",
        AuditSeverity::Warning
    ),
    spec!(
        "DELETE",
        "/api/v1/admin/judge-tokens/{id}",
        "judge_token_revoke",
        "revoke",
        "judge_token",
        AuditSeverity::Warning
    ),
    spec!(
        "PATCH",
        "/api/v1/admin/languages/{id}",
        "language_update",
        "update",
        "language",
        AuditSeverity::Info
    ),
    // Contests
    spec!(
        "POST",
        "/api/v1/admin/contests",
        "contest_create",
        "create",
        "contest",
        AuditSeverity::Info
    ),
    spec!(
        "PATCH",
        "/api/v1/admin/contests/{id}",
        "contest_update",
        "update",
        "contest",
        AuditSeverity::Info
    ),
    spec!(
        "DELETE",
        "/api/v1/admin/contests/{id}",
        "contest_delete",
        "delete",
        "contest",
        AuditSeverity::Warning
    ),
    spec!(
        "PUT",
        "/api/v1/admin/contests/{id}/problems",
        "contest_set_problems",
        "set_problems",
        "contest",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/contests/{id}/unfreeze",
        "contest_unfreeze",
        "unfreeze",
        "contest",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/contests/{id}/refreeze",
        "contest_refreeze",
        "refreeze",
        "contest",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/contests/{id}/calculate-rating",
        "contest_calculate_rating",
        "calculate_rating",
        "contest",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/contests/{id}/grant-points",
        "contest_grant_points",
        "grant_points",
        "contest",
        AuditSeverity::Warning
    ),
    spec!(
        "PUT",
        "/api/v1/admin/contests/{id}/participants/{user_id}",
        "contest_participant_upsert",
        "participant_upsert",
        "contest",
        AuditSeverity::Warning
    ),
    spec!(
        "DELETE",
        "/api/v1/admin/contests/{id}/participants/{user_id}",
        "contest_participant_delete",
        "participant_delete",
        "contest",
        AuditSeverity::Warning
    ),
    // Users
    spec!(
        "POST",
        "/api/v1/admin/users/batch-generate",
        "user_batch_generate",
        "batch_generate",
        "user",
        AuditSeverity::Warning
    ),
    spec!(
        "PATCH",
        "/api/v1/admin/users/{id}",
        "user_update",
        "update",
        "user",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/users/{id}/reset-password",
        "user_reset_password",
        "reset_password",
        "user",
        AuditSeverity::Warning
    ),
    spec!(
        "DELETE",
        "/api/v1/admin/users/{id}/passkeys",
        "user_passkeys_clear",
        "passkeys_clear",
        "user",
        AuditSeverity::Warning
    ),
    spec!(
        "DELETE",
        "/api/v1/admin/users/{id}/passkeys/{passkey_id}",
        "user_passkey_delete",
        "passkey_delete",
        "user",
        AuditSeverity::Warning
    ),
    // Announcements and site settings
    spec!(
        "POST",
        "/api/v1/admin/announcements",
        "announcement_create",
        "create",
        "announcement",
        AuditSeverity::Info
    ),
    spec!(
        "PATCH",
        "/api/v1/admin/announcements/{id}",
        "announcement_update",
        "update",
        "announcement",
        AuditSeverity::Info
    ),
    spec!(
        "DELETE",
        "/api/v1/admin/announcements/{id}",
        "announcement_delete",
        "delete",
        "announcement",
        AuditSeverity::Warning
    ),
    spec!(
        "PATCH",
        "/api/v1/admin/settings",
        "settings_update",
        "update",
        "settings",
        AuditSeverity::Warning
    ),
    // Points
    spec!(
        "PATCH",
        "/api/v1/admin/points/config",
        "points_config_update",
        "config_update",
        "points",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/points/adjust",
        "points_adjust",
        "adjust",
        "points",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/points/clawback/problem",
        "points_clawback_problem",
        "clawback_problem",
        "points",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/points/clawback/contest",
        "points_clawback_contest",
        "clawback_contest",
        "points",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/points/backfill",
        "points_backfill",
        "backfill",
        "points",
        AuditSeverity::Warning
    ),
    // Comments and community
    spec!(
        "PATCH",
        "/api/v1/admin/comments/config",
        "comment_config_update",
        "config_update",
        "comment",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/comments/batch-moderate",
        "comment_batch_moderate",
        "batch_moderate",
        "comment",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/comments/{id}/moderate",
        "comment_moderate",
        "moderate",
        "comment",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/comments/batch-delete",
        "comment_batch_delete",
        "batch_delete",
        "comment",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/comments/sensitive-words",
        "sensitive_word_add",
        "add",
        "sensitive_word",
        AuditSeverity::Warning
    ),
    spec!(
        "PATCH",
        "/api/v1/admin/comments/sensitive-words/{id}",
        "sensitive_word_update",
        "update",
        "sensitive_word",
        AuditSeverity::Warning
    ),
    spec!(
        "DELETE",
        "/api/v1/admin/comments/sensitive-words/{id}",
        "sensitive_word_delete",
        "delete",
        "sensitive_word",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/comments/mutes",
        "comment_mute_user",
        "mute_user",
        "comment",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/comments/mutes/{user_id}/unmute",
        "comment_unmute_user",
        "unmute_user",
        "comment",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/discussion-channels",
        "discussion_channel_create",
        "create",
        "discussion_channel",
        AuditSeverity::Info
    ),
    spec!(
        "PATCH",
        "/api/v1/admin/discussion-channels/{id}",
        "discussion_channel_update",
        "update",
        "discussion_channel",
        AuditSeverity::Info
    ),
    // Solutions governance
    spec!(
        "PATCH",
        "/api/v1/admin/solutions/config",
        "solution_config_update",
        "config_update",
        "solution",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/solutions/{id}/moderate",
        "solution_moderate",
        "moderate",
        "solution",
        AuditSeverity::Warning
    ),
    spec!(
        "PATCH",
        "/api/v1/admin/problems/{id}/solutions-lock",
        "problem_solutions_lock_update",
        "solutions_lock_update",
        "problem",
        AuditSeverity::Warning
    ),
    // Audit log self-actions
    spec!(
        "GET",
        "/api/v1/admin/audit-logs/export",
        "audit_export",
        "export",
        "audit",
        AuditSeverity::Info
    ),
    spec!(
        "POST",
        "/api/v1/admin/audit-logs/prune",
        "audit_prune",
        "prune",
        "audit",
        AuditSeverity::Warning
    ),
    // Asset library
    spec!(
        "DELETE",
        "/api/v1/admin/assets/{public_id}/purge",
        "asset_purge",
        "purge",
        "asset",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/assets/batch-delete",
        "asset_batch_delete",
        "batch_delete",
        "asset",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/assets/batch-restore",
        "asset_batch_restore",
        "batch_restore",
        "asset",
        AuditSeverity::Info
    ),
    spec!(
        "POST",
        "/api/v1/admin/assets/batch-purge",
        "asset_batch_purge",
        "batch_purge",
        "asset",
        AuditSeverity::Warning
    ),
    // Storage settings and migrations
    spec!(
        "PUT",
        "/api/v1/admin/storage",
        "storage_update",
        "update",
        "storage",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/storage/test",
        "storage_test",
        "test",
        "storage",
        AuditSeverity::Info
    ),
    spec!(
        "POST",
        "/api/v1/admin/storage/rotate-keys",
        "storage_rotate_keys",
        "rotate_keys",
        "storage",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/storage/migrations",
        "storage_migration_create",
        "create_migration",
        "storage",
        AuditSeverity::Warning
    ),
    spec!(
        "POST",
        "/api/v1/admin/storage/migrations/{id}/cancel",
        "storage_migration_cancel",
        "cancel_migration",
        "storage",
        AuditSeverity::Warning
    ),
    // Avatar review
    spec!(
        "POST",
        "/api/v1/admin/avatars/{public_id}/approve",
        "avatar_approve",
        "approve",
        "avatar",
        AuditSeverity::Info
    ),
    spec!(
        "POST",
        "/api/v1/admin/avatars/{public_id}/reject",
        "avatar_reject",
        "reject",
        "avatar",
        AuditSeverity::Warning
    ),
    spec!(
        "DELETE",
        "/api/v1/admin/users/{id}/avatar",
        "avatar_reset",
        "reset",
        "avatar",
        AuditSeverity::Warning
    ),
    // Complete problem packages & tickets
    spec!(
        "POST",
        "/api/v1/admin/problems/import/package",
        "problem_package_import",
        "import",
        "problem",
        AuditSeverity::Info
    ),
    spec!(
        "POST",
        "/api/v1/admin/problems/import/package/ticket",
        "problem_package_import_ticket",
        "issue_ticket",
        "problem",
        AuditSeverity::Info
    ),
    spec!(
        "POST",
        "/api/v1/admin/problems/{id}/export/package/ticket",
        "problem_package_export_ticket",
        "issue_ticket",
        "problem",
        AuditSeverity::Info
    ),
];

pub fn lookup(method: &Method, route: &str) -> Option<&'static AuditActionSpec> {
    ADMIN_ACTIONS
        .iter()
        .find(|spec| spec.method == method.as_str() && spec.route == route)
}

/// Resolve a registered action or derive a generic one from the route and method.
pub fn resolve(method: &Method, route: &str) -> ResolvedAction {
    if let Some(spec) = lookup(method, route) {
        return spec.into();
    }

    let resource = resource_from_route(route);
    let operation = operation_from_method(method);
    ResolvedAction {
        action: format!("{resource}_{operation}"),
        operation: operation.to_string(),
        target_type: resource.to_string(),
        category: AuditCategory::Admin,
        severity: if method.as_str() == "DELETE" {
            AuditSeverity::Warning
        } else {
            AuditSeverity::Info
        },
        registered: false,
    }
}

pub fn resource_from_route(route: &str) -> &str {
    let rest = route
        .strip_prefix("/api/v1/admin/")
        .unwrap_or(route)
        .trim_start_matches('/');
    let first = rest.split('/').next().unwrap_or("admin");
    match first {
        "problems" => "problem",
        "problem-banks" => "problem_bank",
        "tags" => "tag",
        "contests" => "contest",
        "users" => "user",
        "announcements" => "announcement",
        "judges" => "judge_node",
        "judge-tokens" => "judge_token",
        "languages" => "language",
        "points" => "points",
        "comments" => "comment",
        "solutions" => "solution",
        "discussion-channels" => "discussion_channel",
        "audit-logs" => "audit",
        "settings" => "settings",
        "plagiarism" => "plagiarism",
        "overview" => "overview",
        "rejudge" => "submission",
        "email-logs" => "email_log",
        other => other,
    }
}

pub fn operation_from_method(method: &Method) -> &'static str {
    match method.as_str() {
        "POST" => "create",
        "PUT" => "upsert",
        "PATCH" => "update",
        "DELETE" => "delete",
        "GET" => "read",
        _ => "mutate",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_routes_resolve_to_semantic_actions() {
        let cases = [
            (
                Method::POST,
                "/api/v1/admin/problems",
                "problem_create",
                "problem",
            ),
            (
                Method::PATCH,
                "/api/v1/admin/contests/{id}",
                "contest_update",
                "contest",
            ),
            (
                Method::DELETE,
                "/api/v1/admin/users/{id}/passkeys/{passkey_id}",
                "user_passkey_delete",
                "user",
            ),
            (
                Method::POST,
                "/api/v1/admin/audit-logs/prune",
                "audit_prune",
                "audit",
            ),
        ];
        for (method, route, action, target) in cases {
            let resolved = resolve(&method, route);
            assert!(resolved.registered, "{method} {route} should be registered");
            assert_eq!(resolved.action, action);
            assert_eq!(resolved.target_type, target);
        }
    }

    #[test]
    fn unknown_route_falls_back_to_resource_and_method() {
        let resolved = resolve(&Method::PATCH, "/api/v1/admin/widgets/{id}");
        assert!(!resolved.registered);
        assert_eq!(resolved.action, "widgets_update");
        assert_eq!(resolved.operation, "update");
        assert_eq!(resolved.target_type, "widgets");
        assert_eq!(resolved.severity, AuditSeverity::Info);

        let deleted = resolve(&Method::DELETE, "/api/v1/admin/widgets/{id}");
        assert_eq!(deleted.severity, AuditSeverity::Warning);
    }

    #[test]
    fn registry_has_no_duplicate_method_route_pairs() {
        for (index, spec) in ADMIN_ACTIONS.iter().enumerate() {
            for other in &ADMIN_ACTIONS[index + 1..] {
                assert!(
                    !(spec.method == other.method && spec.route == other.route),
                    "duplicate audit action for {} {}",
                    spec.method,
                    spec.route
                );
            }
        }
    }
}
