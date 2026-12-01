use crate::landlock::PreparedLandlock;
use crate::seccomp::SeccompProgram;
use crate::syscalls::SyscallFilter;
use crate::{RunOutcome, RunRequest, RunStatus, SandboxConfig, SandboxError};
use hgoj_domain::MemoryMeasureMode;
use std::ffi::CString;
use std::fs::File;
use std::os::unix::io::IntoRawFd;
use std::path::Path;
use std::time::{Duration, Instant};

const PTRACE_O_TRACESYSGOOD: libc::c_long = 0x0000_0001;
/// `NT_PRSTATUS` note type used by `PTRACE_GETREGSET` to fetch general registers
/// on architectures without `PTRACE_GETREGS` (aarch64).
#[cfg(target_arch = "aarch64")]
const NT_PRSTATUS: libc::c_int = 1;

pub fn run_sandboxed(config: &SandboxConfig, req: &RunRequest) -> Result<RunOutcome, SandboxError> {
    if req.cmd.is_empty() {
        return Err(SandboxError::Failed("empty run command".into()));
    }

    let c_args: Vec<CString> = req
        .cmd
        .iter()
        .map(|s| CString::new(s.as_str()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| SandboxError::Failed("command contains interior NUL byte".into()))?;

    let c_work_dir = CString::new(
        req.work_dir
            .to_str()
            .ok_or_else(|| SandboxError::Failed("non-utf8 work_dir".into()))?,
    )
    .map_err(|_| SandboxError::Failed("work_dir contains NUL".into()))?;

    let c_envs: Vec<CString> = vec![
        CString::new("PATH=/usr/local/bin:/usr/bin:/bin").unwrap(),
        CString::new("HOME=/tmp").unwrap(),
        CString::new("LANG=C.UTF-8").unwrap(),
        CString::new("OMP_NUM_THREADS=1").unwrap(),
        CString::new("GOMAXPROCS=1").unwrap(),
    ];

    let prepared_seccomp = if config.use_seccomp {
        SeccompProgram::for_language(req.language_id)
    } else {
        None
    };
    let prepared_landlock = if config.use_landlock && !config.use_chroot {
        Some(PreparedLandlock::prepare(&req.work_dir, req.relaxed_as))
    } else {
        None
    };

    // Pre-open stdin/stdout/stderr before fork so child only calls async-signal-safe syscalls.
    let in_fd = File::open(&req.input_path)?.into_raw_fd();
    let out_fd = File::create(&req.output_path)?.into_raw_fd();
    let err_fd = File::create(&req.error_path)?.into_raw_fd();

    // Ensure output files are writable by the judge uid when running as root.
    if unsafe { libc::geteuid() } == 0 {
        unsafe {
            libc::fchown(out_fd, config.judge_uid, config.judge_gid);
            libc::fchown(err_fd, config.judge_uid, config.judge_gid);
        }
    }

    let pid = unsafe { libc::fork() };
    if pid < 0 {
        unsafe {
            libc::close(in_fd);
            libc::close(out_fd);
            libc::close(err_fd);
        }
        return Err(SandboxError::Io(std::io::Error::last_os_error()));
    }

    if pid == 0 {
        // === CHILD PROCESS (async-signal-safe only) ===
        unsafe {
            libc::setsid();

            libc::dup2(in_fd, libc::STDIN_FILENO);
            libc::dup2(out_fd, libc::STDOUT_FILENO);
            libc::dup2(err_fd, libc::STDERR_FILENO);
            libc::close(in_fd);
            libc::close(out_fd);
            libc::close(err_fd);

            if libc::chdir(c_work_dir.as_ptr()) != 0 {
                libc::_exit(120);
            }

            // CPU limit (seconds): soft = ceil(ms/1000) + 1, hard = soft + 1
            let cpu_sec = (req.time_limit_ms.max(100) as u64).div_ceil(1000) + 1;
            let rlim_cpu = libc::rlimit {
                rlim_cur: cpu_sec,
                rlim_max: cpu_sec + 1,
            };
            libc::setrlimit(libc::RLIMIT_CPU, &rlim_cpu);

            // File size limit: slightly above OLE threshold so monitor catches OLE cleanly
            let fsize_bytes = req
                .max_output_bytes
                .saturating_add(64 * 1024)
                .max(1024 * 1024);
            let rlim_fsize = libc::rlimit {
                rlim_cur: fsize_bytes,
                rlim_max: fsize_bytes,
            };
            libc::setrlimit(libc::RLIMIT_FSIZE, &rlim_fsize);

            // Disable core dumps
            let rlim_core = libc::rlimit {
                rlim_cur: 0,
                rlim_max: 0,
            };
            libc::setrlimit(libc::RLIMIT_CORE, &rlim_core);

            // Stack limit: match memory limit (min 64MB)
            let stack_bytes = ((req.memory_limit_kb as u64) * 1024).max(64 * 1024 * 1024);
            let rlim_stack = libc::rlimit {
                rlim_cur: stack_bytes,
                rlim_max: stack_bytes,
            };
            libc::setrlimit(libc::RLIMIT_STACK, &rlim_stack);

            // Address space hard guard for non-JVM/non-Go languages
            if !req.relaxed_as {
                let as_bytes = ((req.memory_limit_kb as u64) + 65536)
                    .saturating_mul(2)
                    .saturating_mul(1024)
                    .max(256 * 1024 * 1024);
                let rlim_as = libc::rlimit {
                    rlim_cur: as_bytes,
                    rlim_max: as_bytes,
                };
                libc::setrlimit(libc::RLIMIT_AS, &rlim_as);
            }

            let nofile = if req.relaxed_as { 256 } else { 64 };
            let rlim_nofile = libc::rlimit {
                rlim_cur: nofile,
                rlim_max: nofile,
            };
            libc::setrlimit(libc::RLIMIT_NOFILE, &rlim_nofile);

            // Chroot BEFORE dropping privileges (must be done as root)
            if config.use_chroot && libc::geteuid() == 0 {
                if libc::chroot(c_work_dir.as_ptr()) != 0 {
                    libc::_exit(121);
                }
                let root = b"/\0";
                if libc::chdir(root.as_ptr() as *const libc::c_char) != 0 {
                    libc::_exit(122);
                }
            }

            // Drop privileges to judge user
            if libc::geteuid() == 0 {
                libc::setgroups(0, std::ptr::null());
                if libc::setgid(config.judge_gid) != 0 {
                    libc::_exit(123);
                }
                if libc::setuid(config.judge_uid) != 0 {
                    libc::_exit(124);
                }
            }

            // Prevent privilege re-escalation (required by Landlock & seccomp)
            libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);

            // Enforce Landlock filesystem whitelist BEFORE execve
            if let Some(ref ll) = prepared_landlock {
                let _ = ll.enforce();
            }

            // Wall-clock alarm catches sleep() / blocking syscalls
            let alarm_sec = (cpu_sec + 1).min(300) as libc::c_uint;
            libc::alarm(alarm_sec);

            if config.use_ptrace
                && libc::ptrace(
                    libc::PTRACE_TRACEME,
                    0,
                    std::ptr::null_mut::<libc::c_void>(),
                    std::ptr::null_mut::<libc::c_void>(),
                ) != 0
            {
                libc::_exit(125);
            }

            // Enforce thread-wide seccomp-bpf filter right before execve
            if let Some(ref sc) = prepared_seccomp {
                if sc.install() != 0 {
                    libc::_exit(126);
                }
            }

            let mut argv: Vec<*const libc::c_char> = c_args.iter().map(|s| s.as_ptr()).collect();
            argv.push(std::ptr::null());

            let mut envp: Vec<*const libc::c_char> = c_envs.iter().map(|s| s.as_ptr()).collect();
            envp.push(std::ptr::null());

            libc::execve(argv[0], argv.as_ptr(), envp.as_ptr());
            libc::_exit(127);
        }
    }

    // === PARENT PROCESS ===
    unsafe {
        libc::close(in_fd);
        libc::close(out_fd);
        libc::close(err_fd);
    }

    monitor_child(pid, config, req)
}

