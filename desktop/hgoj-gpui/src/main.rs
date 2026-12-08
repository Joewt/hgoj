//! HGOJ Desktop · GPUI 原生原型
//!
//! 完全不走 WebView：请求由 hgoj-client（reqwest）直接打到 HGOJ 站点，
//! 界面用 GPUI 的声明式元素手写。判题仍然在远端，客户端只负责提交与状态展示。

use std::sync::{Arc, OnceLock};

use gpui::{
    App, Application, Bounds, Context, ElementId, KeyDownEvent, SharedString, Window, WindowBounds,
    WindowOptions, div, prelude::*, px, rgb, size,
};
use hgoj_client::{
    HgojClient, Language, ProblemDetail, ProblemSummary, SubmissionEvent, UserInfo, verdict_color,
    verdict_label,
};

mod editor;
use editor::TextEditor;

const BG: u32 = 0x0b1220;
const SURFACE: u32 = 0x121c2e;
const CARD: u32 = 0x16223a;
const BORDER: u32 = 0x24314d;
const TEXT: u32 = 0xe5e7eb;
const MUTED: u32 = 0x94a3b8;
const ACCENT: u32 = 0x38bdf8;
const OK: u32 = 0x22c55e;
const WARN: u32 = 0xf59e0b;

fn rt() -> &'static tokio::runtime::Runtime {
    static RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("tokio runtime")
    })
}

/// 把一个 tokio 请求丢到后台，回到 gpui 主线程再更新界面。
fn spawn_http<T: Send + 'static>(
    cx: &mut Context<Root>,
    fut: impl std::future::Future<Output = T> + Send + 'static,
    done: impl FnOnce(&mut Root, T, &mut Context<Root>) + 'static,
) {
    let (tx, rx) = tokio::sync::oneshot::channel();
    rt().spawn(async move {
        let _ = tx.send(fut.await);
    });
    cx.spawn(async move |this, cx| {
        let Ok(value) = rx.await else { return };
        this.update(cx, |root, cx| {
            done(root, value, cx);
            cx.notify();
        })
        .ok();
    })
    .detach();
}

struct Root {
    client: Arc<HgojClient>,
    user: Option<UserInfo>,
    site_name: SharedString,
    login_id: TextEditor,
    login_pw: TextEditor,
    problems: Vec<ProblemSummary>,
    total: i64,
    selected: Option<ProblemDetail>,
    languages: Vec<Language>,
    lang_idx: usize,
    editor: TextEditor,
    verdict: Option<SubmissionEvent>,
    status: SharedString,
    busy: bool,
}

impl Root {
    fn new(cx: &mut Context<Self>) -> Self {
        let base = std::env::var("HGOJ_BASE").unwrap_or_else(|_| "http://127.0.0.1:18080".into());
        Self {
            client: HgojClient::new(base),
            user: None,
            site_name: "HGOJ".into(),
            login_id: TextEditor::new(cx, false, "用户名 / 邮箱"),
            login_pw: TextEditor::new(cx, false, "密码"),
            problems: Vec::new(),
            total: 0,
            selected: None,
            languages: Vec::new(),
            lang_idx: 0,
            editor: TextEditor::new(cx, true, "在此粘贴或输入代码…"),
            verdict: None,
            status: "未登录".into(),
            busy: false,
        }
    }

    fn bootstrap(&mut self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        let creds = std::env::var("HGOJ_DEMO_LOGIN").ok();
        spawn_http(
            cx,
            async move {
                client.bootstrap().await?;
                if let Some(creds) = creds {
                    let (ident, password) = creds.split_once(':').unwrap_or((creds.as_str(), ""));
                    client.login(ident, password).await?;
                }
                let languages = client.languages().await?;
                let page = client.problems(1, 50, None).await?;
                let detail = match page.items.first().map(|p| p.id) {
                    Some(id) => Some(client.problem(id).await?),
                    None => None,
                };
                Ok::<_, hgoj_client::Error>((client.user().await, languages, page, detail))
            },
            |root, result, cx| match result {
                Ok((user, languages, page, detail)) => {
                    if let Some(user) = &user {
                        root.status = format!("已登录：{}", user.username).into();
                    } else {
                        root.status = "未登录".into();
                    }
                    root.user = user;
                    root.total = page.total;
                    root.problems = page.items;
                    root.languages = languages.into_iter().filter(|l| l.enabled).collect();
                    root.lang_idx = root
                        .languages
                        .iter()
                        .position(|l| l.code == "cpp")
                        .unwrap_or(0);
                    if let Some(detail) = detail {
                        root.editor.set_text(hgoj_client::starter_code("cpp"));
                        root.selected = Some(detail);
                        if std::env::var("HGOJ_AUTO_SUBMIT").is_ok() {
                            root.submit(cx);
                        }
                    }
                }
                Err(err) => root.status = format!("初始化失败: {err}").into(),
            },
        );
    }

