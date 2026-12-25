use std::{env, path::PathBuf, thread, time::Duration};

use anyhow::Result;
use tokio::{
    process::Command,
    time::{sleep, timeout},
};
use tokio_util::sync::CancellationToken;

use crate::{Toolchain, functions, process, validate_path};

#[test]
fn reads_only_public_functions_from_exact_file() -> Result<()> {
    let map = br#"{"sigs":[
        {"name":"one.GET","file":"a\\route.blood","kind":"fn","visibility":"pub","sig":"get"},
        {"name":"two.GET","file":"b/route.blood","kind":"fn","visibility":"pub","sig":"other"},
        {"name":"one.POST","file":"a/route.blood","kind":"fn","visibility":"priv","sig":"hidden"},
        {"name":"one.Item","file":"a/route.blood","kind":"struct","visibility":"pub","sig":"record"}
    ]}"#;
    let actual = functions(map, "a/route.blood")?;
    assert_eq!(actual.len(), 1);
    assert_eq!(actual[0].name, "one.GET");
    assert_eq!(actual[0].signature, "get");
    assert!(functions(br#"{"error":"invalid"}"#, "a/route.blood").is_err());
    Ok(())
}

#[test]
fn refuses_paths_that_escape_or_change_compiler_state() {
    for path in [
        "",
        "/x",
        "../outside",
        "a/../other",
        "a//x",
        "a/./b",
        "C:/x",
        "a\\b",
        "a/.blood/store",
        ".BLOOD/db",
        "a./x",
        "foo:stream",
        "--help",
    ] {
        assert!(validate_path(path).is_err(), "{path}");
    }
    validate_path("app/(group)/[...id]/route.blood").unwrap();
}

#[tokio::test]
async fn stages_are_private_and_removed_on_drop() -> Result<()> {
    let cancel = CancellationToken::new();
    let tool = Toolchain {
        compiler: PathBuf::new(),
        version: String::new(),
    };
    let input = ("package.blood", &b"one"[..]);
    assert!(tool.stage([input, input], &cancel).await.is_err());
    assert!(
        tool.stage([("main.blood", &b""[..])], &cancel)
            .await
            .is_err()
    );
    let first = tool.stage([input], &cancel).await?;
    let second = tool.stage([input], &cancel).await?;
    assert_ne!(first.root, second.root);
    let root = first.dir.path().to_owned();
    drop(first);
    assert!(!root.exists());
    assert!(second.root.join("package.blood").is_file());
    Ok(())
}

#[tokio::test]
async fn pre_cancelled_commands_do_not_spawn() {
    let cancel = CancellationToken::new();
    cancel.cancel();
    let err = process::run(Command::new("absent-blood-command"), &cancel)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("cancelled"));
}

#[tokio::test]
async fn aborts_an_active_compiler() -> Result<()> {
    const READY: &str = "BLOOD_TEST_COMPILER_READY";
    if env::var_os(READY).is_some() {
        std::fs::File::create_new("ready")?;
        thread::sleep(Duration::from_secs(30));
        return Ok(());
    }

    let dir = tempfile::tempdir()?;
    let ready = dir.path().join("ready");
    let mut command = Command::new(env::current_exe()?);
    command
        .current_dir(dir.path())
        .args(["--exact", "tests::aborts_an_active_compiler"])
        .env(READY, "1");
    let cancel = CancellationToken::new();
    let abort = async {
        while !ready.exists() {
            sleep(Duration::from_millis(10)).await;
        }
        cancel.cancel();
    };
    let (result, ()) = timeout(Duration::from_secs(12), async {
        tokio::join!(process::run(command, &cancel), abort)
    })
    .await?;
    assert!(result.unwrap_err().to_string().contains("cancelled"));
    Ok(())
}
