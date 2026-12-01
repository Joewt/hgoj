//! Linux Landlock LSM filesystem sandboxing (pure libc syscalls, ABI v1+ compatible).
//! Restricts user programs so they can only read runtime libraries (/usr, /lib, /bin, /etc/ld.so*)
//! and read/write inside their own isolated work_dir — blocking /etc/passwd, /data/problems, etc.

use std::ffi::CString;
use std::path::Path;

const LANDLOCK_CREATE_RULESET_VERSION: u32 = 1 << 0;
const LANDLOCK_RULE_PATH_BENEATH: u32 = 1;

// Landlock ABI v1 filesystem access rights
const ACCESS_FS_EXECUTE: u64 = 1 << 0;
const ACCESS_FS_WRITE_FILE: u64 = 1 << 1;
const ACCESS_FS_READ_FILE: u64 = 1 << 2;
const ACCESS_FS_READ_DIR: u64 = 1 << 3;
const ACCESS_FS_REMOVE_DIR: u64 = 1 << 4;
const ACCESS_FS_REMOVE_FILE: u64 = 1 << 5;
const ACCESS_FS_MAKE_CHAR: u64 = 1 << 6;
const ACCESS_FS_MAKE_DIR: u64 = 1 << 7;
const ACCESS_FS_MAKE_REG: u64 = 1 << 8;
const ACCESS_FS_MAKE_SOCK: u64 = 1 << 9;
const ACCESS_FS_MAKE_FIFO: u64 = 1 << 10;
const ACCESS_FS_MAKE_BLOCK: u64 = 1 << 11;
const ACCESS_FS_MAKE_SYM: u64 = 1 << 12;

const ACCESS_FS_READ_ONLY: u64 = ACCESS_FS_EXECUTE | ACCESS_FS_READ_FILE | ACCESS_FS_READ_DIR;
const ACCESS_FS_READ_WRITE: u64 = ACCESS_FS_READ_ONLY
    | ACCESS_FS_WRITE_FILE
    | ACCESS_FS_REMOVE_DIR
    | ACCESS_FS_REMOVE_FILE
    | ACCESS_FS_MAKE_DIR
    | ACCESS_FS_MAKE_REG;
const ACCESS_FS_ALL_V1: u64 = ACCESS_FS_READ_WRITE
    | ACCESS_FS_MAKE_CHAR
    | ACCESS_FS_MAKE_SOCK
    | ACCESS_FS_MAKE_FIFO
    | ACCESS_FS_MAKE_BLOCK
    | ACCESS_FS_MAKE_SYM;

#[cfg(target_arch = "x86_64")]
const SYS_LANDLOCK_CREATE_RULESET: libc::c_long = 444;
#[cfg(target_arch = "x86_64")]
const SYS_LANDLOCK_ADD_RULE: libc::c_long = 445;
#[cfg(target_arch = "x86_64")]
const SYS_LANDLOCK_RESTRICT_SELF: libc::c_long = 446;

#[cfg(target_arch = "aarch64")]
const SYS_LANDLOCK_CREATE_RULESET: libc::c_long = 444;
#[cfg(target_arch = "aarch64")]
const SYS_LANDLOCK_ADD_RULE: libc::c_long = 445;
#[cfg(target_arch = "aarch64")]
const SYS_LANDLOCK_RESTRICT_SELF: libc::c_long = 446;

#[repr(C)]
struct LandlockRulesetAttr {
    handled_access_fs: u64,
}

#[repr(C, packed)]
struct LandlockPathBeneathAttr {
    allowed_access: u64,
    parent_fd: i32,
}

pub struct PreparedLandlock {
    read_only_paths: Vec<CString>,
    read_write_paths: Vec<CString>,
}

impl PreparedLandlock {
    /// Prepare path CStrings before fork() so child only executes raw syscalls.
    pub fn prepare(work_dir: &Path, allow_tmp: bool) -> Self {
        let ro_candidates = [
            "/usr",
            "/lib",
            "/lib64",
            "/bin",
            "/etc/ld.so.cache",
            "/etc/ld.so.conf",
            "/etc/ld.so.conf.d",
            "/etc/alternatives",
            "/etc/java-17-openjdk",
            "/etc/java-21-openjdk",
            "/etc/localtime",
            "/dev/null",
            "/dev/zero",
            "/dev/urandom",
            "/dev/random",
            "/proc/self",
            "/proc/cpuinfo",
            "/proc/meminfo",
            "/proc/stat",
            "/sys/devices/system/cpu",
        ];

        let read_only_paths = ro_candidates
            .iter()
            .filter(|p| Path::new(p).exists())
            .filter_map(|p| CString::new(*p).ok())
            .collect();

        let mut read_write_paths = Vec::new();
        if let Some(s) = work_dir.to_str() {
            if let Ok(cs) = CString::new(s) {
                read_write_paths.push(cs);
            }
        }
        if allow_tmp && Path::new("/tmp").exists() {
            if let Ok(cs) = CString::new("/tmp") {
                read_write_paths.push(cs);
            }
        }

        Self {
            read_only_paths,
            read_write_paths,
        }
    }