    fn load_languages(&mut self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        spawn_http(cx, async move { client.languages().await }, |root, result, cx| {
            if let Ok(list) = result {
                root.languages = list.into_iter().filter(|l| l.enabled).collect();
                root.lang_idx = root.languages.iter().position(|l| l.code == "cpp").unwrap_or(0);
            }
        });
    }

    fn do_login(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.status = "正在登录…".into();
        let client = self.client.clone();
        let ident = self.login_id.text.clone();
        let password = self.login_pw.text.clone();
        spawn_http(
            cx,
            async move { client.login(&ident, &password).await },
            |root, result, cx| {
                root.busy = false;
                match result {
                    Ok(me) => {
                        if let Some(site) = me.site {
                            root.site_name = site.name.into();
                        }
                        root.user = me.user;
                        if root.user.is_some() {
                            root.status = "已登录".into();
                            root.load_problems(cx);
                            root.load_languages(cx);
                        } else {
                            root.status = "登录失败：账号或密码不正确".into();
                        }
                    }
                    Err(err) => root.status = format!("登录失败: {err}").into(),
                }
            },
        );
    }

    fn load_problems(&mut self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        spawn_http(cx, async move { client.problems(1, 50, None).await }, |root, result, cx| {
            match result {
                Ok(page) => {
                    root.total = page.total;
                    root.problems = page.items;
                    root.status = format!("题库 {} 题", root.total).into();
                }
                Err(err) => root.status = format!("题库加载失败: {err}").into(),
            }
        });
    }

    fn open_problem(&mut self, id: i64, cx: &mut Context<Self>) {
        let client = self.client.clone();
        spawn_http(cx, async move { client.problem(id).await }, |root, result, cx| {
            match result {
                Ok(p) => {
                    root.editor.set_text(hgoj_client::starter_code("cpp"));
                    root.verdict = None;
                    root.status = format!("已打开 #{} {}", p.id, p.title).into();
                    root.selected = Some(p);
                }
                Err(err) => root.status = format!("题目加载失败: {err}").into(),
            }
        });
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let Some(problem) = self.selected.as_ref() else {
            self.status = "先选一道题".into();
            return;
        };
        let Some(lang) = self.languages.get(self.lang_idx).cloned() else {
            self.status = "语言列表未加载".into();
            return;
        };
        if self.editor.text.trim().is_empty() {
            self.status = "代码为空".into();
            return;
        }
        if self.busy {
            return;
        }
        self.busy = true;
        self.status = "正在提交…".into();
        let client = self.client.clone();
        let problem_id = problem.id;
        let source = self.editor.text.clone();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let client2 = client.clone();
        spawn_http(
            cx,
            async move { client.submit(problem_id, lang.id, &source).await },
            move |root, result, cx| {
                root.busy = false;
                match result {
                    Ok(created) => {
                        root.status = format!("已提交 #{}，等待评测…", created.id).into();
                        root.verdict = Some(SubmissionEvent {
                            id: created.id,
                            status: "queued".into(),
                            ..Default::default()
                        });
                        let id = created.id;
                        rt().spawn(async move { client2.watch_submission(id, tx).await });
                    }
                    Err(err) => root.status = format!("提交失败: {err}").into(),
                }
            },
        );
        cx.spawn(async move |this, cx| {
            while let Some(event) = rx.recv().await {
                let finished = event.finished();
                this.update(cx, |root, cx| {
                    root.status = format!("提交 #{} {}", event.id, event.status).into();
                    root.verdict = Some(event);
                    cx.notify();
                })
                .ok();
                if finished {
                    return;
                }
            }
        })
        .detach();
    }

    fn logout(&mut self, cx: &mut Context<Self>) {
        let client = self.client.clone();
        spawn_http(cx, async move { client.logout().await }, |root, _, _cx| {
            root.user = None;
            root.problems.clear();
            root.selected = None;
            root.verdict = None;
            root.status = "已退出".into();
        });
    }
}

