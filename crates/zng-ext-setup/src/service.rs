#![allow(clippy::result_large_err)]
#![cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(unused))]

use core::fmt;
use std::{
    collections::VecDeque,
    io::Write,
    pin::Pin,
    sync::{Arc, SyncView},
};

use zng_app::{event::app_local, update::UPDATES};
use zng_clone_move::clmv;
use zng_ext_config::RawConfigValue;
use zng_task::Progress;
use zng_txt::Txt;
use zng_var::{AnyVarValue, IntoVar, ResponderVar, ResponseVar, Var, VarEq, VarValue, const_var, response_var, var};

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
use zng_task::process::is_elevated;
#[cfg(any(target_os = "android", target_arch = "wasm32"))]
fn is_elevated() -> std::io::Result<bool> {
    Ok(false)
}

use crate::{
    exit_code,
    task::{SetupTask, SetupTaskError, SetupTaskType, TaskTypeId},
};

/// Setup service.
///
/// This service runs [install] and [uninstall] operations sequentially. Operations
/// start once the current app update finishes and there are no other running operations.
///
/// [install]:  Self::install
/// [uninstall]:  Self::uninstall
pub struct SETUP;

impl SETUP {
    /// Gets if (prepare_)install operations will request elevation (admin/root rights) before starting.
    ///
    /// Note that custom tasks may request elevation mid operation too, that is not covered by this method,
    /// but generally tasks will [hint] the requirement before they start.
    ///
    /// [hint]: SetupTask::hint_install_elevates
    pub fn install_elevates(&self, config: &InstallConfig) -> bool {
        for (t, c) in &config.cfg {
            if (t.hint_install_elevates)(c) {
                return true;
            }
        }
        false
    }

    /// Enqueue a new install operation for .
    ///
    /// Thill will [`install`] and [`save`] uninstall data to an standard path.
    ///
    /// The uninstall data is saved to [`default_su_path`], the location is retrieved from
    /// the `RegisterUninstaller` data on Windows or [`ExtractTar`] data on Unix, install fails if the location cannot be retrieved
    /// from `config`.
    ///
    /// Returns a response var that updates once with the result of the operation. If
    /// successful the result is the extracted `install_location` that can be used with [`uninstall_load`].
    ///
    /// The install data is saved on success or in case the installation fails with [`SetupErrorState::PartialInstall`].
    ///
    /// [`install`]: Self::install
    /// [`save`]: UninstallConfig::save
    /// [`ExtractTar`]: crate::task::ExtractTar
    /// [`uninstall_load`]: Self::uninstall_load
    /// [`default_su_path`]: Self::default_su_path
    #[cfg(feature = "save")]
    pub fn install_save(
        &self,
        config: InstallConfig,
        update: Option<UninstallConfig>,
    ) -> ResponseVar<Result<std::path::PathBuf, SetupError>> {
        let (r, rsp) = response_var();
        UPDATES.once_update("install_save", move || {
            SETUP_SV.write().run(async move { install_save(config, update).await }, r);
        });
        rsp
    }

    /// Enqueue a new install operation.
    ///
    /// This will [prepare] and [commit] an install.
    ///
    /// Returns a response var that updates once with the result of the operation. If
    /// successful an [`UninstallConfig`] is set, this data can be (de)serialized and used
    /// with [`uninstall`].
    ///
    /// [prepare]: Self::prepare_install
    /// [commit]: Self::commit_install
    /// [`uninstall`]: Self::uninstall
    pub fn install(&self, config: InstallConfig, update: Option<UninstallConfig>) -> ResponseVar<Result<UninstallConfig, SetupError>> {
        let (r, rsp) = response_var();
        UPDATES.once_update("install", move || {
            SETUP_SV.write().run(async move { install(config, update).await }, r);
        });
        rsp
    }

    /// Enqueue a new prepare install operation.
    ///
    /// This will run all expensive install operations that can run without affecting the system or previous installs.
    /// One reason to run this step separate is to begin an update installation while the application is still running.
    ///
    /// If `update` is set the tasks will use it to find and patch/replace a previous install.
    ///
    /// Returns a response var that updates once with the result of the operation. If
    /// successful a [`PreparedInstallConfig`], this data can be (de)serialized and used with
    /// to [`commit_install`] or [`cancel_prepared`].
    ///
    /// [`commit_install`]: Self::commit_install
    /// [`cancel_prepared`]: Self::cancel_prepared
    pub fn prepare_install(
        &self,
        config: InstallConfig,
        update: Option<UninstallConfig>,
    ) -> ResponseVar<Result<PreparedInstallConfig, SetupError>> {
        let (r, rsp) = response_var();
        UPDATES.once_update("prepare_install", move || {
            SETUP_SV.write().run(async move { prepare_install(config, update).await }, r);
        });
        rsp
    }

    /// Enqueue a prepared install cancellation operation.
    ///
    /// Note that [`prepare_install`] will automatically cancel if requested. This method cancels
    /// a prepared install that already completed.
    ///
    /// [`prepare_install`]: Self::prepare_install
    pub fn cancel_prepared(&self, config: PreparedInstallConfig) -> ResponseVar<Result<(), SetupError>> {
        let (r, rsp) = response_var();
        UPDATES.once_update("cancel_prepared", move || {
            SETUP_SV.write().run(async move { cancel_prepared(config).await }, r);
        });
        rsp
    }

    /// Enqueue a new commit prepared install operation.
    ///
    /// This operation cannot be canceled once it starts, if cancel is requested while enqueued
    /// the [`cancel_prepared`] operation will run instead.
    ///
    /// Returns a response var that updates once with the result of the operation. If
    /// successful an [`UninstallConfig`], this data can be (de)serialized and used with
    /// to [`uninstall`].
    ///
    /// [`cancel_prepared`]: Self::cancel_prepared
    /// [`uninstall`]: Self::uninstall
    pub fn commit_install(&self, config: PreparedInstallConfig) -> ResponseVar<Result<UninstallConfig, SetupError>> {
        let (r, rsp) = response_var();
        UPDATES.once_update("commit_install", move || {
            SETUP_SV.write().run(async move { commit_install(config).await }, r);
        });
        rsp
    }

    /// Gets if (validate_)uninstall operations will request elevation (admin/root rights) before starting.
    ///
    /// Note that custom tasks may request elevation mid operation too, that is not covered by this method,
    /// but generally tasks that [elevated] during install will need it during uninstall.
    ///
    /// [elevated]: UninstallConfig::requires_elevation
    pub fn uninstall_elevates(&self, config: &UninstallConfig) -> bool {
        config.requires_elevation()
    }

    /// Gets if [`uninstall_load`] will require elevation when uninstalling from the given path.
    ///
    /// [`uninstall_load`]: Self::uninstall_load
    #[cfg(feature = "save")]
    pub fn uninstall_load_elevates(&self, install_location: std::path::PathBuf) -> ResponseVar<bool> {
        zng_task::respond(async move {
            let uninstall_file = SETUP.default_su_path(&install_location);
            if crate::task::hint_path_requires_elevation(&uninstall_file).unwrap_or(false) {
                return true;
            }
            if let Ok(cfg) = UninstallConfig::load(uninstall_file).await {
                return cfg.requires_elevation();
            }
            false
        })
    }

