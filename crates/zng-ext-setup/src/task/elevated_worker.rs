use serde::*;
use std::{
    io::{self, ErrorKind},
    path::PathBuf,
    sync::Arc,
};
use zng_clone_move::async_clmv;
use zng_task::{
    Progress,
    process::worker::{WorkerMuxReceiver, WorkerMuxSender},
};
use zng_unit::Factor;
use zng_var::{Var, var};

use zng_ext_config::{ConfigValue, RawConfigValue};
use zng_txt::{ToTxt, Txt};

use crate::{
    SETUP_SV,
    task::{InstallTaskError, SetupTaskError, TaskTypeId},
};

const WORKER_NAME: &str = "zng-ext-setup-elevated-worker";

pub(crate) struct Client(zng_task::process::worker::WorkerClient<Request, Result<Response, ElevatedSetupTaskError>>);

zng_env::on_process_start!(|args| {
    if args.yield_count == 0 {
        return args.yield_once();
    }
    if let Some(mut w) = zng_task::process::worker::WorkerServer::connect(WORKER_NAME) {
        let mut app = zng_app::APP.minimal().run_headless(false);
        app.run_task(async move { while w.run_request(worker_request).await.is_continue() {} });
        app.exit();
    }
});

async fn worker_request(args: zng_task::process::worker::RequestArgs<Request>) -> Result<Response, ElevatedSetupTaskError> {
    match args.request {
        Request::PrepareInstall {
            task_type_id,
            config,
            update,
            mut cancel_receiver,
            mut progress_sender,
        } => {
            let t = SETUP_SV.read().task_type(&task_type_id)?;
            let progress = var(Progress::indeterminate());
            progress
                .hook(move |a| {
                    let p = a.value();
                    progress_sender.send_blocking((p.fct(), p.msg().get())).is_ok()
                })
                .perm();
            let cancel = var(false);
            zng_task::spawn(async_clmv!(cancel, {
                if let Ok(true) = cancel_receiver.recv().await {
                    cancel.set(true);
                }
            }));
            let output = (t.prepare_install_elevated)(config, update, progress, cancel.read_only()).await?;
            Ok(Response::PreparedInstall(output))
        }
        Request::Install {
            task_type_id,
            data,
            mut progress_sender,
        } => {
            let t = SETUP_SV.read().task_type(&task_type_id)?;
            let progress = var(Progress::indeterminate());
            progress
                .hook(move |a| {
                    let p = a.value();
                    progress_sender.send_blocking((p.fct(), p.msg().get())).is_ok()
                })
                .perm();
            let output = (t.install)(data, progress, true).await?;
            Ok(Response::Installed(output))
        }
        Request::CancelInstall {
            task_type_id,
            data,
            mut progress_sender,
        } => {
            let t = SETUP_SV.read().task_type(&task_type_id)?;
            let progress = var(Progress::indeterminate());
            progress
                .hook(move |a| {
                    let p = a.value();
                    progress_sender.send_blocking((p.fct(), p.msg().get())).is_ok()
                })
                .perm();
            (t.cancel_install)(data, progress, true).await?;
            Ok(Response::CancelledInstall)
        }
        Request::ValidateUninstall {
            task_type_id,
            data,
            mut cancel_receiver,
            mut progress_sender,
        } => {
            let t = SETUP_SV.read().task_type(&task_type_id)?;
            let cancel = var(false);
            let progress = var(Progress::indeterminate());
            progress
                .hook(move |a| {
                    let p = a.value();
                    progress_sender.send_blocking((p.fct(), p.msg().get())).is_ok()
                })
                .perm();
            zng_task::spawn(async_clmv!(cancel, {
                if let Ok(true) = cancel_receiver.recv().await {
                    cancel.set(true);
                }
            }));
            let output = ((t.validate_uninstall)(data, progress, cancel.read_only(), true)).await?;
            Ok(Response::ValidatedUninstall(output))
        }
        Request::Uninstall {
            task_type_id,
            data,
            mut progress_sender,
        } => {
            let t = SETUP_SV.read().task_type(&task_type_id)?;
            let progress = var(Progress::indeterminate());
            progress
                .hook(move |a| {
                    let p = a.value();
                    progress_sender.send_blocking((p.fct(), p.msg().get())).is_ok()
                })
                .perm();
            (t.uninstall)(data, progress, true).await?;
            Ok(Response::Uninstalled)
        }
        #[cfg(feature = "save")]
        Request::SaveUninstall { data, file } => {
            if let Err(e) = data.save(file.clone()).await {
                Err(SetupTaskError::io(file, e))?;
            }
            Ok(Response::SavedUninstall)
        }
        #[cfg(feature = "save")]
        Request::CleanupUninstall { file } => {
            if let Err(e) = zng_task::fs::remove_file(&file).await
                && !matches!(e.kind(), ErrorKind::NotFound)
            {
                Err(SetupTaskError::io(file.clone(), e))?;
            }

            let install_location = file.parent().unwrap();
            if let Err(e) = zng_task::fs::remove_dir(install_location).await
                && !matches!(e.kind(), ErrorKind::NotFound | ErrorKind::DirectoryNotEmpty)
            {
                Err(SetupTaskError::io(install_location.to_path_buf(), e))?;
            }
            Ok(Response::CleanupUninstall)
        }
    }
}

