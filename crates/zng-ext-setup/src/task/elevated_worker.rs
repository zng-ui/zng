// use serde::*;
// use std::{
//     io::{self, ErrorKind},
//     path::PathBuf,
//     sync::Arc,
// };

// use zng_ext_config::RawConfigValue;
// use zng_txt::{ToTxt, Txt};

// use crate::task::{SetupTaskError, TaskTypeId};

// const WORKER_NAME: &str = "zng-ext-setup-elevated-worker";

// pub(crate) type ElevatedWorker = zng_task::process::worker::Worker<RunElevatedInput, RunElevatedOutput>;

// zng_env::on_process_start!(|args| {
//     if args.yield_count == 0 {
//         return args.yield_once();
//     }
//     zng_task::process::worker::run_worker(WORKER_NAME, async |a| worker_run(a.request).await);
// });
// async fn worker_run(input: RunElevatedInput) -> Result<RawConfigValue, SerializedSetupTaskError> {
//     let _ = input; // TODO(breaking) need breaking change to implement this
//     todo!()
// }

// pub async fn app_spawn() -> std::io::Result<ElevatedWorker> {
//     ElevatedWorker::start_elevated(WORKER_NAME).await
// }

// #[derive(Serialize, Deserialize)]
// pub(crate) struct RunElevatedInput {
//     task_type_id: TaskTypeId,
//     name: Txt,
//     args: RawConfigValue,
// }

// #[derive(Serialize, Deserialize)]
// pub(crate) struct RunElevatedOutput {
//     output: Result<RawConfigValue, SerializedSetupTaskError>,
// }

// #[derive(Serialize, Deserialize)]
// enum SerializedSetupTaskError {
//     CorruptedTaskData(Txt),
//     UnknownType(TaskTypeId),
//     Io(Vec<(PathBuf, SerializedIoError)>),
//     Other(Vec<Txt>),
//     UnknownElevatedStep(Txt),
// }
// impl From<SetupTaskError> for SerializedSetupTaskError {
//     fn from(e: SetupTaskError) -> Self {
//         match e {
//             SetupTaskError::CorruptedTaskData(e) => Self::CorruptedTaskData(e.to_txt()),
//             SetupTaskError::UnknownType(t) => Self::UnknownType(t),
//             SetupTaskError::Io(e) => Self::Io(
//                 e.into_iter()
//                     .map(|(p, e)| {
//                         let e = SerializedIoError::from(&*e);
//                         (p, e)
//                     })
//                     .collect(),
//             ),
//             SetupTaskError::Other(e) => Self::Other(e.into_iter().map(|e| e.to_txt()).collect()),
//             SetupTaskError::UnknownElevatedStep(name) => Self::UnknownElevatedStep(name),
//         }
//     }
// }
// impl From<SerializedSetupTaskError> for SetupTaskError {
//     fn from(e: SerializedSetupTaskError) -> Self {
//         match e {
//             SerializedSetupTaskError::CorruptedTaskData(e) => {
//                 let e: Box<dyn std::error::Error + Send + Sync> = e.into();
//                 Self::CorruptedTaskData(e.into())
//             }
//             SerializedSetupTaskError::UnknownType(t) => Self::UnknownType(t),
//             SerializedSetupTaskError::Io(e) => Self::Io(e.into_iter().map(|(p, e)| (p, Arc::new(e.into()))).collect()),
//             SerializedSetupTaskError::Other(e) => Self::Other(
//                 e.into_iter()
//                     .map(|e| {
//                         let e: Box<dyn std::error::Error + Send + Sync> = e.into();
//                         e.into()
//                     })
//                     .collect(),
//             ),
//             SerializedSetupTaskError::UnknownElevatedStep(name) => Self::UnknownElevatedStep(name),
//         }
//     }
// }

// #[derive(Serialize, Deserialize)]
// struct SerializedIoError {
//     pub kind: SerializedErrorKind,
//     pub message: Txt,
// }

