use crate::mail::{EmailMessage, EmailPurpose};

pub fn render_verification_email(
    site_name: &str,
    to: &str,
    code: &str,
    expires_minutes: u32,
    locale: Option<&str>,
    purpose: EmailPurpose,
) -> EmailMessage {
    let is_en = locale
        .map(|l| l.to_ascii_lowercase().starts_with("en"))
        .unwrap_or(false);

    let (subject, heading, lead, text_body, footer) = match (purpose, is_en) {
        (EmailPurpose::VerifyEmail, true) => (
            format!("[{}] Email Verification Code: {}", site_name, code),
            format!("{} Email Verification", escape_html(site_name)),
            "Enter the verification code below in your Profile Settings to verify your email address:",
            format!(
                "Your {} email verification code is: {}\n\nEnter it in Profile Settings to complete verification. This code is valid for {} minutes. Do not share it with anyone. If you did not request this, please ignore this email.",
                site_name, code, expires_minutes
            ),
            format!(
                "This code expires in {} minutes. Do not share it with anyone. If you did not initiate this request, you can safely ignore this message.",
                expires_minutes
            ),
        ),
        (EmailPurpose::VerifyEmail, false) => (
            format!("[{}] 邮箱验证验证码：{}", site_name, code),
            format!("{} 邮箱验证", escape_html(site_name)),
            "请在个人中心输入以下验证码完成邮箱验证：",
            format!(
                "您正在验证 {} 账号绑定的邮箱，验证码为：{}\n\n请在个人中心输入此验证码完成验证。验证码 {} 分钟内有效，请勿泄露给他人。如非本人操作，请忽略此邮件。",
                site_name, code, expires_minutes
            ),
            format!(
                "验证码 {} 分钟内有效，请勿向他人泄露。如非本人操作，请忽略本邮件。",
                expires_minutes
            ),
        ),
        (EmailPurpose::ResetPassword, true) => (
            format!("[{}] Password Reset Code: {}", site_name, code),
            format!("{} Password Reset", escape_html(site_name)),
            "You are requesting to reset your password. Use the verification code below to continue:",
            format!(
                "Your {} password reset verification code is: {}\n\nThis code is valid for {} minutes. Never share this code with anyone. If you did not request a password reset, please ignore this email.",
                site_name, code, expires_minutes
            ),
            format!(
                "This code expires in {} minutes. Never share this code with anyone. If you did not request a password reset, please ignore this email.",
                expires_minutes
            ),
        ),
        (EmailPurpose::ResetPassword, false) => (
            format!("[{}] 重置密码验证码：{}", site_name, code),
            format!("{} 重置密码", escape_html(site_name)),
            "您正在进行找回密码操作，请使用以下验证码完成密码重置：",
            format!(
                "您正在重置 {} 账号密码，验证码为：{}\n\n验证码 {} 分钟内有效，切勿泄露给他人。如非本人操作，请忽略此邮件。",
                site_name, code, expires_minutes
            ),
            format!(
                "验证码 {} 分钟内有效，切勿向他人泄露。如非本人操作，请忽略本邮件。",
                expires_minutes
            ),
        ),
        (EmailPurpose::AddPasskey, true) => (
            format!("[{}] Add Passkey Verification Code: {}", site_name, code),
            format!("{} Add Passkey", escape_html(site_name)),
            "You are adding a new passkey to your account. Enter the verification code below in Profile Security to authorize this action:",
            format!(
                "Your {} verification code for adding a passkey is: {}\n\nThis code is valid for {} minutes. Never share this code with anyone. If you did not request this, please change your password immediately.",
                site_name, code, expires_minutes
            ),
            format!(
                "This code expires in {} minutes. Never share it with anyone. If you did not initiate this request, please secure your account immediately.",
                expires_minutes
            ),
        ),
        (EmailPurpose::AddPasskey, false) => (
            format!("[{}] 添加通行密钥验证码：{}", site_name, code),
            format!("{} 添加通行密钥", escape_html(site_name)),
            "您正在为账号绑定新的通行密钥（Passkey），请在个人中心安全设置中输入以下验证码完成授权：",
            format!(
                "您正在为 {} 账号添加通行密钥，验证码为：{}\n\n验证码 {} 分钟内有效，切勿泄露给他人。如非本人操作，请立即修改密码并检查账号安全。",
                site_name, code, expires_minutes
            ),
            format!(
                "验证码 {} 分钟内有效，切勿向他人泄露。如非本人操作，请立即修改账号密码。",
                expires_minutes
            ),
        ),
        (EmailPurpose::ChangeEmail, true) => (
            format!("[{}] Change Email Verification Code: {}", site_name, code),
            format!("{} Change Email", escape_html(site_name)),
            "You are changing the email address linked to your account. Enter the verification code below in Profile Security to confirm:",
            format!(
                "Your {} email change verification code is: {}\n\nThis code is valid for {} minutes. Never share this code with anyone. If you did not request this, please change your password immediately.",
                site_name, code, expires_minutes
            ),
            format!(
                "This code expires in {} minutes. Never share it with anyone. If you did not initiate this request, please secure your account immediately.",
                expires_minutes
            ),
        ),
        (EmailPurpose::ChangeEmail, false) => (
            format!("[{}] 换绑邮箱验证码：{}", site_name, code),
            format!("{} 更换绑定邮箱", escape_html(site_name)),
            "您正在为账号更换新的绑定邮箱，请在个人中心安全设置中输入以下验证码完成确认：",
            format!(
                "您正在为 {} 账号更换绑定邮箱，验证码为：{}\n\n验证码 {} 分钟内有效，切勿泄露给他人。如非本人操作，请立即修改密码并检查账号安全。",
                site_name, code, expires_minutes
            ),
            format!(
                "验证码 {} 分钟内有效，切勿向他人泄露。如非本人操作，请立即修改账号密码。",
                expires_minutes
            ),
        ),
    };

    let font_family = if is_en {
        "-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif"
    } else {
        "-apple-system,BlinkMacSystemFont,'PingFang SC','Microsoft YaHei',sans-serif"
    };

    let html_body = format!(
        r#"<div style="font-family:{font};max-width:520px;margin:0 auto;padding:24px;border:1px solid #e5e7eb;border-radius:10px;color:#111827;">
  <h2 style="margin:0 0 12px;font-size:20px;">{heading}</h2>
  <p style="margin:0 0 16px;font-size:14px;line-height:1.6;color:#374151;">{lead}</p>
  <div style="font-size:28px;font-weight:700;letter-spacing:6px;text-align:center;padding:16px;background:#f3f4f6;border-radius:8px;color:#1d4ed8;margin:0 0 16px;">{code}</div>
  <p style="margin:0;font-size:13px;color:#6b7280;">{footer}</p>
</div>"#,
        font = font_family,
        heading = heading,
        lead = lead,
        code = escape_html(code),
        footer = footer,
    );

    EmailMessage {
        to: to.to_string(),
        subject,
        html_body,
        text_body,
        purpose,
        tag: Some(format!("hgoj-{}", purpose.as_str())),
    }
}