    /// Gets the [`app_id`] and [`version`] that will be uninstalled by [`uninstall_load`].
    ///
    /// [`app_id`]: crate::task::RegisterUninstallerInstallData::app_id
    /// [`version`]: crate::task::RegisterUninstallerInstallData::version
    /// [`uninstall_load`]: Self::uninstall_load
    #[cfg(all(feature = "save", windows))]
    pub fn uninstall_load_version(&self, install_location: std::path::PathBuf) -> ResponseVar<Option<(Txt, Txt)>> {
        zng_task::respond(async move {
            let uninstall_file = SETUP.default_su_path(&install_location);
            let cfg = UninstallConfig::load(uninstall_file).await.ok()?;
            let id = <crate::task::RegisterUninstaller as SetupTask>::task_type_id();
            let uninstall_cfg_i = cfg.tasks().iter().position(|(k, _)| k == &id)?;
            let install_data = cfg.cfg[uninstall_cfg_i].clone();
            let install_data: <crate::task::RegisterUninstaller as SetupTask>::Install = install_data.deserialize().ok()?;
            Some((install_data.app_id, install_data.version))
        })
    }

    /// Enqueue a new [`load`] of [`default_su_path`] followed by an [`uninstall`] operation.
    ///
    /// Loads uninstall data from .
    ///
    /// [`load`]: UninstallConfig::load
    /// [`uninstall`]: Self::uninstall
    /// [`default_su_path`]: Self::default_su_path
    #[cfg(feature = "save")]
    pub fn uninstall_load(&self, install_location: std::path::PathBuf) -> ResponseVar<Result<(), SetupError>> {
        let (r, rsp) = response_var();
        UPDATES.once_update("uninstall_load", move || {
            SETUP_SV.write().run(async move { uninstall_load(install_location).await }, r);
        });
        rsp
    }

    /// Enqueue a new uninstall operation.
    ///
    /// This will quickly [validate] the installation and uninstall. During uninstall
    /// the operation cannot be canceled.
    ///
    /// Returns a response var that updates once with the result of the operation.
    ///
    /// [validate]: Self::validate_uninstall
    pub fn uninstall(&self, config: UninstallConfig) -> ResponseVar<Result<(), SetupError>> {
        let (r, rsp) = response_var();
        UPDATES.once_update("uninstall", move || {
            SETUP_SV.write().run(async move { uninstall(config).await }, r);
        });
        rsp
    }

    /// Enqueue a new validate uninstall config operation.
    ///
    /// This will verify that the uninstall config can still be used to [`uninstall`].
    ///
    /// Returns a response var that updates once with the result of the operation. If
    /// successful the config data is returned, potentially corrected if recoverable issues where found.
    ///
    /// [`uninstall`]: Self::uninstall
    pub fn validate_uninstall(&self, config: UninstallConfig) -> ResponseVar<Result<UninstallConfig, SetupError>> {
        let (r, rsp) = response_var();
        UPDATES.once_update("validate_uninstall", move || {
            SETUP_SV.write().run(async move { validate_uninstall(config).await }, r);
        });
        rsp
    }

    /// Status of running operation.
    pub fn status(&self) -> Var<SetupStatus> {
        SETUP_SV.read().status.read_only()
    }

    /// Register a custom task type.
    ///
    /// Custom tasks must declare a process start handler to register the type.
    ///
    /// ```
    /// # macro_rules! demo { () => {
    /// on_process_start!(|a| {
    ///     zng_app::APP.on_init(hn!(|a| {
    ///         SETUP.register_task_type::<FooTask>();
    ///     }));
    /// });
    /// # }}
    /// ```
    ///
    /// This is required because elevated requests runs on a worker process headless app,
    /// so the task must be registered for all apps.
    pub fn register_task_type<T: SetupTask>(&self) {
        self.register_task_type_impl(SetupTaskType::new::<T>());
    }
    fn register_task_type_impl(&self, t: SetupTaskType) {
        UPDATES.once_update("register_task_type", move || {
            let mut sv = SETUP_SV.write();
            let id = (t.task_type_id)();
            if let Some(e) = sv.task_types.iter_mut().find(|t| (t.task_type_id)() == id) {
                tracing::debug!("{id:?} was already registered, replaced");
                *e = t;
            } else {
                sv.task_types.push(t);
                tracing::trace!("registered {id:?}");
            }
        });
    }

    /// Get the default file path for the self uninstaller config.
    ///
    /// This is `$install_location/uninstall.bin`.
    pub fn default_su_path(&self, install_location: &std::path::Path) -> std::path::PathBuf {
        install_location.join("uninstall.bin")
    }

    #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
    async fn spawn_elevated_worker(&self) -> Result<(), SetupTaskError> {
        let signal = {
            let sv = SETUP_SV.read();
            match &sv.elevated_worker {
                ElevatedWorkerState::None => None,
                ElevatedWorkerState::Spawning(s) => Some(s.clone()),
                ElevatedWorkerState::Running(_) => return Ok(()),
                ElevatedWorkerState::SpawnError(e) => return Err(e.clone()),
            }
        };
        if let Some(s) = signal {
            s.await;
            let sv = SETUP_SV.read();
            match &sv.elevated_worker {
                ElevatedWorkerState::SpawnError(e) => Err(e.clone()),
                ElevatedWorkerState::Running(_) => Ok(()),
                ElevatedWorkerState::Spawning(_) | ElevatedWorkerState::None => unreachable!(),
            }
        } else {
            let raced = {
                let mut sv = SETUP_SV.write();
                match &sv.elevated_worker {
                    ElevatedWorkerState::None => {
                        sv.elevated_worker = ElevatedWorkerState::Spawning(zng_task::SignalOnce::new());
                        false
                    }
                    _ => true, // other request raced between first read lock and this
                }
            };
            if raced {
                return Box::pin(SETUP.spawn_elevated_worker()).await;
            }

            let (state, result) = match crate::task::elevated_worker::app_spawn().await {
                Ok(w) => (ElevatedWorkerState::Running(w), Ok(())),
                Err(e) => {
                    let e = SetupTaskError::io(std::env::current_exe().unwrap_or_default(), e);
                    (ElevatedWorkerState::SpawnError(e.clone()), Err(e))
                }
            };
            let mut sv = SETUP_SV.write();
            match std::mem::replace(&mut sv.elevated_worker, state) {
                ElevatedWorkerState::Spawning(s) => s.set(),
                ElevatedWorkerState::None | ElevatedWorkerState::Running(_) | ElevatedWorkerState::SpawnError(_) => unreachable!(),
            }
            result
        }
    }

    #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
    async fn with_elevated_worker<R>(&self, f: impl FnOnce(&mut crate::task::elevated_worker::Client) -> R) -> Result<R, SetupTaskError> {
        self.spawn_elevated_worker().await?;
        match &mut SETUP_SV.write().elevated_worker {
            ElevatedWorkerState::Running(c) => Ok(f(c)),
            _ => unreachable!(),
        }
    }
}

type SetupOp = Pin<Box<dyn Future<Output = ()> + Send>>;

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
enum ElevatedWorkerState {
    None,
    Spawning(zng_task::SignalOnce),
    SpawnError(SetupTaskError),
    Running(crate::task::elevated_worker::Client),
}

pub(crate) struct Setup {
    task_types: Vec<SetupTaskType>,
    queue: SyncView<VecDeque<SetupOp>>,
    status: Var<SetupStatus>,
    cancel: Var<bool>,
    #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
    elevated_worker: ElevatedWorkerState,
}
app_local! {
    pub(crate) static SETUP_SV: Setup = Setup {
        task_types: vec![
            SetupTaskType::new::<crate::task::ExtractTar>(),
            #[cfg(any(windows, target_os = "linux"))]
            SetupTaskType::new::<crate::task::CreateShortcut>(),
            #[cfg(windows)]
            SetupTaskType::new::<crate::task::RegisterUninstaller>(),
        ],
        queue: SyncView::default(),
        status: var(SetupStatus::Idle),
        cancel: var(false),
        #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
        elevated_worker: ElevatedWorkerState::None,
    };
}

