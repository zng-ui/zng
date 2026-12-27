//! Async worker process tasks.
//!
//! This module defines a worker process that can run tasks in a separate process instance.
//!
//! Each worker process can run multiple tasks in parallel, the worker type is [`Worker`]. Note that this module does not offer a fork
//! implementation, the worker processes begin from the start state.
//!
//! You can use worker tasks to isolate code that potentially terminates the process, or to run tasks elevated as administrator/root on Windows, Linux and macOS.
//! Note that you only want to recover from panics in safe code consider using [`task::run_catch`] or [`task::wait_catch`] instead.
//!
//! You can send [IPC channel] endpoints in the task request messages, this can be useful for implementing progress reporting,
//! you can also send [`IpcBytes`] to efficiently share large byte blobs with the worker process.
//!
//! [`task::run_catch`]: crate::run_catch
//! [`task::wait_catch`]: crate::wait_catch
//! [IPC channel]: crate::channel::ipc_unbounded
//! [`IpcBytes`]: crate::channel::IpcBytes
//!
//! # Examples
//!
//! The example below demonstrates a worker-process setup that uses the same executable as the app-process.
//!
//! ```
//! # fn main() { }
//! # mod zng { pub mod env { pub use zng_env::*; } pub mod task { pub use zng_task::*; } }
//! # fn demo() {
//! fn main() {
//!     zng::env::init!();
//!     // normal app init..
//!     # zng::task::doc_test(false, on_click());
//! }
//! # }
//!
//! mod task1 {
//!     # use super::zng;
//!     use zng::{env, task::process::worker};
//!
//!     const NAME: &str = "zng::example::task1";
//!
//!     env::on_process_start!(|args| {
//!         // give tracing handlers a chance to observe the worker-process
//!         if args.yield_count == 0 {
//!             return args.yield_once();
//!         }
//!         // run the worker server
//!         if let Some(w) = worker::WorkerServer::connect(NAME) {
//!             w.run(work)
//!         }
//!     });
//!     async fn work(args: worker::RequestArgs<Request>) -> Response {
//!         let rsp = format!(
//!             "received 'task1' request `{:?}` in worker-process #{}",
//!             &args.request.data,
//!             std::process::id()
//!         );
//!         Response { data: rsp }
//!     }
//!
//!     #[derive(Debug, serde::Serialize, serde::Deserialize)]
//!     pub struct Request {
//!         pub data: String,
//!     }
//!
//!     #[derive(Debug, serde::Serialize, serde::Deserialize)]
//!     pub struct Response {
//!         pub data: String,
//!     }
//!
//!     // called in app-process
//!     pub async fn start() -> worker::WorkerClient<Request, Response> {
//!         worker::Worker::new().spawn(NAME).await.expect("cannot spawn 'task1'")
//!     }
//! }
//!
//! // This runs in the app-process, it starts a worker process and requests a task run.
//! async fn on_click() {
//!     println!("app-process #{} starting a worker", std::process::id());
//!     let mut worker = task1::start().await;
//!     // request a task run and await it.
//!     match worker
//!         .run(task1::Request {
//!             data: "request".to_owned(),
//!         })
//!         .await
//!     {
//!         Ok(task1::Response { data }) => println!("ok. {data}"),
//!         Err(e) => eprintln!("error: {e}"),
//!     }
//!     // multiple tasks can be requested in parallel, use `task::all!` to await ..
//!
//!     // the worker process can be gracefully shutdown, awaits all pending tasks.
//!     let _ = worker.shutdown().await;
//! }
//! ```
//!
//! Note that you can setup multiple workers the same executable, as long as the `on_process_start!` call happens
//! on different modules.
//!
//! # Connect Timeout
//!
//! If the worker process takes longer than 10 seconds to connect the tasks fails. This is more then enough in most cases, but
//! it can be too little in some test runner machines. You can set the `"ZNG_TASK_WORKER_TIMEOUT"` environment variable to a custom
//! timeout in seconds. The minimum value is 1 second, set to 0 or empty use the default timeout.

use std::{cell::RefCell, fmt, marker::PhantomData, mem, path::PathBuf, pin::Pin, process::Stdio, sync::Arc};

use futures_lite::io;
use parking_lot::Mutex;
use zng_clone_move::clmv;
use zng_time::Deadline;
use zng_txt::Txt;
use zng_unique_id::IdMap;
use zng_unit::TimeUnits as _;

use crate::{
    TaskPanicError,
    channel::{self, ChannelError, IpcReceiver, IpcSender, IpcValue, NamedIpcReceiver, NamedIpcSender},
    process::tap::{StderrTap, contains_ansi_csi, remove_ansi_csi},
};

use super::tap::PanicInfo;

const WORKER_VERSION: &str = "ZNG_TASK_IPC_WORKER_VERSION";
const WORKER_SERVER: &str = "ZNG_TASK_IPC_WORKER_SERVER";
const WORKER_NAME: &str = "ZNG_TASK_IPC_WORKER_NAME";

const WORKER_TIMEOUT: &str = "ZNG_TASK_WORKER_TIMEOUT";

/// The *App Process* and *Worker Process* must be build using the same exact version and this is
/// validated during run-time, causing a panic if the versions don't match.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Represents a worker process builder.
#[derive(Clone)]
pub struct Worker {
    program: PathBuf,
    envs: Vec<(Txt, Txt)>,
    args: Vec<Txt>,
    elevate: bool,
    elevate_prompt: Txt,
}
impl Default for Worker {
    fn default() -> Self {
        Self::new()
    }
}
impl Worker {
    /// New worker build with default configurations.
    pub fn new() -> Self {
        Self {
            program: std::env::current_exe().unwrap_or_default(),
            envs: vec![],
            args: vec![],
            elevate: false,
            elevate_prompt: Txt::default(),
        }
    }

    /// Use a custom executable path to run the worker.
    ///
    /// The custom `exe` must be compiled with the same exact `zng-task` dependency.
    /// By default workers use the [`current_exe`].
    ///
    /// [`current_exe`]: std::env::current_exe
    pub fn program(mut self, exe: impl Into<PathBuf>) -> Self {
        self.program = exe.into();
        self
    }

    /// Add custom command line `arg` to pass the worker process.
    pub fn arg(mut self, arg: impl Into<Txt>) -> Self {
        self.args.push(arg.into());
        self
    }

    /// Add multiple custom command line `args` to pass the worker process.
    pub fn args<S: Into<Txt>>(mut self, args: impl IntoIterator<Item = S>) -> Self {
        for arg in args {
            self.args.push(arg.into());
        }
        self
    }

    /// Insert or override an environment variable to set on the worker process.
    pub fn env(mut self, key: impl Into<Txt>, value: impl Into<Txt>) -> Self {
        self.envs.push((key.into(), value.into()));
        self
    }

    /// Insert or override multiple environment variables to set on the worker process.
    pub fn envs<K: Into<Txt>, V: Into<Txt>>(mut self, env_vars: impl IntoIterator<Item = (K, V)>) -> Self {
        for (key, value) in env_vars {
            self.envs.push((key.into(), value.into()));
        }
        self
    }

    /// Run the worker elevated, with admin rights on Windows or as root on Unix.
    ///
    /// Note that when the app-process is already running elevated this is ignored.
    ///
    /// ## Limitations
    ///
    /// The input type must not contains IPC resources (channels, `IpcBytes`), transferring these objects
    /// requires cloning system handles into the worker-process from the app-process, that will fail with access denied.
    /// The output type could in principle contain IPC resources, but currently this panics on Windows, this might be solved upstream in the
    /// `ipc-channel` crate (last reviewed v0.23.2).
    ///
    /// You can use [`WorkerClient::mux_channel`] as a workaround, these virtual channels are multiplexed over the worker input/output channels
    /// so they always work. A workaround for `IpcBytes` is sending a cloned `Vec<u8>`, or if the payload is too
    /// big, saving to a temporary file and sending only the file path, if your security constrains allow it.
    ///
    /// On Unix (Linux and macOS) a `/tmp` directory is used to pass the worker input/output channel names, this can fail if the root instance runs
    /// in an isolated mount namespace, such as a PrivateTmp service or a container, this is unlikely to affect normal desktop or CLI apps, but if you
    /// are targeting such an environment a workaround would be to use the normal `start_other` instead, with a proxy executable that negotiations the
    /// elevation of the worker instance.
    pub fn elevate(mut self) -> Self {
        self.elevate = true;
        self
    }

    /// Custom `message` to show on the system elevate request dialog.
    ///
    /// ## Support
    ///
    /// Currently only macOS shows the custom message.
    ///
    /// Windows uses the icon and name metadata embedded on the executable.
    ///
    /// Linux uses the installed metadata in `/usr/share/polkit-1/actions/app.policy` if present or just the executable file name.
    pub fn elevate_prompt(mut self, message: impl Into<Txt>) -> Self {
        self.elevate_prompt = message.into();
        self
    }

    /// Spawn a worker process using the worker configuration and `worker_name`.
    ///
    /// Note that the worker process must call [`WorkerServer::connect`] at startup, with the same `worker_name`.
    /// You can use [`zng_env::on_process_start!`] to inject startup code that runs as worker.
    pub async fn spawn<I: IpcValue, O: IpcValue>(&self, worker_name: impl Into<Txt>) -> io::Result<WorkerClient<I, O>> {
        WorkerClient::spawn_impl(self, worker_name.into()).await
    }

