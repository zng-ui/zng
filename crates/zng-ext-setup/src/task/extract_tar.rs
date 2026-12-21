use std::{
    collections::HashSet,
    fmt, fs, io,
    path::{Path, PathBuf},
    pin::Pin,
    sync::Arc,
};

use zng_task::Progress;
use zng_txt::{ToTxt as _, Txt, formatx};
use zng_unit::ByteUnits as _;
use zng_var::{expr_var, var};

use crate::{
    SfxClient,
    task::{InstallTaskError, SetupTaskError},
};

/// Setup task that extracts TAR container to a new or existing directory
/// on install and removes these files on uninstall.
pub enum ExtractTar {}
impl ExtractTar {
    fn prepare_install_blocking(args: super::PrepareInstallArgs<Self>) -> Result<PrepareInstallData, SetupTaskError> {
        let (parent_dir, dir_name) = match (args.config.target_dir.parent(), args.config.target_dir.file_name()) {
            (Some(p), Some(n)) if let Some(n) = n.to_str() => (p, n),
            _ => {
                return Err(SetupTaskError::io(
                    args.config.target_dir,
                    io::Error::new(io::ErrorKind::InvalidInput, "invalid target"),
                ));
            }
        };
        if let Err(e) = fs::create_dir_all(parent_dir) {
            return Err(SetupTaskError::io(parent_dir.to_owned(), e));
        }

        // make a temp path beside the target_dir
        let mut retries = 0;
        let (tmp, tmp_state) = loop {
            let tmp = parent_dir.join(format!("{dir_name}-temp{retries}"));
            let state = tmp.join(TEMP_STATE);

            if tmp.is_dir() {
                if state.exists() {
                    if let Ok(s) = fs::read_to_string(&state)
                        && s != "prepared"
                        && fs::remove_dir_all(&tmp).is_ok()
                    {
                        // existed, but was leftover from a failed cleanup
                        break (tmp, state);
                    }
                } else if fs::remove_dir(&tmp).is_ok() {
                    // existed, but empty
                    break (tmp, state);
                }
            }

            retries += 1;
            if retries == 1000 {
                return Err(SetupTaskError::io(
                    args.config.target_dir,
                    io::Error::new(io::ErrorKind::QuotaExceeded, "cannot create temp target"),
                ));
            }
        };
        if let Err(e) = fs::create_dir(&tmp) {
            return Err(SetupTaskError::io(tmp, e));
        }
        if let Err(e) = fs::write(&tmp_state, "preparing") {
            let _ = fs::remove_dir(&tmp);
            return Err(SetupTaskError::io(tmp_state, e));
        }

        macro_rules! error {
            ($e:expr) => {{
                let _ = fs::write(&tmp_state, "error");
                let _ = fs::remove_dir(&tmp);
                return Err($e);
            }};
        }

        let mut entries = HashSet::new();

        let (tar_len, tar) = args.config.tar.open_blocking()?;

        // prepare progress reporting
        let tar = zng_task::io::Measure::new(tar, tar_len.bytes(), 0.bytes());
        let progress_name = var(Txt::default());
        let progress = expr_var! {
            let metrics = #{tar.metrics()};
            let (n, total) = metrics.read_progress;
            if n <= total {
                Progress::from_n_of(n.0, total.0)
            } else {
                Progress::indeterminate()
            }
            .with_msg(formatx!("{}\n{}", #{progress_name.clone()}, metrics))
            .with_meta_mut(|mut m| {
                m.set(*zng_task::io::METRICS_ID, metrics.clone());
            })
        };
        progress.set_bind(&args.progress).perm();

        // extract
        let mut tar = tar::Archive::new(tar);
        let tar_entries = match tar.entries() {
            Ok(e) => e,
            Err(e) => error!(SetupTaskError::io(":tar/entries".into(), e)),
        };
        entries.insert(PathBuf::new()); // target_dir
        for entry in tar_entries {
            let mut entry = match entry {
                Ok(e) => e,
                Err(e) => error!(SetupTaskError::io(":tar/entry".into(), e)),
            };
            let path = match entry.path() {
                Ok(p) => p.into_owned(),
                Err(e) => error!(SetupTaskError::io(":tar/entry/path".into(), e)),
            };

            let display_name = path.as_os_str().to_string_lossy().replace('\\', "/").to_txt();

            let entry_type = entry.header().entry_type();
            if entry_type.is_dir() {
                entries.insert(path);
            } else if entry_type.is_file() {
                for p in path.ancestors() {
                    if !entries.contains(p) {
                        entries.insert(p.to_owned());
                    }
                }
                if !entries.insert(path) {
                    error!(SetupTaskError::io(
                        ":tar/entry/path".into(),
                        io::Error::new(io::ErrorKind::InvalidData, "repeated file in tar")
                    ))
                }
            } else {
                if args.config.strict {
                    error!(SetupTaskError::io(
                        ":tar/entry/entry_type".into(),
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("found entry {entry_type:?}, only directory and files are allowed")
                        )
                    ))
                } else {
                    continue;
                }
            }

            progress_name.set(display_name);

            if let Err(e) = entry.unpack_in(&tmp) {
                error!(SetupTaskError::io(":tar/entry/unpack_in".into(), e))
            }

            if args.cancel.get() {
                break;
            }
        }
        let _ = tar.into_inner().finish();

        // if is updating find orphan entries
        let mut remove = vec![];
        if let Some(prev) = args.update
            && !args.cancel.get()
        {
            args.progress.set(Progress::indeterminate());

            if prev.target_dir != args.config.target_dir {
                remove = prev
                    .entries
                    .into_iter()
                    .filter_map(|p| {
                        let p = prev.target_dir.join(p);
                        if p.exists() { Some(p) } else { None }
                    })
                    .collect();
            } else {
                remove = prev
                    .entries
                    .into_iter()
                    .filter_map(|p| {
                        if entries.contains(&p) {
                            None
                        } else {
                            let p = prev.target_dir.join(p);
                            if p.exists() { Some(p) } else { None }
                        }
                    })
                    .collect();
            }
        }

        let _ = fs::write(&tmp_state, "prepared");

        let mut entries: Vec<_> = entries.into_iter().collect();
        entries.sort(); // root first, this allows renaming entire dirs when possible during `install`

        Ok(PrepareInstallData {
            temp_dir: tmp,
            target_dir: args.config.target_dir,
            add: entries,
            remove,
        })
    }

    fn install_blocking(args: super::InstallArgs<Self>) -> Result<InstallData, InstallTaskError<InstallData>> {
        let mut errors = vec![];

        let mut entries = args.data.add;
        let mut moved_dirs = HashSet::<&Path>::new();
        for add in &entries {
            if add.ancestors().any(|p| moved_dirs.contains(p)) {
                // already renamed parent dir
                continue;
            }
            let from = args.data.temp_dir.join(add);
            let to = args.data.target_dir.join(add);

            if from.is_dir() {
                // if `to` is existing dir
                if to.is_dir() {
                    // can still move entire dir if is empty
                    let empty = match fs::read_dir(&to) {
                        Ok(mut d) => d.next().is_none(),
                        Err(_) => false,
                    };
                    if !empty {
                        // otherwise needs to merge per entry
                        continue;
                    }
                }

                // if `to` is existing file, remove it
                if let Err(e) = fs::remove_file(&to)
                    && !matches!(e.kind(), io::ErrorKind::NotFound)
                {
                    errors.push((to, Arc::new(e)));
                    continue;
                }

                // move dir
                if let Err(e) = fs::rename(from, &to) {
                    errors.push((to, Arc::new(e)));
                    continue;
                }

                // moved entire dir
                if add.as_os_str().is_empty() {
                    // already moved root dir
                    break;
                }
                moved_dirs.insert(add);
            } else if from.is_file() {
                // if is existing dir, remove it all
                if let Err(e) = fs::remove_dir_all(&to)
                    && !matches!(e.kind(), io::ErrorKind::NotADirectory)
                {
                    errors.push((to, Arc::new(e)));
                    continue;
                }

                // move file
                if let Err(e) = fs::rename(from, &to) {
                    errors.push((to, Arc::new(e)));
                }
            } else {
                let e = io::Error::new(io::ErrorKind::NotFound, "expected dir or file");
                errors.push((from, Arc::new(e)));
            }
        }

        entries.reverse(); // uninstall removes depth first to cleanup empty dirs as it goes
        let data = InstallData {
            target_dir: args.data.target_dir,
            entries,
        };

        if errors.is_empty() {
            Ok(data)
        } else {
            // tasks must cleanup prepared data in case of error
            if let Err(e) = fs::remove_dir_all(&args.data.temp_dir)
                && !matches!(e.kind(), io::ErrorKind::NotFound)
            {
                errors.push((args.data.temp_dir, Arc::new(e)));
            }

            Err(InstallTaskError {
                error: SetupTaskError::Io(errors),
                clean_data: Some(data),
            })
        }
    }

    fn validate_uninstall_blocking(args: super::ValidateUninstallArgs<Self>) -> Result<InstallData, SetupTaskError> {
        let mut data = args.data;
        if !data.target_dir.exists() {
            data.entries.clear();
            return Ok(data);
        }

        // retain only entries that exist
        // expand entries to full path
        // check if entries are really in the target_dir
        let len = data.entries.len() as u64;
        let mut i = 0u64;
        let mut invalid_entry = false;
        data.entries.retain_mut(|e| {
            let path = data.target_dir.join(&e);
            let retain = if path.starts_with(&data.target_dir) {
                path.exists()
            } else {
                invalid_entry = true;
                false
            };
            *e = path;
            i += 1;
            if i.is_multiple_of(50) {
                // avoid too many progress notifications
                args.progress.set(Progress::from_n_of(i, len));
            }
            retain
        });
        if invalid_entry {
            #[derive(Debug)]
            struct EntryPathNotInTargetDir;
            impl fmt::Display for EntryPathNotInTargetDir {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    write!(f, "entry path not in target dir")
                }
            }
            impl std::error::Error for EntryPathNotInTargetDir {}
            return Err(super::SetupTaskError::CorruptedTaskData(Arc::new(EntryPathNotInTargetDir)));
        }

        if i > 50 {
            // go back to indeterminate if notified
            args.progress.set(Progress::indeterminate());
        }

        // verify order, uninstall must consume depth first
        data.entries.sort_by(|a, b| b.cmp(a));

        Ok(data)
    }

