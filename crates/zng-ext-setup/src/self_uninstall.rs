use std::path::{Path, PathBuf};

use zng_txt::Txt;

#[cfg(any(windows, unix))]
zng_env::on_process_start!(|_| {
    if std::env::args().skip(1).any(|a| a.starts_with("--zng-self-uninstall-"))
        && let Ok(exe) = std::env::current_exe()
    {
        let mut args: Vec<_> = std::env::args().collect();
        args.pop();
        let args = args.join("\n");
        run_uninstaller(exe, args);
        zng_env::exit(0);
    }
});

/// Self uninstaller arguments.
#[non_exhaustive]
pub struct SelfUninstallArgs {
    args: Vec<Txt>,
    install_location: PathBuf,
    silent: bool,
}
impl SelfUninstallArgs {
    /// Get self uninstaller arguments if is running as an uninstaller.
    pub fn parse() -> Option<Self> {
        let mut out = Self {
            args: Vec::with_capacity(1),
            install_location: PathBuf::new(),
            silent: false,
        };

        let args = std::env::var("SELF_UNINSTALL_ARGS").ok()?;
        let mut args = args.lines();
        while let Some(arg) = args.next() {
            if let Some(arg) = arg.strip_prefix("--zng-self-uninstall-") {
                match arg {
                    "path" => {
                        let path = args.next()?;
                        out.install_location = path.into();
                    }
                    "silent" => out.silent = true,
                    _ => {}
                }
            } else {
                out.args.push(Txt::from_str(arg));
            }
        }

        Some(out)
    }

    /// Primary install location.
    ///
    /// This identifies the installation for [`SETUP.uninstall_load`].
    ///
    /// [`SETUP.uninstall_load`]: crate::SETUP::uninstall_load
    pub fn install_location(&self) -> &Path {
        &self.install_location
    }

    /// If the system requested a silent uninstall.
    ///
    /// If this is `true` no UI must present, not even error messages, a standard [`exit_code`]
    /// must be used to communicate uninstall status.
    ///
    /// [`exit_code`]: crate::exit_code
    pub fn silent(&self) -> bool {
        self.silent
    }

    /// Other arguments
    pub fn args(&self) -> &[Txt] {
        &self.args
    }
}
#[cfg(feature = "test_util")]
impl SelfUninstallArgs {
    /// Call this function before [`SelfUninstallArgs::parse`] to set fake data for testing.
    pub fn setup_test(install_location: PathBuf, silent: bool, args: Vec<Txt>) {
        let mut v = format!(
            "--zng-self-uninstall-path\n{}{}",
            install_location.display(),
            if silent { "\n--zng-self-uninstall-silent" } else { "" }
        );
        for arg in args {
            use std::fmt::Write as _;
            write!(&mut v, "\n{arg}").unwrap();
        }
        // SAFETY: This is only used within the same process
        unsafe { std::env::set_var("SELF_UNINSTALL_ARGS", v) };
    }
}

#[cfg(any(windows, unix))]
fn run_uninstaller(exe: PathBuf, args: String) {
    let file_name = exe.file_name();
    let file_name = file_name.unwrap().to_string_lossy();
    let mut temp_exe = std::env::temp_dir().join(format!("uninstall-{file_name}"));
    for i in 0..1000 {
        if !temp_exe.exists() {
            break;
        }
        temp_exe.set_file_name(format!("uninstall-{i}-{file_name}"));
    }
    if temp_exe.exists() {
        panic!("cannot copy uninstaller, all slots used");
    }

    std::fs::copy(exe, &temp_exe).expect("cannot copy uninstaller");

    spawn_temp(&temp_exe, &args).expect("cannot spawn uninstaller");
}

#[cfg(unix)]
use unix::spawn_detached_and_unlink as spawn_temp;
#[cfg(windows)]
use windows::spawn_detached_delete_on_close as spawn_temp;

#[cfg(windows)]
mod windows {
    use std::fs::OpenOptions;
    use std::io;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::{Command, Stdio};
    use std::thread;
    use std::time::Duration;
    use windows::Win32::Foundation::ERROR_SHARING_VIOLATION;
    use windows::Win32::Storage::FileSystem::{FILE_FLAG_DELETE_ON_CLOSE, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE};
    use windows::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, DETACHED_PROCESS};

    pub fn spawn_detached_delete_on_close(temp_exe: &Path, args: &str) -> io::Result<()> {
        let flags = (DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP).0;
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;

        let max_attempts = 20;
        let retry_delay = Duration::from_millis(25);

        // open with FILE_FLAG_DELETE_ON_CLOSE, retry if something locks the file (anti-virus can do this)
        let delete_handle = {
            let mut attempt = 0;
            loop {
                match OpenOptions::new()
                    .read(true)
                    .share_mode(share.0)
                    .custom_flags(FILE_FLAG_DELETE_ON_CLOSE.0)
                    .open(temp_exe)
                {
                    Ok(file) => break file,
                    Err(err) if is_sharing_violation(&err) && attempt < max_attempts => {
                        attempt += 1;
                        thread::sleep(retry_delay);
                    }
                    Err(err) => return Err(err),
                }
            }
        };

        // spawn, retry if something locks the file right before CreateProcessW
        let child = {
            let mut attempt = 0;
            loop {
                match Command::new(temp_exe)
                    .env("SELF_UNINSTALL_ARGS", args)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .creation_flags(flags)
                    .spawn()
                {
                    Ok(child) => break child,
                    Err(err) if is_sharing_violation(&err) && attempt < max_attempts => {
                        attempt += 1;
                        thread::sleep(retry_delay);
                    }
                    Err(err) => return Err(err),
                }
            }
        };

        // detach
        drop(child);
        drop(delete_handle);

        Ok(())
    }

    fn is_sharing_violation(err: &io::Error) -> bool {
        err.raw_os_error() == Some(ERROR_SHARING_VIOLATION.0 as i32)
    }
}

#[cfg(unix)]
mod unix {
    use std::fs::{self, Permissions};
    use std::io;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::process::CommandExt;
    use std::path::Path;
    use std::process::{Command, Stdio};

    pub fn spawn_detached_and_unlink(temp_exe: &Path, args: &str) -> io::Result<()> {
        fs::set_permissions(temp_exe, Permissions::from_mode(0o755))?;

        let child = unsafe {
            Command::new(temp_exe)
                .env("SELF_UNINSTALL_ARGS", args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .pre_exec(|| {
                    if libc::setsid() == -1 {
                        return Err(io::Error::last_os_error());
                    }
                    Ok(())
                })
                .spawn()?
        };

        drop(child);

        fs::remove_file(temp_exe)?;

        Ok(())
    }
}