    /// Spawn a worker process, run a single task and shutdown.
    pub async fn run<I: IpcValue, O: IpcValue>(&self, worker_name: impl Into<Txt>, input: I) -> io::Result<O> {
        let mut w = self.spawn(worker_name).await?;
        let output = w.run(input).await;
        if let Err(e) = w.shutdown().await {
            tracing::error!("one-shot worker shutdown failed, {e}");
        }
        Ok(output?)
    }
}

/// Represents a running worker process.
///
/// Use [`Worker`] build build and spawn a process.
pub struct WorkerClient<I: IpcValue, O: IpcValue> {
    running: Option<(std::thread::JoinHandle<()>, WorkerProcess)>,

    sender: Arc<Mutex<IpcSender<Request<I>>>>,
    requests: Arc<Mutex<IdMap<RequestId, channel::Sender<O>>>>,

    mux_ctx: Option<Box<dyn WorkerContext>>,

    _p: PhantomData<fn(I) -> O>,

    crash: Option<WorkerCrashError>,
}
enum WorkerProcess {
    Std {
        worker: std::process::Child,
        stderr_tap: StderrTap,
    },
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    UnixElevated {
        worker: std::process::Child,
        stderr_tap: StderrTap,
    },
    #[cfg(windows)]
    WindowsElevated { handle: usize },
}
impl WorkerProcess {
    /// Some code means worker exited.
    fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        match self {
            WorkerProcess::Std { worker, .. } => worker.try_wait(),
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            WorkerProcess::UnixElevated { worker, .. } => worker.try_wait(),
            #[cfg(windows)]
            WorkerProcess::WindowsElevated { handle } => Ok(windows_impl::try_wait(*handle, 50)?),
        }
    }

    fn kill_wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        match self {
            WorkerProcess::Std { worker, .. } => {
                worker.kill()?;
                worker.wait()
            }
            #[cfg(target_os = "linux")]
            WorkerProcess::UnixElevated { worker, .. } => {
                // pkexec kills the worker process when it is killed
                worker.kill()?;
                worker.wait()
            }
            #[cfg(target_os = "macos")]
            WorkerProcess::UnixElevated { worker, .. } => {
                // shell script does not kill worker process when it is killed, wait 1s like Windows
                let _ = worker.kill();
                for _ in 0..10 {
                    match worker.try_wait()? {
                        Some(s) => return Ok(s),
                        None => {
                            std::thread::sleep(std::time::Duration::from_millis(100));
                            continue;
                        }
                    }
                }
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "cannot kill elevated process and it did not exit after 1s",
                ))
            }
            #[cfg(windows)]
            WorkerProcess::WindowsElevated { handle } => match windows_impl::try_wait(*handle, 1000)? {
                Some(s) => Ok(s),
                None => Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "cannot kill elevated process and it did not exit after 1s",
                )),
            },
        }
    }

    fn into_stderr(self, remove_ansi_csi: bool) -> Txt {
        match self {
            WorkerProcess::Std { stderr_tap, .. } => stderr_tap.into_txt_blocking(remove_ansi_csi),
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            WorkerProcess::UnixElevated { stderr_tap, .. } => stderr_tap.into_txt_blocking(remove_ansi_csi),
            #[cfg(windows)]
            WorkerProcess::WindowsElevated { .. } => "<cannot read stderr from elevated>".into(),
        }
    }
}

