#![cfg(windows)]

use std::fmt::Write as _;
use std::sync::Arc;
use std::{fmt, path::PathBuf};

use zng_txt::{ToTxt as _, Txt};
use zng_unit::ByteLength;

use crate::task::{InstallTaskError, SetupTaskError, escape_arg, path_utf8};

/// Setup task that register an uninstaller for the app on Windows.
pub enum RegisterUninstaller {}

/// Config for [`RegisterUninstaller`].
#[non_exhaustive]
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct RegisterUninstallerConfig {
    /// Register file associations for all users on the local machine.
    ///
    /// If enabled setup must run as administrator.
    ///
    /// Enabled by default.
    pub all_users: bool,

    /// Globally unique ID of the app.
    ///
    /// This must be the same ID as previous versions if the installer is updating.
    ///
    /// This does not need to be the same ID used to identify the app in shell services like notifications,
    /// but it is strongly recommended the app uses an unified ID, in the reverse-DNS style. Only use a different ID
    /// if the app was already deployed with another setup builder that generated a GUID.
    ///
    /// # Default
    ///
    /// If this is empty the [`zng::env::About::app_id`] value is used. Note that this is only valid
    /// if the setup app is defined on the same app executable.
    ///
    /// [`zng::env::About::app_id`]: zng_env::About::app_id
    pub app_id: Txt,

    /// Uninstaller executable.
    ///
    /// Must be an absolute path.
    pub uninstaller: PathBuf,
    /// Arguments for the `uninstaller` that can show a GUI.
    pub args: Vec<Txt>,
    /// Arguments for the `uninstaller` to run without showing any GUI.
    ///
    /// Note that this replaces `args` when running in silent mode. Any common args
    /// between GUI and silent must be duplicated here.
    pub silent_args: Vec<Txt>,

    /// Modify/repair installer executable.
    ///
    /// This is an optional GUI that instructs the user on how to modify or repair the installation,
    /// it does not need to be the entire installer, can be something that downloads the installer.
    ///
    /// Must be an absolute path.
    pub modify_installer: Option<PathBuf>,
    /// Arguments for the `modify_installer` executable.
    pub modify_args: Vec<Txt>,

    /// App display name.
    ///
    /// # Default
    ///
    /// If this is empty the [`zng::env::About::app`] value is used. Note that this is only valid
    /// if the setup app is defined on the same app executable.
    ///
    /// [`zng::env::About::app`]: zng_env::About::app
    pub app: Txt,
    /// App display version.
    ///
    /// # Default
    ///
    /// If this is empty the [`zng::env::About::version`] value is used. Note that this is only valid
    /// if the setup app is defined on the same app executable.
    ///
    /// [`zng::env::About::version`]: zng_env::About::version
    pub version: Txt,
    /// Path to the executable that defines the app icon.
    ///
    /// # Default
    ///
    /// If this is empty the `uninstaller` executable is used.
    pub icon: PathBuf,
    /// Primary install location.
    ///
    /// Must be an absolute path.
    pub install_location: PathBuf,
    /// Estimated sum total of the files installed.
    ///
    /// # Default
    ///
    /// If this is `0` no estimated size is registered. If this is grater than `u32::MAX` no
    /// estimated size is registered too, due to limitation on Windows API.
    pub estimated_size: ByteLength,
}
impl RegisterUninstallerConfig {
    /// New with minimal required info.
    ///
    /// Note that `app_id` and other metadata are copied from the `zng::env::about()`. This
    /// is only valid if the setup app is implemented on the same app executable.
    pub fn new(uninstaller: PathBuf, args: Vec<Txt>, silent_args: Vec<Txt>, install_location: PathBuf) -> Self {
        Self {
            all_users: true,
            uninstaller,
            args,
            silent_args,
            modify_installer: None,
            modify_args: vec![],
            install_location,
            app_id: Txt::default(),
            app: Txt::default(),
            version: Txt::default(),
            icon: PathBuf::new(),
            estimated_size: ByteLength(0),
        }
    }