    /// Prepare a Landlock ruleset for the compiler process: allows toolchain & work_dir,
    /// explicitly excluding `/dev/random`, `/etc/passwd`, and `/data/problems` to stop
    /// compile-time `#include </dev/random>` or testdata exfiltration attacks.
    pub fn prepare_for_compile(work_dir: &Path) -> Self {
        let ro_candidates = [
            "/usr",
            "/lib",
            "/lib64",
            "/bin",
            "/etc/ld.so.cache",
            "/etc/ld.so.conf",
            "/etc/ld.so.conf.d",
            "/etc/alternatives",
            "/etc/java-17-openjdk",
            "/etc/java-21-openjdk",
            "/etc/localtime",
            "/dev/null",
            "/dev/zero",
            "/dev/urandom",
            "/proc/self",
            "/proc/cpuinfo",
            "/proc/meminfo",
            "/proc/stat",
            "/sys/devices/system/cpu",
        ];

        let read_only_paths = ro_candidates
            .iter()
            .filter(|p| Path::new(p).exists())
            .filter_map(|p| CString::new(*p).ok())
            .collect();

        let mut read_write_paths = Vec::new();
        if let Some(s) = work_dir.to_str() {
            if let Ok(cs) = CString::new(s) {
                read_write_paths.push(cs);
            }
        }
        if Path::new("/tmp").exists() {
            if let Ok(cs) = CString::new("/tmp") {
                read_write_paths.push(cs);
            }
        }

        Self {
            read_only_paths,
            read_write_paths,
        }
    }

    /// Enforce Landlock ruleset on the current process (async-signal-safe).
    /// Returns `0` on success or graceful skip if kernel lacks Landlock support.
    ///
    /// # Safety
    ///
    /// Must be called in the forked, single-threaded child after
    /// `prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0)` succeeded and before `execve`.
    /// Only async-signal-safe syscalls are issued, and the restriction is
    /// irreversible for the calling process once Landlock returns successfully.
    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    pub unsafe fn enforce(&self) -> libc::c_int {
        // Probe kernel Landlock ABI version
        let abi = libc::syscall(
            SYS_LANDLOCK_CREATE_RULESET,
            std::ptr::null::<libc::c_void>(),
            0usize,
            LANDLOCK_CREATE_RULESET_VERSION,
        );
        if abi < 1 {
            // Kernel does not support Landlock; skip gracefully
            return 0;
        }

        let attr = LandlockRulesetAttr {
            handled_access_fs: ACCESS_FS_ALL_V1,
        };
        let ruleset_fd = libc::syscall(
            SYS_LANDLOCK_CREATE_RULESET,
            &attr as *const LandlockRulesetAttr,
            std::mem::size_of::<LandlockRulesetAttr>(),
            0u32,
        ) as i32;
        if ruleset_fd < 0 {
            return 0;
        }

        for path in &self.read_only_paths {
            add_path_rule(ruleset_fd, path, ACCESS_FS_READ_ONLY);
        }
        for path in &self.read_write_paths {
            add_path_rule(ruleset_fd, path, ACCESS_FS_READ_WRITE);
        }

        let ret = libc::syscall(SYS_LANDLOCK_RESTRICT_SELF, ruleset_fd, 0u32) as libc::c_int;
        libc::close(ruleset_fd);
        ret
    }

    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    pub unsafe fn enforce(&self) -> libc::c_int {
        0
    }
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
unsafe fn add_path_rule(ruleset_fd: i32, path: &CString, access: u64) {
    let fd = libc::open(path.as_ptr(), libc::O_PATH | libc::O_CLOEXEC);
    if fd < 0 {
        return;
    }
    let mut stat_buf: libc::stat = std::mem::zeroed();
    let effective_access = if libc::fstat(fd, &mut stat_buf) == 0
        && (stat_buf.st_mode & libc::S_IFMT) != libc::S_IFDIR
    {
        // Non-directory files only accept file-level access bits in Landlock
        access & (ACCESS_FS_EXECUTE | ACCESS_FS_READ_FILE | ACCESS_FS_WRITE_FILE)
    } else {
        access
    };

    let rule = LandlockPathBeneathAttr {
        allowed_access: effective_access,
        parent_fd: fd,
    };
    libc::syscall(
        SYS_LANDLOCK_ADD_RULE,
        ruleset_fd,
        LANDLOCK_RULE_PATH_BENEATH,
        &rule as *const LandlockPathBeneathAttr,
        0u32,
    );
    libc::close(fd);
}