impl<I: IpcValue, O: IpcValue> WorkerClient<I, O> {
    async fn spawn_impl(p: &Worker, worker_name: Txt) -> std::io::Result<Self> {
        let exe = dunce::canonicalize(&p.program)?;

        let elevate = p.elevate;
        let elevate = cfg_select! {
            windows => elevate && super::is_elevated().ok() != Some(true),
            target_os = "linux" => elevate && super::is_elevated().ok() != Some(true),
            target_os = "macos" => elevate && super::is_elevated().ok() != Some(true),
            _ => false,
        };

        #[cfg(not(target_os = "macos"))]
        let _ = &p.elevate_prompt;

        // use two named channels instead of a single temporary one that sends channels
        // because elevated workers can only connect with named channels
        //
        // on macOS root channels need to be created on the worker-process
        cfg_select! {
            target_os = "macos" => {
                let request_sender;
                let response_receiver;
                let server_names;
                if elevate {
                    request_sender = None;
                    response_receiver = None;
                    server_names = None;
                } else {
                    request_sender = Some(NamedIpcSender::<Request<I>>::new()?);
                    response_receiver = Some(NamedIpcReceiver::<Response<O>>::new()?);
                    server_names = Some(format!("{}-zng-worker-{}", request_sender.as_ref().unwrap().name(), response_receiver.as_ref().unwrap().name()));
                }
            }
            _ => {
                let request_sender = NamedIpcSender::<Request<I>>::new()?;
                let response_receiver = NamedIpcReceiver::<Response<O>>::new()?;
                let server_names = format!("{}-zng-worker-{}", request_sender.name(), response_receiver.name());
            }
        }

        // in !elevate runs these vars and `env_vars` are set on the std Command
        // in elevate these vars are written to `init_vars_path` and `env_vars` is send over channel
        //  to avoid potentially writing secrets to disk
        let worker_env_vars = cfg_select! {
            target_os = "macos" => if elevate {
                &[
                    (WORKER_VERSION, crate::process::worker::VERSION),
                    (WORKER_NAME, worker_name.as_str()),
                ][..]
            } else {
                &[
                    (WORKER_VERSION, crate::process::worker::VERSION),
                    (WORKER_SERVER, server_names.as_ref().unwrap().as_str()),
                    (WORKER_NAME, worker_name.as_str()),
                ][..]
            },
            _ => &[
                (WORKER_VERSION, crate::process::worker::VERSION),
                (WORKER_SERVER, server_names.as_str()),
                (WORKER_NAME, worker_name.as_str()),
            ]
        };

        #[cfg(target_os = "macos")]
        let mut channel_names = None;

        let (mut worker, elevated_env_vars) = if elevate {
            #[cfg(windows)]
            {
                let init_file = windows_impl::write_init_vars(worker_env_vars)?;
                let handle = windows_impl::spawn_elevated_worker(exe, &p.args).await?;
                windows_impl::commit_init_vars(init_file, handle)?;
                (WorkerProcess::WindowsElevated { handle }, p.envs.clone())
            }
            #[cfg(any(target_os = "linux", target_os = "macos"))]
            {
                #[cfg(target_os = "linux")]
                let (_lock, init_path) = linux_impl::lock_write_init_vars(&exe, worker_env_vars)?;
                #[cfg(target_os = "macos")]
                let (_lock, init_path, channels_path) = macos_impl::lock_write_init_vars(&exe, worker_env_vars)?;

                #[cfg(target_os = "linux")]
                let mut elevator = linux_impl::worker_elevator(exe, &p.args);
                #[cfg(target_os = "macos")]
                let mut elevator = macos_impl::worker_elevator(exe, &p.args, &p.elevate_prompt);

                let mut elevator = blocking::unblock(move || elevator.spawn()).await?;
                let stderr_tap = StderrTap::new_blocking(elevator.stderr.take().unwrap());

                // wait user answer to password dialog (5 minutes)
                let max_time = 5.minutes().as_millis() / 100;
                for time in 0..=max_time {
                    crate::deadline(100.ms()).await;
                    if !init_path.exists() {
                        // worker is running
                        break;
                    }
                    if let Some(s) = elevator.try_wait()? {
                        let stderr = stderr_tap.into_txt(true).await;
                        #[cfg(target_os = "macos")]
                        let is_cancel = matches!(s.code(), Some(1)) && stderr.contains("User canceled");
                        #[cfg(target_os = "linux")]
                        let is_cancel = matches!(s.code(), Some(126));
                        return Err(if is_cancel {
                            std::io::Error::new(
                                std::io::ErrorKind::PermissionDenied,
                                "cannot spawn elevated worker, user cancelled prompt",
                            )
                        } else {
                            std::io::Error::other(format!("cannot spawn elevated worker\nexit code: {s:?}\nstderr:\n{stderr}"))
                        });
                    }
                    if time == max_time {
                        use std::fmt::Write as _;
                        let mut msg = "elevated worker did not spawn after 5min".to_owned();
                        if let Err(e) = elevator.kill() {
                            write!(&mut msg, "\nkill error: {e:?}").unwrap();
                        }
                        let r = elevator.wait();
                        let stderr = stderr_tap.into_txt(true).await;
                        write!(&mut msg, "\nkill result: {r:?}\nstderr:\n{stderr}").unwrap();
                        return Err(std::io::Error::other(msg));
                    }
                }
                #[cfg(target_os = "macos")]
                {
                    use std::io::BufRead as _;
                    channel_names = Some({
                        let f = std::fs::File::open(channels_path)?;
                        let line = std::io::BufReader::new(f)
                            .lines()
                            .next()
                            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "expected channel names"))??;
                        let (a, b) = line
                            .split_once("-zng-worker-")
                            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "expected channel names"))?;
                        (a.to_owned(), b.to_owned())
                    });
                }

                (
                    WorkerProcess::UnixElevated {
                        worker: elevator,
                        stderr_tap,
                    },
                    p.envs.clone(),
                )
            }
            #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
            unreachable!();
        } else {
            let mut worker = std::process::Command::new(exe);
            for (key, value) in p
                .envs
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .chain(worker_env_vars.iter().copied())
            {
                worker.env(key, value);
            }
            for arg in p.args.iter() {
                worker.arg(arg);
            }

            worker.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());

            let mut worker = blocking::unblock(move || worker.spawn()).await?;

            let stderr_tap = StderrTap::new_blocking(worker.stderr.take().unwrap());
            (WorkerProcess::Std { worker, stderr_tap }, vec![])
        };

        let timeout = match std::env::var(WORKER_TIMEOUT) {
            Ok(t) if !t.is_empty() => match t.parse::<u64>() {
                Ok(t) => t.max(1),
                Err(e) => {
                    tracing::error!("invalid {WORKER_TIMEOUT:?} value, {e}");
                    10
                }
            },
            _ => 10,
        };

        cfg_select! {
            target_os = "macos" => {
                let req;
                let resp;
                if let Some((s, r)) = channel_names {
                    req = IpcSender::connect(s);
                    resp = if let Err(e) = &req {
                        Err(e.clone())
                    } else {
                        IpcReceiver::connect(r)
                    };
                } else {
                    req = request_sender.unwrap().connect_deadline(timeout.secs()).await;
                    resp = if let Err(e) = &req {
                        Err(e.clone())
                    } else {
                        response_receiver.unwrap().connect_deadline(timeout.secs()).await
                    };
                }
                let mut request_sender = req;
                let mut response_receiver = resp;
            }
            _ => {
                let mut request_sender = request_sender.connect_deadline(timeout.secs()).await;
                let mut response_receiver = if let Err(e) = &request_sender {
                    Err(e.clone())
                } else {
                    response_receiver.connect_deadline(timeout.secs()).await
                };
            }
        }

        if let Ok(s) = &mut request_sender
            && let Ok(r) = &mut response_receiver
        {
            if let Err(e) = s.send_blocking(Request::Init(elevated_env_vars)) {
                request_sender = Err(e);
            } else {
                match r.recv_deadline(timeout.secs()).await {
                    Ok(r) => match r {
                        Response::Inited => {}
                        _ => panic!("unexpected init response"),
                    },
                    Err(e) => response_receiver = Err(e),
                }
            }
        }

        let (request_sender, mut response_receiver) = match (request_sender, response_receiver) {
            (Ok(s), Ok(r)) => (s, r),
            (Err(ce), _) | (_, Err(ce)) => {
                let cleanup = blocking::unblock(move || worker.kill_wait()).await;
                let cleanup = match cleanup {
                    Ok(c) => format!("\nworker exit code: {c:?}"),
                    Err(e) => format!("\ncannot kill worker process, {e}"),
                };
                match ce {
                    ChannelError::Disconnected { cause } => {
                        let cause = match cause {
                            Some(c) => format!(", {c}"),
                            None => String::new(),
                        };
                        let msg = format!("worker process disconnected{cause}{cleanup}");
                        return Err(std::io::Error::new(std::io::ErrorKind::ConnectionRefused, msg));
                    }
                    ChannelError::Timeout => {
                        let msg = format!("worker process did not connect in {timeout}s{cleanup}");
                        return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, msg));
                    }
                }
            }
        };

        let sender = Arc::new(Mutex::new(request_sender));
        let mux_receivers = Arc::default();
        let mux_ctx = WorkerContextClient {
            sender: sender.clone(),
            mux_receivers: Arc::clone(&mux_receivers),
        };

        let requests = Arc::new(Mutex::new(IdMap::<RequestId, channel::Sender<O>>::new()));
        let receiver = std::thread::Builder::new()
            .name("task-ipc-recv".into())
            .stack_size(256 * 1024)
            .spawn(clmv!(requests, || {
                loop {
                    match response_receiver.recv_blocking() {
                        Ok(Response::Out(id, r)) => match requests.lock().remove(&id) {
                            Some(s) => {
                                let _ = s.send_blocking(r);
                            }
                            None => tracing::error!("worker responded to unknown request #{}", id.sequential()),
                        },
                        Ok(Response::Mux(cid, msg)) => {
                            let mut rmv = matches!(&msg, MuxMessage::Disconnected);
                            if let Some(s) = mux_receivers.lock().get(&cid) {
                                let r = s.send_blocking(msg);
                                rmv |= r.is_err();
                            } else {
                                tracing::debug!("worker sent to unknown mux channel #{}", cid.sequential());
                            }
                            if rmv {
                                mux_receivers.lock().remove(&cid);
                            }
                        }
                        Err(e) => match e {
                            ChannelError::Disconnected { .. } => {
                                requests.lock().clear();
                                break;
                            }
                            e => {
                                tracing::error!("worker response error, will shutdown, {e}");
                                break;
                            }
                        },
                        Ok(Response::Inited) => panic!("unexpected response"),
                    }
                }
            }))
            .expect("failed to spawn thread");

        Ok(Self {
            running: Some((receiver, worker)),
            sender,
            _p: PhantomData,
            crash: None,
            requests,
            mux_ctx: Some(Box::new(mux_ctx)),
        })
    }

    /// Awaits current tasks and shutdown or kill the worker process.
    pub async fn shutdown(mut self) -> std::io::Result<()> {
        if let Some((receiver, mut worker)) = self.running.take() {
            while !self.requests.lock().is_empty() {
                crate::deadline(100.ms()).await;
            }
            let _ = self.sender.lock().send_blocking(Request::Shutdown);

            // wait graceful shutdown for 2s
            let mut r = None;
            for _ in 0..20 {
                crate::deadline(100.ms()).await;
                match worker.try_wait() {
                    Ok(Some(c)) => {
                        r = Some(Ok(c));
                        break;
                    }
                    Ok(None) => continue,
                    Err(e) => {
                        r = Some(Err(e));
                        break;
                    }
                }
            }
            // force shutdown
            let r = match r {
                Some(r) => r,
                None => blocking::unblock(move || worker.kill_wait()).await,
            };

            match crate::with_deadline(blocking::unblock(move || receiver.join()), 1.secs()).await {
                Ok(r) => {
                    if let Err(p) = r {
                        tracing::error!(
                            "worker receiver thread exited panicked, {}",
                            TaskPanicError::new(p).panic_str().unwrap_or("")
                        );
                    }
                }
                Err(_) => {
                    // timeout
                    if r.is_ok() {
                        // after awaiting kill receiver thread should join fast because disconnect breaks loop
                        panic!("worker receiver thread did not exit after worker process did");
                    }
                }
            }

            let code = r?;
            if !code.success() {
                tracing::error!("worker process exited with error {code:?}");
            }
        }
        Ok(())
    }

    /// Run a task in a free worker process thread.
    ///
    /// Note that you only need exclusive access to the client to register the request, the returned future is `'static`, you
    /// can run multiple tasks in parallel on the worker process.
    pub fn run(&mut self, input: I) -> impl Future<Output = Result<O, RunError>> + Send + 'static + use<I, O> {
        self.run_request(input)
    }

    fn run_request(&mut self, request: I) -> Pin<Box<dyn Future<Output = Result<O, RunError>> + Send + 'static>> {
        if self.crash_error().is_some() {
            return Box::pin(std::future::ready(Err(RunError::Disconnected)));
        }

        let id = RequestId::new_unique();
        let (sx, rx) = channel::bounded(1);

        let requests = self.requests.clone();
        requests.lock().insert(id, sx);

        let send_r = {
            WORKER_MUX_CTX.with_borrow_mut(|w| std::mem::swap(w, &mut self.mux_ctx));
            let _restore = std::mem::DropGuard::new((), |_| {
                WORKER_MUX_CTX.with_borrow_mut(|w| std::mem::swap(w, &mut self.mux_ctx));
            });
            self.sender.lock().send_blocking(Request::Run(id, request))
        };

        Box::pin(async move {
            if let Err(e) = send_r {
                tracing::error!("cannot send request, {e}");
                requests.lock().remove(&id);
                return Err(RunError::Other(Arc::new(e)));
            }

            match rx.recv().await {
                Ok(r) => Ok(r),
                Err(e) => match e {
                    ChannelError::Disconnected { cause } => {
                        let cause = match cause {
                            Some(e) => format!(", {e}"),
                            None => String::new(),
                        };
                        tracing::error!("cannot receive response, disconnected{cause}, more info in `crash_error`");
                        requests.lock().remove(&id);
                        Err(RunError::Disconnected)
                    }
                    _ => unreachable!(),
                },
            }
        })
    }

    /// Clone the crash error.
    ///
    /// The worker cannot be used if this is set, run requests will immediately disconnect.
    pub fn crash_error(&mut self) -> Option<WorkerCrashError> {
        if let Some((t, _)) = &self.running
            && t.is_finished()
        {
            let (t, mut p) = self.running.take().unwrap();

            if let Err(e) = t.join() {
                tracing::error!(
                    "panic in worker receiver thread, {}",
                    TaskPanicError::new(e).panic_str().unwrap_or("")
                );
            }

            let code = match p.kill_wait() {
                Ok(c) => c,
                Err(e) => {
                    tracing::error!("error killing worker process after receiver exit, {e}");
                    #[cfg(unix)]
                    {
                        use std::os::unix::process::ExitStatusExt;
                        std::process::ExitStatus::from_raw(-1)
                    }
                    #[cfg(windows)]
                    {
                        use std::os::windows::process::ExitStatusExt as _;
                        std::process::ExitStatus::from_raw(u32::MAX)
                    }
                    #[cfg(not(any(unix, windows)))]
                    {
                        std::process::ExitStatus::default()
                    }
                }
            };

            self.crash = Some(WorkerCrashError {
                status: code,
                stderr: p.into_stderr(false),
            });
        }

        self.crash.clone()
    }

    /// Create a virtual channel that can be sent in an `I` request. The channel
    /// messages are multiplexed over the existing `run` IPC channels.
    ///
    /// This channel is lightweight, it does not use any system resource, and it works across
    /// security boundaries, like elevated workers.
    ///
    /// This channel can only be used to communicate with the worker, attempting to use
    /// both ends in the same process, or in a different IPC context will fail.
    pub fn mux_channel<T: IpcValue>(&mut self) -> (WorkerMuxSender<T>, WorkerMuxReceiver<T>) {
        let state = Arc::new(Mutex::new(MuxChannelState::Init { buf: vec![] }));
        (
            WorkerMuxSender {
                state: state.clone(),
                _type: PhantomData,
            },
            WorkerMuxReceiver { state, _type: PhantomData },
        )
    }
}
impl<I: IpcValue, O: IpcValue> Drop for WorkerClient<I, O> {
    fn drop(&mut self) {
        if let Some((receiver, mut process)) = self.running.take() {
            if !receiver.is_finished() {
                tracing::error!("dropped worker without shutdown");
            }
            if let Err(e) = process.kill_wait() {
                tracing::error!("failed to kill worker process on drop, {e}");
            }
        }
    }
}