impl Root {
    fn render_field(&mut self, which: u8, cx: &mut Context<Self>) -> impl IntoElement {
        let (value, placeholder, handle) = if which == 0 {
            (
                self.login_id.text.clone(),
                self.login_id.placeholder.clone(),
                self.login_id.focus.clone(),
            )
        } else {
            (
                self.login_pw.text.clone(),
                self.login_pw.placeholder.clone(),
                self.login_pw.focus.clone(),
            )
        };
        let shown = if which == 0 || value.is_empty() {
            value
        } else {
            "*".repeat(value.chars().count())
        };
        div()
            .id(ElementId::Name(format!("field-{which}").into()))
            .w_full()
            .px_3()
            .py_2()
            .rounded_md()
            .bg(rgb(BG))
            .border_1()
            .border_color(rgb(BORDER))
            .child(if shown.is_empty() {
                div().text_color(rgb(0x64748b)).child(placeholder)
            } else {
                div().child(shown)
            })
            .track_focus(&handle)
            .on_key_down(cx.listener(move |root, event: &KeyDownEvent, _window, cx| {
                let editor = if which == 0 {
                    &mut root.login_id
                } else {
                    &mut root.login_pw
                };
                if editor.handle_key(event) {
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |root, _event, window, cx| {
                let handle = if which == 0 {
                    root.login_id.focus.clone()
                } else {
                    root.login_pw.focus.clone()
                };
                window.focus(&handle);
                cx.notify();
            }))
    }

    fn render_login(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex_1().flex().items_center().justify_center().child(
            div()
                .w(px(380.))
                .p_6()
                .rounded_lg()
                .bg(rgb(CARD))
                .border_1()
                .border_color(rgb(BORDER))
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_2xl()
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(self.site_name.clone()),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(MUTED))
                        .child("GPUI 原生客户端原型 · 判题仍然跑在远端"),
                )
                .child(self.render_field(0, cx))
                .child(self.render_field(1, cx))
                .child(
                    div()
                        .id("login-submit")
                        .mt_2()
                        .w_full()
                        .py_2()
                        .rounded_md()
                        .bg(rgb(ACCENT))
                        .flex()
                        .justify_center()
                        .cursor_pointer()
                        .text_color(rgb(0x0b1220))
                        .on_click(cx.listener(|root, _event, _window, cx| {
                            root.do_login(cx);
                        }))
                        .child(div().font_weight(gpui::FontWeight::SEMIBOLD).child("登录")),
                )
                .child(div().text_xs().text_color(rgb(MUTED)).child(self.status.clone())),
        )
    }

