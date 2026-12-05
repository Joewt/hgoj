//! Thread-wide seccomp-bpf filter for Linux sandbox hardening.
//! Pre-compiles classic BPF instructions before fork() so installation in the
//! child process is a single async-signal-safe prctl() call.

use hgoj_domain::language::{LANG_C, LANG_CPP, LANG_JAVA};

const BPF_LD: u16 = 0x00;
const BPF_W: u16 = 0x00;
const BPF_ABS: u16 = 0x20;
const BPF_JMP: u16 = 0x05;
const BPF_JEQ: u16 = 0x10;
const BPF_K: u16 = 0x00;
const BPF_RET: u16 = 0x06;

const SECCOMP_RET_KILL_PROCESS: u32 = 0x8000_0000;
const SECCOMP_RET_ERRNO_EPERM: u32 = 0x0005_0000 | (libc::EPERM as u32);
const SECCOMP_RET_ALLOW: u32 = 0x7fff_0000;
const SECCOMP_MODE_FILTER: libc::c_ulong = 2;

// Offsets inside `struct seccomp_data`
const OFFSET_NR: u32 = 0;
const OFFSET_ARCH: u32 = 4;

#[cfg(target_arch = "x86_64")]
const EXPECTED_AUDIT_ARCH: u32 = 0xC000_003E;
#[cfg(target_arch = "aarch64")]
const EXPECTED_AUDIT_ARCH: u32 = 0xC000_00B7;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SockFilter {
    pub code: u16,
    pub jt: u8,
    pub jf: u8,
    pub k: u32,
}

#[repr(C)]
struct SockFprog {
    len: u16,
    filter: *const SockFilter,
}

#[derive(Clone)]
pub struct SeccompProgram {
    insns: Vec<SockFilter>,
}

fn bpf_stmt(code: u16, k: u32) -> SockFilter {
    SockFilter {
        code,
        jt: 0,
        jf: 0,
        k,
    }
}

fn bpf_jump(code: u16, k: u32, jt: u8, jf: u8) -> SockFilter {
    SockFilter { code, jt, jf, k }
}

impl SeccompProgram {
    /// Build a thread-wide denylist BPF program blocking networking, privilege escalation,
    /// tracing, mount/namespace escapes, and (for C/C++) process/thread creation.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    pub fn for_language(language_id: i16) -> Option<Self> {
        let mut hard_kill: Vec<u32> = vec![
            // Container / kernel / trace / privilege escapes (always KILL across all languages)
            libc::SYS_ptrace as u32,
            libc::SYS_mount as u32,
            libc::SYS_umount2 as u32,
            libc::SYS_pivot_root as u32,
            libc::SYS_chroot as u32,
            libc::SYS_setuid as u32,
            libc::SYS_setgid as u32,
            libc::SYS_setreuid as u32,
            libc::SYS_setregid as u32,
            libc::SYS_setresuid as u32,
            libc::SYS_setresgid as u32,
            libc::SYS_setgroups as u32,
            libc::SYS_capset as u32,
            libc::SYS_reboot as u32,
            libc::SYS_kexec_load as u32,
            libc::SYS_init_module as u32,
            libc::SYS_finit_module as u32,
            libc::SYS_delete_module as u32,
            libc::SYS_bpf as u32,
            libc::SYS_userfaultfd as u32,
            libc::SYS_io_uring_setup as u32,
            libc::SYS_perf_event_open as u32,
            libc::SYS_unshare as u32,
            libc::SYS_setns as u32,
            libc::SYS_swapon as u32,
            libc::SYS_swapoff as u32,
            libc::SYS_sethostname as u32,
            libc::SYS_setdomainname as u32,
            libc::SYS_process_vm_readv as u32,
            libc::SYS_process_vm_writev as u32,
        ];

        let net_syscalls: Vec<u32> = vec![
            libc::SYS_socket as u32,
            libc::SYS_socketpair as u32,
            libc::SYS_connect as u32,
            libc::SYS_accept as u32,
            libc::SYS_accept4 as u32,
            libc::SYS_bind as u32,
            libc::SYS_listen as u32,
            libc::SYS_sendto as u32,
            libc::SYS_recvfrom as u32,
            libc::SYS_sendmsg as u32,
            libc::SYS_recvmsg as u32,
            libc::SYS_setsockopt as u32,
            libc::SYS_getsockopt as u32,
            libc::SYS_shutdown as u32,
        ];

        // OpenJDK probes socket() during JVM initialization; return EPERM instead of SIGSYS
        // so JVM boots cleanly while still making all network calls fail with EPERM.
        let mut eperm_list: Vec<u32> = Vec::new();
        if language_id == LANG_JAVA {
            eperm_list.extend(net_syscalls);
        } else {
            hard_kill.extend(net_syscalls);
        }

        // Single-threaded C/C++: also block fork/clone/kill at the kernel BPF level
        if matches!(language_id, LANG_C | LANG_CPP) {
            hard_kill.push(libc::SYS_kill as u32);
            hard_kill.push(libc::SYS_clone as u32);
            hard_kill.push(libc::SYS_clone3 as u32);
            #[cfg(target_arch = "x86_64")]
            {
                hard_kill.push(libc::SYS_fork as u32);
                hard_kill.push(libc::SYS_vfork as u32);
            }
        }

        let mut insns = Vec::with_capacity(hard_kill.len() + eperm_list.len() + 7);