fn monitor_child(
    pid: libc::pid_t,
    config: &SandboxConfig,
    req: &RunRequest,
) -> Result<RunOutcome, SandboxError> {
    let mut filter = SyscallFilter::for_language(req.language_id);
    let mut peak_memory_kb: i32 = 0;
    let mut first_trap = true;
    let mut in_syscall = false;
    let page_size_kb = (unsafe { libc::sysconf(libc::_SC_PAGESIZE) }.max(4096) / 1024) as i64;
    let start_wall = Instant::now();
    let max_wall = Duration::from_millis((req.time_limit_ms.max(100) as u64) * 2 + 3000);

    let mut status: libc::c_int = 0;
    let mut rusage: libc::rusage = unsafe { std::mem::zeroed() };

    let outcome = loop {
        let waited = unsafe { libc::wait4(pid, &mut status, libc::__WALL, &mut rusage) };
        if waited < 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            kill_group(pid);
            return Err(SandboxError::Io(err));
        }

        // TEMP DEBUG (to be reverted): trace wait4 stops and memory accounting.
        eprintln!(
            "[sandbox-dbg] waited={waited} status=0x{status:x} vmpeak={:?} maxrss={} mode={:?} limit={} peak={}",
            read_proc_vm_peak_kb(pid),
            rusage.ru_maxrss,
            req.memory_mode,
            req.memory_limit_kb,
            peak_memory_kb
        );

        // Sample memory while process is alive
        if req.memory_mode == MemoryMeasureMode::VmPeak {
            if let Some(vm_kb) = read_proc_vm_peak_kb(pid) {
                if vm_kb > peak_memory_kb {
                    peak_memory_kb = vm_kb;
                }
            }
        } else {
            let minflt_kb = (rusage.ru_minflt * page_size_kb) as i32;
            if minflt_kb > peak_memory_kb {
                peak_memory_kb = minflt_kb;
            }
        }

        // Check memory limit early
        if peak_memory_kb > req.memory_limit_kb {
            kill_group(pid);
            reap_child(pid, &mut rusage);
            break RunOutcome {
                status: RunStatus::MemoryLimitExceeded,
                time_ms: calc_cpu_ms(&rusage, config.cpu_compensation),
                memory_kb: peak_memory_kb,
                exit_code: None,
                signal: Some(libc::SIGKILL),
                denied_syscall: None,
                note: None,
            };
        }

        // Check OLE early
        if let Ok(meta) = std::fs::metadata(&req.output_path) {
            if meta.len() > req.max_output_bytes {
                kill_group(pid);
                reap_child(pid, &mut rusage);
                break RunOutcome {
                    status: RunStatus::OutputLimitExceeded,
                    time_ms: calc_cpu_ms(&rusage, config.cpu_compensation),
                    memory_kb: peak_memory_kb,
                    exit_code: None,
                    signal: Some(libc::SIGKILL),
                    denied_syscall: None,
                    note: None,
                };
            }
        }

        // Check wall-clock timeout
        if start_wall.elapsed() > max_wall {
            kill_group(pid);
            reap_child(pid, &mut rusage);
            break RunOutcome {
                status: RunStatus::TimeLimitExceeded,
                time_ms: req.time_limit_ms,
                memory_kb: peak_memory_kb,
                exit_code: None,
                signal: Some(libc::SIGKILL),
                denied_syscall: None,
                note: Some("Wall clock limit exceeded".into()),
            };
        }

        if libc::WIFEXITED(status) {
            let exit_code = libc::WEXITSTATUS(status);
            let time_ms = calc_cpu_ms(&rusage, config.cpu_compensation);
            let final_mem =
                finalize_memory_kb(req.memory_mode, peak_memory_kb, &rusage, page_size_kb);
            let run_status = if time_ms > req.time_limit_ms {
                RunStatus::TimeLimitExceeded
            } else if final_mem > req.memory_limit_kb {
                RunStatus::MemoryLimitExceeded
            } else if exit_code != 0 {
                RunStatus::RuntimeError
            } else {
                RunStatus::Ok
            };
            break RunOutcome {
                status: run_status,
                time_ms,
                memory_kb: final_mem,
                exit_code: Some(exit_code),
                signal: None,
                denied_syscall: None,
                note: if exit_code != 0 {
                    Some(format!("Process exited with status {}", exit_code))
                } else {
                    None
                },
            };
        }

        if libc::WIFSIGNALED(status) {
            let sig = libc::WTERMSIG(status);
            let time_ms = calc_cpu_ms(&rusage, config.cpu_compensation);
            let final_mem =
                finalize_memory_kb(req.memory_mode, peak_memory_kb, &rusage, page_size_kb);
            let run_status = if sig == libc::SIGXCPU
                || sig == libc::SIGALRM
                || (sig == libc::SIGKILL && time_ms >= req.time_limit_ms)
                || time_ms > req.time_limit_ms
            {
                RunStatus::TimeLimitExceeded
            } else if sig == libc::SIGXFSZ {
                RunStatus::OutputLimitExceeded
            } else if final_mem > req.memory_limit_kb {
                RunStatus::MemoryLimitExceeded
            } else {
                RunStatus::RuntimeError
            };
            break RunOutcome {
                status: run_status,
                time_ms,
                memory_kb: final_mem,
                exit_code: None,
                signal: Some(sig),
                denied_syscall: None,
                note: Some(format!("Terminated by signal {}", sig)),
            };
        }

        if libc::WIFSTOPPED(status) {
            let sig = libc::WSTOPSIG(status);
            if config.use_ptrace {
                if first_trap && sig == libc::SIGTRAP {
                    first_trap = false;
                    // Enable PTRACE_O_TRACESYSGOOD so syscall stops arrive as SIGTRAP | 0x80
                    unsafe {
                        libc::ptrace(
                            libc::PTRACE_SETOPTIONS,
                            pid,
                            0,
                            PTRACE_O_TRACESYSGOOD as *mut libc::c_void,
                        );
                        libc::ptrace(libc::PTRACE_SYSCALL, pid, 0, 0);
                    }
                    continue;
                }

                if sig == (libc::SIGTRAP | 0x80) || sig == libc::SIGTRAP {
                    in_syscall = !in_syscall;
                    if in_syscall {
                        if let Ok(nr) = read_syscall_number(pid) {
                            if !filter.check_and_consume(nr) {
                                kill_group(pid);
                                reap_child(pid, &mut rusage);
                                break RunOutcome {
                                    status: RunStatus::RuntimeError,
                                    time_ms: calc_cpu_ms(&rusage, config.cpu_compensation),
                                    memory_kb: peak_memory_kb,
                                    exit_code: None,
                                    signal: Some(libc::SIGKILL),
                                    denied_syscall: Some(nr),
                                    note: Some(format!("Forbidden system call: {}", nr)),
                                };
                            }
                        }
                    }
                    unsafe {
                        libc::ptrace(libc::PTRACE_SYSCALL, pid, 0, 0);
                    }
                    continue;
                }

                if sig == libc::SIGXCPU || sig == libc::SIGALRM {
                    kill_group(pid);
                    reap_child(pid, &mut rusage);
                    break RunOutcome {
                        status: RunStatus::TimeLimitExceeded,
                        time_ms: req
                            .time_limit_ms
                            .max(calc_cpu_ms(&rusage, config.cpu_compensation)),
                        memory_kb: peak_memory_kb,
                        exit_code: None,
                        signal: Some(sig),
                        denied_syscall: None,
                        note: Some("Time limit exceeded".into()),
                    };
                }

                if sig == libc::SIGXFSZ {
                    kill_group(pid);
                    reap_child(pid, &mut rusage);
                    break RunOutcome {
                        status: RunStatus::OutputLimitExceeded,
                        time_ms: calc_cpu_ms(&rusage, config.cpu_compensation),
                        memory_kb: peak_memory_kb,
                        exit_code: None,
                        signal: Some(sig),
                        denied_syscall: None,
                        note: Some("Output limit exceeded".into()),
                    };
                }

                // Forward other signals (e.g. SIGSEGV, SIGFPE, SIGCHLD, SIGURG) to the tracee
                unsafe {
                    libc::ptrace(
                        libc::PTRACE_SYSCALL,
                        pid,
                        0,
                        sig as usize as *mut libc::c_void,
                    );
                }
            }
        }
    };

    kill_group(pid);
    Ok(outcome)
}