/// Run [`Worker`] requests on the worker process.
pub struct WorkerServer<I: IpcValue, O: IpcValue> {
    request_receiver: IpcReceiver<Request<I>>,
    response_sender: Arc<Mutex<IpcSender<Response<O>>>>,

    mux_ctx: Option<Box<dyn WorkerContext>>,
    mux_receivers: Arc<Mutex<IdMap<MuxChannelId, crate::channel::Sender<MuxMessage>>>>,
    shutdown: bool,
}
impl<I: IpcValue, O: IpcValue> WorkerServer<I, O> {
    /// If the current process is a worker process connect with the client channels.
    ///
    /// # Panics
    ///
    /// Panics if is worker process and connection fails.
    ///
    /// Server instance panics on drop if `run` or `run_request` are not called.
    pub fn connect(worker_name: impl AsRef<str>) -> Option<Self> {
        Self::connect_impl(worker_name.as_ref())
    }
    fn connect_impl(worker_name: &str) -> Option<Self> {
        let (request_channel, response_channel, elevated) = worker_server_connection(worker_name, false)?;

        // SAFETY: the process is just initing
        unsafe { std::env::set_var("RUST_BACKTRACE", "full") };

        zng_env::init_process_name(zng_txt::formatx!("worker-process ({worker_name}, {})", std::process::id()));

        cfg_select! {
            target_os = "macos" => {
                let recv;
                let sender;
                if elevated {
                    debug_assert!(request_channel.is_empty() && response_channel.is_empty());
                    let rx = NamedIpcReceiver::<Request<I>>::new().unwrap_or_else(|e| panic!("failed to create channel, {e}"));
                    let sx = NamedIpcSender::<Response<O>>::new().unwrap_or_else(|e| panic!("failed to create channel, {e}"));
                    macos_impl::write_channels(rx.name(), sx.name()).unwrap_or_else(|e| panic!("failed to write channels, {e}"));
                    recv = rx.connect_blocking();
                    sender = sx.connect_blocking();
                } else {
                    recv = IpcReceiver::connect(request_channel);
                    sender = IpcSender::connect(response_channel);
                }
                let request_receiver = recv.unwrap_or_else(|e| panic!("failed to connect to '{worker_name}' init channel, {e}"));
                let response_sender = sender.unwrap_or_else(|e| panic!("failed to connect to '{worker_name}' init channel, {e}"));
            }
            _ => {
                let _ = elevated;
                let request_receiver =
                    IpcReceiver::connect(request_channel).unwrap_or_else(|e| panic!("failed to connect to '{worker_name}' init channel, {e}"));
                let response_sender =
                    IpcSender::connect(response_channel).unwrap_or_else(|e| panic!("failed to connect to '{worker_name}' init channel, {e}"));
            }
        }

        let sender = Arc::new(Mutex::new(response_sender));
        let mux_receivers = Arc::new(Mutex::default());

        let mux_ctx = WorkerContextServer {
            sender: sender.clone(),
            mux_receivers: Arc::clone(&mux_receivers),
        };

        Some(Self {
            request_receiver,
            response_sender: sender,

            mux_ctx: Some(Box::new(mux_ctx)),
            mux_receivers,
            shutdown: false,
        })
    }

    /// Run the server loop until shutdown is requested by the client.
    ///
    /// The `on_request` handler is called blocking for each request, it must quickly return a future that fulfills the request.
    /// The future runs in a [`spawn`] thread.
    ///
    /// [`spawn`]: crate::spawn
    pub fn run<F>(mut self, mut on_request: impl FnMut(RequestArgs<I>) -> F) -> !
    where
        F: Future<Output = O> + Send + 'static,
    {
        loop {
            let r = {
                WORKER_MUX_CTX.with_borrow_mut(|w| std::mem::swap(w, &mut self.mux_ctx));
                let _restore = std::mem::DropGuard::new((), |_| {
                    WORKER_MUX_CTX.with_borrow_mut(|w| std::mem::swap(w, &mut self.mux_ctx));
                });
                self.request_receiver.recv_blocking()
            };
            match r {
                Ok(request) => match request {
                    Request::Run(id, r) => {
                        let task = on_request(RequestArgs { request: r });
                        let sx = self.response_sender.clone();
                        crate::spawn(async move {
                            let output = task.await;
                            let _ = sx.lock().send_blocking(Response::Out(id, output));
                        });
                    }
                    Request::Mux(cid, msg) => {
                        let mut rmv = matches!(&msg, MuxMessage::Disconnected);
                        if let Some(s) = self.mux_receivers.lock().get(&cid) {
                            let r = s.send_blocking(msg);
                            rmv |= r.is_err();
                        } else {
                            tracing::debug!("client sent to unknown mux channel #{}", cid.sequential());
                        }
                        if rmv {
                            self.mux_receivers.lock().remove(&cid);
                        }
                    }
                    Request::Init(vars) => {
                        for (key, value) in vars {
                            // SAFETY: Init is called before any task runs
                            unsafe {
                                std::env::set_var(key, value);
                            }
                        }
                        let _ = self.response_sender.lock().send_blocking(Response::Inited);
                    }
                    Request::Shutdown => break,
                },
                Err(e) => match e {
                    ChannelError::Disconnected { cause } => {
                        match cause {
                            Some(e) => tracing::error!("exit worker, disconnected, {e}"),
                            None => tracing::debug!("exit worker, disconnected"),
                        }
                        break;
                    }
                    ChannelError::Timeout => unreachable!(),
                },
            }
        }
        self.shutdown = true;

        zng_env::exit(0)
    }

    /// Awaits until a request is received, calls `on_request`, spawns the request task.
    ///
    /// Returns `Continue` after each task spawns or `Break` after shutdown request.
    ///
    /// This method is designed poll in an specific context, such as a `HeadlessApp::run_task`. After receiving `Break`
    /// you **must** shutdown the headless app or other context and exit the process.
    pub async fn run_request<F>(&mut self, on_request: impl FnOnce(RequestArgs<I>) -> F) -> std::ops::ControlFlow<()>
    where
        F: Future<Output = O> + Send + 'static,
    {
        if self.shutdown {
            return std::ops::ControlFlow::Break(());
        }

        let r = {
            WORKER_MUX_CTX.with_borrow_mut(|w| std::mem::swap(w, &mut self.mux_ctx));
            let _restore = std::mem::DropGuard::new((), |_| {
                WORKER_MUX_CTX.with_borrow_mut(|w| std::mem::swap(w, &mut self.mux_ctx));
            });
            self.request_receiver.recv().await
        };
        match r {
            Ok(request) => {
                match request {
                    Request::Run(id, r) => {
                        let task = on_request(RequestArgs { request: r });
                        let sx = self.response_sender.clone();
                        crate::spawn(async move {
                            let output = task.await;
                            let _ = sx.lock().send_blocking(Response::Out(id, output));
                        });
                        std::ops::ControlFlow::Continue(())
                    }
                    Request::Mux(cid, msg) => {
                        let mut rmv = matches!(&msg, MuxMessage::Disconnected);
                        if let Some(s) = self.mux_receivers.lock().get(&cid) {
                            let r = s.send_blocking(msg);
                            rmv |= r.is_err();
                        } else {
                            tracing::debug!("client sent to unknown mux channel #{}", cid.sequential());
                        }
                        if rmv {
                            self.mux_receivers.lock().remove(&cid);
                        }
                        std::ops::ControlFlow::Continue(())
                    }
                    Request::Init(vars) => {
                        for (key, value) in vars {
                            // SAFETY: Init is called before any task runs
                            unsafe {
                                std::env::set_var(key, value);
                            }
                        }
                        let _ = self.response_sender.lock().send_blocking(Response::Inited);
                        std::ops::ControlFlow::Continue(())
                    }
                    Request::Shutdown => {
                        self.shutdown = true;
                        std::ops::ControlFlow::Break(())
                    }
                }
            }
            Err(e) => match e {
                ChannelError::Disconnected { cause } => {
                    match cause {
                        Some(e) => tracing::error!("exit worker, disconnected, {e}"),
                        None => tracing::debug!("exit worker, disconnected"),
                    }
                    self.shutdown = true;
                    std::ops::ControlFlow::Break(())
                }
                ChannelError::Timeout => unreachable!(),
            },
        }
    }
}
impl<I: IpcValue, O: IpcValue> Drop for WorkerServer<I, O> {
    fn drop(&mut self) {
        if !self.shutdown {
            panic!("worker server did not shutdown")
        }
    }
}