pub async fn app_spawn() -> std::io::Result<Client> {
    let w = zng_task::process::worker::Worker::new().elevate().spawn(WORKER_NAME).await?;
    Ok(Client(w))
}

impl Client {
    pub(crate) fn prepare_install(
        &mut self,
        task_type_id: TaskTypeId,
        config: RawConfigValue,
        update: Option<RawConfigValue>,
        progress: &Var<Progress>,
        cancel: &Var<bool>,
    ) -> impl Future<Output = Result<RawConfigValue, SetupTaskError>> + Send + 'static + use<> {
        let (mut cancel_sender, cancel_receiver) = self.0.mux_channel();
        let (progress_sender, mut progress_receiver) = self.0.mux_channel();
        cancel
            .hook(move |a| {
                if *a.value() {
                    let _ = cancel_sender.send_blocking(true);
                    return false;
                }
                true
            })
            .perm();
        zng_task::spawn(async_clmv!(progress, {
            while let Ok((f, m)) = progress_receiver.recv().await {
                progress.set(Progress::from_fct(f).with_msg(m));
            }
        }));

        let task = self.0.run(Request::PrepareInstall {
            task_type_id,
            config,
            update,
            cancel_receiver,
            progress_sender,
        });
        async move {
            let r = match task.await {
                Ok(r) => r,
                Err(e) => return Err(SetupTaskError::other(e)),
            };
            match r? {
                Response::PreparedInstall(r) => Ok(r),
                _ => unreachable!(),
            }
        }
    }

    pub(crate) fn cancel_prepared(
        &mut self,
        task_type_id: TaskTypeId,
        data: RawConfigValue,
        progress: &Var<Progress>,
    ) -> impl Future<Output = Result<(), SetupTaskError>> + Send + 'static + use<> {
        let (progress_sender, mut progress_receiver) = self.0.mux_channel();
        zng_task::spawn(async_clmv!(progress, {
            while let Ok((f, m)) = progress_receiver.recv().await {
                progress.set(Progress::from_fct(f).with_msg(m));
            }
        }));
        let task = self.0.run(Request::CancelInstall {
            task_type_id,
            data,
            progress_sender,
        });
        async move {
            let r = match task.await {
                Ok(r) => r,
                Err(e) => return Err(SetupTaskError::other(e)),
            };
            match r? {
                Response::CancelledInstall => Ok(()),
                _ => unreachable!(),
            }
        }
    }

    pub(crate) fn install(
        &mut self,
        task_type_id: TaskTypeId,
        data: RawConfigValue,
        progress: &Var<Progress>,
    ) -> impl Future<Output = Result<RawConfigValue, InstallTaskError<RawConfigValue>>> + Send + 'static + use<> {
        let (progress_sender, mut progress_receiver) = self.0.mux_channel();
        zng_task::spawn(async_clmv!(progress, {
            while let Ok((f, m)) = progress_receiver.recv().await {
                progress.set(Progress::from_fct(f).with_msg(m));
            }
        }));
        let task = self.0.run(Request::Install {
            task_type_id,
            data,
            progress_sender,
        });
        async move {
            let r = match task.await {
                Ok(r) => r,
                Err(e) => {
                    return Err(InstallTaskError {
                        error: SetupTaskError::other(e),
                        clean_data: None,
                    });
                }
            };
            let r = match r {
                Ok(r) => r,
                Err(e) => match InstallTaskError::try_from(e) {
                    Ok(e) => return Err(e),
                    Err(e) => {
                        return Err(InstallTaskError {
                            error: e,
                            clean_data: None,
                        });
                    }
                },
            };
            match r {
                Response::Installed(r) => Ok(r),
                _ => unreachable!(),
            }
        }
    }

    #[cfg(feature = "save")]
    pub(crate) fn save_uninstall(
        &mut self,
        data: crate::UninstallConfig,
        file: PathBuf,
    ) -> impl Future<Output = Result<(), SetupTaskError>> + Send + 'static + use<> {
        let task = self.0.run(Request::SaveUninstall { data, file });
        async move {
            let r = match task.await {
                Ok(r) => r,
                Err(e) => return Err(SetupTaskError::other(e)),
            };
            match r? {
                Response::SavedUninstall => Ok(()),
                _ => unreachable!(),
            }
        }
    }

    #[cfg(feature = "save")]
    pub(crate) fn cleanup_uninstall(&mut self, file: PathBuf) -> impl Future<Output = Result<(), SetupTaskError>> + Send + 'static + use<> {
        let task = self.0.run(Request::CleanupUninstall { file });
        async move {
            let r = match task.await {
                Ok(r) => r,
                Err(e) => return Err(SetupTaskError::other(e)),
            };
            match r? {
                Response::CleanupUninstall => Ok(()),
                _ => unreachable!(),
            }
        }
    }

    pub(crate) fn validate_uninstall(
        &mut self,
        task_type_id: TaskTypeId,
        data: RawConfigValue,
        progress: &Var<Progress>,
        cancel: &Var<bool>,
    ) -> impl Future<Output = Result<RawConfigValue, SetupTaskError>> + Send + 'static + use<> {
        let (mut cancel_sender, cancel_receiver) = self.0.mux_channel();
        let (progress_sender, mut progress_receiver) = self.0.mux_channel();
        cancel
            .hook(move |a| {
                if *a.value() {
                    let _ = cancel_sender.send_blocking(true);
                    return false;
                }
                true
            })
            .perm();
        zng_task::spawn(async_clmv!(progress, {
            while let Ok((f, m)) = progress_receiver.recv().await {
                progress.set(Progress::from_fct(f).with_msg(m));
            }
        }));

        let task = self.0.run(Request::ValidateUninstall {
            task_type_id,
            data,
            progress_sender,
            cancel_receiver,
        });
        async move {
            let r = match task.await {
                Ok(r) => r,
                Err(e) => return Err(SetupTaskError::other(e)),
            };
            match r? {
                Response::ValidatedUninstall(c) => Ok(c),
                _ => unreachable!(),
            }
        }
    }

    pub(crate) fn uninstall(
        &mut self,
        task_type_id: TaskTypeId,
        data: RawConfigValue,
        progress: &Var<Progress>,
    ) -> impl Future<Output = Result<(), SetupTaskError>> + Send + 'static + use<> {
        let (progress_sender, mut progress_receiver) = self.0.mux_channel();
        zng_task::spawn(async_clmv!(progress, {
            while let Ok((f, m)) = progress_receiver.recv().await {
                progress.set(Progress::from_fct(f).with_msg(m));
            }
        }));
        let task = self.0.run(Request::Uninstall {
            task_type_id,
            data,
            progress_sender,
        });
        async move {
            let r = match task.await {
                Ok(r) => r,
                Err(e) => return Err(SetupTaskError::other(e)),
            };
            match r? {
                Response::Uninstalled => Ok(()),
                _ => unreachable!(),
            }
        }
    }
}