    fn uninstall_blocking(args: super::UninstallArgs<Self>) -> Result<(), SetupTaskError> {
        let mut errors = vec![];
        for entry in args.data.entries {
            let entry = args.data.target_dir.join(entry);
            if entry.is_dir() {
                if let Err(e) = fs::remove_dir(&entry)
                    && !matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory | io::ErrorKind::DirectoryNotEmpty
                    )
                {
                    errors.push((entry, Arc::new(e)));
                }
            } else if entry.is_file()
                && let Err(e) = fs::remove_file(&entry)
                && !matches!(e.kind(), io::ErrorKind::NotFound)
            {
                errors.push((entry, Arc::new(e)));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(super::SetupTaskError::Io(errors))
        }
    }
}
impl super::SetupTask for ExtractTar {
    type InstallConfig = ExtractTarConfig;

    type PrepareInstall = PrepareInstallData;

    type Install = InstallData;

    fn task_type_id() -> super::TaskTypeId {
        "zng-setup/ExtractTar".into()
    }

    fn hint_install_elevates(args: &Self::InstallConfig) -> bool {
        super::hint_path_requires_elevation(&args.target_dir).unwrap_or(false)
    }

    async fn prepare_install(args: super::PrepareInstallArgs<Self>) -> Result<Self::PrepareInstall, SetupTaskError> {
        zng_task::wait(move || Self::prepare_install_blocking(args)).await
    }