// #[derive(Serialize, Deserialize)]
// enum SerializedErrorKind {
//     NotFound,
//     PermissionDenied,
//     ConnectionRefused,
//     ConnectionReset,
//     HostUnreachable,
//     NetworkUnreachable,
//     ConnectionAborted,
//     NotConnected,
//     AddrInUse,
//     AddrNotAvailable,
//     NetworkDown,
//     BrokenPipe,
//     AlreadyExists,
//     WouldBlock,
//     NotADirectory,
//     IsADirectory,
//     DirectoryNotEmpty,
//     ReadOnlyFilesystem,
//     StaleNetworkFileHandle,
//     InvalidInput,
//     InvalidData,
//     TimedOut,
//     WriteZero,
//     StorageFull,
//     NotSeekable,
//     QuotaExceeded,
//     FileTooLarge,
//     ResourceBusy,
//     ExecutableFileBusy,
//     Deadlock,
//     CrossesDevices,
//     TooManyLinks,
//     InvalidFilename,
//     ArgumentListTooLong,
//     Interrupted,
//     Unsupported,
//     UnexpectedEof,
//     OutOfMemory,
//     Other,
// }

// impl From<ErrorKind> for SerializedErrorKind {
//     fn from(kind: ErrorKind) -> Self {
//         match kind {
//             ErrorKind::NotFound => Self::NotFound,
//             ErrorKind::PermissionDenied => Self::PermissionDenied,
//             ErrorKind::ConnectionRefused => Self::ConnectionRefused,
//             ErrorKind::ConnectionReset => Self::ConnectionReset,
//             ErrorKind::HostUnreachable => Self::HostUnreachable,
//             ErrorKind::NetworkUnreachable => Self::NetworkUnreachable,
//             ErrorKind::ConnectionAborted => Self::ConnectionAborted,
//             ErrorKind::NotConnected => Self::NotConnected,
//             ErrorKind::AddrInUse => Self::AddrInUse,
//             ErrorKind::AddrNotAvailable => Self::AddrNotAvailable,
//             ErrorKind::NetworkDown => Self::NetworkDown,
//             ErrorKind::BrokenPipe => Self::BrokenPipe,
//             ErrorKind::AlreadyExists => Self::AlreadyExists,
//             ErrorKind::WouldBlock => Self::WouldBlock,
//             ErrorKind::NotADirectory => Self::NotADirectory,
//             ErrorKind::IsADirectory => Self::IsADirectory,
//             ErrorKind::DirectoryNotEmpty => Self::DirectoryNotEmpty,
//             ErrorKind::ReadOnlyFilesystem => Self::ReadOnlyFilesystem,
//             ErrorKind::StaleNetworkFileHandle => Self::StaleNetworkFileHandle,
//             ErrorKind::InvalidInput => Self::InvalidInput,
//             ErrorKind::InvalidData => Self::InvalidData,
//             ErrorKind::TimedOut => Self::TimedOut,
//             ErrorKind::WriteZero => Self::WriteZero,
//             ErrorKind::StorageFull => Self::StorageFull,
//             ErrorKind::NotSeekable => Self::NotSeekable,
//             ErrorKind::QuotaExceeded => Self::QuotaExceeded,
//             ErrorKind::FileTooLarge => Self::FileTooLarge,
//             ErrorKind::ResourceBusy => Self::ResourceBusy,
//             ErrorKind::ExecutableFileBusy => Self::ExecutableFileBusy,
//             ErrorKind::Deadlock => Self::Deadlock,
//             ErrorKind::CrossesDevices => Self::CrossesDevices,
//             ErrorKind::TooManyLinks => Self::TooManyLinks,
//             ErrorKind::InvalidFilename => Self::InvalidFilename,
//             ErrorKind::ArgumentListTooLong => Self::ArgumentListTooLong,
//             ErrorKind::Interrupted => Self::Interrupted,
//             ErrorKind::Unsupported => Self::Unsupported,
//             ErrorKind::UnexpectedEof => Self::UnexpectedEof,
//             ErrorKind::OutOfMemory => Self::OutOfMemory,
//             _ => Self::Other,
//         }
//     }
// }