    /// New with standard args that cause [`SelfUninstallArgs`] to run the app in uninstaller mode.
    ///
    /// The `args` and `silent_args` args are set with args that signal the [`SelfUninstallArgs`] process handler. This
    /// is required because Windows only allows registering args for uninstallers, no env vars or other signaling
    /// is possible. You can push extra custom args, but do not clear those fields.
    ///
    /// [`SelfUninstallArgs`]: crate::SelfUninstallArgs
    pub fn new_su(app_exe: PathBuf, install_location: PathBuf) -> Self {
        let args = vec!["--zng-self-uninstall-path".into(), install_location.display().to_txt()];
        let mut silent_args = args.clone();
        silent_args.push("--zng-self-uninstall-silent".into());
        Self::new(app_exe, args, silent_args, install_location)
    }
}

#[doc(hidden)]
#[derive(Debug, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
pub struct PrepareInstallData {
    update: Option<RegisterUninstallerInstallData>,

    all_users: bool,

    app_id: Txt,
    uninstall: String,
    quiet_uninstall: String,
    modify_install: Option<String>,

    display_name: Txt,
    display_version: Txt,

    icon: String,
    install_location: String,
    // KB
    estimated_size: u32,
}

/// Uninstall data for [`RegisterUninstaller`].
#[non_exhaustive]
#[derive(Debug, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
pub struct RegisterUninstallerInstallData {
    /// The resolved [`all_users`].
    ///
    /// [`all_users`]: RegisterUninstallerConfig::all_users
    pub all_users: bool,
    /// The resolved [`app_id`].
    ///
    /// [`app_id`]: RegisterUninstallerConfig::app_id
    pub app_id: Txt,
    /// The resolved [`version`].
    ///
    /// [`version`]: RegisterUninstallerConfig::version
    pub version: Txt,
}

impl super::SetupTask for RegisterUninstaller {
    type InstallConfig = RegisterUninstallerConfig;

    type PrepareInstall = PrepareInstallData;

    type Install = RegisterUninstallerInstallData;

    fn task_type_id() -> super::TaskTypeId {
        "zng-setup/RegisterUninstaller".into()
    }

    fn hint_install_elevates(args: &Self::InstallConfig) -> bool {
        args.all_users
    }

    async fn prepare_install(args: super::PrepareInstallArgs<Self>) -> Result<Self::PrepareInstall, SetupTaskError> {
        let d = args.config;

        // validate app_id, required, no leading/trailing spaces, no '\'
        let app_id = if d.app_id.is_empty() {
            zng_env::about().app_id.clone()
        } else {
            d.app_id
        };
        let app_id_trim = app_id.trim();
        if app_id_trim.is_empty() || app_id_trim.len() != app_id.len() || app_id.contains('\\') {
            #[derive(Debug)]
            struct InvalidAppId;
            impl fmt::Display for InvalidAppId {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    write!(f, "invalid app_id")
                }
            }
            impl std::error::Error for InvalidAppId {}
            return Err(SetupTaskError::other(InvalidAppId));
        }

        // validate paths
        for (name, path) in [("uninstaller", &d.uninstaller), ("install_location", &d.install_location)] {
            if !path.exists() {
                #[derive(Debug)]
                struct InvalidPath(&'static str);
                impl fmt::Display for InvalidPath {
                    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        write!(f, "invalid {}, must be absolute path", self.0)
                    }
                }
                impl std::error::Error for InvalidPath {}
                return Err(SetupTaskError::other(InvalidPath(name)));
            }
        }

        let uninstaller = escape_arg(&path_utf8(d.uninstaller)?).into_owned();

        let modify_installer = match d.modify_installer {
            Some(p) => Some(escape_arg(&path_utf8(p)?).into_owned()),
            None => None,
        };

        let display_name = if d.app.is_empty() { zng_env::about().app.clone() } else { d.app };
        let display_version = if d.version.is_empty() {
            zng_env::about().version.to_txt()
        } else {
            d.version
        };
        let icon = if d.icon.as_os_str().is_empty() {
            uninstaller.clone()
        } else {
            path_utf8(d.icon)?
        };

