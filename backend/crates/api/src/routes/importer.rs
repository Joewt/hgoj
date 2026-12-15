use crate::state::AppState;
use hgoj_domain::{normalize_problem_samples, AppError, ProblemSample};
use quick_xml::events::Event as XmlEvent;
use quick_xml::Reader;
use serde::{Deserialize, Serialize};
use serde_yaml_ng::Value as Yaml;
use std::collections::HashMap;
use utoipa::ToSchema;

#[derive(Debug, Clone, Default)]
pub struct NormalizedProblem {
    pub title: String,
    pub statement_md: String,
    pub input_md: String,
    pub output_md: String,
    pub hint_md: String,
    pub samples: Vec<ProblemSample>,
    pub time_limit_ms: i32,
    pub memory_limit_kb: i32,
    pub testdata: Vec<(String, Vec<u8>)>,
    pub checker: Option<(String, Vec<u8>)>,
    pub solutions: Vec<(String, String, String)>,
    pub subtasks: Vec<(String, i32, Vec<String>)>,
    pub warnings: Vec<String>,
    pub skipped: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ImportPreviewProblem {
    pub title: String,
    pub format: String,
    pub test_case_count: usize,
    pub has_checker: bool,
    pub solution_count: usize,
    pub subtask_count: usize,
    pub warnings: Vec<String>,
    pub skipped: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ImportPreviewResponse {
    pub token: String,
    pub package_sha256: String,
    pub problems: Vec<ImportPreviewProblem>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct ImportApplyRequest {
    pub token: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ImportedProblemSummary {
    pub id: i64,
    pub title: String,
    pub format: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ImportFailure {
    pub title: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ImportApplyResponse {
    pub imported: Vec<ImportedProblemSummary>,
    pub failed: Vec<ImportFailure>,
    pub warnings: Vec<String>,
}

fn html_to_markdown(html: &str) -> String {
    let mut text = html.to_string();
    for (from, to) in [
        ("<br>", "\n"),
        ("<br/>", "\n"),
        ("<br />", "\n"),
        ("</p>", "\n\n"),
        ("<p>", ""),
        ("<pre>", "\n```\n"),
        ("</pre>", "\n```\n"),
        ("<code>", "`"),
        ("</code>", "`"),
        ("<b>", "**"),
        ("</b>", "**"),
        ("<strong>", "**"),
        ("</strong>", "**"),
        ("<i>", "*"),
        ("</i>", "*"),
        ("<em>", "*"),
        ("</em>", "*"),
        ("<li>", "- "),
        ("</li>", "\n"),
        ("<ul>", ""),
        ("</ul>", "\n"),
    ] {
        text = text.replace(from, to);
    }
    for level in 1..=6 {
        text = text
            .replace(&format!("<h{level}>"), &format!("{} ", "#".repeat(level)))
            .replace(&format!("</h{level}>"), "\n");
    }
    // Keep LaTeX as-is and drop remaining tags.
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for ch in text.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .trim()
        .to_string()
}

fn language_code_for_ext(ext: &str) -> Option<&'static str> {
    match ext.to_ascii_lowercase().as_str() {
        "c" => Some("c"),
        "cc" | "cpp" | "cxx" => Some("cpp"),
        "java" => Some("java"),
        "py" | "python" => Some("python"),
        "go" => Some("go"),
        "rs" | "rust" => Some("rust"),
        _ => None,
    }
}

fn parse_duration_ms(raw: &str) -> Option<i32> {
    let value = raw.trim().to_ascii_lowercase();
    let (num, multiplier) = if let Some(v) = value.strip_suffix("ms") {
        (v.trim().parse::<f64>().ok()?, 1.0)
    } else if let Some(v) = value.strip_suffix('s') {
        (v.trim().parse::<f64>().ok()?, 1000.0)
    } else {
        (value.parse::<f64>().ok()?, 1000.0)
    };
    Some((num * multiplier).round() as i32)
}

fn parse_memory_kb(raw: &str) -> Option<i32> {
    let value = raw.trim().to_ascii_lowercase();
    let (num, multiplier) = if let Some(v) = value.strip_suffix("mb") {
        (v.trim().parse::<f64>().ok()?, 1024.0)
    } else if let Some(v) = value.strip_suffix('m') {
        (v.trim().parse::<f64>().ok()?, 1024.0)
    } else if let Some(v) = value.strip_suffix("kb") {
        (v.trim().parse::<f64>().ok()?, 1.0)
    } else if let Some(v) = value.strip_suffix('k') {
        (v.trim().parse::<f64>().ok()?, 1.0)
    } else {
        (value.parse::<f64>().ok()?, 1024.0)
    };
    Some((num * multiplier).round() as i32)
}

fn yaml_str<'a>(value: &'a Yaml, key: &str) -> Option<&'a str> {
    value.get(key).and_then(|v| v.as_str())
}

fn yaml_i64(value: &Yaml, key: &str) -> Option<i64> {
    value.get(key).and_then(|v| {
        v.as_i64()
            .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
    })
}

fn parse_polygon(entries: &HashMap<String, Vec<u8>>) -> Result<NormalizedProblem, AppError> {
    let xml = entries
        .get("problem.xml")
        .ok_or_else(|| AppError::bad_request("invalid_polygon", "缺少 problem.xml"))?;
    let xml = String::from_utf8_lossy(xml);
    let mut reader = Reader::from_str(&xml);
    let mut problem = NormalizedProblem {
        time_limit_ms: 2000,
        memory_limit_kb: 262_144,
        ..Default::default()
    };
    let mut mode = String::new();
    let mut statement = String::new();
    let mut input = String::new();
    let mut output = String::new();
    let mut notes = String::new();
    let mut tests: Vec<(String, String)> = Vec::new();
    let mut pending_input = String::new();
    let mut pending_output = String::new();
    let mut in_sample = false;
    let mut sample_input = String::new();
    let mut sample_output = String::new();
    let mut in_checker = false;
    let mut in_solution = false;
    let mut source_paths: Vec<(u8, String)> = Vec::new();

    loop {
        match reader.read_event() {
            Ok(XmlEvent::Start(e)) => {
                let name = e.name().as_ref().to_string();
                match name.as_str() {
                    "name" => {
                        let lang = e
                            .attributes()
                            .flatten()
                            .find(|a| a.key.as_ref() == "language")
                            .and_then(|a| {
                                a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok()
                            })
                            .map(|c| c.to_string());
                        if lang.as_deref() == Some("english") || problem.title.is_empty() {
                            if let Some(value) = e
                                .attributes()
                                .flatten()
                                .find(|a| a.key.as_ref() == "value")
                                .and_then(|a| {
                                    a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok()
                                })
                            {
                                problem.title = value.trim().to_string();
                            }
                        }
                    }
                    "sample" => in_sample = true,
                    "checker" => in_checker = true,
                    "solution" => in_solution = true,
                    "source" => {
                        if let Some(path) = e
                            .attributes()
                            .flatten()
                            .find(|a| a.key.as_ref() == "path")
                            .and_then(|a| {
                                a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok()
                            })
                        {
                            let kind = if in_checker {
                                0
                            } else if in_solution {
                                1
                            } else {
                                2
                            };
                            source_paths.push((kind, path.trim().to_string()));
                        }
                    }
                    _ => {}
                }
                mode = match name.as_str() {
                    "description" => "description".into(),
                    "input" => {
                        if in_sample {
                            "sample_input".into()
                        } else {
                            "statement_input".into()
                        }
                    }
                    "output" => {
                        if in_sample {
                            "sample_output".into()
                        } else {
                            "statement_output".into()
                        }
                    }
                    "notes" => "notes".into(),
                    "timeLimit" => "time".into(),
                    "memoryLimit" => "memory".into(),
                    "input-path" => "test_input".into(),
                    "output-path" => "test_output".into(),
                    _ => mode.clone(),
                };
            }
            Ok(XmlEvent::Empty(e)) => {
                let name = e.name().as_ref().to_string();
                if name == "name" {
                    let lang = e
                        .attributes()
                        .flatten()
                        .find(|a| a.key.as_ref() == "language")
                        .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok())
                        .map(|c| c.to_string());
                    if lang.as_deref() == Some("english") || problem.title.is_empty() {
                        if let Some(value) = e
                            .attributes()
                            .flatten()
                            .find(|a| a.key.as_ref() == "value")
                            .and_then(|a| {
                                a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok()
                            })
                        {
                            problem.title = value.trim().to_string();
                        }
                    }
                }
                if name == "source" {
                    if let Some(path) = e
                        .attributes()
                        .flatten()
                        .find(|a| a.key.as_ref() == "path")
                        .and_then(|a| a.normalized_value(quick_xml::XmlVersion::Implicit1_0).ok())
                    {
                        let kind = if in_checker {
                            0
                        } else if in_solution {
                            1
                        } else {
                            2
                        };
                        source_paths.push((kind, path.trim().to_string()));
                    }
                }
            }
            Ok(XmlEvent::Text(e)) => {
                let text = e.to_string();
                match mode.as_str() {
                    "description" => statement.push_str(&text),
                    "statement_input" => input.push_str(&text),
                    "statement_output" => output.push_str(&text),
                    "notes" => notes.push_str(&text),
                    "time" => {
                        if let Ok(ms) = text.trim().parse::<i32>() {
                            problem.time_limit_ms = ms;
                        }
                    }
                    "memory" => {
                        if let Ok(raw) = text.trim().parse::<i64>() {
                            // Standard Polygon exports store memoryLimit in bytes (e.g. 268435456 = 256 MiB);
                            // accept smaller MB values for minimal/handcrafted packages.
                            let kb = if raw >= 1_048_576 {
                                raw / 1024
                            } else {
                                raw.saturating_mul(1024)
                            };
                            problem.memory_limit_kb = kb.clamp(1024, 1_048_576) as i32;
                        }
                    }
                    "test_input" => pending_input.push_str(&text),
                    "test_output" => pending_output.push_str(&text),
                    "sample_input" => sample_input.push_str(&text),
                    "sample_output" => sample_output.push_str(&text),
                    _ => {}
                }
            }
            Ok(XmlEvent::End(e)) => {
                let name = e.name().as_ref().to_string();
                if name == "sample" {
                    if !sample_input.trim().is_empty() || !sample_output.trim().is_empty() {
                        problem.samples.push(ProblemSample {
                            input: sample_input.clone(),
                            output: sample_output.clone(),
                            explanation: String::new(),
                        });
                    }
                    in_sample = false;
                    sample_input.clear();
                    sample_output.clear();
                }
                if name == "test" {
                    if !pending_input.trim().is_empty() {
                        tests.push((pending_input.clone(), pending_output.clone()));
                    }
                    pending_input.clear();
                    pending_output.clear();
                }
                if name == "checker" {
                    in_checker = false;
                }
                if name == "solution" {
                    in_solution = false;
                }
                if matches!(
                    name.as_str(),
                    "description"
                        | "input"
                        | "output"
                        | "notes"
                        | "timeLimit"
                        | "memoryLimit"
                        | "input-path"
                        | "output-path"
                ) {
                    mode.clear();
                }
            }
            Ok(XmlEvent::Eof) => break,
            Err(e) => {
                return Err(AppError::bad_request(
                    "invalid_polygon",
                    format!("problem.xml 解析失败：{e}"),
                ))
            }
            _ => {}
        }
    }

    if problem.title.is_empty() {
        problem.title = "Imported Polygon Problem".into();
    }
    if statement.trim().is_empty() {
        // Standard Polygon packages place rendered HTML statements under statements/.html/<lang>/problem.html.
        let html_fallback = [
            "statements/.html/chinese/problem.html",
            "statements/.html/english/problem.html",
            "statements/chinese/problem.html",
            "statements/english/problem.html",
        ]
        .iter()
        .find_map(|p| entries.get(*p))
        .or_else(|| {
            let mut keys: Vec<&String> = entries
                .keys()
                .filter(|k| k.starts_with("statements/") && k.ends_with(".html"))
                .collect();
            keys.sort();
            keys.first().and_then(|k| entries.get(*k))
        });
        if let Some(bytes) = html_fallback {
            statement = String::from_utf8_lossy(bytes).into_owned();
        }
    }
    if xml.contains("<interactor") {
        problem
            .skipped
            .push("interactor（交互题不支持，已跳过）".into());
    }
    if xml.contains("input-file=") || xml.contains("output-file=") {
        problem
            .warnings
            .push("检测到文件 IO 配置（仅支持标准输入输出，已跳过文件 IO）".into());
    }
    problem.statement_md = html_to_markdown(&statement);
    problem.input_md = html_to_markdown(&input);
    problem.output_md = html_to_markdown(&output);
    problem.hint_md = html_to_markdown(&notes);

    // Pair tests with archive entries (accept tests/NN or the NN.a answer convention).
    for (idx, (input_path, output_path)) in tests.into_iter().enumerate() {
        let Some(data) = entries.get(&input_path) else {
            problem
                .warnings
                .push(format!("缺少测试输入 {input_path}，已跳过"));
            continue;
        };
        let Some(out) = entries.get(&output_path) else {
            problem
                .warnings
                .push(format!("缺少测试输出 {output_path}，已跳过"));
            continue;
        };
        let name = format!("{:02}", idx + 1);
        problem.testdata.push((format!("{name}.in"), data.clone()));
        problem.testdata.push((format!("{name}.out"), out.clone()));
    }
    if problem.testdata.is_empty() {
        // Fallback: pair tests/NN with tests/NN.a or tests/NN.out.
        let mut stems: Vec<String> = entries
            .keys()
            .filter_map(|name| {
                let rest = name.strip_prefix("tests/")?;
                if rest.contains('.') {
                    return None;
                }
                Some(rest.to_string())
            })
            .collect();
        stems.sort();
        for (idx, stem) in stems.into_iter().enumerate() {
            let input = entries.get(&format!("tests/{stem}"));
            let output = entries
                .get(&format!("tests/{stem}.a"))
                .or_else(|| entries.get(&format!("tests/{stem}.out")));
            if let (Some(i), Some(o)) = (input, output) {
                let name = format!("{:02}", idx + 1);
                problem.testdata.push((format!("{name}.in"), i.clone()));
                problem.testdata.push((format!("{name}.out"), o.clone()));
            }
        }
    }
    if problem.samples.is_empty() && !problem.testdata.is_empty() {
        if let (Some(i), Some(o)) = (problem.testdata.first(), problem.testdata.get(1)) {
            problem.samples.push(ProblemSample {
                input: String::from_utf8_lossy(&i.1).into_owned(),
                output: String::from_utf8_lossy(&o.1).into_owned(),
                explanation: String::new(),
            });
        }
    }

    for (kind, path) in source_paths {
        let Some(bytes) = entries.get(&path) else {
            continue;
        };
        if kind == 0 {
            let ext = path.rsplit('.').next().unwrap_or("cpp");
            problem.checker = Some((format!("spj.{ext}"), bytes.clone()));
        } else if kind == 1 {
            if let Some(stem) = path.rsplit('/').next() {
                let tag = stem.split('.').next().unwrap_or("main").to_string();
                let ext = stem.rsplit('.').next().unwrap_or("cpp");
                if let Some(code) = language_code_for_ext(ext) {
                    problem.solutions.push((
                        tag,
                        code.to_string(),
                        String::from_utf8_lossy(bytes).into_owned(),
                    ));
                }
            }
        }
    }
    for name in entries.keys() {
        if name.starts_with("validator/") || name.contains("interactor") {
            problem
                .skipped
                .push(format!("{name}（validator/interactor 不支持，已跳过）"));
        }
    }
    Ok(problem)
}

fn parse_hydro(entries: &HashMap<String, Vec<u8>>) -> Result<NormalizedProblem, AppError> {
    let yaml_bytes = entries
        .get("problem.yaml")
        .ok_or_else(|| AppError::bad_request("invalid_hydro", "缺少 problem.yaml"))?;
    let yaml: Yaml = serde_yaml_ng::from_slice(yaml_bytes)
        .map_err(|e| AppError::bad_request("invalid_hydro", format!("problem.yaml 无效：{e}")))?;
    let config: Option<Yaml> = entries
        .get("testdata/config.yaml")
        .and_then(|b| serde_yaml_ng::from_slice(b).ok());

    let mut problem = NormalizedProblem {
        title: yaml_str(&yaml, "title")
            .or_else(|| yaml_str(&yaml, "name"))
            .unwrap_or("Imported Hydro Problem")
            .to_string(),
        time_limit_ms: yaml_i64(&yaml, "time")
            .map(|v| (v as i32).saturating_mul(1000))
            .or_else(|| yaml_str(&yaml, "timeLimit").and_then(parse_duration_ms))
            .unwrap_or(2000),
        memory_limit_kb: yaml_i64(&yaml, "memory")
            .map(|v| (v as i32).saturating_mul(1024))
            .or_else(|| yaml_str(&yaml, "memoryLimit").and_then(parse_memory_kb))
            .unwrap_or(262_144),
        ..Default::default()
    };
    if let Some(cfg) = &config {
        if let Some(raw) = yaml_str(cfg, "time").or_else(|| yaml_str(cfg, "timeLimit")) {
            if let Some(ms) = parse_duration_ms(raw) {
                problem.time_limit_ms = ms;
            }
        }
        if let Some(raw) = yaml_str(cfg, "memory").or_else(|| yaml_str(cfg, "memoryLimit")) {
            if let Some(kb) = parse_memory_kb(raw) {
                problem.memory_limit_kb = kb;
            }
        }
        if let Some(checker) = yaml_str(cfg, "checker") {
            if checker != "default" && checker != "token" && checker != "wcmp" {
                if let Some((name, bytes)) = entries.iter().find(|(n, _)| {
                    n.ends_with(checker) || n.ends_with(&format!("testdata/{checker}"))
                }) {
                    let ext = name.rsplit('.').next().unwrap_or("cpp");
                    problem.checker = Some((format!("spj.{ext}"), bytes.clone()));
                }
            }
        }
        if yaml_str(cfg, "filename").is_some() {
            problem
                .warnings
                .push("检测到 Hydro 文件 IO（filename），系统仅支持标准输入输出，已跳过".into());
        }
        if matches!(yaml_str(cfg, "type"), Some("interactive" | "objective")) {
            problem
                .skipped
                .push("Hydro 交互/客观题类型不支持，已跳过特殊评测配置".into());
        }
        if let Some(subtasks) = cfg.get("subtasks").and_then(|v| v.as_mapping()) {
            let mut seen: HashMap<String, Vec<String>> = HashMap::new();
            for (key, value) in subtasks {
                let Some(key) = key.as_str() else { continue };
                let points = value
                    .get("score")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0)
                    .max(1) as i32;
                let cases: Vec<String> = value
                    .get("cases")
                    .and_then(|v| v.as_sequence())
                    .map(|seq| {
                        seq.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();
                seen.insert(key.to_string(), cases);
                problem.subtasks.push((key.to_string(), points, Vec::new()));
            }
            for (key, cases) in seen {
                if let Some(entry) = problem.subtasks.iter_mut().find(|s| s.0 == key) {
                    entry.2 = cases;
                }
            }
        }
    }
    if let Some(stmt) = entries
        .get("problem_zh.md")
        .or_else(|| entries.get("problem.md"))
        .or_else(|| entries.get("statement.md"))
    {
        problem.statement_md = String::from_utf8_lossy(stmt).into_owned();
    }
    let mut stems: Vec<String> = entries
        .keys()
        .filter_map(|name| {
            let rest = name
                .strip_prefix("testdata/")
                .or_else(|| name.strip_prefix("additional_file/"))
                .unwrap_or(name);
            let stem = rest.strip_suffix(".in")?;
            (!stem.contains('/')).then(|| stem.to_string())
        })
        .collect();
    stems.sort();
    stems.dedup();
    for stem in stems {
        let input = entries
            .get(&format!("testdata/{stem}.in"))
            .or_else(|| entries.get(&format!("{stem}.in")));
        let output = entries
            .get(&format!("testdata/{stem}.out"))
            .or_else(|| entries.get(&format!("testdata/{stem}.ans")))
            .or_else(|| entries.get(&format!("{stem}.out")));
        if let (Some(i), Some(o)) = (input, output) {
            problem.testdata.push((format!("{stem}.in"), i.clone()));
            problem.testdata.push((format!("{stem}.out"), o.clone()));
        } else {
            problem.warnings.push(format!("缺少输入或输出：{stem}"));
        }
    }
    for (name, bytes) in entries {
        if name.contains("interactor") || name.starts_with("validator/") {
            problem
                .skipped
                .push(format!("{name}（interactor/validator 不支持）"));
        }
        let base = name.rsplit('/').next().unwrap_or(name);
        if let Some(rest) = base
            .strip_prefix("std.")
            .or_else(|| base.strip_prefix("solution."))
        {
            if let Some(code) = language_code_for_ext(rest) {
                problem.solutions.push((
                    "main".into(),
                    code.to_string(),
                    String::from_utf8_lossy(bytes).into_owned(),
                ));
            }
        }
    }
    Ok(problem)
}

fn parse_fps_archive(
    entries: &HashMap<String, Vec<u8>>,
    warnings: &mut Vec<String>,
) -> Result<Vec<NormalizedProblem>, AppError> {
    let Some(xml) = entries.get("problem.xml") else {
        return Err(AppError::bad_request("invalid_package", "缺少 problem.xml"));
    };
    let xml = String::from_utf8_lossy(xml);
    let items = crate::routes::fps::parse_fps_xml(&xml);
    if items.is_empty() {
        return Err(AppError::bad_request(
            "invalid_package",
            "problem.xml 没有题目",
        ));
    }
    let mut out = Vec::new();
    for item in items {
        let mut problem = NormalizedProblem {
            title: item.title,
            statement_md: item.description,
            input_md: item.input,
            output_md: item.output,
            hint_md: item.hint,
            samples: item.samples,
            time_limit_ms: item.time_limit_ms,
            memory_limit_kb: item.memory_limit_kb,
            ..Default::default()
        };
        let pair_count = item.test_inputs.len().min(item.test_outputs.len());
        for i in 0..pair_count {
            let name = format!("{:02}", i + 1);
            problem.testdata.push((
                format!("{name}.in"),
                item.test_inputs[i].as_bytes().to_vec(),
            ));
            problem.testdata.push((
                format!("{name}.out"),
                item.test_outputs[i].as_bytes().to_vec(),
            ));
        }
        if let Some(code) = item.spj_code {
            let is_c = item
                .spj_lang
                .as_deref()
                .map(|s| s.eq_ignore_ascii_case("c"))
                .unwrap_or(false);
            problem.checker = Some((
                format!("spj.{}", if is_c { "c" } else { "cc" }),
                code.into_bytes(),
            ));
        }
        out.push(problem);
    }
    warnings.push("题目包中的资源文件未在预览导入中迁移".into());
    Ok(out)
}

fn parse_hgoj_package(
    entries: &HashMap<String, Vec<u8>>,
    warnings: &mut Vec<String>,
) -> Result<Vec<NormalizedProblem>, AppError> {
    let manifest_bytes = entries
        .get("manifest.json")
        .ok_or_else(|| AppError::bad_request("invalid_package", "缺少 manifest.json"))?;
    let manifest: crate::routes::packages::PackageManifest = serde_json::from_slice(manifest_bytes)
        .map_err(|e| {
            AppError::bad_request("invalid_package", format!("manifest.json 无效：{e}"))
        })?;
    let mut problems = parse_fps_archive(entries, warnings)?;
    if let Some(first) = problems.first_mut() {
        if !manifest.title.trim().is_empty() {
            first.title = manifest.title.trim().to_string();
        }
        let mut pkg_td: Vec<(String, Vec<u8>)> = Vec::new();
        for fname in &manifest.testdata {
            if let Some(bytes) = entries
                .get(&format!("testdata/{fname}"))
                .or_else(|| entries.get(fname))
            {
                if fname.ends_with(".in") || fname.ends_with(".out") {
                    pkg_td.push((fname.clone(), bytes.clone()));
                }
            }
        }
        if !pkg_td.is_empty() {
            first.testdata = pkg_td;
        }
    }
    Ok(problems)
}

pub fn parse_import(
    entries: &HashMap<String, Vec<u8>>,
    max_bytes: u64,
) -> Result<(Vec<NormalizedProblem>, Vec<String>), AppError> {
    if entries.contains_key("manifest.json") {
        let mut warnings = Vec::new();
        let problems = parse_hgoj_package(entries, &mut warnings)?;
        return Ok((problems, warnings));
    }
    if entries.contains_key("problem.yaml") {
        return Ok((vec![parse_hydro(entries)?], Vec::new()));
    }
    if entries.contains_key("problem.xml") {
        let xml = String::from_utf8_lossy(entries.get("problem.xml").unwrap());
        if xml.contains("<fps") || xml.contains("<item>") {
            let mut warnings = Vec::new();
            let problems = parse_fps_archive(entries, &mut warnings)?;
            return Ok((problems, warnings));
        }
        return Ok((vec![parse_polygon(entries)?], Vec::new()));
    }
    let _ = max_bytes;
    Err(AppError::bad_request(
        "unsupported_import",
        "无法识别的题包格式（支持 Polygon / Hydro / HGOJ 包 / FPS）",
    ))
}

pub fn preview_item(problem: &NormalizedProblem, format: &str) -> ImportPreviewProblem {
    ImportPreviewProblem {
        title: problem.title.clone(),
        format: format.into(),
        test_case_count: problem.testdata.len() / 2,
        has_checker: problem.checker.is_some(),
        solution_count: problem.solutions.len(),
        subtask_count: problem.subtasks.len(),
        warnings: problem.warnings.clone(),
        skipped: problem.skipped.clone(),
    }
}

pub async fn persist_problem(
    state: &AppState,
    created_by: i64,
    problem: &NormalizedProblem,
) -> Result<(i64, Vec<String>), AppError> {
    let (samples, sample_input, sample_output) =
        normalize_problem_samples(Some(problem.samples.clone()), "", "")?;
    let created = hgoj_db::problems::create_problem(
        &state.pool,
        hgoj_db::problems::CreateProblemInput {
            title: if problem.title.trim().is_empty() {
                "Imported Problem"
            } else {
                problem.title.trim()
            },
            statement_md: &problem.statement_md,
            input_md: &problem.input_md,
            output_md: &problem.output_md,
            sample_input: &sample_input,
            sample_output: &sample_output,
            samples: Some(&samples),
            hint_md: &problem.hint_md,
            source: None,
            difficulty: 0,
            bank_id: None,
            tag_ids: &[],
            time_limit_ms: problem.time_limit_ms.clamp(100, 300_000),
            memory_limit_kb: problem.memory_limit_kb.clamp(1024, 1_048_576),
            is_special_judge: false,
            is_visible: true,
            created_by: Some(created_by),
        },
    )
    .await
    .map_err(|e| AppError::Internal(format!("create imported problem: {e}")))?;

    match persist_files(state, created.id, created_by, problem).await {
        Ok(file_warnings) => Ok((created.id, file_warnings)),
        Err(e) => {
            let _ = hgoj_db::problems::delete_problem(&state.pool, created.id).await;
            let _ = std::fs::remove_dir_all(state.problems_data_dir.join(created.id.to_string()));
            Err(e)
        }
    }
}

async fn persist_files(
    state: &AppState,
    problem_id: i64,
    created_by: i64,
    problem: &NormalizedProblem,
) -> Result<Vec<String>, AppError> {
    let mut warnings = Vec::new();
    let dir = state.problems_data_dir.join(problem_id.to_string());
    std::fs::create_dir_all(&dir).map_err(|e| AppError::Internal(e.to_string()))?;
    for (name, bytes) in &problem.testdata {
        std::fs::write(dir.join(name), bytes).map_err(|e| AppError::Internal(e.to_string()))?;
    }

    if let Some((checker_name, checker_bytes)) = &problem.checker {
        let src = dir.join(checker_name);
        std::fs::write(dir.join("testlib.h"), crate::testdata_bundle::TESTLIB_H)
            .map_err(|e| AppError::Internal(e.to_string()))?;
        std::fs::write(&src, checker_bytes).map_err(|e| AppError::Internal(e.to_string()))?;
        let bin = dir.join("spj");
        let compiled =
            tokio::task::spawn_blocking(move || hgoj_sandbox::compile::compile_spj(&src, &bin))
                .await
                .map_err(|e| AppError::Internal(e.to_string()))?;
        match compiled {
            Ok((outcome, Some(sha))) if outcome.success => {
                hgoj_db::problems::update_spj_metadata(
                    &state.pool,
                    problem_id,
                    "testlib",
                    &sha,
                    None,
                )
                .await
                .map_err(|e| AppError::Internal(e.to_string()))?;
                sqlx::query("UPDATE problems SET is_special_judge = true WHERE id = $1")
                    .bind(problem_id)
                    .execute(&state.pool)
                    .await
                    .map_err(|e| AppError::Internal(e.to_string()))?;
            }
            Ok(_) | Err(_) => {
                // Compilation failure must never enable SPJ.
                warnings.push(format!(
                    "题目「{}」的 checker 编译失败，未启用 Special Judge",
                    problem.title
                ));
            }
        }
    }
    let dir_for_hash = dir.clone();
    let sha = tokio::task::spawn_blocking(move || {
        crate::testdata_bundle::compute_problem_dir_sha256(&dir_for_hash)
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))??;
    crate::testdata_bundle::write_version_sidecar(&dir, sha.as_deref());
    let pairs = problem.testdata.len() as i32 / 2;
    hgoj_db::problems::update_testdata_metadata(&state.pool, problem_id, pairs, sha.as_deref())
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;

    if !problem.subtasks.is_empty() {
        let cases: Vec<String> = problem
            .testdata
            .iter()
            .filter(|(n, _)| n.ends_with(".in"))
            .map(|(n, _)| n.trim_end_matches(".in").to_string())
            .collect();
        let entries: Vec<hgoj_db::problems::SubtaskConfigEntry> = problem
            .subtasks
            .iter()
            .map(
                |(key, points, assigned)| hgoj_db::problems::SubtaskConfigEntry {
                    key: key.clone(),
                    points: *points,
                    depends_on: Vec::new(),
                    cases: if assigned.is_empty() {
                        cases.clone()
                    } else {
                        assigned.clone()
                    },
                },
            )
            .collect();
        hgoj_db::problems::save_problem_subtasks(&state.pool, problem_id, &entries, &cases)
            .await
            .map_err(|e| AppError::Internal(format!("保存子任务失败：{e}")))?;
    }

    let languages = hgoj_db::settings::list_languages(&state.pool, false).await?;
    for (tag, code, source) in &problem.solutions {
        if let Some(lang) = languages.iter().find(|l| l.code == code.as_str()) {
            let mut hasher = sha2::Sha256::new();
            use sha2::Digest;
            hasher.update(source.as_bytes());
            let source_sha = hex::encode(hasher.finalize());
            hgoj_db::model_solutions::upsert_model_solution(
                &state.pool,
                problem_id,
                tag,
                lang.id,
                source,
                &source_sha,
                tag == "main",
                created_by,
            )
            .await
            .map_err(|e| AppError::Internal(format!("保存标程失败：{e}")))?;
        }
    }
    Ok(warnings)
}

use crate::auth_extract::{load_session_context, require_teacher_or_admin, verify_csrf};
use crate::error::ApiResult;
use axum::extract::{Multipart, State};
use axum::http::HeaderMap;
use axum::Json;

#[utoipa::path(
    post,
    path = "/api/v1/admin/problems/import/preview",
    tag = "Admin",
    request_body(content = String, content_type = "multipart/form-data", description = "Problem package ZIP"),
    responses((status = 200, body = ImportPreviewResponse))
)]
pub async fn admin_import_preview(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> ApiResult<Json<ImportPreviewResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, _user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;

    let mut raw: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::bad_request("invalid_package", e.to_string()))?
    {
        let fname = field.file_name().unwrap_or("").to_lowercase();
        if field.name() == Some("file") || fname.ends_with(".zip") {
            raw = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| AppError::bad_request("invalid_package", e.to_string()))?
                    .to_vec(),
            );
            break;
        }
    }
    let raw = raw.ok_or_else(|| AppError::validation("请上传题包 ZIP", None))?;
    let max_bytes = 256 * 1024 * 1024u64;
    let entries = crate::routes::import_zip::read_zip_entries(&raw, max_bytes, 5000)?;
    let format = if entries.contains_key("problem.yaml") {
        "hydro"
    } else if entries
        .get("problem.xml")
        .map(|x| String::from_utf8_lossy(x).contains("<fps"))
        .unwrap_or(false)
    {
        "fps"
    } else if entries.contains_key("manifest.json") {
        "package"
    } else {
        "polygon"
    };
    let (problems, warnings) = parse_import(&entries, max_bytes)?;
    let previews: Vec<ImportPreviewProblem> =
        problems.iter().map(|p| preview_item(p, format)).collect();
    if previews.is_empty() {
        return Err(AppError::bad_request("unsupported_import", "题包中没有可导入的题目").into());
    }

    let token = uuid::Uuid::new_v4().simple().to_string();
    let imports_dir = state.problems_data_dir.join(".imports");
    std::fs::create_dir_all(&imports_dir).map_err(|e| AppError::Internal(e.to_string()))?;
    // TTL cleanup: one hour.
    if let Ok(entries) = std::fs::read_dir(&imports_dir) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta
                    .modified()
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .map(|d| d.as_secs() > 3600)
                    .unwrap_or(false)
                {
                    let _ = std::fs::remove_file(entry.path());
                }
            }
        }
    }
    std::fs::write(imports_dir.join(format!("{token}.zip")), &raw)
        .map_err(|e| AppError::Internal(e.to_string()))?;
    let package_sha256 = {
        use sha2::Digest;
        hex::encode(sha2::Sha256::digest(&raw))
    };
    Ok(Json(ImportPreviewResponse {
        token,
        package_sha256,
        problems: previews,
        warnings,
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/problems/import/apply",
    tag = "Admin",
    request_body = ImportApplyRequest,
    responses((status = 200, body = ImportApplyResponse))
)]
pub async fn admin_import_apply(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ImportApplyRequest>,
) -> ApiResult<Json<ImportApplyResponse>> {
    let ctx = load_session_context(&state, &headers).await?;
    let (session, user) = require_teacher_or_admin(&ctx)?;
    verify_csrf(&headers, session)?;
    let token = req.token.trim();
    if token.is_empty() || token.len() > 64 || !token.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(AppError::validation("无效的导入 token", None).into());
    }
    let path = state
        .problems_data_dir
        .join(".imports")
        .join(format!("{token}.zip"));
    let raw = std::fs::read(&path).map_err(|_| AppError::not_found("导入包已过期，请重新预览"))?;
    let max_bytes = 256 * 1024 * 1024u64;
    let entries = crate::routes::import_zip::read_zip_entries(&raw, max_bytes, 5000)?;
    let (problems, mut warnings) = parse_import(&entries, max_bytes)?;

    let mut imported = Vec::new();
    let mut failed = Vec::new();
    for problem in problems {
        match persist_problem(&state, user.id, &problem).await {
            Ok((id, mut item_warnings)) => {
                warnings.append(&mut item_warnings);
                imported.push(ImportedProblemSummary {
                    id,
                    title: problem.title,
                    format: "normalized".into(),
                });
            }
            Err(e) => failed.push(ImportFailure {
                title: problem.title,
                error: e.to_string(),
            }),
        }
    }
    let _ = std::fs::remove_file(&path);
    Ok(Json(ImportApplyResponse {
        imported,
        failed,
        warnings,
    }))
}