#[derive(Serialize, Deserialize)]
enum Request {
    PrepareInstall {
        task_type_id: TaskTypeId,
        config: RawConfigValue,
        update: Option<RawConfigValue>,
        cancel_receiver: WorkerMuxReceiver<bool>,
        progress_sender: WorkerMuxSender<(Factor, Txt)>,
    },
    Install {
        task_type_id: TaskTypeId,
        data: RawConfigValue,
        progress_sender: WorkerMuxSender<(Factor, Txt)>,
    },
    CancelInstall {
        task_type_id: TaskTypeId,
        data: RawConfigValue,
        progress_sender: WorkerMuxSender<(Factor, Txt)>,
    },
    ValidateUninstall {
        task_type_id: TaskTypeId,
        data: RawConfigValue,
        cancel_receiver: WorkerMuxReceiver<bool>,
        progress_sender: WorkerMuxSender<(Factor, Txt)>,
    },
    Uninstall {
        task_type_id: TaskTypeId,
        data: RawConfigValue,
        progress_sender: WorkerMuxSender<(Factor, Txt)>,
    },
    #[cfg(feature = "save")]
    SaveUninstall { data: crate::UninstallConfig, file: PathBuf },
    #[cfg(feature = "save")]
    CleanupUninstall { file: PathBuf },
}
#[derive(Serialize, Deserialize)]
enum Response {
    PreparedInstall(RawConfigValue),
    Installed(RawConfigValue),
    CancelledInstall,
    ValidatedUninstall(RawConfigValue),
    Uninstalled,
    SavedUninstall,
    CleanupUninstall,
}

