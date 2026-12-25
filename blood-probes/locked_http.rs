//! CI experiment using the frozen handoff probe, separate from the ordinary Rust test suite.
use std::{env, fs, path::PathBuf, process::Command};

use anyhow::{Result, ensure};
use tokio_util::sync::CancellationToken;
use turbopack_blood::{BuildMode, Toolchain};

#[tokio::test]
async fn linked_http_executable_from_locked_sources() -> Result<()> {
    let dir = PathBuf::from(env::var("BLOOD_TEST_PROBES")?);
    ensure!(dir.is_absolute(), "supply an absolute probe directory");
    let package = dir.join("netprobe");
    let files = ["package.blood", "package.lock", "main.blood"]
        .into_iter()
        .map(|name| Ok((name, fs::read(package.join(name))?)))
        .collect::<Result<Vec<_>>>()?;
    let cancel = CancellationToken::new();
    let compiler = Toolchain::discover(None, &cancel).await?;
    let mut project = compiler
        .stage(
            files.iter().map(|(key, bytes)| (*key, bytes.as_slice())),
            &cancel,
        )
        .await?;
    let bytes = project
        .build("netprobe.main", BuildMode::Release, &cancel)
        .await?;
    drop(project);
    let relocated = tempfile::tempdir()?;
    let program = relocated
        .path()
        .join(format!("server{}", env::consts::EXE_SUFFIX));
    fs::write(&program, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700))?;
    }
    let result = Command::new(env::var("BLOOD_TEST_NODE")?)
        .arg(dir.join("run.mjs"))
        .arg(program)
        .current_dir(relocated.path())
        .env_remove("BLOOD_STD_STORE")
        .env_remove("BLOOD_PKG_CACHE")
        .env_remove("PATH")
        .output()?;
    let stdout = String::from_utf8(result.stdout)?;
    println!("{stdout}");
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    ensure!(
        stdout.lines().any(|s| s == "close hook observed"),
        "disconnect not seen"
    );
    Ok(())
}
