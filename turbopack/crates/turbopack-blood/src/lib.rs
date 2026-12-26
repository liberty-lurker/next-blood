//! Offline Blood compilation from an immutable set of source bytes.
//!
//! The caller owns filesystem tracking and decides which declarations are entrypoints.
//! A project owns one private writable compiler store. Never share it across generations.
#![cfg(not(target_family = "wasm"))]
#![feature(arbitrary_self_types)]
#![feature(arbitrary_self_types_pointers)]

mod process;
mod sources;
pub use sources::{SourceSet, StaleInputs, TrackedProject, route_sources, source_set};
#[cfg(test)]
mod tests;

use std::{
    env,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use tempfile::TempDir;
use tokio::{fs, io::AsyncWriteExt, process::Command};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy)]
pub enum BuildMode {
    Development,
    Release,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub signature: String,
}

#[derive(Deserialize)]
struct SignatureMap {
    sigs: Vec<Signature>,
}

#[derive(Deserialize)]
struct Signature {
    name: String,
    file: String,
    kind: String,
    visibility: String,
    sig: String,
}

fn functions(bytes: &[u8], path: &str) -> Result<Vec<Function>> {
    let map: SignatureMap = serde_json::from_slice(bytes).context("invalid Blood signature map")?;
    Ok(map
        .sigs
        .into_iter()
        .filter(|s| s.kind == "fn" && s.visibility == "pub" && s.file.replace('\\', "/") == path)
        .map(|s| Function {
            name: s.name,
            signature: s.sig,
        })
        .collect())
}

// Project inputs use slash-delimited relative paths on every host. Never stage a store
// supplied by the project or let a filename become an option to the compiler.
fn validate_path(path: &str) -> Result<()> {
    ensure!(
        !path.starts_with('-')
            && !path.contains(['\\', ':', '\0'])
            && path.split('/').all(|part| !matches!(part, "" | "." | "..")
                && !part.eq_ignore_ascii_case(".blood")
                && !part.ends_with([' ', '.'])),
        "invalid Blood input path {path:?}"
    );
    Ok(())
}

#[derive(Debug)]
pub struct Toolchain {
    compiler: PathBuf,
    version: String,
}

impl Toolchain {
    /// Resolve once per session, only when compilation is requested.
    pub async fn discover(executable: Option<&Path>, cancel: &CancellationToken) -> Result<Self> {
        let path = executable
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("blood"));
        let path = if path.components().count() == 1 && !path.is_absolute() {
            let mut name = path.into_os_string();
            if Path::new(&name).extension().is_none() {
                name.push(env::consts::EXE_SUFFIX);
            }
            let search = env::var_os("PATH").unwrap_or_default();
            env::split_paths(&search)
                .filter(|dir| dir.is_absolute())
                .map(|dir| dir.join(&name))
                .find(|candidate| candidate.is_file())
                .context(
                    "Blood not found on PATH. Install Blood 0.0.22 or specify its executable.",
                )?
        } else {
            path
        };
        let compiler = fs::canonicalize(&path)
            .await
            .with_context(|| format!("resolving Blood executable {}", path.display()))?;
        let root = tempfile::tempdir()?;
        let mut cmd = command(&compiler, root.path());
        cmd.arg("-V");
        let output = process::run(cmd, cancel).await?;
        let banner = std::str::from_utf8(&output.stdout)?.trim();
        ensure!(
            output.status.success()
                && banner.starts_with("blood 0.0.22 (")
                && banner.ends_with("store vintage #97d9c993)"),
            "expected Blood 0.0.22 with store vintage #97d9c993, got {banner:?} {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(Self {
            compiler,
            version: banner.to_owned(),
        })
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn executable(&self) -> &Path {
        &self.compiler
    }

    /// Stage only explicitly supplied files. create_new rejects duplicate names, including
    /// aliases on case-insensitive filesystems. No links from the original checkout are copied.
    pub async fn stage<'a>(
        &self,
        inputs: impl IntoIterator<Item = (&'a str, &'a [u8])>,
        cancel: &CancellationToken,
    ) -> Result<Project<'_>> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("src");
        fs::create_dir(&root).await?;
        for (name, bytes) in inputs {
            ensure!(!cancel.is_cancelled(), "Blood compilation cancelled");
            validate_path(name)?;
            let path = root.join(name);
            fs::create_dir_all(path.parent().context("missing Blood input directory")?).await?;
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .await
                .with_context(|| format!("staging Blood input {name}"))?;
            file.write_all(bytes).await?;
            file.flush().await?;
        }
        ensure!(
            root.join("package.blood").is_file() || root.join("workspace.blood").is_file(),
            "Blood requires package.blood or workspace.blood at the project root"
        );
        Ok(Project {
            toolchain: self,
            dir,
            root,
        })
    }
}