#[derive(Serialize, Deserialize)]
enum ElevatedSetupTaskError {
    CorruptedTaskData(Txt),
    UnknownType(TaskTypeId),
    Io(Vec<(PathBuf, SerializedIoError)>),
    Other(Vec<Txt>),
    RetryElevated,
    InstallError {
        error: Box<ElevatedSetupTaskError>,
        clean_data: Option<RawConfigValue>,
    },
}
impl From<SetupTaskError> for ElevatedSetupTaskError {
    fn from(e: SetupTaskError) -> Self {
        match e {
            SetupTaskError::CorruptedTaskData(e) => Self::CorruptedTaskData(e.to_txt()),
            SetupTaskError::UnknownType(t) => Self::UnknownType(t),
            SetupTaskError::Io(e) => Self::Io(
                e.into_iter()
                    .map(|(p, e)| {
                        let e = SerializedIoError::from(&*e);
                        (p, e)
                    })
                    .collect(),
            ),
            SetupTaskError::Other(e) => Self::Other(e.into_iter().map(|e| e.to_txt()).collect()),
            SetupTaskError::RetryElevated => Self::RetryElevated,
        }
    }
}
impl<I: ConfigValue> From<InstallTaskError<I>> for ElevatedSetupTaskError {
    fn from(e: InstallTaskError<I>) -> Self {
        Self::InstallError {
            error: Box::new(e.error.into()),
            clean_data: e.clean_data.and_then(|d| RawConfigValue::serialize(d).ok()),
        }
    }
}
impl From<ElevatedSetupTaskError> for SetupTaskError {
    fn from(e: ElevatedSetupTaskError) -> Self {
        match e {
            ElevatedSetupTaskError::CorruptedTaskData(e) => {
                let e: Box<dyn std::error::Error + Send + Sync> = e.into();
                Self::CorruptedTaskData(e.into())
            }
            ElevatedSetupTaskError::UnknownType(t) => Self::UnknownType(t),
            ElevatedSetupTaskError::Io(e) => Self::Io(e.into_iter().map(|(p, e)| (p, Arc::new(e.into()))).collect()),
            ElevatedSetupTaskError::Other(e) => Self::Other(
                e.into_iter()
                    .map(|e| {
                        let e: Box<dyn std::error::Error + Send + Sync> = e.into();
                        e.into()
                    })
                    .collect(),
            ),
            ElevatedSetupTaskError::RetryElevated => Self::RetryElevated,
            ElevatedSetupTaskError::InstallError { error, .. } => {
                tracing::error!("casting InstallTaskError as SetupTaskError");
                (*error).into()
            }
        }
    }
}
impl<I: ConfigValue> TryFrom<ElevatedSetupTaskError> for InstallTaskError<I> {
    type Error = SetupTaskError;

