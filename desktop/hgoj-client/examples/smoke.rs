//! 端到端冒烟：登录 → 题库 → 详情 → 提交 → SSE 订阅判题结果。
//!
//! 用法：HGOJ_BASE=http://127.0.0.1:18080 cargo run -p hgoj-client --example smoke

use hgoj_client::{HgojClient, verdict_label};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base = std::env::var("HGOJ_BASE").unwrap_or_else(|_| "http://127.0.0.1:18080".into());
    let client = HgojClient::new(base);

    let me = client.bootstrap().await?;
    println!(
        "site={:?} current_user={:?}",
        me.site.as_ref().map(|s| s.name.clone()),
        me.user.as_ref().map(|u| u.username.clone())
    );

    if client.user().await.is_none() {
        client.login("desktop_demo", "Desktop#2026").await?;
        println!("login ok -> {:?}", client.user().await.map(|u| u.username));
    }

    let languages = client.languages().await?;
    println!(
        "languages: {:?}",
        languages
            .iter()
            .map(|l| (l.id, l.code.clone()))
            .collect::<Vec<_>>()
    );

    let page = client.problems(1, 5, None).await?;
    println!(
        "problems total={} first={:?}",
        page.total,
        page.items.first().map(|p| (p.id, p.title.clone()))
    );

    let problem = client.problem(1).await?;
    println!(
        "problem#{} {} tl={}ms ml={}KB cases={}",
        problem.id,
        problem.title,
        problem.time_limit_ms,
        problem.memory_limit_kb,
        problem.test_case_count
    );

    let cpp = languages
        .iter()
        .find(|l| l.code == "cpp")
        .expect("cpp language");
    let source = hgoj_client::starter_code("cpp");
    let created = client.submit(1, cpp.id, &source).await?;
    println!("submitted id={} status={}", created.id, created.status);

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    client.watch_submission(created.id, tx).await;
    let mut last = None;
    while let Some(event) = rx.recv().await {
        println!(
            "event id={} status={} stage={:?} result={:?} {}/{:?} {}ms",
            event.id,
            event.status,
            event.stage,
            event.result,
            event.completed_cases.unwrap_or(0),
            event.total_cases,
            event.time_ms.unwrap_or(0)
        );
        let done = event.finished();
        last = Some(event);
        if done {
            break;
        }
    }
    if let Some(ev) = last {
        println!(
            "verdict = {} ({:?})",
            verdict_label(ev.result.as_deref(), &ev.status),
            ev.result
        );
    }
    Ok(())
}