fn command(exe: &Path, root: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.current_dir(root).env_clear();
    // Keep host linker discovery and a prepared dependency cache. In particular, never
    // inherit BLOOD_DB, which would direct unrelated projects to the same writable store.
    for key in [
        "PATH",
        "HOME",
        "USERPROFILE",
        "SystemRoot",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "VCINSTALLDIR",
        "VCToolsInstallDir",
        "WindowsSdkDir",
        "WindowsSDKVersion",
        "UniversalCRTSdkDir",
        "UCRTVersion",
        "LIBPATH",
        "TEMP",
        "TMP",
        "TMPDIR",
        "LOCALAPPDATA",
        "APPDATA",
        "LIB",
        "INCLUDE",
        "SDKROOT",
        "BLOOD_STD_STORE",
        "BLOOD_PKG_CACHE",
        "BLOOD_CC",
    ] {
        if let Some(value) = env::var_os(key) {
            cmd.env(key, value);
        }
    }
    cmd.env("BLOOD_TOOLCHAIN", "local")
        .env("BLOOD_TOOLCHAIN_AUTO", "0")
        .env("BLOOD_OFFLINE", "1");
    cmd
}

pub struct Project<'tc> {
    toolchain: &'tc Toolchain,
    dir: TempDir,
    root: PathBuf,
}

impl Project<'_> {
    async fn invoke(&mut self, args: &[&str], cancel: &CancellationToken) -> Result<Vec<u8>> {
        let mut cmd = command(&self.toolchain.compiler, &self.root);
        cmd.args(args);
        let out = process::run(cmd, cancel).await?;
        ensure!(
            out.status.success(),
            "blood {} failed ({}):\n{}{}",
            args.join(" "),
            out.status,
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&out.stdout)
        );
        Ok(out.stdout)
    }

    /// Ask the compiler for declarations in exactly one file, including the namespace.
    pub async fn functions(
        &mut self,
        path: &str,
        cancel: &CancellationToken,
    ) -> Result<Vec<Function>> {
        validate_path(path)?;
        ensure!(
            path.ends_with(".blood") && self.root.join(path).is_file(),
            "missing Blood source {path:?}"
        );
        let map = self
            .invoke(&["--json", "map", "--sig", path], cancel)
            .await?;
        functions(&map, path)
    }

    /// Type-check the staged graph before linking. A new destination per build keeps a
    /// failed or interrupted link from ever publishing a previous generation's bytes.
    pub async fn build(
        &mut self,
        entry: &str,
        mode: BuildMode,
        cancel: &CancellationToken,
    ) -> Result<Vec<u8>> {
        ensure!(entry.split('.').all(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')),
            "invalid Blood entrypoint {entry:?}");
        let flag = match mode {
            BuildMode::Development => "--dev",
            BuildMode::Release => "--release",
        };
        let output = tempfile::tempdir_in(self.dir.path())?;
        let target = output
            .path()
            .join(format!("program{}", env::consts::EXE_SUFFIX));
        self.invoke(&["check"], cancel).await?;
        self.invoke(
            &[
                "--frozen",
                "build",
                flag,
                entry,
                "-o",
                target
                    .to_str()
                    .context("non-UTF-8 Blood output directory")?,
            ],
            cancel,
        )
        .await?;
        let bytes = fs::read(target)
            .await
            .context("reading compiled Blood executable")?;
        ensure!(!bytes.is_empty(), "Blood produced an empty executable");
        ensure!(!cancel.is_cancelled(), "Blood compilation cancelled");
        Ok(bytes)
    }
}