        // 1. Validate architecture to prevent compat syscall number spoofing
        insns.push(bpf_stmt(BPF_LD | BPF_W | BPF_ABS, OFFSET_ARCH));
        insns.push(bpf_jump(
            BPF_JMP | BPF_JEQ | BPF_K,
            EXPECTED_AUDIT_ARCH,
            1,
            0,
        ));
        insns.push(bpf_stmt(BPF_RET | BPF_K, SECCOMP_RET_KILL_PROCESS));

        // 2. Load syscall number
        insns.push(bpf_stmt(BPF_LD | BPF_W | BPF_ABS, OFFSET_NR));

        // Layout after checks: [ALLOW, EPERM, KILL]
        let total_hard = hard_kill.len();
        let total_eperm = eperm_list.len();

        // 3. Hard-kill checks -> jump to KILL (offset = remaining_hard + total_eperm + 2)
        for (i, nr) in hard_kill.into_iter().enumerate() {
            let jump = (total_hard - 1 - i) + total_eperm + 2;
            if jump <= 255 {
                insns.push(bpf_jump(BPF_JMP | BPF_JEQ | BPF_K, nr, jump as u8, 0));
            }
        }

        // 4. EPERM checks -> jump to EPERM (offset = remaining_eperm + 1)
        for (i, nr) in eperm_list.into_iter().enumerate() {
            let jump = (total_eperm - 1 - i) + 1;
            if jump <= 255 {
                insns.push(bpf_jump(BPF_JMP | BPF_JEQ | BPF_K, nr, jump as u8, 0));
            }
        }

        // 5. Terminal verdicts: ALLOW, EPERM, KILL
        insns.push(bpf_stmt(BPF_RET | BPF_K, SECCOMP_RET_ALLOW));
        insns.push(bpf_stmt(BPF_RET | BPF_K, SECCOMP_RET_ERRNO_EPERM));
        insns.push(bpf_stmt(BPF_RET | BPF_K, SECCOMP_RET_KILL_PROCESS));

        Some(Self { insns })
    }

    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    pub fn for_language(_language_id: i16) -> Option<Self> {
        None
    }

    /// Install the compiled BPF program inside the forked child (async-signal-safe).
    /// Caller MUST have already called `prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0)`.
    ///
    /// # Safety
    ///
    /// Must be called in the forked child after `prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0)`
    /// succeeded and before `execve`; the filter is installed with
    /// `SECCOMP_MODE_FILTER` and cannot be removed for the lifetime of the process.
    /// The BPF program must be built from `Self::for_language` so its jump offsets
    /// stay within the `u8` range expected by the kernel verifier.
    pub unsafe fn install(&self) -> libc::c_int {
        let prog = SockFprog {
            len: self.insns.len() as u16,
            filter: self.insns.as_ptr(),
        };
        libc::prctl(
            libc::PR_SET_SECCOMP,
            SECCOMP_MODE_FILTER,
            &prog as *const SockFprog,
            0,
            0,
        )
    }
}

#[cfg(test)]
mod tests {
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    #[test]
    fn seccomp_program_builds_valid_bpf_for_all_languages() {
        use super::*;
        use hgoj_domain::language::{LANG_GO, LANG_PYTHON, LANG_RUST};

        for lang in [LANG_C, LANG_CPP, LANG_JAVA, LANG_PYTHON, LANG_GO, LANG_RUST] {
            let prog = SeccompProgram::for_language(lang).expect("BPF program must build");
            assert!(prog.insns.len() > 10);
            // Terminal three verdicts must be ALLOW, EPERM, KILL
            let n = prog.insns.len();
            assert_eq!(prog.insns[n - 3].k, SECCOMP_RET_ALLOW);
            assert_eq!(prog.insns[n - 2].k, SECCOMP_RET_ERRNO_EPERM);
            assert_eq!(prog.insns[n - 1].k, SECCOMP_RET_KILL_PROCESS);

            // Verify every conditional jump target lands inside program bounds
            for (idx, insn) in prog.insns.iter().enumerate() {
                if insn.code == (BPF_JMP | BPF_JEQ | BPF_K) {
                    let target = idx + 1 + insn.jt as usize;
                    assert!(target < n, "jump out of bounds at {idx}: {target} >= {n}");
                }
            }
        }

        // Java routes socket() to EPERM, C/C++ routes socket() to KILL
        let java = SeccompProgram::for_language(LANG_JAVA).unwrap();
        let java_n = java.insns.len();
        let java_sock_idx = java
            .insns
            .iter()
            .position(|i| i.code == (BPF_JMP | BPF_JEQ | BPF_K) && i.k == libc::SYS_socket as u32)
            .expect("socket check in java BPF");
        assert_eq!(
            java_sock_idx + 1 + java.insns[java_sock_idx].jt as usize,
            java_n - 2
        );

        let cpp = SeccompProgram::for_language(LANG_CPP).unwrap();
        let cpp_n = cpp.insns.len();
        let cpp_sock_idx = cpp
            .insns
            .iter()
            .position(|i| i.code == (BPF_JMP | BPF_JEQ | BPF_K) && i.k == libc::SYS_socket as u32)
            .expect("socket check in cpp BPF");
        assert_eq!(
            cpp_sock_idx + 1 + cpp.insns[cpp_sock_idx].jt as usize,
            cpp_n - 1
        );
    }
}
