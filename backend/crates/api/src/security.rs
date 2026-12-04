use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use hgoj_domain::AppError;
use image::{ImageBuffer, Rgb};
use rand::RngExt;
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;

/// OWASP baseline Argon2id parameters: m = 19 MiB (19456 KiB), t = 2, p = 1.
fn argon2_instance() -> Result<Argon2<'static>, AppError> {
    let params = Params::new(19_456, 2, 1, None)
        .map_err(|e| AppError::Internal(format!("argon2 params error: {}", e)))?;
    Ok(Argon2::new(Algorithm::Argon2id, Version::V0x13, params))
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    let argon2 = argon2_instance()?;
    // `password-hash` 0.6 draws the salt from the OS RNG internally (`getrandom`).
    argon2
        .hash_password(password.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("password hash error: {}", e)))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    let Ok(argon2) = argon2_instance() else {
        return false;
    };
    argon2.verify_password(password.as_bytes(), &parsed).is_ok()
}

pub fn validate_password_strength(password: &str) -> Result<(), AppError> {
    let len = password.chars().count();
    if !(8..=128).contains(&len) {
        return Err(AppError::validation(
            "密码长度必须为 8 到 128 个字符",
            Some(serde_json::json!({ "password": ["长度必须为 8-128 位"] })),
        ));
    }
    Ok(())
}

pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    bool::from(ab.ct_eq(bb))
}

/// Distributed Redis-backed rate limiter with automatic in-memory fallback.
pub struct RateLimiter {
    buckets: Mutex<HashMap<String, Vec<Instant>>>,
    redis: Option<crate::redis_bus::RedisBus>,
}

impl RateLimiter {
    pub fn new(redis: Option<crate::redis_bus::RedisBus>) -> Self {
        Self {
            buckets: Mutex::new(HashMap::new()),
            redis,
        }
    }

    pub async fn check(
        &self,
        key: &str,
        max_requests: usize,
        window: Duration,
    ) -> Result<(), AppError> {
        if let Some(ref bus) = self.redis {
            if let Some(allowed) = bus
                .check_rate_limit(key, max_requests, window.as_secs().max(1))
                .await
            {
                if !allowed {
                    return Err(AppError::rate_limited("请求过于频繁，请稍后再试"));
                }
                return Ok(());
            }
        }

        let now = Instant::now();
        let mut map = self.buckets.lock().unwrap();
        let entry = map.entry(key.to_string()).or_default();
        entry.retain(|&t| now.duration_since(t) < window);
        if entry.len() >= max_requests {
            return Err(AppError::rate_limited("请求过于频繁，请稍后再试"));
        }
        entry.push(now);
        Ok(())
    }
}

/// Pure-Rust PNG captcha generator (zero system font dependencies).
pub fn generate_captcha_png() -> Result<(String, String), AppError> {
    const ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
    let mut rng = rand::rng();
    let code: String = (0..4)
        .map(|_| ALPHABET[rng.random_range(0..ALPHABET.len())] as char)
        .collect();

    let width = 140u32;
    let height = 44u32;
    let mut img = ImageBuffer::from_pixel(width, height, Rgb([244u8, 247, 252]));

    // Subtle background noise dots
    for _ in 0..120 {
        let x = rng.random_range(0..width);
        let y = rng.random_range(0..height);
        img.put_pixel(x, y, Rgb([195, 205, 222]));
    }

    // Draw each character using 5x7 bitmap glyphs scaled 4x4 with slight vertical jitter
    for (idx, ch) in code.chars().enumerate() {
        let glyph = bitmap_5x7(ch);
        let base_x = 16 + (idx as u32) * 29;
        let base_y = rng.random_range(5..12);
        let color = Rgb([
            rng.random_range(20..70),
            rng.random_range(40..100),
            rng.random_range(120..210),
        ]);
        for (row_idx, row_bits) in glyph.iter().enumerate() {
            for col_idx in 0..5 {
                if (row_bits >> (4 - col_idx)) & 1 == 1 {
                    for dy in 0..4 {
                        for dx in 0..4 {
                            let px = base_x + (col_idx as u32) * 4 + dx;
                            let py = base_y + (row_idx as u32) * 4 + dy;
                            if px < width && py < height {
                                img.put_pixel(px, py, color);
                            }
                        }
                    }
                }
            }
        }
    }

    // Add 3 subtle interference lines
    for _ in 0..3 {
        let y0 = rng.random_range(4..height - 4) as i32;
        let y1 = rng.random_range(4..height - 4) as i32;
        for x in 6..(width - 6) {
            let t = (x - 6) as f32 / (width - 12) as f32;
            let y = (y0 as f32 + (y1 - y0) as f32 * t).round() as u32;
            if y < height {
                img.put_pixel(x, y, Rgb([140, 160, 195]));
            }
        }
    }

    let mut png_bytes = Cursor::new(Vec::new());
    img.write_to(&mut png_bytes, image::ImageFormat::Png)
        .map_err(|e| AppError::Internal(format!("captcha encode error: {}", e)))?;

    let b64 = STANDARD.encode(png_bytes.into_inner());
    Ok((code, b64))
}

fn bitmap_5x7(ch: char) -> [u8; 7] {
    match ch {
        '2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        _ => [0x1F, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1F],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_hashing_and_strength_validation() {
        let hash = hash_password("StrongPass123!").unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("StrongPass123!", &hash));
        assert!(!verify_password("WrongPass123!", &hash));
        assert!(!verify_password("StrongPass123!", "not-a-valid-phc-hash"));

        assert!(validate_password_strength("1234567").is_err());
        assert!(validate_password_strength("12345678").is_ok());
        assert!(validate_password_strength(&"a".repeat(128)).is_ok());
        assert!(validate_password_strength(&"a".repeat(129)).is_err());
        assert!(validate_password_strength("密码测试八个字符").is_ok());
    }

    #[test]
    fn constant_time_eq_checks_length_and_contents() {
        assert!(constant_time_eq("abc123", "abc123"));
        assert!(!constant_time_eq("abc123", "abc124"));
        assert!(!constant_time_eq("abc", "abcd"));
        assert!(constant_time_eq("", ""));
    }

    #[tokio::test]
    async fn rate_limiter_in_memory_enforces_limit_and_window_expiry() {
        let limiter = RateLimiter::new(None);
        let window = Duration::from_millis(60);

        assert!(limiter.check("k1", 2, window).await.is_ok());
        assert!(limiter.check("k1", 2, window).await.is_ok());
        let err = limiter.check("k1", 2, window).await.unwrap_err();
        assert_eq!(err.status_and_envelope().0, 429);

        // Separate key unaffected
        assert!(limiter.check("k2", 2, window).await.is_ok());

        // After window expires, requests are allowed again
        tokio::time::sleep(Duration::from_millis(75)).await;
        assert!(limiter.check("k1", 2, window).await.is_ok());
    }

    #[test]
    fn generate_captcha_png_returns_valid_code_and_png_bytes() {
        let (code, b64) = generate_captcha_png().unwrap();
        assert_eq!(code.len(), 4);
        assert!(code
            .chars()
            .all(|c| "23456789ABCDEFGHJKLMNPQRSTUVWXYZ".contains(c)));

        let bytes = STANDARD.decode(b64).unwrap();
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    }
}
