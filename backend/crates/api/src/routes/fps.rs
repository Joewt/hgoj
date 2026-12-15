//! HUSTOJ Free Problem Set (FPS 1.1 / 1.2) XML import & export.

use crate::auth_extract::{
    load_session_context, require_admin, require_teacher_or_admin, verify_csrf,
};
use crate::error::ApiResult;
use crate::state::AppState;
use axum::extract::{Multipart, Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use hgoj_db::models::ProblemRow;
use hgoj_db::problems::{
    create_problem, get_problem_by_id, update_spj_metadata, update_testdata_metadata,
    CreateProblemInput,
};
use hgoj_domain::AppError;
use hgoj_sandbox::compile::compile_spj;
use serde::Serialize;
use std::collections::BTreeSet;
use utoipa::ToSchema;

#[derive(Debug, Serialize, ToSchema)]
pub struct ImportedProblemSummary {
    pub id: i64,
    pub title: String,
    pub test_case_count: i32,
    pub spj_compiled: bool,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct FpsImportResponse {
    pub imported_count: usize,
    pub problems: Vec<ImportedProblemSummary>,
}

#[derive(Debug, Default)]
pub(crate) struct FpsItem {
    pub(crate) title: String,
    pub(crate) time_limit_ms: i32,
    pub(crate) memory_limit_kb: i32,
    pub(crate) description: String,
    pub(crate) input: String,
    pub(crate) output: String,
    pub(crate) sample_input: String,
    pub(crate) sample_output: String,
    pub(crate) samples: Vec<hgoj_domain::ProblemSample>,
    pub(crate) hint: String,
    pub(crate) source: String,
    pub(crate) test_inputs: Vec<String>,
    pub(crate) test_outputs: Vec<String>,
    pub(crate) spj_lang: Option<String>,
    pub(crate) spj_code: Option<String>,
}

fn unescape_xml(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
    {
        return inner.to_string();
    }
    trimmed
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn extract_tag_all(xml: &str, tag: &str) -> Vec<(String, String)> {
    let mut results = Vec::new();
    let open_prefix = format!("<{}", tag);
    let close_tag = format!("</{}>", tag);
    let mut pos = 0;

    while let Some(rel_start) = xml[pos..].find(&open_prefix) {
        let start = pos + rel_start;
        let after_name = start + open_prefix.len();
        let next_ch = xml.as_bytes().get(after_name).copied().unwrap_or(0);
        if next_ch != b'>' && !next_ch.is_ascii_whitespace() {
            pos = after_name;
            continue;
        }
        let Some(rel_gt) = xml[after_name..].find('>') else {
            break;
        };
        let attrs = xml[after_name..after_name + rel_gt].trim().to_string();
        let body_start = after_name + rel_gt + 1;
        let Some(rel_end) = xml[body_start..].find(&close_tag) else {
            break;
        };
        let body = &xml[body_start..body_start + rel_end];
        results.push((attrs, unescape_xml(body)));
        pos = body_start + rel_end + close_tag.len();
    }
    results
}

fn extract_tag_first(xml: &str, tag: &str) -> Option<(String, String)> {
    extract_tag_all(xml, tag).into_iter().next()
}

fn parse_attr(attrs: &str, name: &str) -> Option<String> {
    let needle = format!("{}=", name);
    let idx = attrs.find(&needle)?;
    let rest = attrs[idx + needle.len()..].trim_start();
    let quote = rest.as_bytes().first().copied()?;
    if quote == b'"' || quote == b'\'' {
        let end = rest[1..].find(quote as char)?;
        return Some(rest[1..1 + end].to_string());
    }
    rest.split_whitespace().next().map(str::to_string)
}

pub(crate) fn parse_fps_xml(xml: &str) -> Vec<FpsItem> {
    let mut items = Vec::new();
    for (_attrs, body) in extract_tag_all(xml, "item") {
        let title = extract_tag_first(&body, "title")
            .map(|(_, v)| v.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Untitled FPS Problem".to_string());

        let time_limit_ms = extract_tag_first(&body, "time_limit")
            .map(|(a, v)| {
                let unit = parse_attr(&a, "unit")
                    .unwrap_or_else(|| "s".into())
                    .to_lowercase();
                let num: f64 = v.trim().parse().unwrap_or(1.0);
                let ms = if unit == "ms" { num } else { num * 1000.0 };
                (ms.round() as i32).clamp(100, 300_000)
            })
            .unwrap_or(1000);

        let memory_limit_kb = extract_tag_first(&body, "memory_limit")
            .map(|(a, v)| {
                let unit = parse_attr(&a, "unit")
                    .unwrap_or_else(|| "mb".into())
                    .to_lowercase();
                let num: f64 = v.trim().parse().unwrap_or(128.0);
                let kb = if unit == "kb" { num } else { num * 1024.0 };
                (kb.round() as i32).clamp(1024, 1_048_576)
            })
            .unwrap_or(131_072);

        let spj = extract_tag_first(&body, "spj");
        let (spj_lang, spj_code) = match spj {
            Some((a, code)) if !code.trim().is_empty() => (
                Some(parse_attr(&a, "language").unwrap_or_else(|| "C++".into())),
                Some(code),
            ),
            _ => (None, None),
        };

        let sample_inputs: Vec<String> = extract_tag_all(&body, "sample_input")
            .into_iter()
            .map(|(_, v)| v)
            .collect();
        let sample_outputs: Vec<String> = extract_tag_all(&body, "sample_output")
            .into_iter()
            .map(|(_, v)| v)
            .collect();
        let sample_count = sample_inputs
            .len()
            .max(sample_outputs.len())
            .min(hgoj_domain::MAX_PROBLEM_SAMPLES);
        let mut samples = Vec::with_capacity(sample_count);
        for idx in 0..sample_count {
            let input = sample_inputs.get(idx).cloned().unwrap_or_default();
            let output = sample_outputs.get(idx).cloned().unwrap_or_default();
            if !input.is_empty() || !output.is_empty() {
                samples.push(hgoj_domain::ProblemSample {
                    input,
                    output,
                    explanation: String::new(),
                });
            }
        }
        let sample_input = samples.first().map(|s| s.input.clone()).unwrap_or_default();
        let sample_output = samples
            .first()
            .map(|s| s.output.clone())
            .unwrap_or_default();

        items.push(FpsItem {
            title,
            time_limit_ms,
            memory_limit_kb,
            description: extract_tag_first(&body, "description")
                .map(|(_, v)| v)
                .unwrap_or_default(),
            input: extract_tag_first(&body, "input")
                .map(|(_, v)| v)
                .unwrap_or_default(),
            output: extract_tag_first(&body, "output")
                .map(|(_, v)| v)
                .unwrap_or_default(),
            sample_input,
            sample_output,
            samples,
            hint: extract_tag_first(&body, "hint")
                .map(|(_, v)| v)
                .unwrap_or_default(),
            source: extract_tag_first(&body, "source")
                .map(|(_, v)| v)
                .unwrap_or_default(),
            test_inputs: extract_tag_all(&body, "test_input")
                .into_iter()
                .map(|(_, v)| v)
                .collect(),
            test_outputs: extract_tag_all(&body, "test_output")
                .into_iter()
                .map(|(_, v)| v)
                .collect(),
            spj_lang,
            spj_code,
        });
    }
    items
}

fn wrap_cdata(text: &str) -> String {
    // Safely split any embedded "]]>" inside CDATA
    let safe = text.replace("]]>", "]]]]><![CDATA[>");
    format!("<![CDATA[{}]]>", safe)
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/problems/import/fps",
    tag = "Admin",
    responses((status = 200, body = FpsImportResponse))
)]
pub async fn admin_import_fps(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> ApiResult<Json<FpsImportResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let mut xml_bytes: Option<Vec<u8>> = None;
    // Only the first multipart field carries the FPS XML payload.
    if let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::bad_request("validation_error", e.to_string()))?
    {
        let data = field
            .bytes()
            .await
            .map_err(|e| AppError::bad_request("validation_error", e.to_string()))?;
        xml_bytes = Some(data.to_vec());
    }

    let bytes = xml_bytes.ok_or_else(|| AppError::validation("请上传 FPS XML 文件", None))?;
    let xml = String::from_utf8_lossy(&bytes).into_owned();
    let items = parse_fps_xml(&xml);
    if items.is_empty() {
        return Err(AppError::validation("FPS XML 中未解析到任何 <item> 题目", None).into());
    }

    let mut imported = Vec::with_capacity(items.len());
    for item in items {
        let problem = create_problem(
            &state.pool,
            CreateProblemInput {
                title: &item.title,
                statement_md: &item.description,
                input_md: &item.input,
                output_md: &item.output,
                sample_input: &item.sample_input,
                sample_output: &item.sample_output,
                samples: Some(&item.samples),
                hint_md: &item.hint,
                source: (!item.source.trim().is_empty()).then_some(item.source.trim()),
                difficulty: 0,
                bank_id: None,
                tag_ids: &[],
                time_limit_ms: item.time_limit_ms,
                memory_limit_kb: item.memory_limit_kb,
                is_special_judge: false,
                is_visible: true,
                created_by: Some(user.id),
            },
        )
        .await?;

        let dir = state.problems_data_dir.join(problem.id.to_string());
        std::fs::create_dir_all(&dir).map_err(|e| AppError::Internal(e.to_string()))?;

        let pair_count = item.test_inputs.len().min(item.test_outputs.len());
        for i in 0..pair_count {
            let idx = format!("{:02}", i + 1);
            std::fs::write(
                dir.join(format!("{}.in", idx)),
                item.test_inputs[i].as_bytes(),
            )
            .map_err(|e| AppError::Internal(e.to_string()))?;
            std::fs::write(
                dir.join(format!("{}.out", idx)),
                item.test_outputs[i].as_bytes(),
            )
            .map_err(|e| AppError::Internal(e.to_string()))?;
        }
        if pair_count > 0 {
            let dir_hash = dir.clone();
            let td_sha = tokio::task::spawn_blocking(move || {
                crate::testdata_bundle::compute_problem_dir_sha256(&dir_hash)
            })
            .await
            .map_err(|e| AppError::Internal(e.to_string()))??;
            update_testdata_metadata(
                &state.pool,
                problem.id,
                pair_count as i32,
                td_sha.as_deref(),
            )
            .await?;
        }

        let mut spj_compiled = false;
        if let Some(code) = item.spj_code {
            let is_c = item
                .spj_lang
                .as_deref()
                .map(|s| s.eq_ignore_ascii_case("c"))
                .unwrap_or(false);
            let src_path = dir.join(if is_c { "spj.c" } else { "spj.cc" });
            let bin_path = dir.join("spj");
            std::fs::write(dir.join("testlib.h"), crate::testdata_bundle::TESTLIB_H)
                .map_err(|e| AppError::Internal(e.to_string()))?;
            std::fs::write(&src_path, code.as_bytes())
                .map_err(|e| AppError::Internal(e.to_string()))?;
            if let Ok(Ok((out, Some(sha)))) =
                tokio::task::spawn_blocking(move || compile_spj(&src_path, &bin_path)).await
            {
                if out.success {
                    let dir_hash = dir.clone();
                    let td_sha = tokio::task::spawn_blocking(move || {
                        crate::testdata_bundle::compute_problem_dir_sha256(&dir_hash)
                    })
                    .await
                    .ok()
                    .and_then(|r| r.ok())
                    .flatten();
                    update_spj_metadata(&state.pool, problem.id, "hustoj", &sha, td_sha.as_deref())
                        .await?;
                    sqlx::query("UPDATE problems SET is_special_judge = true WHERE id = $1")
                        .bind(problem.id)
                        .execute(&state.pool)
                        .await?;
                    spj_compiled = true;
                }
            }
        }

        imported.push(ImportedProblemSummary {
            id: problem.id,
            title: problem.title,
            test_case_count: pair_count as i32,
            spj_compiled,
        });
    }

    Ok(Json(FpsImportResponse {
        imported_count: imported.len(),
        problems: imported,
    }))
}

pub(crate) fn build_fps_xml(problem: &ProblemRow, dir: &std::path::Path) -> String {
    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str("<fps version=\"1.2\" url=\"https://github.com/zhblue/freeproblemset/\">\n");
    xml.push_str("  <generator name=\"HGOJ v3\" url=\"https://github.com/yinrenxin/hgoj\"/>\n");
    xml.push_str("  <item>\n");
    xml.push_str(&format!(
        "    <title>{}</title>\n",
        wrap_cdata(&problem.title)
    ));
    xml.push_str(&format!(
        "    <time_limit unit=\"ms\">{}</time_limit>\n",
        problem.time_limit_ms
    ));
    xml.push_str(&format!(
        "    <memory_limit unit=\"kb\">{}</memory_limit>\n",
        problem.memory_limit_kb
    ));
    xml.push_str(&format!(
        "    <description>{}</description>\n",
        wrap_cdata(&problem.statement_md)
    ));
    xml.push_str(&format!(
        "    <input>{}</input>\n",
        wrap_cdata(&problem.input_md)
    ));
    xml.push_str(&format!(
        "    <output>{}</output>\n",
        wrap_cdata(&problem.output_md)
    ));
    if !problem.samples.is_empty() {
        for sample in &problem.samples {
            xml.push_str(&format!(
                "    <sample_input>{}</sample_input>\n",
                wrap_cdata(&sample.input)
            ));
            xml.push_str(&format!(
                "    <sample_output>{}</sample_output>\n",
                wrap_cdata(&sample.output)
            ));
        }
    } else {
        xml.push_str(&format!(
            "    <sample_input>{}</sample_input>\n",
            wrap_cdata(&problem.sample_input)
        ));
        xml.push_str(&format!(
            "    <sample_output>{}</sample_output>\n",
            wrap_cdata(&problem.sample_output)
        ));
    }

    if dir.is_dir() {
        let mut ins = BTreeSet::new();
        let mut outs = BTreeSet::new();
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if let Some(stem) = name.strip_suffix(".in") {
                    ins.insert(stem.to_string());
                } else if let Some(stem) = name.strip_suffix(".out") {
                    outs.insert(stem.to_string());
                }
            }
        }
        for stem in ins.intersection(&outs) {
            let in_txt =
                std::fs::read_to_string(dir.join(format!("{}.in", stem))).unwrap_or_default();
            let out_txt =
                std::fs::read_to_string(dir.join(format!("{}.out", stem))).unwrap_or_default();
            xml.push_str(&format!(
                "    <test_input>{}</test_input>\n",
                wrap_cdata(&in_txt)
            ));
            xml.push_str(&format!(
                "    <test_output>{}</test_output>\n",
                wrap_cdata(&out_txt)
            ));
        }

        for (fname, lang) in [("spj.cc", "C++"), ("spj.cpp", "C++"), ("spj.c", "C")] {
            let p = dir.join(fname);
            if p.is_file() {
                if let Ok(code) = std::fs::read_to_string(&p) {
                    xml.push_str(&format!(
                        "    <spj language=\"{}\">{}</spj>\n",
                        lang,
                        wrap_cdata(&code)
                    ));
                    break;
                }
            }
        }
    }

    xml.push_str(&format!(
        "    <hint>{}</hint>\n",
        wrap_cdata(&problem.hint_md)
    ));
    xml.push_str(&format!(
        "    <source>{}</source>\n",
        wrap_cdata(problem.source.as_deref().unwrap_or(""))
    ));
    xml.push_str("  </item>\n</fps>\n");
    xml
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/problems/{id}/export/fps",
    tag = "Admin",
    params(("id" = i64, Path, description = "Problem ID")),
    responses((status = 200, description = "HUSTOJ FPS 1.2 XML export"))
)]
pub async fn admin_export_fps(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> ApiResult<Response> {
    let ctx = load_session_context(&state, &headers).await?;
    let (_session, _user) = require_admin(&ctx)?;

    let problem = get_problem_by_id(&state.pool, id, true)
        .await?
        .ok_or_else(|| AppError::not_found("题目不存在"))?;

    let dir = state.problems_data_dir.join(id.to_string());
    let xml = build_fps_xml(&problem, &dir);

    let mut resp = (StatusCode::OK, xml).into_response();
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        "application/xml; charset=utf-8".parse().unwrap(),
    );
    resp.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        format!("attachment; filename=\"problem_{}.fps.xml\"", id)
            .parse()
            .unwrap(),
    );
    Ok(resp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_helpers_unescape_attributes_and_cdata() {
        assert_eq!(unescape_xml("<![CDATA[a < b & c]]>"), "a < b & c");
        assert_eq!(
            unescape_xml("a &lt; b &gt; &quot;c&quot; &apos;d&apos; &amp; e"),
            "a < b > \"c\" 'd' & e"
        );
        assert_eq!(
            wrap_cdata("hello]]>world"),
            "<![CDATA[hello]]]]><![CDATA[>world]]>"
        );
        assert_eq!(
            parse_attr("unit=\"ms\" lang='C++'", "unit").as_deref(),
            Some("ms")
        );
        assert_eq!(
            parse_attr("unit=\"ms\" lang='C++'", "lang").as_deref(),
            Some("C++")
        );
        assert_eq!(parse_attr("unit=kb other=1", "unit").as_deref(), Some("kb"));
        assert_eq!(parse_attr("unit=\"ms\"", "missing"), None);
    }

    #[test]
    fn parse_fps_xml_extracts_multiple_items_units_and_spj() {
        let xml = r#"
<?xml version="1.0" encoding="UTF-8"?>
<fps version="1.2">
  <item>
    <title><![CDATA[A+B Problem]]></title>
    <time_limit unit="s">2</time_limit>
    <memory_limit unit="mb">256</memory_limit>
    <description><![CDATA[Compute a + b]]></description>
    <input><![CDATA[Two ints]]></input>
    <input_extra>ignored prefix collision</input_extra>
    <output><![CDATA[Sum]]></output>
    <sample_input><![CDATA[1 2]]></sample_input>
    <sample_output><![CDATA[3]]></sample_output>
    <test_input><![CDATA[1 2]]></test_input>
    <test_output><![CDATA[3]]></test_output>
    <test_input><![CDATA[10 20]]></test_input>
    <test_output><![CDATA[30]]></test_output>
    <spj language="C"><![CDATA[int main(){return 0;}]]></spj>
    <hint><![CDATA[Easy]]></hint>
    <source><![CDATA[HGOJ]]></source>
  </item>
  <item>
    <title>   </title>
    <time_limit unit="ms">50</time_limit>
    <memory_limit unit="kb">512</memory_limit>
  </item>
</fps>
"#;
        let items = parse_fps_xml(xml);
        assert_eq!(items.len(), 2);

        let a = &items[0];
        assert_eq!(a.title, "A+B Problem");
        assert_eq!(a.time_limit_ms, 2000);
        assert_eq!(a.memory_limit_kb, 256 * 1024);
        assert_eq!(a.input, "Two ints");
        assert_eq!(a.test_inputs, vec!["1 2", "10 20"]);
        assert_eq!(a.test_outputs, vec!["3", "30"]);
        assert_eq!(a.spj_lang.as_deref(), Some("C"));
        assert!(a.spj_code.as_deref().unwrap().contains("main"));

        // Clamped defaults for item 2
        let b = &items[1];
        assert_eq!(b.title, "Untitled FPS Problem");
        assert_eq!(b.time_limit_ms, 100); // clamped from 50ms -> 100ms
        assert_eq!(b.memory_limit_kb, 1024); // clamped from 512kb -> 1024kb
        assert!(b.spj_code.is_none());
    }
}