fn worker_server_connection(worker_name: &str, elevated: bool) -> Option<(String, String, bool)> {
    if let Ok(w_name) = std::env::var(WORKER_NAME)
        && let Ok(version) = std::env::var(WORKER_VERSION)
        && let Ok(server_name) = std::env::var(WORKER_SERVER)
    {
        if w_name != worker_name {
            return None;
        }
        if version != VERSION {
            eprintln!("worker '{worker_name}' API version is not equal, app-process: {version}, worker-process: {VERSION}");
            zng_env::exit(i32::from_le_bytes(*b"vapi"));
        }

        if let Some((s, r)) = server_name.split_once("-zng-worker-") {
            Some((s.to_owned(), r.to_owned(), elevated))
        } else {
            eprintln!("worker '{worker_name}' has invalid server name");
            zng_env::exit(i32::from_le_bytes(*b"vapi"));
        }
    } else {
        #[cfg(windows)]
        if let Ok(true) = super::is_elevated()
            && let Ok(true) = windows_impl::take_init_vars()
        {
            return worker_server_connection(worker_name, true);
        }
        #[cfg(target_os = "linux")]
        if let Ok(true) = (super::is_elevated())
            && let Ok(true) = (linux_impl::take_init_vars())
        {
            return worker_server_connection(worker_name, true);
        }
        #[cfg(target_os = "macos")]
        if let Ok(true) = super::is_elevated()
            && let Ok(true) = macos_impl::take_init_vars()
        {
            // SAFETY: this is just a signal for inverted init that is read on the same thread recursive
            unsafe {
                std::env::set_var(WORKER_SERVER, "-zng-worker-");
            }
            return worker_server_connection(worker_name, true);
        }

        None
    }
}

/// Arguments for [`WorkerServer`].
#[non_exhaustive]
pub struct RequestArgs<I: IpcValue> {
    /// The task request data.
    pub request: I,
}

/// Worker run error.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum RunError {
    /// Lost connection with the worker process.
    ///
    /// See [`WorkerClient::crash_error`] for the error.
    Disconnected,
    /// Other error.
    Other(Arc<dyn std::error::Error + Send + Sync>),
}
impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Disconnected => write!(f, "worker process disconnected"),
            RunError::Other(e) => write!(f, "run error, {e}"),
        }
    }
}
impl std::error::Error for RunError {}
impl From<RunError> for io::Error {
    fn from(e: RunError) -> Self {
        match e {
            RunError::Disconnected => io::Error::new(io::ErrorKind::ConnectionAborted, "worker process disconnected"),
            RunError::Other(e) => io::Error::other(Box::<dyn std::error::Error + Send + Sync>::from(e)),
        }
    }
}

/// Info about a worker process crash.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct WorkerCrashError {
    /// Worker process exit code.
    pub status: std::process::ExitStatus,
    /// Recorded stderr of the worker process.
    pub stderr: Txt,
}
impl WorkerCrashError {
    /// Gets if `stderr` does not contain any ANSI scape sequences.
    pub fn is_stderr_plain(&self) -> bool {
        !contains_ansi_csi(&self.stderr)
    }

    /// Get `stderr` without any ANSI escape sequences (CSI).
    pub fn stderr_plain(&self) -> Txt {
        if self.is_stderr_plain() {
            self.stderr.clone()
        } else {
            remove_ansi_csi(&self.stderr)
        }
    }

    /// Try parse `stderr` for the crash panic if exit code was `101`.
    ///
    /// Only reliably works if the panic fully printed correctly and was formatted by the panic
    /// hook installed by `crash_handler` or by the display print of [`PanicInfo`].
    pub fn find_panic(&self) -> Option<PanicInfo> {
        if self.status.code() == Some(101) {
            PanicInfo::find(&self.stderr)
        } else {
            None
        }
    }
}
/// Alternate displays the `stderr` too.
impl fmt::Display for WorkerCrashError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "worker process crashed, exit code: {:?}", self.status)?;
        if f.alternate() {
            write!(f, "\nstderr:\n{}", self.stderr)?;
        }
        Ok(())
    }
}
impl std::error::Error for WorkerCrashError {}

#[derive(serde::Serialize, serde::Deserialize)]
enum Request<I> {
    Run(RequestId, I),
    Init(Vec<(Txt, Txt)>),
    Mux(MuxChannelId, MuxMessage),
    Shutdown,
}

#[derive(serde::Serialize, serde::Deserialize)]
enum Response<O> {
    Out(RequestId, O),
    Inited,
    Mux(MuxChannelId, MuxMessage),
}

zng_unique_id::unique_id_64! {
    #[derive(serde::Serialize, serde::Deserialize)]
    struct RequestId;
}
zng_unique_id::unique_id_32! {
    #[derive(serde::Serialize, serde::Deserialize, Debug)]
    struct MuxChannelId;
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod unix_impl {
    use std::{
        fs,
        hash::{Hash as _, Hasher as _},
        io::{self, BufRead as _, Write as _},
        os::unix::fs::MetadataExt as _,
        path::{Path, PathBuf},
    };

    // Both `pkexec` and `osascript` don't provide the the actual worker process ID on spawn,
    // so we can't use it to disambiguate. That means we need the same path for potentially multiple
    // workers, the solution is:
    //
    // - app-process creates all $runas_stage_dir/.lock and locks
    // - app-process creates $runas_stage_dir/init with vars
    // - app-process spawns worker-process
    // - system shows shows password dialog
    // - worker-process spawns and deletes $runas_stage_dir/init
    // - app-process detects that and unlocks, cleanup
    // - OR user cancels, app-process detects that (from exit code/stderr) and removes init, unlocks, cleanup
    // - OR app-process timeout, kill the spawn (removes password dialog?), cleanup
    //
    // path needs to be globally unique, same issue as Windows, can't trust TEMP is not different elevated,
    // unfortunately there no way to avoid a PrivateTmp type of issue where root's /tmp is a different mount namespace,
    // this limitation is documented
    pub(crate) fn stage_dir() -> PathBuf {
        PathBuf::from("/tmp/zng-task-worker-runas")
    }
    pub(crate) struct InitVarsGuard {
        _lock: Option<fs::File>,
        lock_path: PathBuf,
    }
    impl Drop for InitVarsGuard {
        fn drop(&mut self) {
            // unlink $stage_dir/hash/id
            let _ = fs::remove_file(&self.lock_path);
            // unlink $stage_dir/hash if empty
            let hash_dir = self.lock_path.parent().unwrap();
            let _ = fs::remove_dir(hash_dir);
            // unlink $stage_dir if empty
            let _ = fs::remove_dir(hash_dir.parent().unwrap());

            if let Err(e) = self._lock.take().unwrap().unlock() {
                tracing::error!("cannot unlock init vars, {e}");
            }
        }
    }

    pub(crate) fn lock_write_init_vars(bin_path: &Path, env: &[(&str, &str)]) -> io::Result<(InitVarsGuard, PathBuf)> {
        let mut s = std::hash::DefaultHasher::new();
        bin_path.hash(&mut s);
        let hash = s.finish();

        let stage_dir = stage_dir().join(format!("{hash:x}"));
        fs::create_dir_all(&stage_dir)?;

        let lock_path = stage_dir.join("lock");
        let lock_file = loop {
            fs::create_dir_all(&stage_dir)?;

            let file = match fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(&lock_path)
            {
                Ok(f) => f,
                // previous guard removed file before we lock
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e),
            };

            file.lock()?;

            // verify the .lock was not unlinked while we waited
            let fd_meta = file.metadata()?;
            match fs::metadata(&lock_path) {
                Ok(path_meta) if fd_meta.dev() == path_meta.dev() && fd_meta.ino() == path_meta.ino() => {
                    break file;
                }
                _ => continue,
            }
        };

        let guard = InitVarsGuard {
            _lock: Some(lock_file),
            lock_path,
        };

        let init_path = stage_dir.join("init");
        let init = fs::File::create(&init_path)?;
        let mut init = io::BufWriter::new(init);
        for (key, value) in env {
            init.write_fmt(format_args!("{key}={value}\n"))?;
        }

        Ok((guard, init_path))
    }

    pub(crate) fn take_init_vars() -> std::io::Result<bool> {
        let bin_path = std::env::current_exe()?;
        let mut s = std::hash::DefaultHasher::new();
        bin_path.hash(&mut s);
        let hash = s.finish();

        let init_path = stage_dir().join(format!("{hash:x}/init"));
        let init = fs::File::open(&init_path)?;
        for line in io::BufReader::new(init).lines() {
            let line = line?;
            let (key, value) = line.split_once('=').unwrap();
            assert!(key.starts_with("ZNG_TASK_IPC_WORKER_"), "");
            // SAFETY: the process is just initing
            unsafe {
                std::env::set_var(key, value);
            }
        }
        let _ = fs::remove_file(init_path);

        Ok(true)
    }
}

#[cfg(target_os = "linux")]
mod linux_impl {
    use std::{path::PathBuf, process::Stdio};

    pub(crate) use super::unix_impl::*;
    use zng_txt::Txt;

    /// Special exit codes
    ///
    /// - 126 user cancelled
    /// - 127  no pkexec or auth fails
    pub fn worker_elevator(bin_path: PathBuf, args: &[Txt]) -> std::process::Command {
        let mut cmd = std::process::Command::new("pkexec");
        cmd.arg(bin_path)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        cmd
    }
}

#[cfg(target_os = "macos")]
mod macos_impl {
    use std::{
        hash::{Hash as _, Hasher as _},
        io,
        path::{Path, PathBuf},
        process::Stdio,
    };
    use zng_txt::Txt;

    pub(crate) use super::unix_impl::*;

