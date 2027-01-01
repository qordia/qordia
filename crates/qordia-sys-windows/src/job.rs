//! Starting a program in a job object, which tells of it and of every program that it starts. Some
//! start another and end at once, so one process is not enough to tell whether an app still runs.

use core::ffi::c_void;
use core::ptr;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;

use windows_sys::Win32::Foundation::ERROR_MORE_DATA;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_BREAKAWAY_OK,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicProcessIdList,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    TerminateJobObject,
};
use winsafe::{CreateProcess, HPROCESS, STARTUPINFO, co};

use crate::error::{SysError, done, refused};
use crate::wide::bytes_of;

/// How many processes of one job are told of. A job with more still runs.
const MOST: usize = 256;

/// A program, and every program that it started, unless that asked to be on its own. Dropping it ends
/// none of them.
#[derive(Debug)]
pub struct Job(OwnedHandle);

impl Job {
    /// Starts the program at the path `program`, in its own folder, with a line of `arguments` that it
    /// splits itself. It gets none of this process's handles, and a console of its own if it needs one.
    ///
    /// # Errors
    ///
    /// [`SysError`] when Windows does not start it, such as 740 when it runs only as an administrator.
    pub fn start(program: &str, arguments: &str) -> Result<Self, SysError> {
        const CALL: &str = "CreateProcessW";
        let line = line_of(program, arguments);
        let folder = Path::new(program).parent().and_then(Path::to_str);
        // Windows would read the line only up to a NUL.
        let Some(folder) = folder.filter(|_| !line.contains('\0')) else {
            return Err(SysError::nul(CALL));
        };
        let job = Self::new()?;
        let how = co::CREATE::SUSPENDED | co::CREATE::NEW_CONSOLE | co::CREATE::DEFAULT_ERROR_MODE;
        let mut look = STARTUPINFO::default();
        // The program is named apart from its line, so that Windows never looks for it elsewhere.
        let (file, line, folder) = (Some(program), Some(&*line), Some(folder));
        let started = CreateProcess(file, line, None, None, false, how, &[], folder, &mut look);
        let started = started.map_err(refused(CALL))?;
        let resume = |()| {
            started
                .hThread
                .ResumeThread()
                .map_err(refused("ResumeThread"))
        };
        if let Err(error) = job.take(&started.hProcess).and_then(resume) {
            // It has run nothing, and never does if it cannot be ended.
            started.hProcess.TerminateProcess(1).ok();
            return Err(error);
        }
        Ok(job)
    }

    /// The ids of its processes that run: none once the program ended, and all that it started.
    ///
    /// # Errors
    ///
    /// [`SysError`] when Windows does not say.
    #[allow(unsafe_code)]
    pub fn processes(&self) -> Result<Vec<u32>, SysError> {
        /// `JOBOBJECT_BASIC_PROCESS_ID_LIST`, with room for [`MOST`].
        #[repr(C)]
        struct List {
            assigned: u32,
            listed: u32,
            ids: [usize; MOST],
        }
        let mut list = List {
            assigned: 0,
            listed: 0,
            ids: [0; MOST],
        };
        let bytes = bytes_of::<List>();
        let into = (&raw mut list).cast::<c_void>();
        // SAFETY: the handle is ours. Windows writes at most `bytes` bytes to `into`, which has that many
        // and the layout of the information asked for, and keeps no pointer.
        let told = unsafe {
            let which = JobObjectBasicProcessIdList;
            QueryInformationJobObject(self.0.as_raw_handle(), which, into, bytes, ptr::null_mut())
        };
        if told == 0 {
            let error = SysError::last("QueryInformationJobObject");
            // More run than there is room for, and those that fit are told of.
            if error.code != ERROR_MORE_DATA {
                return Err(error);
            }
        }
        let listed = usize::try_from(list.listed).unwrap_or(MOST);
        let ids = list.ids.iter().take(listed);
        Ok(ids.filter_map(|id| u32::try_from(*id).ok()).collect())
    }

