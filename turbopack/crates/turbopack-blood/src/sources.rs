//! Source selection for a self-contained package or a dedicated Blood workspace.
//! Directory reads are dependencies too: creating a new sibling changes the generation.
use std::{collections::BTreeMap, fmt, io::Read, path::Path};

use anyhow::{Context, Result, bail, ensure};
use tokio::fs;
use tokio_util::sync::CancellationToken;
use turbo_rcstr::RcStr;
use turbo_tasks::Vc;
use turbo_tasks_fs::{DirectoryContent, DirectoryEntry, FileContent, FileSystemPath, to_sys_path};

use crate::{BuildMode, Function, Project, Toolchain, validate_path};

#[turbo_tasks::value(shared)]
#[derive(Clone, Debug)]
pub struct SourceSet {
    siblings_only: bool,
    directory: RcStr,
    files: BTreeMap<RcStr, RcStr>,
}

fn input(name: &str) -> bool {
    name.ends_with(".blood") || name == "package.lock"
}

fn excluded(name: &str) -> bool {
    matches!(name, ".git" | "node_modules") || name.eq_ignore_ascii_case(".blood")
}

/// Select a dedicated source tree. The caller must choose a bounded package root,
/// outside generated outputs and caches. Never follow links out of this tree.
#[turbo_tasks::function]
pub async fn source_set(root: FileSystemPath) -> Result<Vc<SourceSet>> {
    collect(root, false).await
}

/// Route handlers include sibling helpers, never child routes or generated stores.
#[turbo_tasks::function]
pub async fn route_sources(root: FileSystemPath) -> Result<Vc<SourceSet>> {
    collect(root, true).await
}

async fn collect(root: FileSystemPath, siblings_only: bool) -> Result<Vc<SourceSet>> {
    let directory = to_sys_path(root.clone())
        .await?
        .context("Blood requires a disk filesystem")?;
    let mut pending = vec![root.clone()];
    let mut files = BTreeMap::new();
    while let Some(folder) = pending.pop() {
        let listing = folder.read_dir().await?;
        let DirectoryContent::Entries(entries) = &*listing else {
            bail!("missing Blood input directory: {}", folder.path)
        };
        for (name, entry) in entries {
            if excluded(name) || (siblings_only && !input(name)) {
                continue;
            }
            match entry {
                DirectoryEntry::Directory(child) if !siblings_only => pending.push(child.clone()),
                DirectoryEntry::File(file) if input(name) => {
                    let path = root
                        .get_path_to(file)
                        .context("Blood input outside its package")?;
                    validate_path(path)?;
                    let content = file.read().await?;
                    let FileContent::Content(content) = &*content else {
                        bail!("missing Blood input: {path}")
                    };
                    let mut text = String::new();
                    content
                        .read()
                        .read_to_string(&mut text)
                        .with_context(|| format!("reading Blood input {path}"))?;
                    files.insert(path.into(), text.into());
                }
                DirectoryEntry::File(_) => {}
                DirectoryEntry::Error(error) => bail!("reading Blood input {name}: {error}"),
                _ => bail!("unsupported link or special file in Blood package: {name}"),
            }
        }
    }
    if siblings_only {
        ensure!(files.contains_key("route.blood"), "missing route.blood");
        ensure!(
            !["package.blood", "workspace.blood", "package.lock"]
                .iter()
                .any(|name| files.contains_key(*name)),
            "route.blood uses the framework package. Custom manifests are unsupported"
        );
    } else {
        ensure!(
            files.contains_key("package.blood") || files.contains_key("workspace.blood"),
            "expected package.blood or workspace.blood in {}",
            root.path
        );
    }
    Ok(SourceSet {
        siblings_only,
        directory: directory
            .to_str()
            .context("non-UTF-8 Blood directory")?
            .into(),
        files,
    }
    .cell())
}

/// A file changed underneath an external compiler command. Callers must discard
/// its output (including diagnostics) and obtain a fresh tracked source set.
#[derive(Debug)]
pub struct StaleInputs;
impl fmt::Display for StaleInputs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Blood inputs changed during compilation")
    }
}
impl std::error::Error for StaleInputs {}

impl SourceSet {
    pub fn files(&self) -> &BTreeMap<RcStr, RcStr> {
        &self.files
    }

    /// Watch events can arrive after a process exits. Check the actual files instead
    /// of reading the same cached tasks again. No persistent build reuse occurs here.
    pub async fn validate(&self, cancel: &CancellationToken) -> Result<()> {
        let root = Path::new(self.directory.as_str());
        let mut pending = vec![root.to_owned()];
        let mut count = 0;
        while let Some(folder) = pending.pop() {
            ensure!(!cancel.is_cancelled(), "Blood compilation cancelled");
            ensure!(fs::symlink_metadata(&folder).await?.is_dir(), StaleInputs);
            let mut listing = fs::read_dir(folder).await?;
            while let Some(entry) = listing.next_entry().await? {
                let name = entry.file_name();
                let name = name.to_str().context("non-UTF-8 Blood input")?;
                if excluded(name) || (self.siblings_only && !input(name)) {
                    continue;
                }
                let kind = entry.file_type().await?;
                if kind.is_dir() {
                    pending.push(entry.path());
                    continue;
                }
                ensure!(kind.is_file(), StaleInputs);
                if !input(name) {
                    continue;
                }
                let path = entry.path();
                let relative = path
                    .strip_prefix(root)?
                    .to_str()
                    .context("non-UTF-8 Blood path")?
                    .replace('\\', "/");
                let expected = self.files.get(relative.as_str()).ok_or(StaleInputs)?;
                ensure!(fs::read(path).await? == expected.as_bytes(), StaleInputs);
                count += 1;
            }
        }
        ensure!(count == self.files.len(), StaleInputs);
        Ok(())
    }

    pub async fn stage<'a>(
        &'a self,
        toolchain: &'a Toolchain,
        generated: impl IntoIterator<Item = (&'a str, &'a [u8])>,
        cancel: &CancellationToken,
    ) -> Result<TrackedProject<'a>> {
        self.validate(cancel).await?;
        let sources = self.files.iter().map(|(k, v)| (k.as_str(), v.as_bytes()));
        let compiler = toolchain.stage(sources.chain(generated), cancel).await?;
        Ok(TrackedProject {
            sources: self,
            compiler,
        })
    }
}

/// Keep analysis and compilation tied to the same private source generation.
pub struct TrackedProject<'a> {
    sources: &'a SourceSet,
    compiler: Project<'a>,
}

impl TrackedProject<'_> {
    pub async fn functions(
        &mut self,
        path: &str,
        cancel: &CancellationToken,
    ) -> Result<Vec<Function>> {
        let result = self.compiler.functions(path, cancel).await;
        self.sources.validate(cancel).await?;
        result
    }

    pub async fn build(
        &mut self,
        entry: &str,
        mode: BuildMode,
        cancel: &CancellationToken,
    ) -> Result<Vec<u8>> {
        self.sources.validate(cancel).await?;
        let result = self.compiler.build(entry, mode, cancel).await;
        self.sources.validate(cancel).await?;
        result
    }
}