    pub(crate) fn lock_write_init_vars(bin_path: &Path, env: &[(&str, &str)]) -> io::Result<(InitVarsGuard, PathBuf, PathBuf)> {
        let (guard, init_path) = super::unix_impl::lock_write_init_vars(bin_path, env)?;
        let channels_path = init_path.with_file_name("names");
        Ok((guard, init_path, channels_path))
    }

    pub(crate) fn write_channels(request: &str, response: &str) -> io::Result<()> {
        let bin_path = std::env::current_exe()?;
        let mut s = std::hash::DefaultHasher::new();
        bin_path.hash(&mut s);
        let hash = s.finish();
        let channels_path = stage_dir().join(format!("{hash:x}/names"));
        std::fs::write(channels_path, format!("{request}-zng-worker-{response}").as_bytes())
    }

    /// Special exit code:
    ///
    /// - 1 and stderr contains "User canceled. (-128)" when user cancels
    pub fn worker_elevator(bin_path: PathBuf, args: &[Txt], custom_prompt: &str) -> std::process::Command {
        // osascript executes an AppleScript string. Because `do shell script` runs via `/bin/sh`,
        // we must shell-escape the binary path and arguments, then escape quotes/backslashes for AppleScript.
        let mut shell_cmd = shell_escape(bin_path.to_str().unwrap_or_default());
        for arg in args {
            shell_cmd.push(' ');
            shell_cmd.push_str(&shell_escape(arg));
        }

        let custom_prompt = if custom_prompt.is_empty() {
            String::new()
        } else {
            format!(" with prompt \"{}\"", escape_applescript(custom_prompt))
        };
        let applescript = format!(
            "do shell script \"{}\"{custom_prompt} with administrator privileges",
            escape_applescript(&shell_cmd)
        );

        let mut cmd = std::process::Command::new("osascript");
        cmd.arg("-e")
            .arg(applescript)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        cmd
    }
    fn shell_escape(s: &str) -> String {
        // Single-quoting in POSIX sh safely escapes everything except single quotes themselves
        format!("'{}'", s.replace('\'', "'\\''"))
    }
    fn escape_applescript(s: &str) -> String {
        // Inside AppleScript double-quoted strings, backslashes and double quotes must be escaped
        s.replace('\\', "\\\\").replace('"', "\\\"")
    }
}

#[cfg(windows)]
mod windows_impl {
    use std::ffi::OsStr;
    use std::io::{BufRead, Write};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::ExitStatusExt as _;
    use std::path::PathBuf;
    use std::process::ExitStatus;

    use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, WAIT_OBJECT_0};
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::System::Threading::{GetExitCodeProcess, GetProcessId, WaitForSingleObject};
    use windows::Win32::UI::Shell::{
        FOLDERID_ProgramData, KF_FLAG_CREATE, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, SHGetKnownFolderPath, ShellExecuteExW,
    };
    use windows::core::{PCWSTR, Result as WinResult};
    use windows_core::Error;
    use zng_txt::Txt;

    /// Spawns the worker elevated via `runas` with only non-secret CLI arguments
    /// (such as the IPC channel name).
    pub async fn spawn_elevated_worker(exe_path: PathBuf, args: &[Txt]) -> std::io::Result<usize> {
        let mut params_str = String::new();
        let mut sep = "";
        for arg in args {
            params_str.push_str(sep);
            escape_windows_arg(arg, &mut params_str);
            sep = " ";
        }

        blocking::unblock(move || {
            let verb = to_wide("runas");
            let file = to_wide(&exe_path);
            let params = to_wide(&params_str);

            let mut sei = SHELLEXECUTEINFOW {
                cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOCLOSEPROCESS,
                hwnd: HWND::default(),
                lpVerb: PCWSTR::from_raw(verb.as_ptr()),
                lpFile: PCWSTR::from_raw(file.as_ptr()),
                lpParameters: PCWSTR::from_raw(params.as_ptr()),
                lpDirectory: PCWSTR::null(),
                nShow: 0,
                hInstApp: Default::default(),
                lpIDList: core::ptr::null_mut(),
                lpClass: PCWSTR::null(),
                hkeyClass: windows::Win32::System::Registry::HKEY::default(),
                dwHotKey: 0,
                Anonymous: Default::default(),
                hProcess: HANDLE::default(),
            };

            // SAFETY: `verb`, `file`, and `params` remain alive for the duration of `ShellExecuteExW`.
            unsafe { ShellExecuteExW(&mut sei) }?;

            if sei.hProcess.is_invalid() || sei.hProcess.0.is_null() {
                return Err(std::io::Error::other(
                    "ShellExecuteExW succeeded without returning a process handle",
                ));
            }

            Ok(sei.hProcess.0 as usize)
        })
        .await
    }

    pub fn try_wait(handle: usize, deadline_ms: u32) -> WinResult<Option<ExitStatus>> {
        let h_process = HANDLE(handle as _);
        let wait_result = unsafe { WaitForSingleObject(h_process, deadline_ms) };
        if wait_result != WAIT_OBJECT_0 {
            return Ok(None);
        }

        let mut exit_code: u32 = 0;
        let res = unsafe { GetExitCodeProcess(h_process, &mut exit_code) };

        // SAFETY: `h_process` is only closed once the process has signaled completion and exit code is read.
        unsafe {
            let _ = CloseHandle(h_process);
        }
        res?;

        Ok(Some(ExitStatus::from_raw(exit_code)))
    }

    fn to_wide(s: impl AsRef<OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
    }

    fn escape_windows_arg(arg: &str, out: &mut String) {
        let needs_quotes = arg.is_empty() || arg.contains([' ', '\t', '"']);

        if !needs_quotes {
            out.push_str(arg);
            return;
        }

        out.push('"');
        let mut backslashes = 0;

        for ch in arg.chars() {
            match ch {
                '\\' => {
                    backslashes += 1;
                }
                '"' => {
                    for _ in 0..(backslashes * 2 + 1) {
                        out.push('\\');
                    }
                    out.push('"');
                    backslashes = 0;
                }
                _ => {
                    for _ in 0..backslashes {
                        out.push('\\');
                    }
                    backslashes = 0;
                    out.push(ch);
                }
            }
        }

        for _ in 0..(backslashes * 2) {
            out.push('\\');
        }
        out.push('"');
    }

    fn pid_from_handle(handle: usize) -> WinResult<u32> {
        // SAFETY: correct usage, and if handle is invalid just returns 0
        let pid = unsafe { GetProcessId(HANDLE(handle as _)) };
        if pid == 0 {
            return Err(Error::from_thread());
        }
        Ok(pid)
    }

    fn program_data() -> WinResult<PathBuf> {
        // SAFETY: correct ProgramData request and frees the PWSTR after it is cloned
        let s = unsafe {
            let pwstr = SHGetKnownFolderPath(&FOLDERID_ProgramData, KF_FLAG_CREATE, None)?;
            let s = pwstr.to_string()?;
            CoTaskMemFree(Some(pwstr.0.cast()));
            s
        };
        Ok(PathBuf::from(s).join("zng-task-worker-runas"))
    }

    pub fn write_init_vars(env_vars: &[(&str, &str)]) -> std::io::Result<PathBuf> {
        let dir = program_data()?;
        let _ = std::fs::create_dir(&dir);
        let id = std::process::id();
        let mut n = 0;
        let mut path = dir.join(format!("init-from-{id}-{n}"));
        let file = loop {
            match std::fs::File::create_new(&path) {
                Ok(f) => break f,
                Err(e) => {
                    if let std::io::ErrorKind::AlreadyExists = e.kind() {
                        n += 1;
                        path = dir.join(format!("init-from-{id}-{n}"));
                    } else {
                        return Err(e);
                    }
                }
            }
        };
        let mut file = std::io::BufWriter::new(file);
        for (key, value) in env_vars {
            file.write_fmt(format_args!("{key}={value}\n"))?;
        }
        file.flush()?;
        Ok(path)
    }

    pub fn commit_init_vars(from: PathBuf, handle: usize) -> std::io::Result<()> {
        let id = pid_from_handle(handle)?;
        let dir = from.parent().unwrap();
        let to = dir.join(format!("init-{id}"));
        std::fs::rename(from, to)
    }

    pub fn take_init_vars() -> std::io::Result<bool> {
        let dir = program_data()?;
        let path = dir.join(format!("init-{}", std::process::id()));

        let mut retries = 0;
        let file = loop {
            match std::fs::File::open(&path) {
                Ok(f) => break f,
                Err(e) => {
                    if let std::io::ErrorKind::NotFound = e.kind()
                        && dir.exists()
                        && retries < 5
                    {
                        // app-process creates the dir and file before spawning us
                        // after spawn it renames to the pid file, so we just need to wait a bit
                        std::thread::sleep(std::time::Duration::from_millis(30));
                        retries += 1;
                        continue;
                    } else {
                        return Err(e);
                    }
                }
            }
        };
        for line in std::io::BufReader::new(file).lines() {
            let line = line?;
            let (key, value) = line.split_once('=').unwrap();
            assert!(key.starts_with("ZNG_TASK_IPC_WORKER_"), "");
            // SAFETY: the process is just initing
            unsafe {
                std::env::set_var(key, value);
            }
        }

        if let Err(e) = std::fs::remove_file(path) {
            tracing::error!("cannot cleanup runas init file, {e}");
        }
        let _ = std::fs::remove_dir(dir);

        Ok(true)
    }
}

enum MuxChannelState {
    /// Sender and Receiver are on the client process.
    ///
    /// Associate value is a buffer of sent messages.
    Init {
        buf: Vec<MuxMessage>,
    },