/// Security notice sent to the previously verified email address after an email change completes.
pub fn render_email_changed_notice_email(
    site_name: &str,
    old_email: &str,
    new_email_masked: &str,
    locale: Option<&str>,
) -> EmailMessage {
    let is_en = locale
        .map(|l| l.to_ascii_lowercase().starts_with("en"))
        .unwrap_or(false);
    let (subject, heading, body, footer) = if is_en {
        (
            format!("[{}] Security Alert: Your email address was changed", site_name),
            format!("{} Security Notice", escape_html(site_name)),
            format!(
                "The email address associated with your {} account was changed to {}. All other active sessions have been signed out.",
                site_name, new_email_masked
            ),
            "If you did not make this change, please contact an administrator immediately.",
        )
    } else {
        (
            format!("[{}] 安全提醒：您的账号绑定邮箱已变更", site_name),
            format!("{} 账号安全提醒", escape_html(site_name)),
            format!(
                "您的 {} 账号绑定邮箱已变更为 {}，其他设备上的活跃会话已全部自动下线。",
                site_name, new_email_masked
            ),
            "如非本人操作，请立即联系网站管理员处理。",
        )
    };
    let html_body = format!(
        r#"<div style="font-family:-apple-system,BlinkMacSystemFont,'PingFang SC','Segoe UI',sans-serif;max-width:520px;margin:0 auto;padding:24px;border:1px solid #e5e7eb;border-radius:10px;color:#111827;">
  <h2 style="margin:0 0 12px;font-size:20px;">{heading}</h2>
  <p style="margin:0 0 16px;font-size:14px;line-height:1.6;color:#374151;">{body}</p>
  <p style="margin:0;font-size:13px;color:#6b7280;">{footer}</p>
</div>"#,
        heading = heading,
        body = escape_html(&body),
        footer = footer,
    );
    EmailMessage {
        to: old_email.to_string(),
        subject,
        html_body,
        text_body: format!("{}\n\n{}", body, footer),
        purpose: EmailPurpose::ChangeEmail,
        tag: Some("hgoj-change_email_notice".to_string()),
    }
}

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_verify_email_templates_bilingual() {
        let zh = render_verification_email(
            "HGOJ",
            "alice@hgoj.ac",
            "123456",
            10,
            Some("zh-CN"),
            EmailPurpose::VerifyEmail,
        );
        assert_eq!(zh.subject, "[HGOJ] 邮箱验证验证码：123456");
        assert!(zh.text_body.contains("个人中心"));
        assert!(zh.html_body.contains("123456"));
        assert_eq!(zh.tag.as_deref(), Some("hgoj-verify_email"));

        let en = render_verification_email(
            "HGOJ",
            "alice@hgoj.ac",
            "123456",
            10,
            Some("en-US"),
            EmailPurpose::VerifyEmail,
        );
        assert_eq!(en.subject, "[HGOJ] Email Verification Code: 123456");
        assert!(en.text_body.contains("Profile Settings"));
        assert!(en.html_body.contains("123456"));
    }

    #[test]
    fn renders_reset_password_templates_bilingual() {
        let zh = render_verification_email(
            "HGOJ",
            "bob@hgoj.ac",
            "654321",
            10,
            Some("zh-CN"),
            EmailPurpose::ResetPassword,
        );
        assert_eq!(zh.subject, "[HGOJ] 重置密码验证码：654321");
        assert!(zh.text_body.contains("切勿泄露"));
        assert_eq!(zh.tag.as_deref(), Some("hgoj-reset_password"));

        let en = render_verification_email(
            "HGOJ",
            "bob@hgoj.ac",
            "654321",
            10,
            Some("en-US"),
            EmailPurpose::ResetPassword,
        );
        assert_eq!(en.subject, "[HGOJ] Password Reset Code: 654321");
        assert!(en.text_body.contains("password reset"));
    }

    #[test]
    fn renders_add_passkey_templates_bilingual() {
        let zh = render_verification_email(
            "HGOJ",
            "carol@hgoj.ac",
            "246810",
            10,
            Some("zh-CN"),
            EmailPurpose::AddPasskey,
        );
        assert_eq!(zh.subject, "[HGOJ] 添加通行密钥验证码：246810");
        assert!(zh.text_body.contains("通行密钥"));
        assert_eq!(zh.tag.as_deref(), Some("hgoj-add_passkey"));

        let en = render_verification_email(
            "HGOJ",
            "carol@hgoj.ac",
            "246810",
            10,
            Some("en-US"),
            EmailPurpose::AddPasskey,
        );
        assert_eq!(en.subject, "[HGOJ] Add Passkey Verification Code: 246810");
        assert!(en.text_body.contains("passkey"));
    }
}