/// Represents a list of tasks for a [`SETUP.install`] operation.
///
/// [`SETUP.install`]: SETUP::install
#[derive(Default)]
pub struct InstallConfig {
    cfg: Vec<(SetupTaskType, Box<dyn AnyVarValue>)>,
    tasks: Vec<(TaskTypeId, Txt)>,
}
impl InstallConfig {
    /// New empty.
    pub fn new() -> Self {
        Self::default()
    }

    /// Push a task to run.
    ///
    /// The `name` is used to identify the task instance in progress status.
    pub fn push<T: SetupTask>(&mut self, name: impl Into<Txt>, config: T::InstallConfig) {
        let t = SetupTaskType::new::<T>();
        self.tasks.push(((t.task_type_id)(), name.into()));
        self.cfg.push((t, Box::new(config)))
    }

    /// Task types and names in order they will execute.
    pub fn tasks(&self) -> &[(TaskTypeId, Txt)] {
        &self.tasks
    }

    /// Deprecated, use `get`.
    #[deprecated = "use `get`"]
    pub fn config<T: SetupTask>(&self, index: usize) -> Option<&T::InstallConfig> {
        self.cfg.get(index)?.1.downcast_ref()
    }

    /// Reference the task config, if its present in [`tasks`].
    ///
    /// If `name` is not set matches any name.
    ///
    /// [`tasks`]: Self::tasks
    pub fn get<T: SetupTask>(&self, name: Option<&str>) -> Option<&T::InstallConfig> {
        let t = T::task_type_id();
        for ((t_id, t_name), (_, cfg)) in self.tasks.iter().zip(&self.cfg) {
            if &t == t_id {
                if let Some(name) = name
                    && name != t_name
                {
                    continue;
                }
                return cfg.downcast_ref();
            }
        }
        None
    }

    /// Mutable reference the task config, if its present in [`tasks`].
    ///  
    /// If `name` is not set matches any name.
    ///
    /// [`tasks`]: Self::tasks
    pub fn get_mut<T: SetupTask>(&mut self, name: Option<&str>) -> Option<&mut T::InstallConfig> {
        let t = T::task_type_id();
        for ((t_id, t_name), (_, cfg)) in self.tasks.iter().zip(&mut self.cfg) {
            if &t == t_id {
                if let Some(name) = name
                    && name != t_name
                {
                    continue;
                }
                return cfg.downcast_mut();
            }
        }
        None
    }
}
impl fmt::Debug for InstallConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InstallConfig").field("tasks", &self.tasks).finish_non_exhaustive()
    }
}

/// Represents data generated  by [`SETUP.prepare_install`] that can be used to run a [`SETUP.commit_install`] operation.
///
/// [`SETUP.prepare_install`]: SETUP::prepare_install
/// [`SETUP.commit_install`]: SETUP::commit_install
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct PreparedInstallConfig {
    tasks: Vec<(TaskTypeId, Txt)>,
    cfg: Vec<RawConfigValue>,
    elevated: Vec<bool>,
}
impl PreparedInstallConfig {
    /// Task types and names in order they will execute.
    pub fn tasks(&self) -> &[(TaskTypeId, Txt)] {
        &self.tasks
    }

    /// Gets elevated process is required to install this config.
    pub fn requires_elevation(&self) -> bool {
        self.elevated.contains(&true)
    }

    /// Deserialize the task prepared install data, if its present in [`tasks`].
    ///
    /// If `name` is not set matches any name.
    ///
    /// [`tasks`]: Self::tasks
    pub fn get<T: SetupTask>(&self, name: Option<&str>) -> Option<T::PrepareInstall> {
        let t = T::task_type_id();
        for ((t_id, t_name), cfg) in self.tasks.iter().zip(&self.cfg) {
            if &t == t_id {
                if let Some(name) = name
                    && name != t_name
                {
                    continue;
                }
                return cfg.clone().deserialize().ok();
            }
        }
        None
    }
}

/// Represents data generated by [`SETUP.install`] that can be used to run a [`SETUP.uninstall`] operation.
///
/// [`SETUP.install`]: SETUP::install
/// [`SETUP.uninstall`]: SETUP::uninstall
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct UninstallConfig {
    tasks: Vec<(TaskTypeId, Txt)>,
    cfg: Vec<RawConfigValue>,
    elevated: Vec<bool>,
}
impl UninstallConfig {
    /// Task types and names in order they will execute.
    pub fn tasks(&self) -> &[(TaskTypeId, Txt)] {
        &self.tasks
    }

    /// Gets elevated process is required to uninstall this config.
    pub fn requires_elevation(&self) -> bool {
        self.elevated.contains(&true)
    }

    /// Deserialize the task installed data, if its present in [`tasks`].
    ///
    /// If `name` is not set matches any name.
    ///
    /// [`tasks`]: Self::tasks
    pub fn get<T: SetupTask>(&self, name: Option<&str>) -> Option<T::Install> {
        let t = T::task_type_id();
        for ((t_id, t_name), cfg) in self.tasks.iter().zip(&self.cfg) {
            if &t == t_id {
                if let Some(name) = name
                    && name != t_name
                {
                    continue;
                }
                return cfg.clone().deserialize().ok();
            }
        }
        None
    }
}

#[cfg(feature = "save")]
macro_rules! impl_save {
    ($($Config:ident),+) => {$(

#[cfg(feature = "save")]
impl $Config {
    /// Serialize and write config to file.
    ///
    /// The file is written using a [`WriteFile`] transaction, in case of error an existing `file` is not touched and
    /// all partial writes are removed.
    ///
    /// The format is a ZStandard compressed JSON.
    ///
    /// [`WriteFile`]: https://zng-ui.github.io/doc/zng/fs_watcher/struct.WriteFile.html
    pub fn save_blocking(&self, file: &std::path::Path) -> std::io::Result<()> {
        save(self, file.to_owned())
    }

    /// Serialize and write config to file.
    ///
    /// The file is written using a [`WriteFile`] transaction, in case of error an existing `file` is not touched and
    /// all partial writes are removed.
    ///
    /// The format is a ZStandard compressed JSON.
    ///
    /// [`WriteFile`]: https://zng-ui.github.io/doc/zng/fs_watcher/struct.WriteFile.html
    pub async fn save(self, file: std::path::PathBuf) -> std::io::Result<()> {
        zng_task::wait(move || save(&self, file)).await
    }

    /// Read and deserialize config from file.
    ///
    /// The format must be a ZStandard compressed JSON.
    pub fn load_blocking(file: &std::path::Path) -> std::io::Result<Self> {
        load(file)
    }

    /// Read and deserialize config from file.
    ///
    /// The format must be a ZStandard compressed JSON.
    pub async fn load(file: std::path::PathBuf) -> std::io::Result<Self> {
        zng_task::wait(move || load(&file)).await
    }
}
    )+};
}
#[cfg(feature = "save")]
impl_save! { UninstallConfig, PreparedInstallConfig }

#[cfg(feature = "save")]
fn save(config: &impl serde::Serialize, file: std::path::PathBuf) -> std::io::Result<()> {
    let mut file = zng_ext_fs_watcher::WriteFile::open(file)?;
    // encoder already creates an optimal BufWriter internally
    let mut zstd = zstd::Encoder::new(&mut *file, 22)?;
    serde_json::to_writer(&mut zstd, config)?;
    zstd.finish()?;
    file.commit()
}

