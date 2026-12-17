use std::{collections::HashSet, io::Write, rc::Rc};

use lzma_rust2::filter::bcj::BcjWriter;
use serde::Deserialize;

use crate::util::glob_walker;

use super::*;

const TAR_HELP: &str = r#"
Pack files and dirs into a TAR container with optional compression

The request file:
  source/data.tar.zst 'tar
   | [[entry]]
   | path = "res/bin/*"
   | name = "bin/*"
   |
   | [[entry]]
   | path = "README.md"
   | name = "docs/README.md"
   |
   | # Optional compression
   | [zstd]
   | level = 19

Packs entries into a TAR, compresses it with ZSTD.

The syntax is a TOML file, the tables are:

[[entry]] — Array of entries to pack.
path — Path or glob pattern, relative to the workspace root. Required.
name — Name of the file on the TAR container. Optional.
remove — Remove all matched files/dirs after successful compression. Optional.

Each entry can be a file, directory or glob selection. Only file and directory 
entries are supported by this tool, other tar archive entries are not supported.

If 'path' matches a directory all contained files and sub directories are packed. 

Matching is case insensitive in all platforms. See 'glob tool for glob syntax.

If 'name' is not set it is path relative to workspace root. 

If 'name' is set it must not contain "/..".

If 'name' ends with "/*" the selected files and dirs are named in this TAR dir.

All 'name' paths are relative to the TAR root, "/foo" is packed as "foo".

If 'remove' is true and compression succeeds all matched files and directories are removed,
files are removed first, then empty directories.

If the path is a glob the prefix part is not removed, example: "bin/*" will not remove "bin".

If the path is a dir, example "staging", and the name is just "/" the entries will pack the
same as path "staging/*" with name "/*", but the dir can be removed.

[filter] — Optional lossless transform to apply to the TAR
bcj — Branch/Call/Jump filter that optimizes compression of binary code files.
    Values: "x86", "arm", "arm64", "arm-thumb", "ppc", "sparc", "ia64", "riscv"
    Note that decompressor must revert the filter.

The decompressor must undo these changes before reading the TAR. The 'sfx supports decoding BCJ. 

[zstd] — Optional ZStandard compression
level — Compression level, -131072..=22, 0 means no compression, default is 19.

Compress the TAR, after [filter] is applied, using ZStandard. The "contentsize" field of zstd header
is correctly set, so this is fully compatible with 'sfx that reports response stream length.

[gzip] — Optional GZip compression
level — Compression level, 0..=9, 0 means no compression, default is 8.

Compress the TAR, after [filter] is applies, using GZip deflate.

"#;
pub(super) fn tar() {
    help(TAR_HELP);

    let request = std::fs::read_to_string(path(ZR_REQUEST)).unwrap_or_else(|e| fatal!("{e}"));
    let request: Request = toml::from_str(&request).unwrap_or_else(|e| fatal!("{e}"));

    let target = path(ZR_TARGET);

    let target = fs::File::create(&target).unwrap_or_else(|e| fatal!("{e}"));
    let mut target: Box<dyn WriteFinish> = Box::new(target);

    let (tar_entries, root_dir_source) = collect_tar_entries(request.entries);

    if let Some(zstd) = request.zstd
        && zstd.level != 0
    {
        let range = zstd::compression_level_range();
        let level = zstd.level.clamp(*range.start(), *range.end());
        let mut encoder = zstd::Encoder::new(target, level).unwrap_or_else(|e| fatal!("{e}"));

        let len = sum_tar_len(&tar_entries);
        encoder.set_pledged_src_size(Some(len)).unwrap_or_else(|e| fatal!("{e}"));
        encoder.include_contentsize(true).unwrap_or_else(|e| fatal!("{e}"));
        target = Box::new(encoder);
    } else if let Some(gzip) = request.gzip
        && gzip.level != 0
    {
        let level = flate2::Compression::new(gzip.level.clamp(0, 9));
        let encoder = flate2::write::GzEncoder::new(target, level);
        target = Box::new(encoder);
    }

    if !request.filter.bcj.is_empty() {
        let bcj = match request.filter.bcj.as_str() {
            "x86" => BcjWriter::new_x86(target, 0),
            "arm" => BcjWriter::new_arm(target, 0),
            "arm64" => BcjWriter::new_arm64(target, 0),
            "arm-thumb" => BcjWriter::new_arm_thumb(target, 0),
            "ppc" => BcjWriter::new_ppc(target, 0),
            "sparc" => BcjWriter::new_sparc(target, 0),
            "ia64" => BcjWriter::new_ia64(target, 0),
            "riscv" => BcjWriter::new_riscv(target, 0),
            _ => fatal!("unknown bcj filter"),
        };
        target = Box::new(bcj)
    }

    let mut target = ::tar::Builder::new(target);
    // all symlinks are skipped anyway, this is just an optimization
    // avoids some IO in the builder
    target.follow_symlinks(false);

    let mut remove_files = vec![];
    let mut remove_dirs = vec![];

    if let Some(dir) = root_dir_source {
        // source dir named just "/"
        remove_dirs.push(dir);
    }

    for entry in tar_entries {
        println!("{}", entry.name);
        if matches!(entry.header.entry_type(), ::tar::EntryType::Directory) {
            const NONE: &[u8] = &[];
            target.append(&entry.header, NONE).unwrap_or_else(|e| fatal!("{e}"));
            if entry.remove {
                remove_dirs.push(entry.source);
            }
        } else {
            let file = std::fs::File::open(&entry.source).unwrap_or_else(|e| fatal!("{e}"));
            target.append(&entry.header, file).unwrap_or_else(|e| fatal!("{e}"));
            if entry.remove {
                remove_files.push(entry.source);
            }
        }
    }

    target.finish().unwrap_or_else(|e| fatal!("{e}"));
    target.into_inner().unwrap().finish().unwrap_or_else(|e| fatal!("{e}"));

    for file in remove_files {
        println_v!("remove file {}", file.display());
        if let Err(e) = std::fs::remove_file(&file)
            && !matches!(e.kind(), std::io::ErrorKind::NotFound)
        {
            error!("cannot remove file {}, {e}", file.display());
        }
    }
    remove_dirs.sort_by(|a, b| b.cmp(a));
    for dir in remove_dirs {
        println_v!("remove dir {}", dir.display());
        if let Err(e) = std::fs::remove_dir(&dir)
            && !matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::DirectoryNotEmpty)
        {
            error!("cannot remove dir {}, {e}", dir.display());
        }
    }
}