    fn render_sidebar(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows: Vec<gpui::AnyElement> = Vec::new();
        for problem in self.problems.clone() {
            let id = problem.id;
            let dot = match problem.user_status.as_str() {
                "solved" => OK,
                "attempted" => WARN,
                _ => 0x475569,
            };
            let rate = match problem.acceptance() {
                Some(rate) => format!("{:.0}%", rate * 100.0),
                None => "—".to_string(),
            };
            rows.push(
                div()
                    .id(ElementId::Name(format!("problem-{id}").into()))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(CARD)))
                    .on_click(cx.listener(move |root, _event, _window, cx| {
                        root.open_problem(id, cx);
                    }))
                    .child(div().w(px(6.)).h(px(6.)).rounded_full().bg(rgb(dot)))
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .child(format!("#{} {}", problem.id, problem.title)),
                    )
                    .child(div().text_xs().text_color(rgb(MUTED)).child(rate))
                    .into_any_element(),
            );
        }
        div()
            .w(px(300.))
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(rgb(BORDER))
            .bg(rgb(SURFACE))
            .child(
                div()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child("题库"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child(format!("{} 题", self.total)),
                    ),
            )
            .child(div().id("problem-scroll").flex_1().min_h_0().overflow_y_scroll().children(rows))
    }

    fn render_editor_lines(&self) -> Vec<gpui::AnyElement> {
        let mut lines: Vec<gpui::AnyElement> = Vec::new();
        let caret = self.editor.caret;
        let mut offset = 0usize;
        for line in self.editor.text.split('\n') {
            let start = offset;
            let end = offset + line.len();
            let row = if caret >= start && caret <= end {
                let mut rel = caret - start;
                while rel > 0 && !line.is_char_boundary(rel) {
                    rel -= 1;
                }
                let (before, after) = line.split_at(rel);
                div()
                    .flex()
                    .items_center()
                    .child(div().child(before.to_string()))
                    .child(div().w(px(2.)).h(px(16.)).bg(rgb(ACCENT)))
                    .child(div().child(after.to_string()))
            } else if line.is_empty() {
                div().child(" ")
            } else {
                div().child(line.to_string())
            };
            lines.push(row.into_any_element());
            offset = end + 1;
        }
        lines
    }

    fn render_problem(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(problem) = self.selected.clone() else {
            return div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgb(MUTED))
                .child("从左侧选择题库")
                .into_any_element();
        };

        let mut statement: Vec<gpui::AnyElement> = Vec::new();
        for line in problem.statement_md.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                statement.push(div().h(px(6.)).into_any_element());
            } else if trimmed.starts_with('#') {
                statement.push(
                    div()
                        .mt_2()
                        .text_lg()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(trimmed.trim_start_matches('#').trim().to_string())
                        .into_any_element(),
                );
            } else if trimmed.starts_with("|") {
                statement.push(
                    div()
                        .font_family("Menlo")
                        .text_xs()
                        .text_color(rgb(MUTED))
                        .child(trimmed.to_string())
                        .into_any_element(),
                );
            } else {
                statement.push(
                    div()
                        .text_sm()
                        .child(trimmed.replace("**", "").replace("$", ""))
                        .into_any_element(),
                );
            }
        }

        let meta = format!(
            "时间限制 {} ms · 内存 {} MB · 测试点 {} · 通过 {}/{}",
            problem.time_limit_ms,
            problem.memory_limit_kb / 1024,
            problem.test_case_count,
            problem.accepted_count,
            problem.submission_count
        );

        let langs: Vec<gpui::AnyElement> = self
            .languages
            .iter()
            .enumerate()
            .map(|(index, lang)| {
                let active = index == self.lang_idx;
                div()
                    .id(ElementId::Name(format!("lang-{index}").into()))
                    .px_2()
                    .py_1()
                    .rounded_sm()
                    .cursor_pointer()
                    .bg(if active { rgb(ACCENT) } else { rgb(CARD) })
                    .text_color(if active { rgb(0x0b1220) } else { rgb(TEXT) })
                    .text_xs()
                    .on_click(cx.listener(move |root, _event, _window, cx| {
                        root.lang_idx = index;
                        cx.notify();
                    }))
                    .child(lang.name.clone())
                    .into_any_element()
            })
            .collect();

        let lines = self.render_editor_lines();
        let verdict = self.render_verdict();

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(format!("#{} {}", problem.id, problem.title)),
                    )
                    .child(div().text_xs().text_color(rgb(MUTED)).child(meta)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("statement")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p_4()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .children(statement)
                            .child(
                                div()
                                    .mt_3()
                                    .text_xs()
                                    .text_color(rgb(MUTED))
                                    .child("样例输入"),
                            )
                            .child(
                                div()
                                    .p_2()
                                    .rounded_md()
                                    .bg(rgb(BG))
                                    .font_family("Menlo")
                                    .text_sm()
                                    .child(problem.sample_input.clone()),
                            )
                            .child(
                                div()
                                    .mt_2()
                                    .text_xs()
                                    .text_color(rgb(MUTED))
                                    .child("样例输出"),
                            )
                            .child(
                                div()
                                    .p_2()
                                    .rounded_md()
                                    .bg(rgb(BG))
                                    .font_family("Menlo")
                                    .text_sm()
                                    .child(problem.sample_output.clone()),
                            ),
                    )
                    .child(
                        div()
                            .h(px(220.))
                            .border_t_1()
                            .border_color(rgb(BORDER))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .px_3()
                                    .py_2()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().text_xs().text_color(rgb(MUTED)).child("语言"))
                                    .children(langs)
                                    .child(div().flex_1())
                                    .child(
                                        div()
                                            .id("submit")
                                            .px_3()
                                            .py_1()
                                            .rounded_sm()
                                            .bg(rgb(if self.busy { 0x475569 } else { OK }))
                                            .text_color(rgb(0x0b1220))
                                            .text_sm()
                                            .cursor_pointer()
                                            .on_click(cx.listener(|root, _event, _window, cx| {
                                                root.submit(cx);
                                            }))
                                            .child("提交"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("editor")
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scroll()
                                    .p_3()
                                    .font_family("Menlo")
                                    .text_sm()
                                    .flex()
                                    .flex_col()
                                    .track_focus(&self.editor.focus)
                                    .on_key_down(cx.listener(|root, event: &KeyDownEvent, _window, cx| {
                                        if root.editor.handle_key(event) {
                                            cx.notify();
                                        }
                                    }))
                                    .on_click(cx.listener(|root, _event, window, cx| {
                                        let handle = root.editor.focus.clone();
                                        window.focus(&handle);
                                        cx.notify();
                                    }))
                                    .children(lines),
                            ),
                    ),
            )
            .child(verdict)
            .into_any_element()
    }

    fn render_verdict(&mut self) -> gpui::AnyElement {
        let Some(event) = self.verdict.clone() else {
            return div().h(px(0.)).into_any_element();
        };
        let color = verdict_color(event.result.as_deref(), &event.status);
        let label = verdict_label(event.result.as_deref(), &event.status);
        let progress = match (event.completed_cases, event.total_cases) {
            (Some(done), Some(total)) if total > 0 => format!("{done}/{total}"),
            _ => String::new(),
        };
        let timing = match (event.time_ms, event.memory_kb) {
            (Some(t), Some(m)) => format!("{t}ms / {m}KB"),
            _ => String::new(),
        };
        let mut cases: Vec<gpui::AnyElement> = Vec::new();
        for case in event.judge_detail.iter() {
            cases.push(
                div()
                    .flex()
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .text_color(rgb(verdict_color(Some(&case.result), "finished")))
                            .child(format!(
                                "{} {}",
                                case.case,
                                verdict_label(Some(&case.result), "finished")
                            )),
                    )
                    .child(
                        div()
                            .text_color(rgb(MUTED))
                            .child(format!("{}ms / {}KB", case.time_ms, case.memory_kb)),
                    )
                    .into_any_element(),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap_1()
            .px_4()
            .py_2()
            .border_t_1()
            .border_color(rgb(BORDER))
            .bg(rgb(SURFACE))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(color))
                            .child(label),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(MUTED))
                            .child(format!("#{} {}", event.id, progress)),
                    )
                    .child(div().text_xs().text_color(rgb(MUTED)).child(timing)),
            )
            .children(cases)
            .into_any_element()
    }
}