#[cfg(feature = "save")]
fn load<T: serde::de::DeserializeOwned>(file: &std::path::Path) -> std::io::Result<T> {
    let file = std::fs::File::open(file)?;
    // optimal BufReader created internally by decoder
    let zstd = zstd::Decoder::new(file)?;
    let cfg = serde_json::from_reader(zstd)?;
    Ok(cfg)
}

/// Represents a [`SETUP`] operation error.
#[derive(Clone, PartialEq, Debug)]
#[non_exhaustive]
pub struct SetupError {
    /// Error associated with operation itself that affects all tasks.
    pub op_error: Option<SetupTaskError>,

    /// Errors associated with a task in the operation.
    ///
    /// Each task is identified by index on the operation, type and name.
    pub task_errors: Vec<((usize, TaskTypeId, Txt), SetupTaskError)>,

    /// Operation state after not completing successfully.
    pub state: SetupErrorState,
}
impl SetupError {
    /// No actual error, canceled by request.
    pub fn canceled() -> Self {
        Self {
            op_error: None,
            task_errors: vec![],
            state: SetupErrorState::Canceled,
        }
    }

    /// One or more tasks failed.
    ///
    /// Each task is identified by index on the operation, type and name.
    ///
    /// If the tasks managed to reverse all changes before committing the `state` must be `Canceled`.
    pub fn task_errors(errors: Vec<((usize, TaskTypeId, Txt), SetupTaskError)>, state: SetupErrorState) -> Self {
        Self {
            op_error: None,
            task_errors: errors,
            state,
        }
    }

    /// Operation failed with error associated with operation itself that affects all tasks.
    ///
    /// If the error is detected before any task runs and any non-destructive change was made the `state` must be `Canceled`.
    pub fn op_error(error: SetupTaskError, state: SetupErrorState) -> Self {
        Self {
            op_error: Some(error),
            task_errors: vec![],
            state,
        }
    }

    /// Operation cannot start due to corrupted config data.
    pub fn corrupted_op_config(config_name: &'static str) -> Self {
        #[derive(Debug)]
        struct CorruptedOpConfig(&'static str);
        impl fmt::Display for CorruptedOpConfig {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{} is corrupted", self.0)
            }
        }
        impl std::error::Error for CorruptedOpConfig {}
        Self::op_error(
            SetupTaskError::CorruptedTaskData(Arc::new(CorruptedOpConfig(config_name))),
            SetupErrorState::Canceled,
        )
    }

    /// Gets the best [`exit_code`] given the error state.
    ///
    /// Note that if the setup app-process is built with `"crash_handler"` feature the
    /// crash-handler will detect any error code as a crash, see [`exit`] source code for
    /// how do avoid this.
    ///
    /// [`exit`]: Self::exit
    pub fn exit_code(&self) -> i32 {
        match &self.state {
            SetupErrorState::Canceled => {
                if self.op_error.is_none() && self.task_errors.is_empty() {
                    exit_code::ERROR_INSTALL_USEREXIT
                } else {
                    exit_code::ERROR_INSTALL_FAILURE
                }
            }
            SetupErrorState::PartialPrepareInstall => exit_code::ERROR_INSTALL_FAILURE,
            SetupErrorState::PartialInstall { .. } | SetupErrorState::PartialUninstall => exit_code::ERROR_INSTALL_FAILURE,
        }
    }

    /// Exit the process with [`exit_code`]
    ///
    /// [`exit_code`]: Self::exit_code
    pub fn exit(&self) -> ! {
        // can't call this function from here because it is feature gated
        // zng::app::crash_handler::force_exit(self.exit_code())
        let code = self.exit_code();
        if let Ok(file) = std::env::var("ZNG_CRASH_RESPONSE") {
            let file = std::path::PathBuf::from(file);
            if file.is_absolute()
                && let Ok(mut file) = std::fs::File::create(file)
            {
                let _ = file.write_fmt(format_args!("exit {code}"));
            }
        }
        zng_env::exit(code)
    }
}
impl fmt::Display for SetupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "setup error")?;
        if let Some(e) = &self.op_error {
            write!(f, "\n  op: {e}")?;
        }
        if self.task_errors.is_empty() {
            write!(f, "\n  tasks: ")?;
            for ((_, ty, name), e) in &self.task_errors {
                write!(f, "\n    {:?}: {e}", (ty, name))?;
            }
        }
        write!(f, "\n  state: {:?}", self.state)
    }
}

/// Represents state of a setup operation that ended in a [`SetupError`].
#[derive(Clone, PartialEq, Debug)]
pub enum SetupErrorState {
    /// Canceled successfully, all changes where reverted.
    ///
    /// The operation is canceled by request or by error before it starts committing irreversible changes,
    /// either way the system and any previous installation is not affected when ended in this state.
    Canceled,

    /// Install operation failed before it started making irreversible changes and failed to cleanup
    /// temporary changes.
    ///
    /// When an install fails during the preparing phase it automatically attempts to *cancel*, this is
    /// the error when that cancel fails. If the install was an update the previous version will still be valid.
    PartialPrepareInstall,

    /// Install operation failed while making irreversible changes to the system.
    ///
    /// Operation attempts to complete as much of the install as possible, the associated `data`
    /// can be used to uninstall the committed changes. Well designed tasks will cleanup all temporary
    /// *prepared* data on error and generate uninstall data that cleanups even partial written files, but
    /// there is no guarantee that this data will fully uninstall every change.
    ///
    /// If the operation was replacing a previous install (update or repair) the `data` will also
    /// uninstall the previous installation.
    PartialInstall {
        /// Data that can uninstall all the successfully committed changes made during the failed install.
        data: UninstallConfig,
        /// Tasks that failed without generating uninstall data.
        ///
        /// If this is not empty uninstalling `data` will not fully cleanup the broken install.
        ///
        /// Tasks are identified by index on the operation, type and name.
        no_data: Vec<(usize, TaskTypeId, Txt)>,
    },
    /// Uninstall operation failed while making irreversible changes to the system.
    ///
    /// Operation attempts to complete as much of the uninstall as possible, so all tasks without error
    /// have completed successfully.
    ///
    /// If all tasks completed successfully this represents a post uninstall cleanup error.
    PartialUninstall,
}

/// Represents status of [`SETUP`].
#[derive(Debug, PartialEq, Clone)]
#[non_exhaustive]
pub enum SetupStatus {
    /// No setup operation is running.
    Idle,
    /// Prepare install is running or complete.
    PrepareInstall(SetupOpStatus),
    /// Commit install is running or complete.
    CommitInstall(SetupOpStatus),
    /// Validate uninstall is running or complete.
    ValidateUninstall(SetupOpStatus),
    /// Uninstall is running or complete.
    Uninstall(SetupOpStatus),
}
impl SetupStatus {
    /// If is `Idle` or op is complete.
    pub fn is_idle(&self) -> bool {
        match self {
            SetupStatus::Idle => true,
            SetupStatus::PrepareInstall(s)
            | SetupStatus::CommitInstall(s)
            | SetupStatus::ValidateUninstall(s)
            | SetupStatus::Uninstall(s) => s.is_complete(),
        }
    }

    /// Get operation status.
    pub fn op_status(&self) -> Option<&SetupOpStatus> {
        match self {
            SetupStatus::Idle => None,
            SetupStatus::PrepareInstall(s)
            | SetupStatus::CommitInstall(s)
            | SetupStatus::ValidateUninstall(s)
            | SetupStatus::Uninstall(s) => Some(s),
        }
    }
}

/// Represents status of a [`SETUP`] install or uninstall operation.
#[derive(Debug, PartialEq, Clone)]
#[non_exhaustive]
pub struct SetupOpStatus {
    /// Is cancelling.
    pub cancel: bool,
    /// Current task.
    pub task: (TaskTypeId, Txt),
    /// Task index of len.
    pub progress: (usize, usize),
    /// Progress report from task.
    pub task_progress: VarEq<Progress>,