    /// Sender is on the client process, receiver is on the worker process.
    ///
    /// This state instance is on the client process.
    ClientSender {
        id: MuxChannelId,
        sender: Box<dyn MuxSender>,
    },
    /// Sender is on the client process, receiver is on the worker process.
    ///
    /// This state instance is on the worker process.
    WorkerReceiver {
        id: MuxChannelId,
        receiver: crate::channel::Receiver<MuxMessage>,
        disconnect_sender: Box<dyn MuxSender>,
    },

    /// Sender is on the worker process, receiver is on the client process.
    ///
    /// This state instance is on the worker process.
    WorkerSender {
        id: MuxChannelId,
        sender: Box<dyn MuxSender>,
    },

    /// Sender is on the worker process, receiver is on the client process.
    ///
    /// This state instance is on the client process.
    ClientReceiver {
        id: MuxChannelId,
        receiver: crate::channel::Receiver<MuxMessage>,
        disconnect_sender: Box<dyn MuxSender>,
    },

    Disconnected,
}

#[derive(serde::Serialize, serde::Deserialize)]
enum MuxMessage {
    Value(serde_bytes::ByteBuf),
    Disconnected,
}

trait MuxSender: Send + Sync {
    fn send(&self, id: MuxChannelId, msg: MuxMessage) -> Result<(), ChannelError>;
}
impl<I: IpcValue> MuxSender for std::sync::Weak<Mutex<IpcSender<Request<I>>>> {
    fn send(&self, id: MuxChannelId, msg: MuxMessage) -> Result<(), ChannelError> {
        match self.upgrade() {
            Some(s) => s.lock().send_blocking(Request::Mux(id, msg)),
            None => Err(ChannelError::disconnected()),
        }
    }
}
impl<O: IpcValue> MuxSender for std::sync::Weak<Mutex<IpcSender<Response<O>>>> {
    fn send(&self, id: MuxChannelId, msg: MuxMessage) -> Result<(), ChannelError> {
        match self.upgrade() {
            Some(s) => s.lock().send_blocking(Response::Mux(id, msg)),
            None => Err(ChannelError::disconnected()),
        }
    }
}
impl MuxSender for ChannelError {
    fn send(&self, _: MuxChannelId, _: MuxMessage) -> Result<(), ChannelError> {
        Err(self.clone())
    }
}

/// The transmitting end of a worker multiplexed channel.
///
/// See [`WorkerClient::mux_channel`] for more details.
pub struct WorkerMuxSender<T: IpcValue> {
    state: Arc<Mutex<MuxChannelState>>,
    _type: PhantomData<fn(T)>,
}
impl<T: IpcValue> fmt::Debug for WorkerMuxSender<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.state.try_lock() {
            Some(s) => match &*s {
                MuxChannelState::Init { buf, .. } => write!(f, "WorkerMuxSender({} pending)", buf.len()),
                MuxChannelState::ClientSender { id, .. }
                | MuxChannelState::WorkerReceiver { id, .. }
                | MuxChannelState::WorkerSender { id, .. }
                | MuxChannelState::ClientReceiver { id, .. } => write!(f, "WorkerMuxSender(#{})", id.sequential()),
                MuxChannelState::Disconnected => write!(f, "WorkerMuxSender(disconnected)"),
            },
            None => write!(f, "WorkerMuxSender(locked)"),
        }
    }
}
impl<T: IpcValue> serde::Serialize for WorkerMuxSender<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut s = self.state.lock();
        match mem::replace(&mut *s, MuxChannelState::Disconnected) {
            MuxChannelState::Init { buf } => {
                if !buf.is_empty() {
                    return Err(serde::ser::Error::custom("cannot send mux sender, already used in client"));
                }
                WORKER_MUX_CTX.with_borrow(|w| match w {
                    Some(w) => {
                        let id = MuxChannelId::new_unique();
                        let ok = serde::ser::Serialize::serialize(&id, serializer)?;

                        let (sx, rx) = crate::channel::unbounded();
                        w.subscribe_recv(id, sx);

                        *s = MuxChannelState::ClientReceiver {
                            id,
                            receiver: rx,
                            disconnect_sender: w.sender(),
                        };
                        Ok(ok)
                    }
                    None => Err(serde::ser::Error::custom("cannot serialize mux sender outside worker channel")),
                })
            }
            _ => Err(serde::ser::Error::custom("cannot send mux sender, invalid state")),
        }
    }
}
impl<'de, T: IpcValue> serde::Deserialize<'de> for WorkerMuxSender<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        WORKER_MUX_CTX.with_borrow(|w| match w {
            Some(w) => {
                let id: MuxChannelId = serde::Deserialize::deserialize(deserializer)?;
                let sender = w.sender();
                Ok(Self {
                    state: Arc::new(Mutex::new(MuxChannelState::WorkerSender { id, sender })),
                    _type: PhantomData,
                })
            }
            None => Err(serde::de::Error::custom("cannot deserialize mux sender outside worker channel")),
        })
    }
}
impl<T: IpcValue> WorkerMuxSender<T> {
    /// Send a value into the channel.
    ///
    /// IPC channels are unbounded, this never blocks in the current release.
    pub fn send_blocking(&mut self, msg: T) -> Result<(), ChannelError> {
        match postcard::to_stdvec(&msg) {
            Ok(msg) => {
                let msg = MuxMessage::Value(serde_bytes::ByteBuf::from(msg));
                let mut state = self.state.lock();
                match &mut *state {
                    MuxChannelState::Init { buf } => {
                        buf.push(msg);
                        Ok(())
                    }
                    MuxChannelState::ClientSender { id, sender } | MuxChannelState::WorkerSender { id, sender } => {
                        if let Err(e) = sender.send(*id, msg) {
                            // entire IPC channel disconnected
                            *state = MuxChannelState::Disconnected;
                            return Err(e);
                        }
                        Ok(())
                    }
                    MuxChannelState::Disconnected => Err(ChannelError::disconnected()),
                    _ => unreachable!(),
                }
            }
            Err(e) => {
                // disconnect, like IpcSender, but only "disconnects" the mux channel.
                let e = ChannelError::disconnected_by(e);
                match mem::replace(&mut *self.state.lock(), MuxChannelState::Disconnected) {
                    MuxChannelState::ClientSender { id, sender } | MuxChannelState::WorkerSender { id, sender } => {
                        let _ = sender.send(id, MuxMessage::Disconnected);
                    }
                    _ => {}
                }
                Err(e)
            }
        }
    }
}
impl<T: IpcValue> Drop for WorkerMuxSender<T> {
    fn drop(&mut self) {
        let mut s = self.state.lock();
        match &*s {
            MuxChannelState::Init { .. } => *s = MuxChannelState::Disconnected,
            MuxChannelState::ClientSender { id, sender } | MuxChannelState::WorkerSender { id, sender } => {
                let _ = sender.send(*id, MuxMessage::Disconnected);
                *s = MuxChannelState::Disconnected;
            }
            _ => {}
        }
    }
}

trait WorkerContext: Send + Sync {
    fn sender(&self) -> Box<dyn MuxSender>;
    fn subscribe_recv(&self, id: MuxChannelId, s: crate::channel::Sender<MuxMessage>);
}
thread_local! {
    static WORKER_MUX_CTX: RefCell<Option<Box<dyn WorkerContext>>> = const { RefCell::new(None) };
}
struct WorkerContextClient<I: IpcValue> {
    sender: Arc<Mutex<crate::channel::IpcSender<Request<I>>>>,
    mux_receivers: Arc<Mutex<IdMap<MuxChannelId, crate::channel::Sender<MuxMessage>>>>,
}
impl<I: IpcValue> WorkerContext for WorkerContextClient<I> {
    fn sender(&self) -> Box<dyn MuxSender> {
        Box::new(Arc::downgrade(&self.sender))
    }

    fn subscribe_recv(&self, id: MuxChannelId, s: crate::channel::Sender<MuxMessage>) {
        let mut mr = self.mux_receivers.lock();
        mr.retain(|_, s| !s.is_disconnected());
        mr.insert(id, s);
    }
}
struct WorkerContextServer<O: IpcValue> {
    sender: Arc<Mutex<crate::channel::IpcSender<Response<O>>>>,
    mux_receivers: Arc<Mutex<IdMap<MuxChannelId, crate::channel::Sender<MuxMessage>>>>,
}
impl<O: IpcValue> WorkerContext for WorkerContextServer<O> {
    fn sender(&self) -> Box<dyn MuxSender> {
        Box::new(Arc::downgrade(&self.sender))
    }

    fn subscribe_recv(&self, id: MuxChannelId, s: crate::channel::Sender<MuxMessage>) {
        let mut mr = self.mux_receivers.lock();
        mr.retain(|_, s| !s.is_disconnected());
        mr.insert(id, s);
    }
}