    async fn install(args: super::InstallArgs<Self>) -> Result<Self::Install, InstallTaskError<Self::Install>> {
        zng_task::wait(move || Self::install_blocking(args)).await
    }

    async fn cancel_install(args: super::CancelInstallArgs<Self>) -> Result<(), SetupTaskError> {
        if let Err(e) = zng_task::fs::remove_dir_all(&args.data.temp_dir).await
            && !matches!(e.kind(), io::ErrorKind::NotFound)
        {
            return Err(SetupTaskError::io(args.data.temp_dir, e));
        }
        Ok(())
    }

    fn hint_uninstall_elevates(args: &Self::Install) -> bool {
        super::hint_path_requires_elevation(&args.target_dir).unwrap_or(false)
    }

    async fn validate_uninstall(args: super::ValidateUninstallArgs<Self>) -> Result<Self::Install, SetupTaskError> {
        zng_task::wait(move || Self::validate_uninstall_blocking(args)).await
    }

    async fn uninstall(args: super::UninstallArgs<Self>) -> Result<(), SetupTaskError> {
        zng_task::wait(move || Self::uninstall_blocking(args)).await
    }
}

const TEMP_STATE: &str = ".zng-setup-ExtractTar";

/// Represents the data source for [`ExtractTar`].
#[non_exhaustive]
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum TarSource {
    /// Extract from a .tar file.
    ///
    /// Does not support compressed files, just .tar.
    File(PathBuf),
    /// Extract from a SFX server.
    Sfx {
        /// Connected client.
        client: SfxClient,
        /// Entry name.
        name: Txt,
    },
}
impl TarSource {
    /// Open the TAR stream.
    ///
    /// Returns the estimated total length and stream. The estimated length is only useful for progress reporting,
    // it may not be accurate, or 0 meaning indeterminate.
    pub fn open_blocking(&self) -> Result<(u64, Box<dyn std::io::Read>), SetupTaskError> {
        match self {
            TarSource::File(p) => {
                let file = std::fs::File::open(p).map_err(|e| SetupTaskError::io(p.clone(), e))?;
                let len = file.metadata().map(|m| m.len()).unwrap_or(0);
                Ok((len, Box::new(file)))
            }
            TarSource::Sfx { client, name } => {
                let stream = client.read_blocking(name).map_err(SetupTaskError::other)?;
                let len = client.info(name).unwrap().exact_len.unwrap_or(0);
                Ok((len, Box::new(stream)))
            }
        }
    }

