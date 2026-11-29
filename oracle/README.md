# HGOJ C Judge Oracle

本目录保留原版 HUSTOJ C++ 判题核心（`oracle/core/`），**仅用于测试环境与 Rust 判题核心（`hgoj-judge` + `hgoj-sandbox`）进行一致性差分对比**，不参与生产构建。

## 一键运行差分对比

```bash
./oracle/run-diff.sh
```

脚本会自动启动临时 `mysql:8.4`（供旧版 C `judge_client`）和 `postgres:18-alpine`（供新版 Rust `hgoj-judge`），在同一个 Linux 容器环境中分别编译并执行 [`oracle/corpus.json`](corpus.json) 中的全部语料，输出逐项对照表。

## 实测差分记录（2026-11-29，Linux aarch64 容器）

| Case | Expected | C Oracle (`judge_client`) | Rust Judge (`hgoj-judge`) | Time (C / Rust) | Mem (C / Rust) | 说明 |
| --- | --- | --- | --- | --- | --- | --- |
| `cpp_ac` | `accepted` | `accepted` | `accepted` | 0ms / 2ms | 1912KB / 5596KB | 一致 |
| `cpp_wa` | `wrong_answer` | `wrong_answer` | `wrong_answer` | 0ms / 1ms | 1920KB / 5596KB | 一致 |
| `cpp_pe` | `presentation_error` | `presentation_error` | `presentation_error` | 0ms / 2ms | 1920KB / 5596KB | 一致 |
| `cpp_ce` | `compile_error` | `compile_error` | `compile_error` | 0ms / 0ms | 0KB / 0KB | 一致 |
| `cpp_tle` | `time_limit_exceeded` | `time_limit_exceeded` | `time_limit_exceeded` | 2815ms / 2096ms | 848KB / 2212KB | 一致 |
| `cpp_mle` | `memory_limit_exceeded` | `runtime_error`* | `memory_limit_exceeded` | 0ms / 2ms | 2056KB / 87520KB | Rust 精确捕获 87MB `VmPeak` 判 MLE；C 版在 `OJ_USE_PTRACE=0` 下触发 `RLIMIT_AS` -> `bad_alloc` 判 RE |
| `cpp_ole` | `output_limit_exceeded` | `output_limit_exceeded` | `output_limit_exceeded` | 0ms / 1ms | 848KB / 2280KB | 一致 |
| `cpp_re_segfault` | `runtime_error` | `runtime_error` | `runtime_error` | 0ms / 1ms | 848KB / 2944KB | 一致 |
| `spj_ac` | `accepted` | `accepted` | `accepted` | 0ms / 1ms | 1920KB / 5596KB | 一致 |
| `spj_wa` | `wrong_answer` | `wrong_answer` | `wrong_answer` | 0ms / 2ms | 1920KB / 5596KB | 一致 |
| `py_ac` | `accepted` | `wrong_answer`* | `accepted` | 0ms / 7ms | 0KB / 13956KB | 旧 C 版硬编码 `python`（无 Python 3 且依赖 chroot 挂载）；Rust 版借助 Landlock 直接正常判 AC |
| `py_wa` | `wrong_answer` | `wrong_answer` | `wrong_answer` | 0ms / 6ms | 0KB / 13956KB | 一致 |

**结论**：Rust `hgoj-judge` 在全部 12 组语料上 **12/12（100%）命中期望判决**；在旧版 C `judge_client` 可正常运行的 10 组 C++/SPJ 语料中（排除 C 版自身无 ptrace 采样 MLE 及 Python 2 路径历史缺陷），两者结果码完全一致。