struct TarEntry {
    source: PathBuf,
    name: Rc<String>,
    header: ::tar::Header,
    remove: bool,
}
fn collect_tar_entries(entries: Vec<Entry>) -> (Vec<TarEntry>, Option<PathBuf>) {
    let mut tar = Vec::with_capacity(entries.len());
    let mut root_dir_source = None;
    let mut names = HashSet::new();
    for entry in entries {
        let mut name = entry.name.as_str();

        println_v!("name={name:?}");

        if name.contains("/..") {
            error!("name cannot contain /..");
            continue;
        }
        if name.contains('\\') {
            error!("name must use / slashes");
            continue;
        }
        let name_is_prefix = name.ends_with("/*");
        if name_is_prefix {
            name = &name[..name.len() - "/*".len()];
        }
        let mut name_is_root = false;
        if name.starts_with('/') {
            name = &name["/".len()..];
            if name.is_empty() {
                name_is_root = true;
            }
        }
        let name_is_root = name_is_root;

        if name.contains('*') {
            error!("name can only contain * in suffix /*");
            continue;
        }

        let mut any = false;
        for glob_entry in glob_walker(&entry.path, true).unwrap_or_else(|e| fatal!("{e}")) {
            let glob_entry = glob_entry.unwrap_or_else(|e| fatal!("{e}")).into_path();
            let entry_name = if let Some(n) = glob_entry.file_name()
                && let Some(n) = n.to_str()
            {
                n
            } else {
                continue;
            };
            if glob_entry.is_file() {
                let name = if name_is_prefix {
                    if name.is_empty() {
                        entry_name.to_owned()
                    } else {
                        format!("{name}/{entry_name}")
                    }
                } else {
                    if name.ends_with('/') {
                        error!("matched file, but name ends with /");
                        continue;
                    } else if name_is_root {
                        error!("matched file, but name is /");
                        continue;
                    }
                    name.to_owned()
                };
                let name = Rc::new(name);

                let meta = std::fs::metadata(&glob_entry).unwrap_or_else(|e| fatal!("{e}"));
                let mut header = ::tar::Header::new_gnu();
                header.set_metadata(&meta);
                if let Err(e) = header.set_path(name.as_str()) {
                    error!("name {name:?} is not a valid TAR path, {e}");
                    continue;
                }
                header.set_cksum();

                if !names.insert(name.clone()) {
                    warn!("name {name:?} already defined, entry overwritten");
                    let i = tar.iter().position(|t: &TarEntry| t.name == name).unwrap();
                    tar.swap_remove(i);
                }

                tar.push(TarEntry {
                    source: glob_entry,
                    name,
                    header,
                    remove: entry.remove,
                });
            } else if glob_entry.is_dir() {
                if name_is_root && !tar.is_empty() {
                    error!("/ dir already defined, entries overwritten");
                    tar.clear();
                }

                let dir_prefix = if name_is_prefix {
                    glob_entry.parent().unwrap_or_else(|| Path::new(""))
                } else {
                    &glob_entry
                };

                for dir_entry in walkdir::WalkDir::new(&glob_entry).follow_links(false) {
                    let dir_entry = dir_entry.unwrap_or_else(|e| fatal!("{e}"));

                    if name_is_root && dir_entry.depth() == 0 {
                        continue;
                    }

                    let dir_entry = dir_entry.path();
                    if dir_entry.is_file() || dir_entry.is_dir() {
                        let name = Path::new(&name)
                            .join(dir_entry.strip_prefix(dir_prefix).unwrap())
                            .display()
                            .to_string()
                            .replace('\\', "/")
                            .to_owned();
                        let name = Rc::new(name);

                        let meta = std::fs::metadata(dir_entry).unwrap_or_else(|e| fatal!("{e}"));
                        let mut header = ::tar::Header::new_gnu();
                        header.set_metadata(&meta);
                        if let Err(e) = header.set_path(name.as_str()) {
                            error!("name {name:?} is not a valid TAR path, {e}");
                            continue;
                        }
                        header.set_cksum();

                        if !names.insert(name.clone()) {
                            warn!("name already defined, entry overwritten");
                            let i = tar.iter().position(|t: &TarEntry| t.name == name).unwrap();
                            tar.swap_remove(i);
                        }

                        tar.push(TarEntry {
                            source: dir_entry.to_path_buf(),
                            name,
                            header,
                            remove: entry.remove,
                        });
                    }
                }

                if name_is_root {
                    root_dir_source = Some(glob_entry);
                }
            } else {
                continue;
            }
            any = true;
        }
        if !any {
            if entry.path.contains('*') {
                warn!("no matches")
            } else {
                error!("no matches")
            }
        }
    }
    tar.sort_by(|a, b| a.name.cmp(&b.name));
    (tar, root_dir_source)
}

