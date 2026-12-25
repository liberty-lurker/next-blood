#![feature(arbitrary_self_types)]

use std::{fs, time::Duration};

use anyhow::Result;
use tokio_util::sync::CancellationToken;
use turbo_rcstr::{RcStr, rcstr};
use turbo_tasks::{ResolvedVc, TurboTasks, Vc};
use turbo_tasks_backend::{BackendOptions, TurboTasksBackend, noop_backing_storage};
use turbo_tasks_fs::{DiskFileSystem, DiskFileSystemMap, DiskWatcherConfig, FileSystemPath};
use turbopack_blood::{BuildMode, SourceSet, StaleInputs, Toolchain, source_set};

#[turbo_tasks::function(operation, root)]
fn filesystem(path: RcStr) -> Vc<DiskFileSystem> {
    DiskFileSystem::new_with_options(
        rcstr!("blood-test"),
        Vc::cell(path),
        Vec::new(),
        DiskWatcherConfig {
            poll_interval: Some(Duration::from_millis(50)),
            ..Default::default()
        },
        DiskFileSystemMap::empty(),
    )
}

#[turbo_tasks::function(operation, root)]
fn sources(fs: ResolvedVc<DiskFileSystem>) -> Vc<SourceSet> {
    source_set(FileSystemPath {
        fs: ResolvedVc::upcast(fs),
        path: rcstr!(""),
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rejects_stale_generations_and_picks_up_new_siblings() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fs::write(
        root.join("package.blood"),
        "Package { name: \"sample\", entry: \"sample.main\" }\n",
    )?;
    let handler = root.join("route.blood");
    fs::write(&handler, "namespace sample\n\npub fn GET() -> u8 { 1 }\n")?;
    let tasks = TurboTasks::new(TurboTasksBackend::new(
        BackendOptions {
            storage_mode: None,
            small_preallocation: true,
            ..Default::default()
        },
        noop_backing_storage(),
    ));
    let path: RcStr = root.canonicalize()?.to_str().unwrap().into();
    let fs = tasks
        .run_once(async move {
            let fs = filesystem(path).resolve().strongly_consistent().await?;
            fs.await?.start_watching().await?;
            Ok(fs)
        })
        .await?;
    let read = || tasks.run_once(async move { sources(fs).read_strongly_consistent().await });
    let initial = read().await?;
    let cancel = CancellationToken::new();
    let tool = Toolchain::discover(None, &cancel).await?;
    let entry = (
        "entry.blood",
        &b"namespace sample\n\npub fn main() -> u8 { GET() }\n"[..],
    );
    let mut old = initial.stage(&tool, [entry], &cancel).await?;
    assert_eq!(
        old.functions("route.blood", &cancel).await?[0].name,
        "sample.GET"
    );
    fs::write(root.join("notes.txt"), "unrelated")?;
    initial.validate(&cancel).await?;
    fs::write(
        root.join("helper.blood"),
        "namespace sample\n\npub fn helper() -> u8 { 7 }\n",
    )?;
    assert!(
        initial
            .validate(&cancel)
            .await
            .unwrap_err()
            .is::<StaleInputs>()
    );
    fs::write(
        &handler,
        "namespace sample\n\npub fn GET() -> u8 { helper() }\n",
    )?;
    let error = old
        .build("sample.main", BuildMode::Development, &cancel)
        .await
        .unwrap_err();
    assert!(error.is::<StaleInputs>());
    // Wait for the real watcher to invalidate both the listing and the changed file.
    let refreshed = tokio::time::timeout(Duration::from_secs(15), async {
        loop {
            let value = read().await?;
            match value.validate(&cancel).await {
                Ok(()) => break Ok::<_, anyhow::Error>(value),
                Err(e) if e.is::<StaleInputs>() => {
                    tokio::time::sleep(Duration::from_millis(50)).await
                }
                Err(e) => return Err(e),
            }
        }
    })
    .await??;
    let mut project = refreshed.stage(&tool, [entry], &cancel).await?;
    let binary = project
        .build("sample.main", BuildMode::Development, &cancel)
        .await?;
    assert!(!binary.is_empty());
    assert!(!root.join("entry.blood").exists());
    assert!(!root.join(".blood").exists());
    fs::write(
        root.join("helper.blood"),
        "namespace sample\n\npub fn helper() -> u8 { 8 }\n",
    )?;
    assert!(
        refreshed
            .validate(&cancel)
            .await
            .unwrap_err()
            .is::<StaleInputs>()
    );
    fs::write(
        root.join("helper.blood"),
        "namespace sample\n\npub fn helper() -> u8 { 7 }\n",
    )?;
    refreshed.validate(&cancel).await?;
    fs::remove_file(&handler)?;
    assert!(
        refreshed
            .validate(&cancel)
            .await
            .unwrap_err()
            .is::<StaleInputs>()
    );
    tasks
        .run_once(async move {
            fs.await?.stop_watching().await;
            Ok(())
        })
        .await?;
    tasks.stop_and_wait().await;
    Ok(())
}
