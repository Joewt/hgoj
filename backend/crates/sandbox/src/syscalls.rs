use hgoj_domain::language::{LANG_C, LANG_CPP, LANG_GO, LANG_JAVA, LANG_PYTHON};
use std::collections::HashMap;

/// Unlimited syscall allowance sentinel (mirrors HUSTOJ HOJ_MAX_LIMIT = -1).
const UNLIMITED: i32 = -1;

/// Per-process syscall whitelist and invocation counter.
#[derive(Debug, Clone)]
pub struct SyscallFilter {
    allowed: HashMap<i64, i32>,
}

impl SyscallFilter {
    pub fn for_language(language_id: i16) -> Self {
        let mut allowed = HashMap::new();
        let list = base_syscalls();
        for nr in list {
            allowed.insert(nr, UNLIMITED);
        }

        // Initial execve is consumed by the first SIGTRAP before syscall filtering starts;
        // any subsequent execve initiated by user code (e.g. system("/bin/sh")) is denied.
        let _ = libc::SYS_execve;

        match language_id {
            LANG_C | LANG_CPP => {
                // Single-threaded C/C++: fork/clone/socket remain strictly denied.
            }
            LANG_PYTHON => {
                for nr in python_extra_syscalls() {
                    allowed.insert(nr, UNLIMITED);
                }
            }
            LANG_JAVA => {
                for nr in jvm_go_extra_syscalls() {
                    allowed.insert(nr, UNLIMITED);
                }
            }
            LANG_GO => {
                for nr in jvm_go_extra_syscalls() {
                    allowed.insert(nr, UNLIMITED);
                }
            }
            _ => {}
        }

        Self { allowed }
    }

    /// Record a syscall entry. Returns `true` if allowed, `false` if denied or quota exhausted.
    pub fn check_and_consume(&mut self, nr: i64) -> bool {
        match self.allowed.get_mut(&nr) {
            Some(limit) if *limit == UNLIMITED => true,
            Some(limit) if *limit > 0 => {
                *limit -= 1;
                true
            }
            _ => false,
        }
    }
}

/// Architecture-aware baseline syscalls needed by glibc/libstdc++ statically & dynamically linked C/C++ binaries.
/// Explicitly omits network (socket/connect/bind), process creation (fork/vfork/clone/clone3),
/// privilege/mount/ptrace, and destructive filesystem ops.
#[cfg(target_arch = "x86_64")]
fn base_syscalls() -> Vec<i64> {
    vec![
        libc::SYS_read,
        libc::SYS_write,
        libc::SYS_writev,
        libc::SYS_pread64,
        libc::SYS_open,
        libc::SYS_openat,
        libc::SYS_close,
        libc::SYS_stat,
        libc::SYS_fstat,
        libc::SYS_lstat,
        libc::SYS_newfstatat,
        libc::SYS_statx,
        libc::SYS_lseek,
        libc::SYS_mmap,
        libc::SYS_mprotect,
        libc::SYS_munmap,
        libc::SYS_mremap,
        libc::SYS_madvise,
        libc::SYS_brk,
        libc::SYS_rt_sigaction,
        libc::SYS_rt_sigprocmask,
        libc::SYS_rt_sigreturn,
        libc::SYS_ioctl,
        libc::SYS_access,
        libc::SYS_faccessat,
        libc::SYS_faccessat2,
        libc::SYS_readlink,
        libc::SYS_readlinkat,
        libc::SYS_uname,
        libc::SYS_fcntl,
        libc::SYS_getcwd,
        libc::SYS_getpid,
        libc::SYS_gettid,
        libc::SYS_getuid,
        libc::SYS_geteuid,
        libc::SYS_getgid,
        libc::SYS_getegid,
        libc::SYS_arch_prctl,
        libc::SYS_set_tid_address,
        libc::SYS_set_robust_list,
        libc::SYS_rseq,
        libc::SYS_prlimit64,
        libc::SYS_getrlimit,
        libc::SYS_getrandom,
        libc::SYS_futex,
        libc::SYS_clock_gettime,
        libc::SYS_clock_getres,
        libc::SYS_gettimeofday,
        libc::SYS_time,
        libc::SYS_sysinfo,
        libc::SYS_exit,
        libc::SYS_exit_group,
        libc::SYS_tgkill,
        libc::SYS_sigaltstack,
        libc::SYS_prctl,
        // poll(2) family: Rust std sanitises the stdio fds and probes readiness at startup.
        libc::SYS_poll,
        libc::SYS_ppoll,
        libc::SYS_pselect6,
        // glibc/Rust runtime CPU-count probe (read-only affinity mask).
        libc::SYS_sched_getaffinity,
    ]
}