fn sum_tar_len(entries: &[TarEntry]) -> u64 {
    struct SumWriter(u64);
    impl io::Write for SumWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0 += buf.len() as u64;
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut sum = SumWriter(0);
    {
        let mut tar = ::tar::Builder::new(&mut sum);
        tar.follow_symlinks(false);

        for entry in entries {
            struct LenRead(u64);
            impl io::Read for LenRead {
                fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                    let n = self.0.min(buf.len() as u64) as usize;
                    buf[..n].fill(0);
                    self.0 -= n as u64;
                    Ok(n)
                }
            }
            let len = entry.header.size().unwrap();
            tar.append(&entry.header, LenRead(len)).unwrap();
        }
    }
    sum.0
}

#[derive(Deserialize)]
struct Request {
    #[serde(default, rename = "entry")]
    entries: Vec<Entry>,
    #[serde(default)]
    filter: Filter,
    #[serde(default)]
    zstd: Option<ZStd>,
    #[serde(default)]
    gzip: Option<GZip>,
}
#[derive(Deserialize)]
struct Entry {
    path: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    remove: bool,
}
#[derive(Deserialize, Default)]
struct Filter {
    #[serde(default)]
    bcj: String,
}
#[derive(Deserialize, Default)]
struct ZStd {
    #[serde(default = "default_zstd_level")]
    level: i32,
}
fn default_zstd_level() -> i32 {
    19
}
#[derive(Deserialize, Default)]
struct GZip {
    #[serde(default = "default_gzip_level")]
    level: u32,
}
fn default_gzip_level() -> u32 {
    7
}

/// BcjWriter and zstd::Encoder need to write a "footer" after data write
trait WriteFinish: io::Write {
    fn finish(self: Box<Self>) -> io::Result<()>;
}
impl WriteFinish for fs::File {
    fn finish(mut self: Box<Self>) -> io::Result<()> {
        self.flush()
    }
}
impl WriteFinish for BcjWriter<Box<dyn WriteFinish>> {
    fn finish(self: Box<Self>) -> io::Result<()> {
        (*self).finish()?.finish()
    }
}
impl WriteFinish for zstd::Encoder<'static, Box<dyn WriteFinish>> {
    fn finish(self: Box<Self>) -> io::Result<()> {
        (*self).finish()?.finish()
    }
}
impl WriteFinish for flate2::write::GzEncoder<Box<dyn WriteFinish>> {
    fn finish(self: Box<Self>) -> io::Result<()> {
        (*self).finish()?.finish()
    }
}
