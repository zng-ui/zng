#![cfg(feature = "setup")]

//! Widgets for setup UI and a service for implementing it.
//!
//! The [`SETUP`] service manages running setup operations. Operations are
//! composed of [`task::SetupTask`] that are the building blocks of installing, updating
//! and uninstalling an app or resource on the operating system. To start, a list of
//! tasks is grouped into an [`InstallConfig`] that runs in [`SETUP.install`].
//!
//! The [`SetupWizard!`] widget can be used together with [`page`] builders to create the
//! classic Windows setup experience. Usually the wizard starts with a set of config pages,
//! once these pages are finished an [`InstallConfig`] is built and started, the set of pages
//! is replaced with a progress page, once the operation is done the pages are replaced again
//! with a a results page.
//!
//! Note that the wizard widget is not required, a completely custom UI could also build an [`InstallConfig`],
//! the [`SETUP`] service has no connection with what UI is using it, it can even be operated from a command
//! line interface (CLI) in a headless app.
//!
//! Note that this module is only tested on Windows, it should work in other operating systems, some
//! tasks make a minimal effort to be cross platform, but Windows is the only OS without a standard way
//! of installing apps, so it is the focus of this API.
//!
//! # SFX Setup
//!
//! The `cargo zng res --tool sfx` tool can be used to build a self-extracting executable
//! that extracts and runs a setup program implemented using this module. The examples that follow
//! show how to implement a setup app in the same executable as the app that will be installed.
//!
//! The reasons for implementing on the same executable are:
//!
//! * Reduced payload size. All the heavy dependencies like the renderer are shared with the setup app.
//! * Consistent visual identity. Any themes applied to the app are naturally used in the setup app.
//! * Shared config. Settings like language preference selected during setup naturally apply to the installed app.
//! * Shared metadata. The [`zng::env::about`] metadata is used by default in [`SetupWizard!`] pages.
//!
//! ## Pack
//!
//! Before implementing the setup app lets overview how the `cargo zng res` command will be used to package
//! it and the rest of the app data in a single setup executable.
//!
//! The `pack/windows/my-app-setup.exe 'sfxf` file:
//!
//! ```toml
//! [sfx]
//! run = "target/release/my-app.exe"
//!
//! [[data]]
//! name = "data"
//! compress = "zstd"
//! file = "target/pack/windows/setup/data.tar"
//! ```
//!
//! The command `cargo zng res --pack "pack/windows" "target/pack/windows"` will generate a `target/pack/windows/my-app-setup.exe`
//! file that contains the executable and data, both compressed. Note that the data is pre-packed into a `tar`, this can be
//! done using the ` 'tar` tool, outside of the scope of this example.
//!
//! When the `my-app-setup.exe` runs it extracts the `my-app.exe` and runs it with the `SFX_ARGS` environment variable set.
//! Inside the `my-app.exe` this variable causes the setup app to run, instead of the normal app.
//!
//! The `my-app.exe` will run from a temp dir, without any accompanying files. It must use the `SFX_ARGS` to call
//! the `my-app-setup.exe` in server mode to read any extra file it requires to run, and also to extract the install
//! payload.
//!
//! Call `cargo zng res --tool sfx` to read detailed docs about this tool.
//!
//! ## Setup App
//!
//! In this example the setup app is implemented on the same crate as the installed app.
//!
//! ```
//! # mod demo_no_run {
//! use zng::prelude::*;
//!
//! fn main() {
//!     zng::env::init!();
//!
//!     // if "SFX_ARGS" is set intercept and run setup app
//!     #[cfg(windows)]
//!     windows_setup::setup_main();
//!     // if not, run normal app
//!     app_main();
//! }
//!
//! #[cfg(windows)]
//! mod windows_setup {
//!     use std::path::PathBuf;
//!     use zng::prelude::*;
//!     use zng::setup::{task as setup_task, *};
//!
//!     pub fn setup_main() {
//!         install_main();
//!         uninstall_main();
//!     }
//!
//!     fn install_main() {
//!         // connect if a valid SFX_ARGS is set.
//!         let sfx = match SfxClient::connect_blocking() {
//!             Ok(c) => c,
//!             Err(e) => return assert!(e.is_no_sfx(), "{e}"),
//!         };
//!
//!         // basic CLI parsing
//!         let destination = match sfx.sfx_args().get(1) {
//!             Some(d) => PathBuf::from(d.clone()),
//!             // print CLI help, SFX replicates all stdout/err
//!             None => return println!("{} DESTINATION", sfx.sfx_args()[0]),
//!         };
//!
//!         let mut app = APP.defaults().run_headless(false);
//!         app.run_task(async move {
//!             // define install operation
//!             let mut install_cfg = InstallConfig::new();
//!
//!             // first task, extract TAR read from SFX
//!             let extract_cfg = setup_task::ExtractTarConfig::from_sfx(sfx.read_deferred("data"), destination.clone());
//!             install_cfg.push::<setup_task::ExtractTar>("extract", extract_cfg);
//!
//!             // second task, copy installer exe because it is the app exe too
//!             let app_exe = destination.join("bin/my-app.exe");
//!             let copy_exe_cfg = setup_task::CopyCurrentExeConfig::new(app_exe.clone());
//!             install_cfg.push::<setup_task::CopyCurrentExe>("", copy_exe_cfg);
//!
//!             // third task, register app exe as self uninstaller
//!             let register_cfg = setup_task::RegisterUninstallerConfig::new_su(app_exe, destination);
//!             install_cfg.push::<setup_task::RegisterUninstaller>("", register_cfg);
//!
//!             // install and save uninstaller data
//!             SETUP.install_save(install_cfg, None).wait_rsp().await.unwrap();
//!         });
//!
//!         zng::env::exit(0);
//!     }
//!
//!     fn uninstall_main() {
//!         // gets if is running from a temporary uninstaller copy
//!         let su = match SelfUninstallArgs::parse() {
//!             Some(su) => su,
//!             None => return,
//!         };
//!
//!         let mut app = APP.defaults().run_headless(false);
//!         app.run_task(async move {
//!             // SETUP.register_task_type(..); // register any custom setup task
//!
//!             // load `UninstallConfig` and run uninstall
//!             SETUP.uninstall_load(su.install_location().to_path_buf()).wait_rsp().await.unwrap();
//!         });
//!
//!         zng::env::exit(0);
//!     }
//! }
//! # fn app_main() { }
//! # }
//! ```
//!
//! In the example above a headless app is used to run a very simple install operation configured directly
//! from CLI. In a full setup app both CLI and UI modes should be provided, with a CLI parsed by something
//! more robust like [`clap::Parser::parse_from`].
//!
//! The following example shows a [`SetupWizard!`] that does the same simple install operation, configured
//! by the user using a GUI.
//!
//! ```
//! # use zng::prelude::*;
//! # use zng::setup::{task as setup_task, *};
//! # use zng::wizard::WIZARD;
//! # fn same_install_cfg() -> InstallConfig {
//! # InstallConfig::new()
//! # }
//! # fn demo(sfx: SfxClient) -> UiNode {
//! let destination_page = page::InstallDirPage::new();
//! let destination = destination_page.install_dir.clone();
//! SetupWizard! {
//!     // Set window title from page
//!     get_title = WINDOW.vars().title();
//!
//!     pages = vec![page::WelcomePage::new("").build(), destination_page.build()];
//!     setup_op = SetupOp::Install;
//!
//!     on_begin = async_hn!(destination, sfx, |args| {
//!         args.propagation.stop();
//!
//!         // define install operation
//!         let install_cfg = same_install_cfg();
//!
//!         // begin install
//!         let r = SETUP.install(install_cfg, None);
//!
//!         // go to progress page, wizard cannot back to `pages` after this call
//!         WIZARD.selected_page().set(page::StatusPage::new().build());
//!
//!         // wait install
//!         let uninstall_cfg = r.wait_rsp().await.unwrap();
//!
//!         // go to finish page
//!         WIZARD.selected_page().set(page::FinishPage::new().build());
//!     });
//! }
//! # }
//! ```
//!
//! [`SETUP.install`]: SETUP::install
//! [`SetupWizard!`]: struct@SetupWizard
//! [`clap::Parser::parse_from`]: https://docs.rs/clap/latest/clap/trait.Parser.html#method.parse_from
//!
//! ### Self Uninstall
//!
//! On uninstall the app executable needs to run as a setup app again, this time as an uninstaller. Because the
//! app executable also needs to be removed it first copies itself to a temp dir, runs that copy as the uninstaller,
//! running is a way that causes the uninstaller exe to also be removed once the process exits.
//!
//! This entire dance happens automatically if you use `RegisterUninstallerConfig::new_su` to register the uninstaller.
//! Compiling with setup feature generates an `on_process_start!` handler that intercepts the uninstall request, creates
//! the temporary copy and runs it.
//!
//! The [`SelfUninstallArgs::parse`] is `Some(_)` when the process is running as an uninstall setup.
//!
//! # Full API
//!
//! See [`zng_ext_setup`] and [`zng_wgt_setup`] for the full API.

