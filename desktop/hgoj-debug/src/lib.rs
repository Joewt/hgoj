//! HGOJ 桌面工作台的调试适配器桥（DAP）。
//!
//! 目标：以最小依赖实现「启动适配器 → 分帧通信 → 收发请求/事件」，
//! 供工作台后端复用。协议与实现分离：适配器只是命令 + 参数，
//! 因此同一套代码可以驱动 lldb-dap（macOS/Linux）与 gdb --interpreter=dap（Windows）。
//!
//! DAP 的分帧与 LSP 完全一致：Content-Length: <n>\r\n\r\n<json>。

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("启动适配器失败: {0}")]
    Spawn(String),
    #[error("协议错误: {0}")]
    Protocol(String),
    #[error("等待响应超时: {0}")]
    Timeout(String),
    #[error("适配器返回错误: {0}")]
    Adapter(String),
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// 一条 DAP 消息（响应或事件）。
#[derive(Debug, Clone)]
pub struct Message {
    pub seq: i64,
    pub kind: String,
    pub value: Value,
}

pub struct Adapter {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Message>,
    name: String,
}

impl Adapter {
    pub fn spawn(command: &str, args: &[String]) -> Result<Self> {
        let mut child = Command::new(command)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|e| Error::Spawn(format!("{command}: {e}")))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| Error::Spawn("stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error::Spawn("stdout".into()))?;
        let (tx, rx) = channel();
        std::thread::spawn(move || read_loop(stdout, tx));
        // 包装进程（如 docker CLI）启动需要一点时间，过早写入会丢首帧。
        std::thread::sleep(std::time::Duration::from_millis(150));

        Ok(Self {
            child,
            stdin,
            rx,
            name: command.to_string(),
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    fn send(&mut self, payload: &str) -> Result<()> {
        if std::env::var("HGOJ_DAP_TRACE").is_ok() {
            eprintln!(
                "[dap] -> {} bytes: {}",
                payload.len(),
                &payload[..payload.len().min(160)]
            );
        }
        let frame = format!("Content-Length: {}\r\n\r\n{}", payload.len(), payload);
        self.stdin.write_all(frame.as_bytes())?;
        self.stdin.flush()?;
        Ok(())
    }

    fn recv(&mut self, timeout: Duration) -> Result<Message> {
        match self.rx.recv_timeout(timeout) {
            Ok(msg) => Ok(msg),
            Err(RecvTimeoutError::Timeout) => Err(Error::Timeout(format!("{} 无响应", self.name))),
            Err(RecvTimeoutError::Disconnected) => Err(Error::Protocol("适配器已退出".to_string())),
        }
    }
}

fn read_loop(stdout: ChildStdout, tx: std::sync::mpsc::Sender<Message>) {
    let mut reader = BufReader::new(stdout);
    loop {
        let mut content_length: Option<usize> = None;
        loop {
            let mut line = String::new();
            match reader.read_line(&mut line) {
                Ok(0) => return,
                Ok(_) => {
                    let trimmed = line.trim_end();
                    if trimmed.is_empty() {
                        break;
                    }
                    if let Some(rest) = trimmed.strip_prefix("Content-Length:") {
                        content_length = rest.trim().parse::<usize>().ok();
                    }
                }
                Err(_) => return,
            }
        }
        let Some(len) = content_length else { continue };
        let mut buf = vec![0u8; len];
        if reader.read_exact(&mut buf).is_err() {
            return;
        }
        if std::env::var("HGOJ_DAP_TRACE").is_ok() {
            eprintln!(
                "[dap] <- {} bytes: {}",
                len,
                String::from_utf8_lossy(&buf[..len.min(160)])
            );
        }
        let Ok(value) = serde_json::from_slice::<Value>(&buf) else {
            continue;
        };
        let kind = value
            .get("type")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();
        let msg = Message {
            seq: value.get("seq").and_then(|v| v.as_i64()).unwrap_or(0),
            kind,
            value,
        };
        if tx.send(msg).is_err() {
            return;
        }
    }
}

/// 有状态的 DAP 客户端：负责序号、响应配对与事件排队。
pub struct DapClient {
    adapter: Adapter,
    next_seq: i64,
    pending: HashMap<i64, Value>,
    events: VecDeque<Message>,
    pub supports_configuration_done: bool,
}

impl DapClient {
    pub fn start(command: &str, args: &[String]) -> Result<Self> {
        let adapter = Adapter::spawn(command, args)?;
        Ok(Self {
            adapter,
            next_seq: 1,
            pending: HashMap::new(),
            events: VecDeque::new(),
            supports_configuration_done: true,
        })
    }

    pub fn adapter_name(&self) -> &str {
        self.adapter.name()
    }

    pub fn request(&mut self, command: &str, arguments: Value) -> Result<i64> {
        let seq = self.next_seq;
        self.next_seq += 1;
        let payload =
            json!({ "seq": seq, "type": "request", "command": command, "arguments": arguments });
        self.adapter.send(&payload.to_string())?;
        Ok(seq)
    }

    fn pump(&mut self, deadline: Instant) -> Result<()> {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(Error::Timeout("等待消息超时".into()));
        }
        let msg = self.adapter.recv(remaining.min(Duration::from_secs(30)))?;
        match msg.kind.as_str() {
            "response" => {
                let req_seq = msg
                    .value
                    .get("request_seq")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(-1);
                if msg.value.get("success").and_then(|v| v.as_bool()) == Some(false) {
                    let err = msg
                        .value
                        .get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or("unknown");
                    return Err(Error::Adapter(err.to_string()));
                }
                self.pending.insert(req_seq, msg.value);
            }
            "event" => self.events.push_back(msg),
            "reverse_request" => {
                // lldb-dap 偶尔会反向请求 runInTerminal；原型直接回失败，避免卡死。
                let req_seq = msg.value.get("seq").and_then(|v| v.as_i64()).unwrap_or(0);
                let payload = json!({
                    "seq": self.next_seq, "type": "response", "request_seq": req_seq,
                    "success": false, "command": msg.value.get("command").cloned().unwrap_or(Value::Null)
                });
                self.next_seq += 1;
                self.adapter.send(&payload.to_string())?;
            }
            _ => {}
        }
        Ok(())
    }

    /// 发送请求并等待其响应，期间收到的事件进入队列。
    pub fn request_sync(&mut self, command: &str, arguments: Value) -> Result<Value> {
        let seq = self.request(command, arguments)?;
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Some(resp) = self.pending.remove(&seq) {
                return Ok(resp);
            }
            self.pump(deadline)?;
        }
    }

    /// 等待指定事件（期间会继续处理响应）。
    pub fn wait_event(&mut self, name: &str, timeout: Duration) -> Result<Value> {
        if let Some(pos) = self
            .events
            .iter()
            .position(|m| m.value.get("event").and_then(|v| v.as_str()) == Some(name))
        {
            let msg = self.events.remove(pos).unwrap();
            return Ok(msg.value);
        }
        let deadline = Instant::now() + timeout;
        loop {
            self.pump(deadline)?;
            if let Some(pos) = self
                .events
                .iter()
                .position(|m| m.value.get("event").and_then(|v| v.as_str()) == Some(name))
            {
                let msg = self.events.remove(pos).unwrap();
                return Ok(msg.value);
            }
        }
    }

    pub fn initialize(&mut self, client_name: &str) -> Result<Value> {
        let resp = self.request_sync(
            "initialize",
            json!({
                "clientID": "hgoj-desktop",
                "clientName": client_name,
                "adapterID": "hgoj",
                "linesStartAt1": true,
                "columnsStartAt1": true,
                "pathFormat": "path",
                "supportsVariableType": true,
                "supportsRunInTerminalRequest": false
            }),
        )?;
        // 注意：LLVM 21 的 lldb-dap 在 initialize 响应后并不下发 initialized 事件
        // （部分适配器在 launch 之后才发），因此这里只做短暂等待，不视为失败。
        let _ = self.wait_event("initialized", Duration::from_secs(2));
        Ok(resp)
    }

    pub fn set_breakpoints(&mut self, source: &str, lines: &[i64]) -> Result<Value> {
        let breakpoints: Vec<Value> = lines.iter().map(|l| json!({ "line": l })).collect();
        self.request_sync(
            "setBreakpoints",
            json!({ "source": { "path": source }, "breakpoints": breakpoints }),
        )
    }

    /// lldb-dap 会立刻应答 launch；gdb 要等程序停下才应答（DAP 允许）。
    /// 因此提供非阻塞版本：先发 launch 与 configurationDone，再等待 stopped 事件。
    pub fn launch_nowait(&mut self, program: &str, args: &[String], cwd: &str) -> Result<i64> {
        self.request(
            "launch",
            json!({
                "program": program,
                "args": args,
                "cwd": cwd,
                "stopOnEntry": false,
                "console": "internalConsole"
            }),
        )
    }

    pub fn configuration_done_nowait(&mut self) -> Result<i64> {
        self.request("configurationDone", json!({}))
    }

    pub fn launch(&mut self, program: &str, args: &[String], cwd: &str) -> Result<Value> {
        self.request_sync(
            "launch",
            json!({
                "program": program,
                "args": args,
                "cwd": cwd,
                "stopOnEntry": false,
                "console": "internalConsole"
            }),
        )
    }

    pub fn configuration_done(&mut self) -> Result<Value> {
        self.request_sync("configurationDone", json!({}))
    }

    pub fn stack_trace(&mut self, thread_id: i64) -> Result<Value> {
        self.request_sync(
            "stackTrace",
            json!({ "threadId": thread_id, "startFrame": 0, "levels": 8 }),
        )
    }

    pub fn scopes(&mut self, frame_id: i64) -> Result<Value> {
        self.request_sync("scopes", json!({ "frameId": frame_id }))
    }

    pub fn variables(&mut self, variables_reference: i64) -> Result<Value> {
        self.request_sync(
            "variables",
            json!({ "variablesReference": variables_reference }),
        )
    }

    pub fn evaluate(&mut self, expression: &str, frame_id: i64) -> Result<Value> {
        self.request_sync(
            "evaluate",
            json!({ "expression": expression, "frameId": frame_id, "context": "watch" }),
        )
    }

    pub fn continue_(&mut self, thread_id: i64) -> Result<Value> {
        self.request_sync("continue", json!({ "threadId": thread_id }))
    }

    pub fn next(&mut self, thread_id: i64) -> Result<Value> {
        self.request_sync("next", json!({ "threadId": thread_id }))
    }

    pub fn disconnect(&mut self) -> Result<()> {
        let _ = self.request_sync("disconnect", json!({ "terminateDebuggee": true }));
        let _ = self.adapter.child.kill();
        let _ = self.adapter.child.wait();
        Ok(())
    }
}

impl Drop for DapClient {
    fn drop(&mut self) {
        let _ = self.adapter.child.kill();
        let _ = self.adapter.child.wait();
    }
}

/// 从 stopped 事件中取出停止原因与线程。
pub fn stop_info(event: &Value) -> (i64, String) {
    let thread = event
        .get("body")
        .and_then(|b| b.get("threadId"))
        .and_then(|v| v.as_i64())
        .unwrap_or(1);
    let reason = event
        .get("body")
        .and_then(|b| b.get("reason"))
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
        .to_string();
    (thread, reason)
}

/// 读取 scopes 中所有变量，返回 (名称, 值, 类型)。
pub fn read_scope_variables(
    client: &mut DapClient,
    frame_id: i64,
) -> Result<Vec<(String, String, String)>> {
    let scopes = client.scopes(frame_id)?;
    let mut out = Vec::new();
    let empty = Vec::new();
    let scopes_arr = scopes
        .get("body")
        .and_then(|b| b.get("scopes"))
        .and_then(|v| v.as_array())
        .unwrap_or(&empty);
    for scope in scopes_arr {
        let scope_name = scope.get("name").and_then(|v| v.as_str()).unwrap_or("");
        // lldb-dap 会把寄存器也作为 scope 返回，界面不需要，过滤掉。
        if scope_name.to_ascii_lowercase().contains("register") {
            continue;
        }
        let Some(reference) = scope.get("variablesReference").and_then(|v| v.as_i64()) else {
            continue;
        };
        if reference <= 0 {
            continue;
        }
        let vars = client.variables(reference)?;
        let vars_arr = vars
            .get("body")
            .and_then(|b| b.get("variables"))
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        for var in vars_arr {
            out.push((
                var.get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                var.get("value")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                var.get("type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
            ));
        }
    }
    Ok(out)
}

/// 等待下一次停止（breakpoint / step / exited）。
pub fn wait_stop(client: &mut DapClient, timeout: Duration) -> Result<(String, Value)> {
    let deadline = Instant::now() + timeout;
    let remaining = deadline.saturating_duration_since(Instant::now());
    let event = match client.wait_event("stopped", remaining) {
        Ok(event) => event,
        Err(_) => {
            let left = deadline.saturating_duration_since(Instant::now());
            client.wait_event("exited", left)?
        }
    };
    let name = event
        .get("event")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    Ok((name, event))
}