    /// Errors.
    ///
    /// The task is identified by index, type and name.
    pub errors: Vec<((usize, TaskTypeId, Txt), SetupTaskError)>,
}
impl SetupOpStatus {
    /// New custom  status.
    pub fn new(
        cancel: bool,
        task: (TaskTypeId, Txt),
        progress: (usize, usize),
        task_progress: impl IntoVar<Progress>,
        errors: Vec<((usize, TaskTypeId, Txt), SetupTaskError)>,
    ) -> Self {
        Self {
            cancel,
            task,
            progress,
            task_progress: VarEq(task_progress.into_var()),
            errors,
        }
    }

    /// If `progress` is last task and `task_progress` is complete.
    ///
    /// Note that tasks report completion on error.
    pub fn is_complete(&self) -> bool {
        self.progress.0 == self.progress.1.saturating_sub(1) && self.task_progress.with(|p| p.is_complete())
    }

    /// If `cancel` and `is_complete`.
    ///
    /// If this is `true` and `errors` is not empty the tasks managed to cleanup and the install is not corrupted.
    pub fn is_canceled(&self) -> bool {
        self.cancel && self.is_complete()
    }

    /// If `is_complete`, not `cancel` and has `errors`.
    ///
    /// If this is `true` the tasks did not manage to cleanup and the install is in a corrupted state.
    pub fn is_corrupted(&self) -> bool {
        !self.errors.is_empty() && !self.cancel && self.is_complete()
    }
}

impl Setup {
    fn run<R: VarValue>(
        &mut self,
        op: impl Future<Output = Result<R, SetupError>> + Send + 'static,
        r: ResponderVar<Result<R, SetupError>>,
    ) {
        self.run_impl(Box::pin(async move {
            let res = op.await;
            r.respond(res);
        }));
    }
    fn run_impl(&mut self, op: SetupOp) {
        let q = self.queue.as_mut();
        q.push_back(op);
        if q.len() == 1 {
            zng_task::spawn(async {
                fn next_op() -> Option<SetupOp> {
                    let mut sv = SETUP_SV.write();
                    let op = sv.queue.as_mut().pop_front();
                    if op.is_some() {
                        // ensure op will not retain errors from previous op
                        sv.status.set(SetupStatus::Idle);
                    }
                    op
                }
                while let Some(op) = next_op() {
                    op.await;
                }
            });
        }
    }

    pub(crate) fn task_type(&self, id: &TaskTypeId) -> Result<SetupTaskType, SetupTaskError> {
        for t in &self.task_types {
            if &(t.task_type_id)() == id {
                return Ok(t.clone());
            }
        }
        Err(SetupTaskError::UnknownType(id.clone()))
    }
}

