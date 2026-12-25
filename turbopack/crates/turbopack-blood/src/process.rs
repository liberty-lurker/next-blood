//! Own the compiler and any linker descendants until completion or cancellation.
use std::{
    process::{Output, Stdio},
    time::Duration,
};

use anyhow::{Context, Result, bail, ensure};
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

struct CompilerGroup(Option<u32>);

impl Drop for CompilerGroup {
    fn drop(&mut self) {
        let Some(pid) = self.0.take() else { return };
        #[cfg(unix)]
        {
            // SAFETY: the child leads its own process group. The guard is disarmed on wait.
            unsafe {
                libc::kill(-(pid as i32), libc::SIGKILL);
            }
        }
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("taskkill.exe")
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

pub async fn run(mut command: Command, cancel: &CancellationToken) -> Result<Output> {
    ensure!(!cancel.is_cancelled(), "Blood compilation cancelled");
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    command.process_group(0);
    let child = command.spawn().context("starting the Blood compiler")?;
    let id = child.id();
    // Declare the guard last so dropping the future terminates the tree before the child.
    let mut wait = std::pin::pin!(child.wait_with_output());
    let mut group = CompilerGroup(id);
    tokio::select! {
        biased;
        result = &mut wait => {
            let output = result.context("waiting for the Blood compiler")?;
            group.0 = None;
            Ok(output)
        }
        _ = cancel.cancelled() => {
            drop(group);
            let _ = tokio::time::timeout(Duration::from_secs(5), wait).await;
            bail!("Blood compilation cancelled")
        }
    }
}