#[cfg(target_arch = "aarch64")]
fn base_syscalls() -> Vec<i64> {
    vec![
        libc::SYS_read,
        libc::SYS_write,
        libc::SYS_writev,
        libc::SYS_pread64,
        libc::SYS_openat,
        libc::SYS_close,
        libc::SYS_fstat,
        libc::SYS_newfstatat,
        libc::SYS_statx,
        libc::SYS_lseek,
        libc::SYS_mmap,
        libc::SYS_mprotect,
        libc::SYS_munmap,
        libc::SYS_mremap,
        libc::SYS_madvise,
        libc::SYS_brk,
        libc::SYS_rt_sigaction,
        libc::SYS_rt_sigprocmask,
        libc::SYS_rt_sigreturn,
        libc::SYS_ioctl,
        libc::SYS_faccessat,
        libc::SYS_faccessat2,
        libc::SYS_readlinkat,
        libc::SYS_uname,
        libc::SYS_fcntl,
        libc::SYS_getcwd,
        libc::SYS_getpid,
        libc::SYS_gettid,
        libc::SYS_getuid,
        libc::SYS_geteuid,
        libc::SYS_getgid,
        libc::SYS_getegid,
        libc::SYS_set_tid_address,
        libc::SYS_set_robust_list,
        libc::SYS_rseq,
        libc::SYS_prlimit64,
        libc::SYS_getrandom,
        libc::SYS_futex,
        libc::SYS_clock_gettime,
        libc::SYS_clock_getres,
        libc::SYS_gettimeofday,
        libc::SYS_sysinfo,
        libc::SYS_exit,
        libc::SYS_exit_group,
        libc::SYS_tgkill,
        libc::SYS_sigaltstack,
        libc::SYS_prctl,
        // aarch64 has no separate poll(2): libc/libstd map it onto ppoll.
        libc::SYS_ppoll,
        libc::SYS_pselect6,
        // glibc/Rust runtime CPU-count probe (read-only affinity mask).
        libc::SYS_sched_getaffinity,
    ]
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
fn base_syscalls() -> Vec<i64> {
    vec![
        libc::SYS_read,
        libc::SYS_write,
        libc::SYS_close,
        libc::SYS_brk,
        libc::SYS_mmap,
        libc::SYS_munmap,
        libc::SYS_exit,
        libc::SYS_exit_group,
    ]
}

fn python_extra_syscalls() -> Vec<i64> {
    #[allow(unused_mut)]
    let mut v = vec![
        libc::SYS_getdents64,
        libc::SYS_dup,
        libc::SYS_dup3,
        libc::SYS_pipe2,
        libc::SYS_epoll_create1,
        libc::SYS_epoll_ctl,
        libc::SYS_epoll_pwait,
        libc::SYS_statfs,
        libc::SYS_fstatfs,
        libc::SYS_getppid,
        libc::SYS_sched_getaffinity,
        libc::SYS_sched_yield,
        libc::SYS_nanosleep,
        libc::SYS_clock_nanosleep,
    ];
    #[cfg(target_arch = "x86_64")]
    {
        v.push(libc::SYS_dup2);
        v.push(libc::SYS_pipe);
        v.push(libc::SYS_getdents);
    }
    v
}

fn jvm_go_extra_syscalls() -> Vec<i64> {
    let mut v = python_extra_syscalls();
    v.extend_from_slice(&[
        libc::SYS_clone,
        libc::SYS_clone3,
        libc::SYS_sched_setaffinity,
        libc::SYS_sched_getparam,
        libc::SYS_sched_getscheduler,
        libc::SYS_sched_get_priority_min,
        libc::SYS_sched_get_priority_max,
        libc::SYS_getrusage,
        libc::SYS_times,
        libc::SYS_ftruncate,
        libc::SYS_fsync,
        libc::SYS_fdatasync,
        libc::SYS_unlinkat,
        libc::SYS_mkdirat,
        libc::SYS_eventfd2,
        libc::SYS_membarrier,
        libc::SYS_wait4,
        libc::SYS_rt_sigsuspend,
        libc::SYS_rt_sigtimedwait,
        libc::SYS_tkill,
        libc::SYS_umask,
        libc::SYS_mincore,
    ]);
    #[cfg(target_arch = "x86_64")]
    {
        v.push(libc::SYS_unlink);
        v.push(libc::SYS_mkdir);
        v.push(libc::SYS_poll);
        v.push(libc::SYS_epoll_wait);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use hgoj_domain::language::LANG_RUST;

    #[test]
    fn c_cpp_rust_allow_basic_io_and_block_dangerous_syscalls() {
        for lang in [LANG_C, LANG_CPP, LANG_RUST] {
            let mut filter = SyscallFilter::for_language(lang);
            assert!(filter.check_and_consume(libc::SYS_read));
            assert!(filter.check_and_consume(libc::SYS_write));
            assert!(filter.check_and_consume(libc::SYS_exit_group));
            assert!(!filter.check_and_consume(libc::SYS_socket));
            assert!(!filter.check_and_consume(libc::SYS_ptrace));
            assert!(!filter.check_and_consume(libc::SYS_execve));
            assert!(!filter.check_and_consume(libc::SYS_clone));
        }
    }

    #[test]
    fn java_go_allow_clone_while_blocking_network_and_execve() {
        for lang in [LANG_JAVA, LANG_GO] {
            let mut filter = SyscallFilter::for_language(lang);
            assert!(filter.check_and_consume(libc::SYS_clone));
            assert!(filter.check_and_consume(libc::SYS_getdents64));
            assert!(!filter.check_and_consume(libc::SYS_socket));
            assert!(!filter.check_and_consume(libc::SYS_connect));
            assert!(!filter.check_and_consume(libc::SYS_execve));
        }

        let mut py = SyscallFilter::for_language(LANG_PYTHON);
        assert!(py.check_and_consume(libc::SYS_getdents64));
        assert!(!py.check_and_consume(libc::SYS_clone));
        assert!(!py.check_and_consume(libc::SYS_socket));
    }
}