/// The receiving end of a worker multiplexed channel.
///
/// See [`WorkerClient::mux_channel`] for more details.
pub struct WorkerMuxReceiver<T: IpcValue> {
    state: Arc<Mutex<MuxChannelState>>,
    _type: PhantomData<fn(T)>,
}
impl<T: IpcValue> fmt::Debug for WorkerMuxReceiver<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.state.try_lock() {
            Some(s) => match &*s {
                MuxChannelState::Init { buf, .. } => write!(f, "WorkerMuxReceiver({} pending)", buf.len()),
                MuxChannelState::ClientSender { id, .. }
                | MuxChannelState::WorkerReceiver { id, .. }
                | MuxChannelState::WorkerSender { id, .. }
                | MuxChannelState::ClientReceiver { id, .. } => write!(f, "WorkerMuxReceiver(#{})", id.sequential()),
                MuxChannelState::Disconnected => write!(f, "WorkerMuxReceiver(disconnected)"),
            },
            None => write!(f, "WorkerMuxReceiver(locked)"),
        }
    }
}
impl<T: IpcValue> serde::Serialize for WorkerMuxReceiver<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut s = self.state.lock();
        match mem::replace(&mut *s, MuxChannelState::Disconnected) {
            MuxChannelState::Init { buf } => WORKER_MUX_CTX.with_borrow(|w| match w {
                Some(w) => {
                    let id = MuxChannelId::new_unique();
                    let ok = serde::Serialize::serialize(&(id, buf), serializer)?;
                    *s = MuxChannelState::ClientSender { id, sender: w.sender() };
                    Ok(ok)
                }
                None => Err(serde::ser::Error::custom("cannot serialize mux sender outside worker channel")),
            }),
            _ => Err(serde::ser::Error::custom("cannot send mux receiver, invalid state")),
        }
    }
}
impl<'de, T: IpcValue> serde::Deserialize<'de> for WorkerMuxReceiver<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        WORKER_MUX_CTX.with_borrow(|w| match w {
            Some(w) => {
                let (id, buf): (MuxChannelId, Vec<MuxMessage>) = serde::Deserialize::deserialize(deserializer)?;
                let (sx, rx) = crate::channel::unbounded();
                for msg in buf {
                    sx.send_blocking(msg).unwrap();
                }
                w.subscribe_recv(id, sx);
                Ok(Self {
                    state: Arc::new(Mutex::new(MuxChannelState::WorkerReceiver {
                        id,
                        receiver: rx,
                        disconnect_sender: w.sender(),
                    })),
                    _type: PhantomData,
                })
            }
            None => Err(serde::de::Error::custom("cannot deserialize mux receiver outside worker channel")),
        })
    }
}
impl<T: IpcValue> WorkerMuxReceiver<T> {
    /// Wait for an incoming value from the channel associated with this receiver.
    ///
    /// Returns an error if all senders have been dropped.
    pub async fn recv(&mut self) -> Result<T, ChannelError> {
        let (worker, id, receiver, disconnect_sender) = match mem::replace(&mut *self.state.lock(), MuxChannelState::Disconnected) {
            MuxChannelState::Init { .. } => return Err(ChannelError::disconnected_by("cannot receive before sending sender")),
            MuxChannelState::Disconnected => return Err(ChannelError::disconnected()),
            MuxChannelState::WorkerReceiver {
                id,
                receiver,
                disconnect_sender,
            } => (true, id, receiver, disconnect_sender),
            MuxChannelState::ClientReceiver {
                id,
                receiver,
                disconnect_sender,
            } => (false, id, receiver, disconnect_sender),
            _ => unreachable!(),
        };
        match receiver.recv().await {
            Ok(msg) => match msg {
                MuxMessage::Value(v) => match postcard::from_bytes(&v) {
                    Ok(v) => {
                        *self.state.lock() = match worker {
                            true => MuxChannelState::WorkerReceiver {
                                id,
                                receiver,
                                disconnect_sender,
                            },
                            false => MuxChannelState::ClientReceiver {
                                id,
                                receiver,
                                disconnect_sender,
                            },
                        };
                        Ok(v)
                    }
                    Err(e) => Err(ChannelError::disconnected_by(e)),
                },
                MuxMessage::Disconnected => Err(ChannelError::disconnected()),
            },
            Err(e) => Err(e),
        }
    }

    /// Wait for an incoming value from the channel associated with this receiver.
    ///
    /// Returns an error if all senders have been dropped or the `deadline` is reached.
    pub async fn recv_deadline(&mut self, deadline: impl Into<Deadline>) -> Result<T, ChannelError> {
        let (worker, id, receiver, disconnect_sender) = match mem::replace(&mut *self.state.lock(), MuxChannelState::Disconnected) {
            MuxChannelState::Init { .. } => return Err(ChannelError::disconnected_by("cannot receive before sending sender")),
            MuxChannelState::Disconnected => return Err(ChannelError::disconnected()),
            MuxChannelState::WorkerReceiver {
                id,
                receiver,
                disconnect_sender,
            } => (true, id, receiver, disconnect_sender),
            MuxChannelState::ClientReceiver {
                id,
                receiver,
                disconnect_sender,
            } => (false, id, receiver, disconnect_sender),
            _ => unreachable!(),
        };
        match receiver.recv_deadline(deadline).await {
            Ok(msg) => match msg {
                MuxMessage::Value(v) => match postcard::from_bytes(&v) {
                    Ok(v) => {
                        *self.state.lock() = match worker {
                            true => MuxChannelState::WorkerReceiver {
                                id,
                                receiver,
                                disconnect_sender,
                            },
                            false => MuxChannelState::ClientReceiver {
                                id,
                                receiver,
                                disconnect_sender,
                            },
                        };
                        Ok(v)
                    }
                    Err(e) => Err(ChannelError::disconnected_by(e)),
                },
                MuxMessage::Disconnected => Err(ChannelError::disconnected()),
            },
            Err(e) => match e {
                ChannelError::Timeout => {
                    *self.state.lock() = match worker {
                        true => MuxChannelState::WorkerReceiver {
                            id,
                            receiver,
                            disconnect_sender,
                        },
                        false => MuxChannelState::ClientReceiver {
                            id,
                            receiver,
                            disconnect_sender,
                        },
                    };
                    Err(ChannelError::Timeout)
                }
                e => Err(e),
            },
        }
    }

    /// Block for an incoming value from the channel associated with this receiver.
    pub fn recv_blocking(&mut self) -> Result<T, ChannelError> {
        let (worker, id, receiver, disconnect_sender) = match mem::replace(&mut *self.state.lock(), MuxChannelState::Disconnected) {
            MuxChannelState::Init { .. } => return Err(ChannelError::disconnected_by("cannot receive before sending sender")),
            MuxChannelState::Disconnected => return Err(ChannelError::disconnected()),
            MuxChannelState::WorkerReceiver {
                id,
                receiver,
                disconnect_sender,
            } => (true, id, receiver, disconnect_sender),
            MuxChannelState::ClientReceiver {
                id,
                receiver,
                disconnect_sender,
            } => (false, id, receiver, disconnect_sender),
            _ => unreachable!(),
        };
        match receiver.recv_blocking() {
            Ok(msg) => match msg {
                MuxMessage::Value(v) => match postcard::from_bytes(&v) {
                    Ok(v) => {
                        *self.state.lock() = match worker {
                            true => MuxChannelState::WorkerReceiver {
                                id,
                                receiver,
                                disconnect_sender,
                            },
                            false => MuxChannelState::ClientReceiver {
                                id,
                                receiver,
                                disconnect_sender,
                            },
                        };
                        Ok(v)
                    }
                    Err(e) => Err(ChannelError::disconnected_by(e)),
                },
                MuxMessage::Disconnected => Err(ChannelError::disconnected()),
            },
            Err(e) => Err(e),
        }
    }

    /// Block for an incoming value from the channel associated with this receiver.
    ///
    /// Returns an error if all senders have been dropped or the `deadline` is reached.
    pub fn recv_deadline_blocking(&mut self, deadline: impl Into<Deadline>) -> Result<T, ChannelError> {
        let (worker, id, receiver, disconnect_sender) = match mem::replace(&mut *self.state.lock(), MuxChannelState::Disconnected) {
            MuxChannelState::Init { .. } => return Err(ChannelError::disconnected_by("cannot receive before sending sender")),
            MuxChannelState::Disconnected => return Err(ChannelError::disconnected()),
            MuxChannelState::WorkerReceiver {
                id,
                receiver,
                disconnect_sender,
            } => (true, id, receiver, disconnect_sender),
            MuxChannelState::ClientReceiver {
                id,
                receiver,
                disconnect_sender,
            } => (false, id, receiver, disconnect_sender),
            _ => unreachable!(),
        };
        match receiver.recv_deadline_blocking(deadline) {
            Ok(msg) => match msg {
                MuxMessage::Value(v) => match postcard::from_bytes(&v) {
                    Ok(v) => {
                        *self.state.lock() = match worker {
                            true => MuxChannelState::WorkerReceiver {
                                id,
                                receiver,
                                disconnect_sender,
                            },
                            false => MuxChannelState::ClientReceiver {
                                id,
                                receiver,
                                disconnect_sender,
                            },
                        };
                        Ok(v)
                    }
                    Err(e) => Err(ChannelError::disconnected_by(e)),
                },
                MuxMessage::Disconnected => Err(ChannelError::disconnected()),
            },
            Err(e) => match e {
                ChannelError::Timeout => {
                    *self.state.lock() = match worker {
                        true => MuxChannelState::WorkerReceiver {
                            id,
                            receiver,
                            disconnect_sender,
                        },
                        false => MuxChannelState::ClientReceiver {
                            id,
                            receiver,
                            disconnect_sender,
                        },
                    };
                    Err(ChannelError::Timeout)
                }
                e => Err(e),
            },
        }
    }
}
impl<T: IpcValue> Drop for WorkerMuxReceiver<T> {
    fn drop(&mut self) {
        let mut s = self.state.lock();
        match &*s {
            MuxChannelState::Init { .. } => *s = MuxChannelState::Disconnected,
            MuxChannelState::WorkerReceiver { id, disconnect_sender, .. }
            | MuxChannelState::ClientReceiver { id, disconnect_sender, .. } => {
                let _ = disconnect_sender.send(*id, MuxMessage::Disconnected);
                *s = MuxChannelState::Disconnected;
            }
            _ => {}
        }
    }
}