// impl From<SerializedErrorKind> for ErrorKind {
//     fn from(kind: SerializedErrorKind) -> Self {
//         match kind {
//             SerializedErrorKind::NotFound => Self::NotFound,
//             SerializedErrorKind::PermissionDenied => Self::PermissionDenied,
//             SerializedErrorKind::ConnectionRefused => Self::ConnectionRefused,
//             SerializedErrorKind::ConnectionReset => Self::ConnectionReset,
//             SerializedErrorKind::HostUnreachable => Self::HostUnreachable,
//             SerializedErrorKind::NetworkUnreachable => Self::NetworkUnreachable,
//             SerializedErrorKind::ConnectionAborted => Self::ConnectionAborted,
//             SerializedErrorKind::NotConnected => Self::NotConnected,
//             SerializedErrorKind::AddrInUse => Self::AddrInUse,
//             SerializedErrorKind::AddrNotAvailable => Self::AddrNotAvailable,
//             SerializedErrorKind::NetworkDown => Self::NetworkDown,
//             SerializedErrorKind::BrokenPipe => Self::BrokenPipe,
//             SerializedErrorKind::AlreadyExists => Self::AlreadyExists,
//             SerializedErrorKind::WouldBlock => Self::WouldBlock,
//             SerializedErrorKind::NotADirectory => Self::NotADirectory,
//             SerializedErrorKind::IsADirectory => Self::IsADirectory,
//             SerializedErrorKind::DirectoryNotEmpty => Self::DirectoryNotEmpty,
//             SerializedErrorKind::ReadOnlyFilesystem => Self::ReadOnlyFilesystem,
//             SerializedErrorKind::StaleNetworkFileHandle => Self::StaleNetworkFileHandle,
//             SerializedErrorKind::InvalidInput => Self::InvalidInput,
//             SerializedErrorKind::InvalidData => Self::InvalidData,
//             SerializedErrorKind::TimedOut => Self::TimedOut,
//             SerializedErrorKind::WriteZero => Self::WriteZero,
//             SerializedErrorKind::StorageFull => Self::StorageFull,
//             SerializedErrorKind::NotSeekable => Self::NotSeekable,
//             SerializedErrorKind::QuotaExceeded => Self::QuotaExceeded,
//             SerializedErrorKind::FileTooLarge => Self::FileTooLarge,
//             SerializedErrorKind::ResourceBusy => Self::ResourceBusy,
//             SerializedErrorKind::ExecutableFileBusy => Self::ExecutableFileBusy,
//             SerializedErrorKind::Deadlock => Self::Deadlock,
//             SerializedErrorKind::CrossesDevices => Self::CrossesDevices,
//             SerializedErrorKind::TooManyLinks => Self::TooManyLinks,
//             SerializedErrorKind::InvalidFilename => Self::InvalidFilename,
//             SerializedErrorKind::ArgumentListTooLong => Self::ArgumentListTooLong,
//             SerializedErrorKind::Interrupted => Self::Interrupted,
//             SerializedErrorKind::Unsupported => Self::Unsupported,
//             SerializedErrorKind::UnexpectedEof => Self::UnexpectedEof,
//             SerializedErrorKind::OutOfMemory => Self::OutOfMemory,
//             SerializedErrorKind::Other => Self::Other,
//         }
//     }
// }

// impl From<&io::Error> for SerializedIoError {
//     fn from(err: &io::Error) -> Self {
//         Self {
//             kind: err.kind().into(),
//             message: err.to_txt(),
//         }
//     }
// }

// impl From<SerializedIoError> for io::Error {
//     fn from(ser: SerializedIoError) -> Self {
//         io::Error::new(ser.kind.into(), ser.message)
//     }
// }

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