// The SPJ checker needs the sandbox config plus four paths and a timeout;
// grouping them would only obscure the call sites.
#[allow(clippy::too_many_arguments)]
pub fn run_spj(
    config: &SandboxConfig,
    spj_bin: &Path,
    mode: crate::SpjMode,
    in_file: &Path,
    expected_out: &Path,
    user_out: &Path,
    work_dir: &Path,
    timeout_sec: u64,
) -> Result<crate::SpjOutcome, SandboxError> {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    let mut command = Command::new(spj_bin);
    match mode {
        crate::SpjMode::Hustoj => {
            command.arg(in_file).arg(expected_out).arg(user_out);
        }
        crate::SpjMode::Testlib => {
            // Codeforces testlib.h argument order: <input> <output/user> <answer/expected>
            command.arg(in_file).arg(user_out).arg(expected_out);
        }
    }
    command
        .current_dir(work_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let uid = config.judge_uid;
    let gid = config.judge_gid;
    unsafe {
        command.pre_exec(move || {
            libc::setsid();
            let cpu = libc::rlimit {
                rlim_cur: timeout_sec,
                rlim_max: timeout_sec + 1,
            };
            libc::setrlimit(libc::RLIMIT_CPU, &cpu);
            let fsize = libc::rlimit {
                rlim_cur: 32 * 1024 * 1024,
                rlim_max: 32 * 1024 * 1024,
            };
            libc::setrlimit(libc::RLIMIT_FSIZE, &fsize);
            if libc::geteuid() == 0 {
                libc::setgroups(0, std::ptr::null());
                let _ = libc::setgid(gid);
                let _ = libc::setuid(uid);
            }
            libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0);
            Ok(())
        });
    }

    let mut child = command.spawn()?;
    let deadline = Instant::now() + Duration::from_secs(timeout_sec + 2);
    loop {
        if let Some(_status) = child.try_wait()? {
            let output = child.wait_with_output()?;
            let code = output.status.code().unwrap_or(-1);
            let stderr_msg = crate::truncate_utf8(&output.stderr, 1024);
            let msg = if stderr_msg.trim().is_empty() {
                None
            } else {
                Some(stderr_msg.trim().to_string())
            };

            if code == 0 {
                return Ok(crate::SpjOutcome {
                    accepted: true,
                    partial_score: Some(1.0),
                    message: msg,
                });
            }

            // Codeforces testlib.h exit code 7 (_points): parse "points <float>" from stderr
            if mode == crate::SpjMode::Testlib && code == 7 {
                let score = parse_testlib_points(&stderr_msg);
                return Ok(crate::SpjOutcome {
                    accepted: false,
                    partial_score: score,
                    message: msg,
                });
            }

            return Ok(crate::SpjOutcome {
                accepted: false,
                partial_score: Some(0.0),
                message: msg,
            });
        }
        if Instant::now() >= deadline {
            kill_group(child.id() as libc::pid_t);
            let _ = child.kill();
            let _ = child.wait();
            return Ok(crate::SpjOutcome {
                accepted: false,
                partial_score: Some(0.0),
                message: Some("SPJ checker timed out".into()),
            });
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn parse_testlib_points(stderr: &str) -> Option<f64> {
    for line in stderr.lines() {
        let lower = line.trim().to_lowercase();
        if let Some(rest) = lower.strip_prefix("points ") {
            if let Some(tok) = rest.split_whitespace().next() {
                if let Ok(val) = tok.parse::<f64>() {
                    if val.is_finite() && val >= 0.0 {
                        // Normalize 0..=100 percentage or 0..=1 ratio to 0.0..=1.0
                        let norm = if val > 1.0 { val / 100.0 } else { val };
                        return Some(norm.clamp(0.0, 1.0));
                    }
                }
            }
        }
    }
    None
}

fn kill_group(pid: libc::pid_t) {
    unsafe {
        libc::kill(-pid, libc::SIGKILL);
        libc::kill(pid, libc::SIGKILL);
    }
}

fn reap_child(pid: libc::pid_t, rusage: &mut libc::rusage) {
    let mut status: libc::c_int = 0;
    unsafe {
        let _ = libc::wait4(pid, &mut status, libc::__WALL, rusage);
    }
}

fn calc_cpu_ms(rusage: &libc::rusage, compensation: f64) -> i32 {
    let user_ms =
        (rusage.ru_utime.tv_sec as f64) * 1000.0 + (rusage.ru_utime.tv_usec as f64) / 1000.0;
    let sys_ms =
        (rusage.ru_stime.tv_sec as f64) * 1000.0 + (rusage.ru_stime.tv_usec as f64) / 1000.0;
    ((user_ms + sys_ms) * compensation).round().max(0.0) as i32
}

fn finalize_memory_kb(
    mode: MemoryMeasureMode,
    observed_kb: i32,
    rusage: &libc::rusage,
    page_size_kb: i64,
) -> i32 {
    match mode {
        MemoryMeasureMode::VmPeak => observed_kb.max(rusage.ru_maxrss as i32).max(0),
        MemoryMeasureMode::MinFlt => {
            let flt_kb = (rusage.ru_minflt * page_size_kb) as i32;
            observed_kb.max(flt_kb).max(0)
        }
    }
}

fn read_proc_vm_peak_kb(pid: libc::pid_t) -> Option<i32> {
    let content = std::fs::read_to_string(format!("/proc/{}/status", pid)).ok()?;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("VmPeak:") {
            let kb_str = rest.split_whitespace().next()?;
            return kb_str.parse::<i32>().ok();
        }
    }
    None
}

#[cfg(target_arch = "x86_64")]
fn read_syscall_number(pid: libc::pid_t) -> Result<i64, std::io::Error> {
    let mut regs: libc::user_regs_struct = unsafe { std::mem::zeroed() };
    let ret = unsafe {
        libc::ptrace(
            libc::PTRACE_GETREGS,
            pid,
            std::ptr::null_mut::<libc::c_void>(),
            &mut regs as *mut _ as *mut libc::c_void,
        )
    };
    if ret != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(regs.orig_rax as i64)
}

#[cfg(target_arch = "aarch64")]
fn read_syscall_number(pid: libc::pid_t) -> Result<i64, std::io::Error> {
    #[repr(C)]
    struct UserPtRegs {
        regs: [u64; 31],
        sp: u64,
        pc: u64,
        pstate: u64,
    }
    let mut regs: UserPtRegs = unsafe { std::mem::zeroed() };
    let mut iov = libc::iovec {
        iov_base: &mut regs as *mut _ as *mut libc::c_void,
        iov_len: std::mem::size_of::<UserPtRegs>(),
    };
    let ret = unsafe {
        libc::ptrace(
            libc::PTRACE_GETREGSET,
            pid,
            NT_PRSTATUS as usize as *mut libc::c_void,
            &mut iov as *mut _ as *mut libc::c_void,
        )
    };
    if ret != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(regs.regs[8] as i64)
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
fn read_syscall_number(_pid: libc::pid_t) -> Result<i64, std::io::Error> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "unsupported architecture for ptrace syscall inspection",
    ))
}
