//! `victory.exe`: the name the Americas Launcher's custom runner slots start
//! (`target\\release\\victory.exe`). It runs `vodka.exe` beside it with the
//! same arguments, waits for it and passes its exit code on, so the runner
//! keeps its own name for `settings.ini`, the NVIDIA driver profile and every
//! path it finds beside itself.
//!
//! On Windows `vodka.exe` runs in a job object that ends it with this process:
//! when the launcher stops `victory.exe`, the game does not run on alone.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// `vodka.exe` in the folder of `exe`.
fn beside(exe: &Path) -> Option<PathBuf> {
    Some(exe.with_file_name("vodka.exe"))
}

/// The code to exit with for the child's: its own, a crash's NTSTATUS
/// included, so the launcher sees what vodka.exe ended with; none a failure.
fn exit_code(code: Option<i32>) -> i32 {
    code.unwrap_or(1)
}

fn main() -> ExitCode {
    let Some(vodka) = std::env::current_exe().ok().as_deref().and_then(beside) else {
        eprintln!("victory: this program's own path is not known");
        return ExitCode::from(1);
    };
    let mut child = match Command::new(&vodka).args(std::env::args_os().skip(1)).spawn() {
        Ok(child) => child,
        Err(error) => {
            eprintln!("victory: {} did not start: {error}", vodka.display());
            return ExitCode::from(1);
        }
    };
    #[cfg(windows)]
    let _job = job::tie(&child);
    match child.wait() {
        Ok(status) => {
            #[cfg(windows)]
            drop(_job);
            std::process::exit(exit_code(status.code()))
        }
        Err(error) => {
            eprintln!("victory: waiting for {} failed: {error}", vodka.display());
            ExitCode::from(1)
        }
    }
}

/// A job object that ends its processes when its last handle closes.
#[cfg(windows)]
mod job {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;

    #[repr(C)]
    #[derive(Default)]
    pub(super) struct BasicLimits {
        user_time: i64,
        job_user_time: i64,
        pub(super) flags: u32,
        min_working_set: usize,
        max_working_set: usize,
        active_processes: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    pub(super) struct ExtendedLimits {
        pub(super) basic: BasicLimits,
        io: [u64; 6],
        process_memory: usize,
        job_memory: usize,
        peak_process_memory: usize,
        peak_job_memory: usize,
    }

    const EXTENDED_LIMIT_INFORMATION: i32 = 9;
    const KILL_ON_JOB_CLOSE: u32 = 0x2000;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> *mut c_void;
        fn SetInformationJobObject(job: *mut c_void, class: i32, info: *const c_void, len: u32) -> i32;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    /// Owns the job; closing it (this process ending) ends the child.
    pub(super) struct Job(*mut c_void);

    impl Drop for Job {
        fn drop(&mut self) {
            // SAFETY: the handle `tie` made.
            unsafe { CloseHandle(self.0) };
        }
    }

    /// Puts `child` into a new job that ends it with this process; `None`
    /// (the child runs on as before) when Windows refuses.
    pub(super) fn tie(child: &std::process::Child) -> Option<Job> {
        // SAFETY: plain calls on a new job and the child's process handle,
        // which `child` keeps open.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let job = Job(job);
            let mut limits = ExtendedLimits::default();
            limits.basic.flags = KILL_ON_JOB_CLOSE;
            let set = SetInformationJobObject(
                job.0,
                EXTENDED_LIMIT_INFORMATION,
                (&raw const limits).cast(),
                size_of::<ExtendedLimits>() as u32,
            );
            (set != 0 && AssignProcessToJobObject(job.0, child.as_raw_handle()) != 0).then_some(job)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn vodka_is_the_exe_beside_this_one() {
        assert_eq!(beside(Path::new(r"D:\runners\custom\target\release\victory.exe")), Some(Path::new(r"D:\runners\custom\target\release\vodka.exe").to_path_buf()));
        assert_eq!(beside(Path::new("victory.exe")), Some(Path::new("vodka.exe").to_path_buf()));
    }

    #[test]
    fn its_exit_code_is_passed_on() {
        assert_eq!(exit_code(Some(0)), 0);
        assert_eq!(exit_code(Some(2)), 2, "`vodka.exe nvprofile` asks for administrator rights with 2");
        assert_eq!(exit_code(Some(0xC000_0005_u32 as i32)), 0xC000_0005_u32 as i32, "a crash keeps its code");
        assert_eq!(exit_code(None), 1, "ended without a code");
    }

    #[cfg(windows)]
    #[test]
    fn the_job_limits_have_windows_layout() {
        assert_eq!(std::mem::size_of::<job::ExtendedLimits>(), 144);
        assert_eq!(std::mem::offset_of!(job::ExtendedLimits, basic) + std::mem::offset_of!(job::BasicLimits, flags), 16);
    }
}
