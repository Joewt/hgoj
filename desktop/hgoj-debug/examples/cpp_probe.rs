//! 端到端验证：用 DAP 客户端驱动调试适配器，命中 C++ 断点、读变量、单步、继续。
//!
//! 默认使用 macOS 自带 lldb-dap；验证 gdb（Windows/容器同协议）时用环境变量覆盖：
//!   HGOJ_ADAPTER=docker HGOJ_ADAPTER_ARGS="exec -i hgoj-gdb-probe gdb --interpreter=dap" \
//!   HGOJ_PROGRAM=/tmp/hgoj_probe/a.out HGOJ_SOURCE=/tmp/hgoj_probe/main.cpp \
//!   HGOJ_WORKDIR=/tmp/hgoj_probe cargo run -p hgoj-debug --example cpp_probe

use std::path::{Path, PathBuf};
use std::time::Duration;

use hgoj_debug::{DapClient, read_scope_variables, stop_info, wait_stop};

const SOURCE: &str = r#"#include <cstdio>

struct Node {
    int v;
    Node* next;
};

int sum_to(int n) {
    int total = 0;
    for (int i = 1; i <= n; ++i) {
        total += i; // BREAK_LOOP
    }
    return total;
}

int main() {
    Node a{7, nullptr};
    int r = sum_to(4); // BREAK_MAIN
    printf("%d %d\n", r, a.v);
    return 0;
}
"#;

fn find_line(source: &str, marker: &str) -> i64 {
    source
        .lines()
        .position(|l| l.contains(marker))
        .map(|i| i as i64 + 1)
        .expect("marker not found")
}

fn prepare() -> (PathBuf, PathBuf, PathBuf) {
    if let Ok(program) = std::env::var("HGOJ_PROGRAM") {
        let source = std::env::var("HGOJ_SOURCE").expect("HGOJ_SOURCE required");
        let workdir = std::env::var("HGOJ_WORKDIR").unwrap_or_else(|_| "/tmp".to_string());
        return (
            PathBuf::from(source),
            PathBuf::from(program),
            PathBuf::from(workdir),
        );
    }
    let dir = Path::new("/tmp/hgoj-dap-probe");
    std::fs::create_dir_all(dir).expect("create dir");
    let source_path = dir.join("main.cpp");
    std::fs::write(&source_path, SOURCE).expect("write source");
    let program = dir.join("main");
    let status = std::process::Command::new("clang++")
        .args(["-g", "-O0", "-std=c++20", "-o"])
        .arg(&program)
        .arg(&source_path)
        .status()
        .expect("run clang++");
    assert!(status.success(), "clang++ 编译失败");
    (source_path, program, dir.to_path_buf())
}

fn dump_vars(client: &mut DapClient, frame_id: i64) -> Vec<(String, String, String)> {
    let vars = read_scope_variables(client, frame_id).expect("read variables");
    for (name, value, ty) in &vars {
        println!("==   var {name} = {value} ({ty})");
    }
    vars
}

fn top_frame(client: &mut DapClient, thread_id: i64) -> (i64, String, i64) {
    let stack = client.stack_trace(thread_id).expect("stackTrace");
    let frames = stack
        .pointer("/body/stackFrames")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let frame = frames.first().expect("no frame");
    (
        frame.get("id").and_then(|v| v.as_i64()).unwrap_or(0),
        frame
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("?")
            .to_string(),
        frame.get("line").and_then(|v| v.as_i64()).unwrap_or(0),
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let adapter = std::env::var("HGOJ_ADAPTER")
        .unwrap_or_else(|_| "/Library/Developer/CommandLineTools/usr/bin/lldb-dap".to_string());
    let args: Vec<String> = std::env::var("HGOJ_ADAPTER_ARGS")
        .unwrap_or_default()
        .split_whitespace()
        .map(|s| s.to_string())
        .collect();
    let (source_path, program, workdir) = prepare();
    // 源码可能只存在于容器/远端：允许用 HGOJ_LINES="<main行>,<循环行>" 直接指定。
    let (main_line, loop_line) = match std::env::var("HGOJ_LINES") {
        Ok(spec) => {
            let mut it = spec.split(',');
            let main = it.next().unwrap_or("1").trim().parse::<i64>().unwrap_or(1);
            let lp = it.next().unwrap_or("1").trim().parse::<i64>().unwrap_or(1);
            (main, lp)
        }
        Err(_) => {
            let text = std::fs::read_to_string(&source_path)?;
            (
                find_line(&text, "BREAK_MAIN"),
                find_line(&text, "BREAK_LOOP"),
            )
        }
    };

    println!("== adapter : {adapter} {}", args.join(" "));
    println!("== program : {}", program.display());
    println!("== breakpoints: main={main_line} loop={loop_line}");

    let mut client = DapClient::start(&adapter, &args)?;
    client.initialize("HGOJ 桌面工作台探针")?;
    client.set_breakpoints(source_path.to_str().unwrap(), &[main_line, loop_line])?;
    client.launch_nowait(program.to_str().unwrap(), &[], workdir.to_str().unwrap())?;
    client.configuration_done_nowait()?;

    // 第 1 次停止：main 里的调用行
    let (name, event) = wait_stop(&mut client, Duration::from_secs(20))?;
    if name != "stopped" {
        return Err(format!("没有命中停止事件: {name}").into());
    }
    let (thread, reason) = stop_info(&event);
    let (frame_id, fname, fline) = top_frame(&mut client, thread);
    println!("== stop#1: reason={reason} frame={fname}:{fline}");
    dump_vars(&mut client, frame_id);

    // 继续 → 第 2 次停止：sum_to 循环内
    client.continue_(thread)?;
    let (name2, event2) = wait_stop(&mut client, Duration::from_secs(20))?;
    if name2 != "stopped" {
        return Err(format!("第二次未停止: {name2}").into());
    }
    let (thread2, reason2) = stop_info(&event2);
    let (frame2, fname2, fline2) = top_frame(&mut client, thread2);
    println!("== stop#2: reason={reason2} frame={fname2}:{fline2}");
    let vars = dump_vars(&mut client, frame2);
    let total_before = vars
        .iter()
        .find(|(n, _, _)| n == "total")
        .map(|(_, v, _)| v.clone())
        .unwrap_or_default();

    let eval = client.evaluate("total + 100", frame2)?;
    println!(
        "==   evaluate(total + 100) = {}",
        eval.pointer("/body/result")
            .and_then(|v| v.as_str())
            .unwrap_or("?")
    );

    // 单步一次，观察 total 变化
    client.next(thread2)?;
    let (_, step_event) = wait_stop(&mut client, Duration::from_secs(20))?;
    let (thread3, _) = stop_info(&step_event);
    let (frame3, _, fline3) = top_frame(&mut client, thread3);
    let vars3 = dump_vars(&mut client, frame3);
    let total_after = vars3
        .iter()
        .find(|(n, _, _)| n == "total")
        .map(|(_, v, _)| v.clone())
        .unwrap_or_default();
    println!("== step: line={fline3} total {total_before} -> {total_after}");

    // 继续到进程退出
    client.continue_(thread3)?;
    let mut guard = 0;
    loop {
        guard += 1;
        if guard > 20 {
            return Err("等待退出超时".into());
        }
        match wait_stop(&mut client, Duration::from_secs(10)) {
            Ok((n, _)) if n == "exited" => {
                println!("== exited");
                break;
            }
            Ok(_) => {
                let _ = client.continue_(thread3);
            }
            Err(_) => break,
        }
    }

    client.disconnect()?;
    println!("== DAP 链路验证通过");
    Ok(())
}