impl Render for Root {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let who = match &self.user {
            Some(user) if !user.nickname.is_empty() => user.nickname.clone(),
            Some(user) => user.username.clone(),
            None => "未登录".to_string(),
        };
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .px_4()
            .py_3()
            .bg(rgb(SURFACE))
            .border_b_1()
            .border_color(rgb(BORDER))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child("HGOJ"),
                    )
                    .child(div().text_xs().text_color(rgb(MUTED)).child("GPUI 原生原型")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(div().text_sm().text_color(rgb(MUTED)).child(who))
                    .child(
                        div()
                            .id("logout")
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .border_1()
                            .border_color(rgb(BORDER))
                            .text_xs()
                            .cursor_pointer()
                            .on_click(cx.listener(|root, _event, _window, cx| {
                                root.logout(cx);
                            }))
                            .child("退出"),
                    ),
            );

        let body = if self.user.is_some() {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .child(self.render_sidebar(cx))
                .child(self.render_problem(cx))
                .into_any_element()
        } else {
            self.render_login(cx).into_any_element()
        };

        let status_bar = div()
            .px_4()
            .py_1()
            .bg(rgb(SURFACE))
            .border_t_1()
            .border_color(rgb(BORDER))
            .text_xs()
            .text_color(rgb(MUTED))
            .child(self.status.clone());

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .child(header)
            .child(body)
            .child(status_bar)
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1240.), px(860.)), cx);
        let handle = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |_window, cx| cx.new(Root::new),
            )
            .expect("open window");

        let entity = handle.entity(cx).expect("entity");
        let _ = entity.update(cx, |root, cx| {
            root.bootstrap(cx);
        });
        let focus = entity.update(cx, |root, _cx| root.login_id.focus.clone());
        handle
            .update(cx, |_root, window, _cx| {
                window.focus(&focus);
            })
            .ok();
        cx.activate(true);
    });
}