    /// Ends every process of it at once, with what they have not saved.
    ///
    /// # Errors
    ///
    /// [`SysError`] when Windows refuses.
    #[allow(unsafe_code)]
    pub fn end(&self) -> Result<(), SysError> {
        // SAFETY: the handle is ours, and the call takes no pointer.
        let ended = unsafe { TerminateJobObject(self.0.as_raw_handle(), 1) };
        done(ended, "TerminateJobObject")
    }

    /// A job that nothing is in yet, and that lets a program start another outside it.
    #[allow(unsafe_code)]
    fn new() -> Result<Self, SysError> {
        // SAFETY: neither attributes nor a name are given.
        let job = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if job.is_null() {
            return Err(SysError::last("CreateJobObjectW"));
        }
        // SAFETY: Windows gave this handle just now, and nothing else closes it.
        let job = Self(unsafe { OwnedHandle::from_raw_handle(job) });
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_BREAKAWAY_OK;
        // SAFETY: the handle is ours, and `limits` lives until the call returns, with its size.
        let set = unsafe {
            SetInformationJobObject(
                job.0.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                bytes_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>(),
            )
        };
        done(set, "SetInformationJobObject")?;
        Ok(job)
    }

    #[allow(unsafe_code)]
    fn take(&self, process: &HPROCESS) -> Result<(), SysError> {
        // SAFETY: both handles are open for as long as their owners, which are borrowed.
        let taken = unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), process.ptr()) };
        done(taken, "AssignProcessToJobObject")
    }
}

/// The line that starts `program`, with its name first, as every program expects it.
fn line_of(program: &str, arguments: &str) -> String {
    let space = if arguments.is_empty() { "" } else { " " };
    format!("\"{program}\"{space}{arguments}")
}

#[cfg(test)]
mod tests {
    use core::time::Duration;
    use std::process::Command;

    use super::*;
    use crate::waiting::wait_until;

    /// Tells this test's own program, started again, to be [`as_a_program`].
    const AS_PROGRAM: &str = "--exact job::tests::as_a_program --ignored --nocapture";

    /// Not a test: what the programs of the test below do. The first starts a second and ends, and the
    /// second runs until it is ended.
    #[test]
    #[ignore = "the test below starts it"]
    #[expect(
        clippy::zombie_processes,
        reason = "it ends before the second does, as launchers do"
    )]
    fn as_a_program() {
        const SECOND: &str = "QORDIA_TEST_SECOND";
        if std::env::var_os(SECOND).is_some() {
            std::thread::sleep(Duration::from_mins(1));
            return;
        }
        let mut second = Command::new(std::env::current_exe().unwrap());
        second.args(AS_PROGRAM.split(' ')).env(SECOND, "1");
        second.spawn().unwrap();
    }

    #[test]
    fn a_job_has_what_its_program_started_once_that_is_gone() {
        let program = std::env::current_exe().unwrap();
        let job = Job::start(program.to_str().unwrap(), AS_PROGRAM).unwrap();
        let [first] = job.processes().unwrap()[..] else {
            panic!("it runs alone at first");
        };
        // The second is there, and the first is gone, with the console that each has.
        wait_until(|| {
            let all = job.processes().unwrap();
            !all.is_empty() && !all.contains(&first)
        });
        job.end().unwrap();
        wait_until(|| job.processes().unwrap().is_empty());
    }

    #[test]
    fn a_line_ends_as_its_arguments_do() {
        assert_eq!(line_of(r"C:\a b.exe", ""), r#""C:\a b.exe""#);
        let wide = "/title 東京\u{3000}";
        assert_eq!(line_of("a.exe", wide), format!("\"a.exe\" {wide}"));
    }

    #[test]
    fn what_is_no_program_does_not_start() {
        let folder = tempfile::tempdir().unwrap();
        let text = folder.path().join("text.exe");
        std::fs::write(&text, "echo hello").unwrap();
        let text = text.to_str().unwrap();
        let refused = |program: &str, arguments: &str| {
            let error = Job::start(program, arguments).unwrap_err();
            (error.call, error.code)
        };
        assert_eq!(refused(text, ""), ("CreateProcessW", 216));
        assert_eq!(refused(&text.replace("text", "missing"), "").1, 2);
        for (program, arguments) in [(text, "a\0b"), ("", "")] {
            assert_eq!(refused(program, arguments).1, 87);
        }
    }
}