    /// Open the TAR stream.
    ///
    /// Returns the estimated total length and stream. The estimated length is only useful for progress reporting,
    // it may not be accurate, or 0 meaning indeterminate.
    pub async fn open(&self) -> Result<(u64, Pin<Box<dyn zng_task::io::AsyncRead>>), SetupTaskError> {
        match self {
            TarSource::File(p) => {
                let file = zng_task::fs::File::open(p).await.map_err(|e| SetupTaskError::io(p.clone(), e))?;
                let len = file.metadata().await.map(|m| m.len()).unwrap_or(0);
                Ok((len, Box::pin(file)))
            }
            TarSource::Sfx { client, name } => {
                let stream = client.read(name).await.map_err(SetupTaskError::other)?;
                let len = client.info(name).unwrap().exact_len.unwrap_or(0);
                Ok((len, Box::pin(stream)))
            }
        }
    }
}

/// Config for [`ExtractTar`].
#[non_exhaustive]
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct ExtractTarConfig {
    /// TAR stream from start to end. Must contain only directory and file entries.
    pub tar: TarSource,
    /// Directory that will be created or merged with the `tar` root directory.
    pub target_dir: PathBuf,

    /// Enable strict errors.
    pub strict: bool,
}
impl ExtractTarConfig {
    /// New config from a .tar file.
    ///
    /// Does not support compressed files.
    pub fn from_file(file: PathBuf, target_dir: PathBuf) -> Self {
        Self {
            tar: TarSource::File(file),
            target_dir,
            strict: false,
        }
    }

    /// New config from a [`SfxClient`] entry.
    ///
    /// [`SfxClient`]: crate::SfxClient
    pub fn from_sfx(client: SfxClient, name: Txt, target_dir: PathBuf) -> Self {
        Self {
            tar: TarSource::Sfx { client, name },
            target_dir,
            strict: false,
        }
    }

    /// Enable strict errors.
    ///
    /// When enabled:
    ///
    /// * Error on TAR entry that is not directory nor file.
    pub fn strict(mut self) -> Self {
        self.strict = true;
        self
    }
}

#[doc(hidden)]
#[derive(Debug, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
pub struct PrepareInstallData {
    temp_dir: PathBuf,
    target_dir: PathBuf,
    /// relative to the temp_dir, must move to temp_dir
    add: Vec<PathBuf>,
    /// absolute paths from previous install
    remove: Vec<PathBuf>,
}

#[doc(hidden)]
#[derive(Debug, PartialEq, Clone, serde::Serialize, serde::Deserialize)]
pub struct InstallData {
    target_dir: PathBuf,
    // entries relative to the `target_dir` that where created by the task.
    entries: Vec<PathBuf>,
}