        fn cmd(mut exe: String, args: Vec<Txt>) -> String {
            for arg in args {
                write!(&mut exe, " {}", escape_arg(&arg)).unwrap();
            }
            exe
        }
        Ok(PrepareInstallData {
            all_users: d.all_users,
            update: args.update,
            app_id,
            uninstall: cmd(uninstaller.clone(), d.args),
            quiet_uninstall: cmd(uninstaller, d.silent_args),
            modify_install: modify_installer.map(|p| cmd(p, d.modify_args)),
            display_name,
            display_version,
            icon,
            install_location: path_utf8(d.install_location)?,
            estimated_size: {
                let kb = d.estimated_size.kilos();
                if kb > u32::MAX as f64 { 0 } else { kb as u32 }
            },
        })
    }

    async fn install(args: super::InstallArgs<Self>) -> Result<Self::Install, InstallTaskError<Self::Install>> {
        fn register(d: &PrepareInstallData) -> windows_registry::Result<()> {
            let key = if d.all_users {
                windows_registry::LOCAL_MACHINE
            } else {
                windows_registry::CURRENT_USER
            }
            .create(format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{}", d.app_id))?;
            key.set_string("UninstallString", &d.uninstall)?;
            key.set_string("QuietUninstallString", &d.quiet_uninstall)?;
            key.set_string("DisplayName", &d.display_name)?;
            if !d.display_version.is_empty() {
                key.set_string("DisplayVersion", &d.display_version)?;
            }
            if d.estimated_size > 0 {
                key.set_u32("EstimatedSize", d.estimated_size)?;
            }

            match &d.modify_install {
                Some(c) => key.set_string("ModifyPath", c)?,
                None => key.set_u32("NoModify", 1)?,
            }

            // legacy, not present in Windows 10/11 UI, modify also repairs
            key.set_u32("NoRepair", 1)?;

            Ok(())
        }

        let mut errors = vec![];

        // if changed ID and is updating remove previous key
        if let Some(u) = &args.data.update
            && u.app_id != args.data.app_id
            && let Err(e) = {
                let app_id = u.app_id.clone();
                let all_users = u.all_users;
                zng_task::wait(move || unregister(&app_id, all_users)).await
            }
        {
            match e {
                SetupTaskError::Other(e) => errors = e,
                _ => unreachable!(),
            }
        }

        let data = RegisterUninstallerInstallData {
            all_users: args.data.all_users,
            app_id: args.data.app_id.clone(),
            version: args.data.display_version.clone(),
        };
        if let Err(e) = zng_task::wait(move || register(&args.data)).await {
            errors.push(Arc::new(e));
            return Err(InstallTaskError {
                error: SetupTaskError::Other(errors),
                // key might not actually exist, but this indicates that
                // the failed install can be uninstalled and `uninstall` does not error
                // if the key is not found.
                clean_data: Some(data),
            });
        }
        Ok(data)
    }

    async fn cancel_install(_: super::CancelInstallArgs<Self>) -> Result<(), SetupTaskError> {
        Ok(())
    }

    async fn validate_uninstall(args: super::ValidateUninstallArgs<Self>) -> Result<Self::Install, SetupTaskError> {
        Ok(args.data)
    }

    async fn uninstall(args: super::UninstallArgs<Self>) -> Result<(), SetupTaskError> {
        zng_task::wait(move || unregister(&args.data.app_id, args.data.all_users)).await
    }
}

fn unregister(app_id: &str, all_users: bool) -> Result<(), SetupTaskError> {
    const ERROR_FILE_NOT_FOUND: i32 = 2;
    let key = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{app_id}");
    if let Err(e) = if all_users {
        windows_registry::LOCAL_MACHINE
    } else {
        windows_registry::CURRENT_USER
    }
    .remove_tree(&key)
        && e.code().0 != ERROR_FILE_NOT_FOUND
    {
        return Err(SetupTaskError::other(e));
    }
    Ok(())
}
