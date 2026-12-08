# v3.16.0 调试链路实测记录（DAP Probe）

> 目的：把「工作台能断点调试」从设计假设变成实测结论。
> 代码：`desktop/hgoj-debug/`（DAP 传输与客户端）+ `examples/cpp_probe.rs`（端到端探针）。
> 结论：**lldb-dap 与 gdb 两条链路都已跑通**；Windows 采用`gdb --interpreter=dap`的方案具备可移植性基础（同协议、同客户端）。

---

## 1. 测试环境

| 项 | 值 |
| --- | --- |
| 主机 | macOS 27.2.1 / Apple Silicon |
| 编译器 | Apple clang 21.0.0 |
| 适配器 A | `lldb-dap` LLVM 21.0.0（Command Line Tools 自带） |
| 适配器 B | GNU gdb 16.3（Debian trixie 容器，模拟 Windows 的 gdb 路线） |
| 被测程序 | 单文件 C++20：`sum_to(int)` 循环累加 + 结构体，`-g -O0` 编译 |

---

## 2. 复现命令

### 2.1 lldb-dap（macOS / Linux）

```bash
cd desktop
cargo run -p hgoj-debug --example cpp_probe
```

### 2.2 gdb（Windows 路线的等价验证）

```bash
# 一次性准备：带 gdb 的 Linux 容器
docker run -d --name hgoj-gdb-probe debian:trixie-slim sleep infinity
docker exec -i hgoj-gdb-probe apt-get update -qq
docker exec -i hgoj-gdb-probe apt-get install -y -qq gdb g++
docker cp main.cpp hgoj-gdb-probe:/tmp/hgoj_probe/main.cpp
docker exec -i hgoj-gdb-probe g++ -g -O0 -std=c++20 -o /tmp/hgoj_probe/a.out /tmp/hgoj_probe/main.cpp

# 用同一个客户端驱动 gdb 的 DAP
HGOJ_ADAPTER=docker \
HGOJ_ADAPTER_ARGS="exec -i hgoj-gdb-probe gdb --interpreter=dap" \
HGOJ_PROGRAM=/tmp/hgoj_probe/a.out \
HGOJ_SOURCE=/tmp/hgoj_probe/main.cpp \
HGOJ_WORKDIR=/tmp/hgoj_probe \
HGOJ_LINES="18,11" \
cargo run -p hgoj-debug --example cpp_probe
```

---

## 3. 实测输出

### 3.1 lldb-dap

```text
== adapter : /Library/Developer/CommandLineTools/usr/bin/lldb-dap
== program : /tmp/hgoj-dap-probe/main
== breakpoints: main=18 loop=11
== stop#1: reason=breakpoint frame=main:18
==   var a = Node @ 0x16fdfddb0 (Node)
==   var r = 1 (int)
== stop#2: reason=breakpoint frame=sum_to(int):11
==   var n = 4 (int)
==   var total = 0 (int)
==   var i = 1 (int)
==   evaluate(total + 100) = 100
== step: line=12 total 0 -> 1
== exited
== DAP 链路验证通过
```

### 3.2 gdb 16.3

```text
== adapter : docker exec -i hgoj-gdb-probe gdb --interpreter=dap
== program : /tmp/hgoj_probe/a.out
== breakpoints: main=18 loop=11
== stop#1: reason=breakpoint frame=main:18
==   var a =  (Node)
==   var r = 2 (int)
== stop#2: reason=breakpoint frame=sum_to:11
==   var n = 4 (int)
==   var i = 1 (int)
==   var total = 0 (int)
==   evaluate(total + 100) = 100
== step: line=10 total 0 -> 1
== exited
== DAP 链路验证通过
```

---

## 4. 实测发现的协议差异（已写进实现）

| 现象 | 影响 | 处理 |
| --- | --- | --- |
| **lldb-dap 在 `initialize` 响应后不发 `initialized` 事件，直到 `launch` 之后才发** | 严格等待该事件会死锁 | 客户端只做 2 s 宽容等待，不视为失败 |
| **gdb 对 `launch` 的响应在首次停止之后才返回**（DAP 允许） | 同步等待 launch 响应会超时 | `launch`/`configurationDone` 改为非阻塞发送，随后等 `stopped` |
| 包装进程（docker CLI）启动略慢 | 首帧可能丢失 | 启动后 150 ms 再写首帧（真实 Windows 上是直接 spawn，无此问题） |
| lldb-dap 把寄存器作为 scope 返回 | 变量面板被寄存器刷屏 | 过滤名称含 `register` 的 scope |
| 结构体变量在两个适配器中的呈现不同 | UI 需支持"引用类型展开" | 变量树按 `variablesReference > 0` 递归展开 |
| 单步落点不同（lldb 12 行 / gdb 10 行） | 无（属于实现差异） | 文档说明，不做适配 |

---

## 5. 对 Windows 的结论

1. GDB 13+ 内置 `--interpreter=dap`，本次用 **gdb 16.3** 验证了完整链路（断点/变量/求值/单步/继续/退出），与 Windows 将使用的 gdb 属同一实现。
2. 客户端代码**零平台分支**：适配器只是「命令 + 参数」，Windows 侧参数为 `gdb.exe --interpreter=dap`（随 MinGW-w64 分发）。
3. 仍需在真实 Windows 上复验的点：路径分隔符与盘符（`C:\…`）、`\r\n`、MinGW 的 `.gdbinit` 行为、Windows 下 gdb 对 `cwd` 的处理。
4. 因此原「Windows 用 lldb-dap」的高风险项解除，改为"M0 真机复验 gdb"，预计 0.5 人日。

---

## 6. 对实现的要求（已落地到 hgoj-debug）

- 分帧：`Content-Length: N\r\n\r\n{json}`，读写分离线程；
- 请求/响应按 `request_seq` 配对，事件单独排队；
- 反向请求（`runInTerminal`）默认回失败，避免卡死；
- 适配器进程随 `Drop` 强制结束，避免孤儿；
- 断点 `verified=false` 是常态（pending），UI 需监听 `breakpoint` 事件更新。