pub use zng_wgt_setup::{APP_ID_VAR, APP_NAME_VAR, APP_ORG_VAR, APP_VERSION_VAR, SETUP_OP_VAR, SetupOp, SetupWizard};

pub use zng_ext_setup::{
    InstallConfig, PreparedInstallConfig, SETUP, SelfUninstallArgs, SetupError, SetupErrorState, SetupOpStatus, SetupStatus, SfxClient,
    SfxDataInfo, SfxError, UninstallConfig, exit_code,
};

/// Common setup tasks and custom task API.
///
/// Setup tasks can be instantiated with [`InstallConfig::push`], usually after configuration
/// is collected using a [`SetupWizard!`] or CLI.
///
/// [`SetupWizard!`]: struct@SetupWizard
///
/// # Full API
///
/// See [`zng_ext_setup::task`] for the full API.
pub mod task {
    pub use zng_ext_setup::task::{
        CopyCurrentExe, CopyCurrentExeConfig, ElevatedWorker, ExtractTar, ExtractTarConfig, RunElevatedArgs, SetupTask, SetupTaskError,
        TaskTypeId, hint_path_requires_elevation,
    };

    #[cfg(windows)]
    pub use zng_ext_setup::task::{RegisterFileTypes, RegisterFileTypesConfig, RegisterUninstaller, RegisterUninstallerConfig};

    #[cfg(any(windows, target_os = "linux"))]
    pub use zng_ext_setup::task::{CreateShortcut, CreateShortcutConfig};
}

/// Common setup wizard pages.
///
/// The types in this module are builders for [`zng::wizard::Page`] instances that
/// can be used with [`SetupWizard!`].
///
/// [`SetupWizard!`]: struct@SetupWizard
///
/// # Full API
///
/// See [`zng_wgt_setup::page`] for the full API.
pub mod page {
    pub use zng_wgt_setup::page::{
        EulaPage, EulaTxt, FailedPage, FailedTaskInfoFnArgs, FinishAction, FinishPage, InstallDirPage, OptionalTask, OptionalTaskGroup,
        OptionalTasksPage, StatusPage, StatusTaskInfoFnArgs, TaskInfo, WelcomePage,
    };
}
