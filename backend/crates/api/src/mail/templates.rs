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

    let (subject, html_body, text_body) = if is_en {
        let subject = format!("[{}] Email Verification Code: {}", site_name, code);
        let text_body = format!(
            "Your {} verification code is: {}\n\nThis code is valid for {} minutes. If you did not request this, please ignore this email.",
            site_name, code, expires_minutes
        );
        let html_body = format!(
            r#"<div style="font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;max-width:520px;margin:0 auto;padding:24px;border:1px solid #e5e7eb;border-radius:10px;color:#111827;">
  <h2 style="margin:0 0 12px;font-size:20px;">{site} Email Verification</h2>
  <p style="margin:0 0 16px;font-size:14px;line-height:1.6;color:#374151;">Use the verification code below to complete your registration:</p>
  <div style="font-size:28px;font-weight:700;letter-spacing:6px;text-align:center;padding:16px;background:#f3f4f6;border-radius:8px;color:#1d4ed8;margin:0 0 16px;">{code}</div>
  <p style="margin:0;font-size:13px;color:#6b7280;">This code expires in {mins} minutes. If you did not initiate this request, you can safely ignore this message.</p>
</div>"#,
            site = escape_html(site_name),
            code = escape_html(code),
            mins = expires_minutes
        );
        (subject, html_body, text_body)
    } else {
        let subject = format!("[{}] 邮箱验证码：{}", site_name, code);
        let text_body = format!(
            "您正在注册 {} 账号，邮箱验证码为：{}\n\n验证码 {} 分钟内有效，请勿泄露给他人。如非本人操作，请忽略此邮件。",
            site_name, code, expires_minutes
        );
        let html_body = format!(
            r#"<div style="font-family:-apple-system,BlinkMacSystemFont,'PingFang SC','Microsoft YaHei',sans-serif;max-width:520px;margin:0 auto;padding:24px;border:1px solid #e5e7eb;border-radius:10px;color:#111827;">
  <h2 style="margin:0 0 12px;font-size:20px;">{site} 邮箱验证</h2>
  <p style="margin:0 0 16px;font-size:14px;line-height:1.6;color:#374151;">您正在进行账号注册，请使用以下验证码完成邮箱验证：</p>
  <div style="font-size:28px;font-weight:700;letter-spacing:6px;text-align:center;padding:16px;background:#f3f4f6;border-radius:8px;color:#1d4ed8;margin:0 0 16px;">{code}</div>
  <p style="margin:0;font-size:13px;color:#6b7280;">验证码 {mins} 分钟内有效，请勿向他人泄露。如非本人操作，请忽略本邮件。</p>
</div>"#,
            site = escape_html(site_name),
            code = escape_html(code),
            mins = expires_minutes
        );
        (subject, html_body, text_body)
    };

    EmailMessage {
        to: to.to_string(),
        subject,
        html_body,
        text_body,
        purpose,
        tag: Some(format!("hgoj-{}", purpose.as_str())),
    }
}

fn escape_html(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
