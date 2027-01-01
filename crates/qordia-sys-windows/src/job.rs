//! Starting a program in a job object, which tells of it and of every program that it starts. Some
//! start another and end at once, so one process is not enough to tell whether an app still runs.

use core::ffi::c_void;
use core::ptr;
use std::env;
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;

use windows_sys::Win32::Foundation::ERROR_MORE_DATA;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_BREAKAWAY_OK,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicProcessIdList,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{
    CREATE_DEFAULT_ERROR_MODE, CREATE_NEW_CONSOLE, CREATE_SUSPENDED, CREATE_UNICODE_ENVIRONMENT,
    CreateProcessW, PROCESS_INFORMATION, ResumeThread, STARTUPINFOW, TerminateProcess,
};

use crate::error::{SysError, done};
use crate::wide::{bytes_of, wide};

/// How many processes of one job are told of. A job with more still runs.
const MOST: usize = 256;

/// A program, and every program that it started, unless that asked to be on its own. Dropping it ends
/// none of them.
#[derive(Debug)]
pub struct Job(OwnedHandle);

impl Job {
    /// Starts the program at the path `program`, in its own folder, with a line of `arguments` that it
    /// splits itself. It gets none of this process's handles, and a console of its own if it needs one.
    /// It gets this process's environment, but for the variables that `changes` name, each with its new
    /// value or with none.
    ///
    /// # Errors
    ///
    /// [`SysError`] when Windows does not start it, such as 740 when it runs only as an administrator.
    pub fn start(
        program: &str,
        arguments: &str,
        changes: &[(&str, Option<&str>)],
    ) -> Result<Self, SysError> {
        let job = Self::new()?;
        let started = Suspended::start(program, &line_of(program, arguments), changes)?;
        if let Err(error) = job.take(&started).and_then(|()| started.resume()) {
            // It has run nothing, and never does if it cannot be ended.
            started.end();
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
    fn take(&self, started: &Suspended) -> Result<(), SysError> {
        let process = started.process.as_raw_handle();
        // SAFETY: both handles are open for as long as their owners, which are borrowed.
        let taken = unsafe { AssignProcessToJobObject(self.0.as_raw_handle(), process) };
        done(taken, "AssignProcessToJobObject")
    }
}

/// A program that has started and run nothing yet. winsafe's `CreateProcess` frees the environment that
/// it is given before Windows reads it, so this does without.
struct Suspended {
    process: OwnedHandle,
    thread: OwnedHandle,
}

impl Suspended {
    #[allow(unsafe_code)]
    fn start(
        program: &str,
        line: &str,
        changes: &[(&str, Option<&str>)],
    ) -> Result<Self, SysError> {
        const CALL: &str = "CreateProcessW";
        let folder = Path::new(program).parent().and_then(Path::to_str);
        let all = folder.and_then(|it| Some((wide(program)?, wide(line)?, wide(it)?)));
        let environment = environment(changes);
        let Some(((program, mut line, folder), environment)) = all.zip(environment) else {
            return Err(SysError::nul(CALL));
        };
        let how = CREATE_SUSPENDED
            | CREATE_NEW_CONSOLE
            | CREATE_DEFAULT_ERROR_MODE
            | CREATE_UNICODE_ENVIRONMENT;
        let look = STARTUPINFOW {
            cb: bytes_of::<STARTUPINFOW>(),
            ..STARTUPINFOW::default()
        };
        let mut started = PROCESS_INFORMATION::default();
        // The program is named apart from its line, so that Windows never looks for it elsewhere.
        // SAFETY: every pointer is null or to something that lives until the call returns: strings that
        // each end in a NUL, of which Windows may write in the line, the environment as it reads one,
        // `look` with its size, and room for what it tells.
        let gave = unsafe {
            CreateProcessW(
                program.as_ptr(),
                line.as_mut_ptr(),
                ptr::null(),
                ptr::null(),
                0,
                how,
                environment.as_ptr().cast(),
                folder.as_ptr(),
                &raw const look,
                &raw mut started,
            )
        };
        done(gave, CALL)?;
        // SAFETY: Windows gave both handles just now, and nothing else closes them.
        let [process, thread] = [started.hProcess, started.hThread]
            .map(|handle| unsafe { OwnedHandle::from_raw_handle(handle) });
        Ok(Self { process, thread })
    }

    #[allow(unsafe_code)]
    fn resume(&self) -> Result<(), SysError> {
        // SAFETY: the handle is ours, and the call takes no pointer.
        let was = unsafe { ResumeThread(self.thread.as_raw_handle()) };
        if was == u32::MAX {
            return Err(SysError::last("ResumeThread"));
        }
        Ok(())
    }

    #[allow(unsafe_code)]
    fn end(&self) {
        // SAFETY: the handle is ours, and the call takes no pointer.
        unsafe { TerminateProcess(self.process.as_raw_handle(), 1) };
    }
}

/// This process's variables with `changes` made, as Windows takes them: `name=value`, sorted by name
/// whatever its case, each with a NUL after it, and at the end two more, as it needs if there is no
/// variable. `None` when a change holds a NUL.
fn environment(changes: &[(&str, Option<&str>)]) -> Option<Vec<u16>> {
    let replaced = |name: &OsStr| {
        let mut changes = changes.iter();
        changes.any(|(other, _)| name.eq_ignore_ascii_case(other))
    };
    let kept = env::vars_os().filter(|(name, _)| !replaced(name));
    let given = changes.iter();
    let given = given.filter_map(|(name, value)| Some(((*name).into(), (*value)?.into())));
    let mut variables: Vec<(OsString, OsString)> = kept.chain(given).collect();
    variables.sort_by_cached_key(|(name, _)| name.to_string_lossy().to_uppercase());
    let mut block = Vec::new();
    for (name, value) in &variables {
        let named = name.encode_wide().chain([u16::from(b'=')]);
        let whole: Vec<u16> = named.chain(value.encode_wide()).collect();
        if whole.contains(&0) {
            return None;
        }
        block.extend(whole);
        block.push(0);
    }
    block.extend([0, 0]);
    Some(block)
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
        let job = Job::start(program.to_str().unwrap(), AS_PROGRAM, &[]).unwrap();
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

    /// Not a test: writes what its variables are to the file that one of them names.
    #[test]
    #[ignore = "the test below starts it"]
    fn as_a_program_that_tells() {
        let all = env::vars().map(|(name, value)| [name, value].join("="));
        let told = all.collect::<Vec<_>>().join("\n");
        std::fs::write(env::var("QORDIA_TEST_TELLS").unwrap(), told).unwrap();
    }

    #[test]
    fn a_program_gets_this_ones_variables_with_the_changes() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("told.txt");
        let changes = [
            ("QORDIA_TEST_TELLS", file.to_str()),
            ("QORDIA_TEST_WIDE", Some("東京 = a;b")),
            ("QORDIA_TEST_NONE", None),
            // Cargo sets it, and a name is the same in any case.
            ("cargo_pkg_name", None),
            ("Cargo_Pkg_Version", Some("new")),
        ];
        let program = env::current_exe().unwrap();
        let tells = "--exact job::tests::as_a_program_that_tells --ignored";
        let job = Job::start(program.to_str().unwrap(), tells, &changes).unwrap();
        wait_until(|| job.processes().unwrap().is_empty());
        let told = std::fs::read_to_string(&file).unwrap();
        let value = |name: &str| {
            let mut lines = told.lines().filter_map(|line| line.split_once('='));
            let named = lines.find(|(it, _)| it.eq_ignore_ascii_case(name));
            named.map(|(_, value)| value.to_owned())
        };
        assert_eq!(value("QORDIA_TEST_WIDE").as_deref(), Some("東京 = a;b"));
        assert_eq!(value("QORDIA_TEST_NONE"), None);
        assert_eq!(value("CARGO_PKG_NAME"), None);
        assert_eq!(value("CARGO_PKG_VERSION").as_deref(), Some("new"));
        assert_eq!(value("PATH"), env::var("PATH").ok());
        assert_eq!(environment(&[("a", Some("b\0c"))]), None);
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
            let error = Job::start(program, arguments, &[]).unwrap_err();
            (error.call, error.code)
        };
        assert_eq!(refused(text, ""), ("CreateProcessW", 216));
        assert_eq!(refused(&text.replace("text", "missing"), "").1, 2);
        for (program, arguments) in [(text, "a\0b"), ("", "")] {
            assert_eq!(refused(program, arguments).1, 87);
        }
    }
}