#[cfg(feature = "save")]
async fn install_save(config: InstallConfig, update: Option<UninstallConfig>) -> Result<std::path::PathBuf, SetupError> {
    #[cfg(windows)]
    let install_path = match config.get::<crate::task::RegisterUninstaller>(None) {
        Some(cfg) => cfg.install_location.clone(),
        None => {
            return Err(SetupError::op_error(
                SetupTaskError::other("can only `install_save` with configs with `RegisterUninstaller`"),
                SetupErrorState::Canceled,
            ));
        }
    };
    #[cfg(not(windows))]
    let install_path = match config.get::<crate::task::ExtractTar>(None) {
        Some(cfg) => cfg.target_dir.clone(),
        None => {
            return Err(SetupError::op_error(
                SetupTaskError::other("can only `install_save` with configs with `ExtractTar`"),
                SetupErrorState::Canceled,
            ));
        }
    };
    let uninstall_file = SETUP.default_su_path(&install_path);
    let save_elevated = crate::task::hint_path_requires_elevation(&uninstall_file).unwrap_or(false);
    #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
    if save_elevated && let Err(e) = SETUP.spawn_elevated_worker().await {
        return Err(SetupError::op_error(e, SetupErrorState::Canceled));
    }

    tracing::info!("install_save to `{}`", uninstall_file.display());

    let r = install(config, update).await;
    let (uninstall, mut r) = match r {
        Ok(d) => (d, Ok(install_path)),
        Err(e) => match &e.state {
            SetupErrorState::PartialInstall { data, .. } => (data.clone(), Err(e)),
            SetupErrorState::Canceled | SetupErrorState::PartialPrepareInstall => return Err(e),
            SetupErrorState::PartialUninstall => unreachable!(),
        },
    };

    if save_elevated {
        #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
        {
            let worker_r = SETUP
                .with_elevated_worker(|c| c.save_uninstall(uninstall.clone(), uninstall_file.clone()))
                .await;
            match worker_r {
                Ok(sr) => {
                    if let Err(e) = sr.await {
                        tracing::error!("cannot save uninstall data task (elevated), {e}");
                        if let Err(re) = &mut r {
                            if let Some(re) = &mut re.op_error {
                                re.extend(e);
                            } else {
                                re.op_error = Some(e);
                            }
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("cannot run elevated worker to save uninstall data, {e}");
                    if let Err(re) = &mut r {
                        if let Some(re) = &mut re.op_error {
                            re.extend(e);
                        } else {
                            re.op_error = Some(e);
                        }
                    }
                }
            }
        }

        #[cfg(any(target_os = "android", target_arch = "wasm32"))]
        unreachable!();
    } else if let Err(e) = uninstall.clone().save(uninstall_file.clone()).await {
        tracing::error!("cannot save uninstall data, {e}");
        if let Err(re) = &mut r {
            std::debug_assert_matches!(&re.state, SetupErrorState::PartialInstall { .. });
            if let Some(re) = &mut re.op_error {
                re.push_io(uninstall_file, e);
            } else {
                re.op_error = Some(SetupTaskError::io(uninstall_file, e));
            }
        } else {
            r = Err(SetupError::op_error(
                SetupTaskError::io(uninstall_file, e),
                SetupErrorState::PartialInstall {
                    data: uninstall,
                    no_data: vec![],
                },
            ));
        }
    }

    r
}

async fn install(config: InstallConfig, update: Option<UninstallConfig>) -> Result<UninstallConfig, SetupError> {
    let config = prepare_install(config, update).await?;
    tracing::trace!("install prepared {config:?}");
    if SETUP_SV.read().cancel.get() {
        match cancel_prepared(config).await {
            Ok(()) => {
                tracing::debug!("cancel prepared");
                Err(SetupError::canceled())
            }
            Err(e) => {
                tracing::error!("cannot cancel prepared, {e}");
                Err(e)
            }
        }
    } else {
        match commit_install(config).await {
            Ok(cfg) => {
                tracing::trace!("finished install {cfg:?}");
                Ok(cfg)
            }
            Err(e) => {
                tracing::error!("cannot commit install, {e}");
                Err(e)
            }
        }
    }
}

async fn prepare_install(config: InstallConfig, update: Option<UninstallConfig>) -> Result<PreparedInstallConfig, SetupError> {
    let (status, cancel) = {
        let sv = SETUP_SV.read();
        (sv.status.clone(), sv.cancel.clone())
    };

    if let Some(u) = &update
        && u.tasks.len() != u.cfg.len()
    {
        return Err(SetupError::corrupted_op_config("UninstallConfig"));
    }

    let tasks_len = config.tasks.len();
    if tasks_len != config.cfg.len() {
        return Err(SetupError::corrupted_op_config("InstallConfig"));
    }

    let is_elevated = match is_elevated() {
        Ok(b) => b,
        Err(e) => return Err(SetupError::op_error(SetupTaskError::other(e), SetupErrorState::Canceled)),
    };
    let mut task_elevate: Vec<_> = config
        .cfg
        .iter()
        .map(|(t, c)| !is_elevated && (t.hint_install_elevates)(c))
        .collect();
    if task_elevate.contains(&true) {
        #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
        if let Err(e) = SETUP.spawn_elevated_worker().await {
            return Err(SetupError::op_error(e, SetupErrorState::Canceled));
        }
        #[cfg(any(target_os = "android", target_arch = "wasm32"))]
        return Err(SetupError::op_error(
            SetupTaskError::other("cannot elevate in Android or WASM"),
            SetupErrorState::Canceled,
        ));
    }

    let mut prepared_cfg: Vec<RawConfigValue> = Vec::with_capacity(tasks_len);
    let mut error = None;
    for (i, (id, (task_ty, cfg), run_elevated)) in itertools::izip!(&config.tasks, config.cfg, &mut task_elevate).enumerate() {
        let task_progress = var(Progress::indeterminate());
        // notify new task started
        let task_progress_s = task_progress.read_only();
        status.modify(clmv!(id, |a| {
            match a.value_mut() {
                SetupStatus::PrepareInstall(s) => {
                    s.task = id;
                    s.progress.0 = i;
                    s.task_progress = VarEq(task_progress_s);
                }
                _ => {
                    **a = SetupStatus::PrepareInstall(SetupOpStatus {
                        cancel: false,
                        task: id,
                        progress: (i, tasks_len),
                        task_progress: VarEq(task_progress_s),
                        errors: vec![],
                    });
                }
            }
        }));

        // find previous install
        let mut uninstall_data = None;
        if let Some(u) = &update {
            // uninstall is reversed
            if let Some(i) = u.cfg.len().checked_sub(i + 1)
                && id == &u.tasks[i]
            {
                uninstall_data = Some(u.cfg[i].clone());
            }

            if uninstall_data.is_none() {
                #[derive(Debug)]
                struct TaskTypeMismatch;
                impl fmt::Display for TaskTypeMismatch {
                    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                        write!(f, "expected different task type")
                    }
                }
                impl std::error::Error for TaskTypeMismatch {}
                error = Some((
                    (i, id.0.clone(), id.1.clone()),
                    SetupTaskError::CorruptedTaskData(Arc::new(TaskTypeMismatch)),
                ));
                break;
            }
        }

        // run task
        let r = loop {
            if *run_elevated {
                #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
                {
                    let cfg = (task_ty.ser_prepare_install)(cfg);
                    let r = SETUP
                        .with_elevated_worker(|c| c.prepare_install(id.0.clone(), cfg, uninstall_data, &task_progress, &cancel))
                        .await;
                    break match r {
                        Ok(r) => r.await,
                        Err(e) => Err(e),
                    };
                }
                #[cfg(any(target_os = "android", target_arch = "wasm32"))]
                unreachable!();
            } else {
                let r = (task_ty.prepare_install)(
                    &*cfg,
                    uninstall_data.clone(),
                    task_progress.clone(),
                    cancel.read_only(),
                    is_elevated,
                )
                .await;
                if let Err(SetupTaskError::RetryElevated) = r {
                    task_progress.set(Progress::indeterminate());
                    *run_elevated = true;
                    continue;
                }
                break r;
            }
        };
        task_progress.set(Progress::complete());
        match r {
            Ok(r) => prepared_cfg.push(r),
            Err(e) => {
                // go to cancel due to error
                error = Some(((i, id.0.clone(), id.1.clone()), e));
                break;
            }
        }
        if cancel.get() {
            break;
        }
    }

    if is_elevated {
        task_elevate.fill(true);
    }

    let prepared_cfg = PreparedInstallConfig {
        tasks: config.tasks,
        cfg: prepared_cfg,
        elevated: task_elevate,
    };

    if let Some(e) = error {
        status.modify(clmv!(e, |a| {
            // add error, cancel_prepared will preserve it as it updates status
            if let SetupStatus::PrepareInstall(s) = a.value_mut() {
                s.errors.push(e);
                // immediately indicate cancelling too, to avoid notifying completion
                s.task_progress = VarEq(const_var(Progress::indeterminate()));
                s.cancel = true;
            }
        }));

        // cancel due to error
        if let Err(mut ce) = cancel_prepared(prepared_cfg).await {
            // did not cleanup prepared either.
            ce.state = SetupErrorState::PartialPrepareInstall;
            ce.task_errors.insert(0, e);
            Err(ce)
        } else {
            Err(SetupError::task_errors(vec![e], SetupErrorState::Canceled))
        }
    } else if cancel.get() {
        // cancel due to request
        cancel_prepared(prepared_cfg).await?;
        Err(SetupError::canceled())
    } else {
        // ensure general status updates to complete
        status.modify(clmv!(|a| {
            if let SetupStatus::PrepareInstall(s) = a.value_mut() {
                s.task_progress = VarEq(const_var(Progress::complete()));
            }
        }));
        Ok(prepared_cfg)
    }
}

async fn cancel_prepared(config: PreparedInstallConfig) -> Result<(), SetupError> {
    let status = SETUP_SV.read().status.clone();

    let tasks_len = config.cfg.len();
    if tasks_len > config.tasks.len() {
        return Err(SetupError::corrupted_op_config("PreparedInstallConfig"));
    }

    let is_elevated = is_elevated().unwrap_or(false);

    let mut errors = vec![];

    for (i, (id, cfg, elevated)) in itertools::izip!(config.tasks, config.cfg, config.elevated).enumerate() {
        let task_progress = var(Progress::indeterminate());
        // notify new task started
        let task_progress_s = task_progress.read_only();
        status.modify(clmv!(id, |a| {
            match a.value_mut() {
                SetupStatus::PrepareInstall(s) => {
                    s.cancel = true;
                    s.task = id;
                    s.progress = (i, tasks_len);
                    s.task_progress = VarEq(task_progress_s);
                }
                _ => {
                    **a = SetupStatus::PrepareInstall(SetupOpStatus {
                        cancel: true,
                        task: id,
                        progress: (i, tasks_len),
                        task_progress: VarEq(task_progress_s),
                        errors: vec![],
                    });
                }
            }
        }));

        // run task
        let task_ty = SETUP_SV.read().task_type(&id.0);
        let error = match task_ty {
            Ok(task_ty) => {
                let mut elevate = !is_elevated && elevated;
                loop {
                    if elevate {
                        #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
                        {
                            let r = SETUP
                                .with_elevated_worker(|c| c.cancel_prepared(id.0.clone(), cfg, &task_progress))
                                .await;
                            break r.err();
                        }
                        #[cfg(any(target_os = "android", target_arch = "wasm32"))]
                        unreachable!()
                    } else {
                        let r = (task_ty.cancel_install)(cfg.clone(), task_progress.clone(), is_elevated).await;
                        if let Err(SetupTaskError::RetryElevated) = r
                            && !is_elevated
                        {
                            task_progress.set(Progress::indeterminate());
                            elevate = true;
                            continue;
                        } else {
                            break r.err();
                        }
                    }
                }
            }
            Err(e) => Some(e),
        };

        if let Some(e) = error {
            let e = ((i, id.0, id.1), e);
            // notify error
            status.modify(clmv!(e, |a| {
                if let SetupStatus::PrepareInstall(s) = a.value_mut() {
                    s.errors.push(e);
                    s.cancel = false;
                    s.task_progress = VarEq(const_var(Progress::complete()));
                }
            }));
            errors.push(e);

            // continues trying to cancel other tasks for best effort cleanup
        } else {
            task_progress.set(Progress::complete());
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(SetupError::task_errors(errors, SetupErrorState::PartialPrepareInstall))
    }
}

async fn commit_install(config: PreparedInstallConfig) -> Result<UninstallConfig, SetupError> {
    let status = SETUP_SV.read().status.clone();

    let tasks_len = config.tasks.len();
    if tasks_len != config.cfg.len() {
        return Err(SetupError::corrupted_op_config("PreparedInstallConfig"));
    }

    let is_elevated = is_elevated().unwrap_or(false);
    let mut elevated = config.elevated;
    if !is_elevated && elevated.contains(&true) {
        // in case the prepare_install did not just happened, so the user is still prompted
        // before start.
        #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
        let _ = SETUP.spawn_elevated_worker().await;
    }

    let mut errors = vec![];
    let mut uninstall_cfg = vec![];
    let mut err_no_clean = vec![];

    for (i, (id, cfg, elevated)) in itertools::izip!(&config.tasks, config.cfg, &mut elevated).enumerate() {
        let task_progress = var(Progress::indeterminate());
        // notify new task started
        let task_progress_s = task_progress.read_only();
        status.modify(clmv!(id, |a| {
            match a.value_mut() {
                SetupStatus::CommitInstall(s) => {
                    s.task = id;
                    s.progress.0 = i;
                    s.task_progress = VarEq(task_progress_s);
                }
                _ => {
                    **a = SetupStatus::CommitInstall(SetupOpStatus {
                        cancel: false,
                        task: id,
                        progress: (i, tasks_len),
                        task_progress: VarEq(task_progress_s),
                        errors: vec![],
                    })
                }
            }
        }));

        // run task
        let mut error = None;
        loop {
            if !is_elevated && *elevated {
                #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
                {
                    let r = SETUP.with_elevated_worker(|c| c.install(id.0.clone(), cfg, &task_progress)).await;
                    match r {
                        Ok(r) => match r.await {
                            Ok(c) => {
                                uninstall_cfg.push(c);
                            }
                            Err(e) => {
                                error = Some(e.error);
                                if let Some(d) = e.clean_data {
                                    uninstall_cfg.push(d);
                                } else {
                                    err_no_clean.push((i, id.0.clone(), id.1.clone()));
                                }
                            }
                        },
                        Err(e) => {
                            error = Some(e);
                            err_no_clean.push((i, id.0.clone(), id.1.clone()));
                        }
                    }
                    break;
                }
                #[cfg(any(target_os = "android", target_arch = "wasm32"))]
                unreachable!();
            } else {
                let task_ty = SETUP_SV.read().task_type(&id.0);
                match task_ty {
                    Ok(task_ty) => match (task_ty.install)(cfg.clone(), task_progress.clone(), is_elevated).await {
                        Ok(c) => {
                            uninstall_cfg.push(c);
                            break;
                        }
                        Err(e) => {
                            #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
                            if let SetupTaskError::RetryElevated = &e.error
                                && !is_elevated
                            {
                                task_progress.set(Progress::indeterminate());
                                *elevated = true;
                                continue;
                            }
                            error = Some(e.error);
                            if let Some(d) = e.clean_data {
                                uninstall_cfg.push(d);
                            } else {
                                err_no_clean.push((i, id.0.clone(), id.1.clone()));
                            }
                            break;
                        }
                    },
                    Err(e) => {
                        error = Some(e);
                        break;
                    }
                }
            }
        }

        if let Some(e) = error {
            let e = ((i, id.0.clone(), id.1.clone()), e);
            // notify error
            status.modify(clmv!(e, |a| {
                if let SetupStatus::CommitInstall(s) = a.value_mut() {
                    s.errors.push(e);
                    s.cancel = false;
                    s.task_progress = VarEq(const_var(Progress::complete()));
                }
            }));
            errors.push(e);

            // continues trying to commit other tasks, since cannot recover at this
            // point might as well try to deliver a partial install
        } else {
            task_progress.set(Progress::complete());
        }
    }

    let mut tasks = config.tasks;
    tasks.reverse();
    uninstall_cfg.reverse();
    let data = UninstallConfig {
        tasks,
        cfg: uninstall_cfg,
        elevated,
    };

    if errors.is_empty() {
        // ensure general status updates to complete
        status.modify(clmv!(|a| {
            if let SetupStatus::CommitInstall(s) = a.value_mut() {
                s.task_progress = VarEq(const_var(Progress::complete()));
            }
        }));

        Ok(data)
    } else {
        Err(SetupError::task_errors(
            errors,
            SetupErrorState::PartialInstall {
                data,
                no_data: err_no_clean,
            },
        ))
    }
}

#[cfg(feature = "save")]
async fn uninstall_load(install_location: std::path::PathBuf) -> Result<(), SetupError> {
    let uninstall_file = SETUP.default_su_path(&install_location);
    let data = match UninstallConfig::load(uninstall_file.clone()).await {
        Ok(d) => d,
        Err(e) => {
            return Err(SetupError::op_error(
                SetupTaskError::io(uninstall_file, e),
                SetupErrorState::Canceled,
            ));
        }
    };

    let cleanup_elevated = crate::task::hint_path_requires_elevation(&uninstall_file).unwrap_or(false);

    #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
    if cleanup_elevated && let Err(e) = SETUP.spawn_elevated_worker().await {
        return Err(SetupError::op_error(e, SetupErrorState::Canceled));
    }

    tracing::info!("uninstall_load from `{}`", uninstall_file.display());

    match uninstall(data).await {
        Ok(()) => {
            if cleanup_elevated {
                #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
                {
                    let worker_r = SETUP.with_elevated_worker(|c| c.cleanup_uninstall(uninstall_file.clone())).await;
                    match worker_r {
                        Ok(r) => {
                            if let Err(e) = r.await {
                                tracing::error!("cannot remove `{}` (elevated), {e}", uninstall_file.display());
                                return Err(SetupError::op_error(e, SetupErrorState::PartialUninstall));
                            }
                        }
                        Err(e) => {
                            tracing::error!("cannot run elevated worker to cleanup uninstaller data, {e}");
                            return Err(SetupError::op_error(e, SetupErrorState::PartialUninstall));
                        }
                    }
                    Ok(())
                }

                #[cfg(any(target_os = "android", target_arch = "wasm32"))]
                unreachable!();
            } else {
                use std::io::ErrorKind;
                if let Err(e) = zng_task::fs::remove_file(&uninstall_file).await
                    && !matches!(e.kind(), ErrorKind::NotFound)
                {
                    tracing::error!("cannot remove `{}`, {e}", uninstall_file.display());
                    return Err(SetupError::op_error(
                        SetupTaskError::io(uninstall_file, e),
                        SetupErrorState::PartialUninstall,
                    ));
                }

                if let Err(e) = zng_task::fs::remove_dir(&install_location).await
                    && !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::DirectoryNotEmpty)
                {
                    tracing::error!("cannot remove empty `{}`, {e}", install_location.display());
                    return Err(SetupError::op_error(
                        SetupTaskError::io(install_location, e),
                        SetupErrorState::PartialUninstall,
                    ));
                }

                Ok(())
            }
        }
        e => e,
    }
}

async fn uninstall(config: UninstallConfig) -> Result<(), SetupError> {
    let config = validate_uninstall(config).await?;

    tracing::trace!("uninstall valid {config:?}");

    let status = SETUP_SV.read().status.clone();

    let tasks_len = config.tasks.len();
    if tasks_len != config.cfg.len() {
        let e = SetupError::corrupted_op_config("UninstallConfig");
        tracing::error!("cannot uninstall, {e}");
        return Err(e);
    }

    let task_types = {
        let sv = SETUP_SV.read();
        let r: Result<Vec<_>, _> = config.tasks.iter().map(|(id, _)| sv.task_type(id)).collect();
        match r {
            Ok(t) => t,
            Err(e) => return Err(SetupError::op_error(e, SetupErrorState::Canceled)),
        }
    };

    let is_elevated = is_elevated().unwrap_or(false);

    let mut errors = vec![];
    for (i, (id, cfg, task_ty, mut elevated)) in itertools::izip!(config.tasks, config.cfg, task_types, config.elevated).enumerate() {
        let task_progress = var(Progress::indeterminate());
        // notify new task started
        let task_progress_s = task_progress.read_only();
        status.modify(clmv!(id, |a| {
            match a.value_mut() {
                SetupStatus::Uninstall(s) => {
                    s.task = id;
                    s.progress.0 = i;
                    s.task_progress = VarEq(task_progress_s);
                }
                _ => {
                    **a = SetupStatus::Uninstall(SetupOpStatus {
                        cancel: false,
                        task: id,
                        progress: (i, tasks_len),
                        task_progress: VarEq(task_progress_s),
                        errors: vec![],
                    })
                }
            }
        }));

        // run task
        let mut error = None;
        loop {
            if elevated && !is_elevated {
                #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
                {
                    let r = SETUP.with_elevated_worker(|c| c.uninstall(id.0.clone(), cfg, &task_progress)).await;
                    match r {
                        Ok(r) => error = r.await.err(),
                        Err(e) => error = Some(SetupTaskError::other(e)),
                    }
                }
                #[cfg(any(target_os = "android", target_arch = "wasm32"))]
                unreachable!();
            } else {
                let r = (task_ty.uninstall)(cfg.clone(), task_progress.clone(), is_elevated).await;
                if let Err(e) = r {
                    #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
                    if let SetupTaskError::RetryElevated = &e
                        && !is_elevated
                    {
                        elevated = true;
                        continue;
                    }
                    error = Some(e);
                }
            }
            break;
        }
        if let Some(e) = error {
            let e = ((i, id.0.clone(), id.1.clone()), e);
            // notify error
            status.modify(clmv!(e, |a| {
                if let SetupStatus::Uninstall(s) = a.value_mut() {
                    s.errors.push(e);
                    s.cancel = false;
                    s.task_progress = VarEq(const_var(Progress::complete()));
                }
            }));
            errors.push(e);

            // continues trying to commit other tasks, since cannot recover at this
            // point might as well try to deliver a partial install
        } else {
            task_progress.set(Progress::complete());
        }
    }
    if errors.is_empty() {
        // ensure general status updates to complete
        status.modify(clmv!(|a| {
            if let SetupStatus::Uninstall(s) = a.value_mut() {
                s.task_progress = VarEq(const_var(Progress::complete()));
            }
        }));
        tracing::trace!("finished uninstall");
        Ok(())
    } else {
        let e = SetupError::task_errors(errors, SetupErrorState::PartialUninstall);
        tracing::error!("cannot uninstall, {e}");
        Err(e)
    }
}

async fn validate_uninstall(config: UninstallConfig) -> Result<UninstallConfig, SetupError> {
    let (status, cancel) = {
        let sv = SETUP_SV.read();
        (sv.status.clone(), sv.cancel.clone())
    };

    let tasks_len = config.tasks.len();
    if tasks_len != config.cfg.len() {
        return Err(SetupError::corrupted_op_config("UninstallConfig"));
    }

    let UninstallConfig {
        tasks,
        mut cfg,
        mut elevated,
    } = config;

    let is_elevated = match is_elevated() {
        Ok(b) => b,
        Err(e) => return Err(SetupError::op_error(SetupTaskError::other(e), SetupErrorState::Canceled)),
    };
    if !is_elevated && elevated.contains(&true) {
        #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
        if let Err(e) = SETUP.spawn_elevated_worker().await {
            return Err(SetupError::op_error(e, SetupErrorState::Canceled));
        }
        #[cfg(any(target_os = "android", target_arch = "wasm32"))]
        return Err(SetupError::op_error(
            SetupTaskError::other("cannot elevate in Android or WASM"),
            SetupErrorState::Canceled,
        ));
    }

    let empty_cfg = RawConfigValue::serialize(()).unwrap();

    let mut errors = vec![];

    for (i, (id, cfg, elevated)) in itertools::izip!(&tasks, &mut cfg, &mut elevated).enumerate() {
        let task_progress = var(Progress::indeterminate());
        // notify new task started
        let task_progress_s = task_progress.read_only();
        status.modify(clmv!(id, |a| {
            match a.value_mut() {
                SetupStatus::ValidateUninstall(s) => {
                    s.task = id;
                    s.progress.0 = i;
                    s.task_progress = VarEq(task_progress_s);
                }
                _ => {
                    **a = SetupStatus::ValidateUninstall(SetupOpStatus {
                        cancel: false,
                        task: id,
                        progress: (i, tasks_len),
                        task_progress: VarEq(task_progress_s),
                        errors: vec![],
                    })
                }
            }
        }));

        // run task
        let mut error = None;
        loop {
            if *elevated && !is_elevated {
                #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
                {
                    let r = SETUP
                        .with_elevated_worker(|c| {
                            c.validate_uninstall(id.0.clone(), std::mem::replace(cfg, empty_cfg.clone()), &task_progress, &cancel)
                        })
                        .await;
                    match r {
                        Ok(r) => match r.await {
                            Ok(c) => {
                                *cfg = c;
                            }
                            Err(e) => {
                                error = Some(e);
                            }
                        },
                        Err(e) => error = Some(e),
                    }
                    break;
                }
                #[cfg(any(target_os = "android", target_arch = "wasm32"))]
                unreachable!();
            } else {
                let task_ty = SETUP_SV.read().task_type(&id.0);
                match task_ty {
                    Ok(task_ty) => {
                        match (task_ty.validate_uninstall)(cfg.clone(), task_progress.clone(), cancel.clone(), is_elevated).await {
                            Ok(c) => {
                                *cfg = c;
                            }
                            Err(e) => {
                                #[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
                                if let SetupTaskError::RetryElevated = &e
                                    && !is_elevated
                                {
                                    *elevated = true;
                                    continue;
                                }
                                error = Some(e);
                            }
                        }
                    }
                    Err(e) => {
                        error = Some(e);
                    }
                };
                break;
            }
        }

        if let Some(e) = error {
            let e = ((i, id.0.clone(), id.1.clone()), e);
            // notify error
            status.modify(clmv!(e, |a| {
                if let SetupStatus::ValidateUninstall(s) = a.value_mut() {
                    s.errors.push(e);
                    s.cancel = false;
                    s.task_progress = VarEq(const_var(Progress::complete()));
                }
            }));
            errors.push(e);

            // continues trying to commit other tasks, since cannot recover at this
            // point might as well try to deliver a partial install
        } else {
            task_progress.set(Progress::complete());
        }

        if cancel.get() {
            break;
        }
    }

    let canceled = cancel.get();
    if errors.is_empty() && !canceled {
        // ensure general status updates to complete
        status.modify(clmv!(|a| {
            if let SetupStatus::ValidateUninstall(s) = a.value_mut() {
                s.task_progress = VarEq(const_var(Progress::complete()));
            }
        }));
        Ok(UninstallConfig { tasks, cfg, elevated })
    } else {
        Err(SetupError::task_errors(errors, SetupErrorState::Canceled))
    }
}