    fn try_from(e: ElevatedSetupTaskError) -> Result<Self, Self::Error> {
        match e {
            ElevatedSetupTaskError::InstallError { error, clean_data } => Ok(Self {
                error: (*error).into(),
                clean_data: match clean_data {
                    Some(d) => Some(d.deserialize().map_err(|e| SetupTaskError::CorruptedTaskData(Arc::new(e)))?),
                    None => None,
                },
            }),
            e => Err(e.into()),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct SerializedIoError {
    pub kind: SerializedErrorKind,
    pub message: Txt,
}

#[derive(Serialize, Deserialize)]
enum SerializedErrorKind {
    NotFound,
    PermissionDenied,
    ConnectionRefused,
    ConnectionReset,
    HostUnreachable,
    NetworkUnreachable,
    ConnectionAborted,
    NotConnected,
    AddrInUse,
    AddrNotAvailable,
    NetworkDown,
    BrokenPipe,
    AlreadyExists,
    WouldBlock,
    NotADirectory,
    IsADirectory,
    DirectoryNotEmpty,
    ReadOnlyFilesystem,
    StaleNetworkFileHandle,
    InvalidInput,
    InvalidData,
    TimedOut,
    WriteZero,
    StorageFull,
    NotSeekable,
    QuotaExceeded,
    FileTooLarge,
    ResourceBusy,
    ExecutableFileBusy,
    Deadlock,
    CrossesDevices,
    TooManyLinks,
    InvalidFilename,
    ArgumentListTooLong,
    Interrupted,
    Unsupported,
    UnexpectedEof,
    OutOfMemory,
    Other,
}

impl From<ErrorKind> for SerializedErrorKind {
    fn from(kind: ErrorKind) -> Self {
        match kind {
            ErrorKind::NotFound => Self::NotFound,
            ErrorKind::PermissionDenied => Self::PermissionDenied,
            ErrorKind::ConnectionRefused => Self::ConnectionRefused,
            ErrorKind::ConnectionReset => Self::ConnectionReset,
            ErrorKind::HostUnreachable => Self::HostUnreachable,
            ErrorKind::NetworkUnreachable => Self::NetworkUnreachable,
            ErrorKind::ConnectionAborted => Self::ConnectionAborted,
            ErrorKind::NotConnected => Self::NotConnected,
            ErrorKind::AddrInUse => Self::AddrInUse,
            ErrorKind::AddrNotAvailable => Self::AddrNotAvailable,
            ErrorKind::NetworkDown => Self::NetworkDown,
            ErrorKind::BrokenPipe => Self::BrokenPipe,
            ErrorKind::AlreadyExists => Self::AlreadyExists,
            ErrorKind::WouldBlock => Self::WouldBlock,
            ErrorKind::NotADirectory => Self::NotADirectory,
            ErrorKind::IsADirectory => Self::IsADirectory,
            ErrorKind::DirectoryNotEmpty => Self::DirectoryNotEmpty,
            ErrorKind::ReadOnlyFilesystem => Self::ReadOnlyFilesystem,
            ErrorKind::StaleNetworkFileHandle => Self::StaleNetworkFileHandle,
            ErrorKind::InvalidInput => Self::InvalidInput,
            ErrorKind::InvalidData => Self::InvalidData,
            ErrorKind::TimedOut => Self::TimedOut,
            ErrorKind::WriteZero => Self::WriteZero,
            ErrorKind::StorageFull => Self::StorageFull,
            ErrorKind::NotSeekable => Self::NotSeekable,
            ErrorKind::QuotaExceeded => Self::QuotaExceeded,
            ErrorKind::FileTooLarge => Self::FileTooLarge,
            ErrorKind::ResourceBusy => Self::ResourceBusy,
            ErrorKind::ExecutableFileBusy => Self::ExecutableFileBusy,
            ErrorKind::Deadlock => Self::Deadlock,
            ErrorKind::CrossesDevices => Self::CrossesDevices,
            ErrorKind::TooManyLinks => Self::TooManyLinks,
            ErrorKind::InvalidFilename => Self::InvalidFilename,
            ErrorKind::ArgumentListTooLong => Self::ArgumentListTooLong,
            ErrorKind::Interrupted => Self::Interrupted,
            ErrorKind::Unsupported => Self::Unsupported,
            ErrorKind::UnexpectedEof => Self::UnexpectedEof,
            ErrorKind::OutOfMemory => Self::OutOfMemory,
            _ => Self::Other,
        }
    }
}

impl From<SerializedErrorKind> for ErrorKind {
    fn from(kind: SerializedErrorKind) -> Self {
        match kind {
            SerializedErrorKind::NotFound => Self::NotFound,
            SerializedErrorKind::PermissionDenied => Self::PermissionDenied,
            SerializedErrorKind::ConnectionRefused => Self::ConnectionRefused,
            SerializedErrorKind::ConnectionReset => Self::ConnectionReset,
            SerializedErrorKind::HostUnreachable => Self::HostUnreachable,
            SerializedErrorKind::NetworkUnreachable => Self::NetworkUnreachable,
            SerializedErrorKind::ConnectionAborted => Self::ConnectionAborted,
            SerializedErrorKind::NotConnected => Self::NotConnected,
            SerializedErrorKind::AddrInUse => Self::AddrInUse,
            SerializedErrorKind::AddrNotAvailable => Self::AddrNotAvailable,
            SerializedErrorKind::NetworkDown => Self::NetworkDown,
            SerializedErrorKind::BrokenPipe => Self::BrokenPipe,
            SerializedErrorKind::AlreadyExists => Self::AlreadyExists,
            SerializedErrorKind::WouldBlock => Self::WouldBlock,
            SerializedErrorKind::NotADirectory => Self::NotADirectory,
            SerializedErrorKind::IsADirectory => Self::IsADirectory,
            SerializedErrorKind::DirectoryNotEmpty => Self::DirectoryNotEmpty,
            SerializedErrorKind::ReadOnlyFilesystem => Self::ReadOnlyFilesystem,
            SerializedErrorKind::StaleNetworkFileHandle => Self::StaleNetworkFileHandle,
            SerializedErrorKind::InvalidInput => Self::InvalidInput,
            SerializedErrorKind::InvalidData => Self::InvalidData,
            SerializedErrorKind::TimedOut => Self::TimedOut,
            SerializedErrorKind::WriteZero => Self::WriteZero,
            SerializedErrorKind::StorageFull => Self::StorageFull,
            SerializedErrorKind::NotSeekable => Self::NotSeekable,
            SerializedErrorKind::QuotaExceeded => Self::QuotaExceeded,
            SerializedErrorKind::FileTooLarge => Self::FileTooLarge,
            SerializedErrorKind::ResourceBusy => Self::ResourceBusy,
            SerializedErrorKind::ExecutableFileBusy => Self::ExecutableFileBusy,
            SerializedErrorKind::Deadlock => Self::Deadlock,
            SerializedErrorKind::CrossesDevices => Self::CrossesDevices,
            SerializedErrorKind::TooManyLinks => Self::TooManyLinks,
            SerializedErrorKind::InvalidFilename => Self::InvalidFilename,
            SerializedErrorKind::ArgumentListTooLong => Self::ArgumentListTooLong,
            SerializedErrorKind::Interrupted => Self::Interrupted,
            SerializedErrorKind::Unsupported => Self::Unsupported,
            SerializedErrorKind::UnexpectedEof => Self::UnexpectedEof,
            SerializedErrorKind::OutOfMemory => Self::OutOfMemory,
            SerializedErrorKind::Other => Self::Other,
        }
    }
}

impl From<&io::Error> for SerializedIoError {
    fn from(err: &io::Error) -> Self {
        Self {
            kind: err.kind().into(),
            message: err.to_txt(),
        }
    }
}

impl From<SerializedIoError> for io::Error {
    fn from(ser: SerializedIoError) -> Self {
        io::Error::new(ser.kind.into(), ser.message)
    }
}

/// Gets if creating/writing files in `path` requires more access rights than the current process possess.
///
/// Note that this might be a false positive, or rights change while access is requested, it is only a
/// strong hint that admin/root access should be requested.
pub fn hint_path_requires_elevation(path: &std::path::Path) -> std::io::Result<bool> {
    let mut existing_ancestor = path;
    while !existing_ancestor.exists() {
        match existing_ancestor.parent() {
            Some(parent) => existing_ancestor = parent,
            None => return Ok(true),
        }
    }
    if !existing_ancestor.is_dir() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "An ancestor path exists as a regular file",
        ));
    }

    let probe_path = existing_ancestor.join(format!(".zng-worker-access-probe-{}", std::process::id()));

    match std::fs::OpenOptions::new().write(true).create_new(true).open(&probe_path) {
        Ok(file) => {
            drop(file);
            let _ = std::fs::remove_file(&probe_path);
            Ok(false) // Writable by current user
        }
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Ok(true),
        Err(e) => Err(e),
    }
}
