//! Real compiler tests. Use the pinned Blood release and its native linker.
use std::{fs, path::Path, process::Command};

use anyhow::Result;
use tokio_util::sync::CancellationToken;
use turbopack_blood::{BuildMode, Toolchain};

const PACKAGE: &[u8] = b"Package { name: \"sample\", entry: \"sample.main\" }\n";
const MAIN: &[u8] = b"namespace sample\n\npub fn main() -> u8 { GET() }\n";
const HANDLER: &[u8] =
    b"namespace sample\n\npub fn GET() -> u8 { helper() }\n\npriv fn POST() -> u8 { 1 }\n";

fn execute(bytes: &[u8]) -> Result<i32> {
    let dir = tempfile::tempdir()?;
    let path = dir
        .path()
        .join(format!("test{}", std::env::consts::EXE_SUFFIX));
    fs::write(&path, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700))?;
    }
    Ok(Command::new(&path)
        .current_dir(dir.path())
        .env_remove("BLOOD_STD_STORE")
        .status()?
        .code()
        .expect("program exited normally"))
}

#[tokio::test]
async fn discover_and_link_two_independent_generations() -> Result<()> {
    let cancel = CancellationToken::new();
    let tool = Toolchain::discover(None, &cancel).await?;
    assert!(tool.version().starts_with("blood 0.0.22 "));
    assert!(tool.executable().is_absolute());

    let first = b"namespace sample\n\npub fn helper() -> u8 { 23 }\n\npub fn PATCH() -> u8 { 0 }\n";
    let next = b"namespace sample\n\npub fn helper() -> u8 { 42 }\n\npub fn PATCH() -> u8 { 0 }\n";
    let files = |helper: &'static [u8]| {
        [
            ("package.blood", PACKAGE),
            ("entry.blood", MAIN),
            ("helper.blood", helper),
            ("route.blood", HANDLER),
        ]
    };
    let mut a = tool.stage(files(first), &cancel).await?;
    let mut b = tool.stage(files(next), &cancel).await?;
    let functions = a.functions("route.blood", &cancel).await?;
    assert_eq!(functions.len(), 1);
    assert_eq!(functions[0].name, "sample.GET");
    assert!(functions[0].signature.contains("GET() -> u8"));
    let (dev, release) = tokio::try_join!(
        a.build("sample.main", BuildMode::Development, &cancel),
        b.build("sample.main", BuildMode::Release, &cancel)
    )?;
    assert_eq!(execute(&dev)?, 23);
    assert_eq!(execute(&release)?, 42);
    Ok(())
}

#[tokio::test]
async fn reports_original_file_and_rejects_invalid_entry() -> Result<()> {
    let cancel = CancellationToken::new();
    let tool = Toolchain::discover(None, &cancel).await?;
    let mut project = tool
        .stage(
            [
                ("package.blood", PACKAGE),
                ("entry.blood", MAIN),
                (
                    "route.blood",
                    b"namespace sample\n\npub fn GET() -> u8 { \"invalid\" }\n",
                ),
            ],
            &cancel,
        )
        .await?;
    let err = project
        .build("sample.main", BuildMode::Development, &cancel)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("route.blood"), "{err:#}");
    let err = project
        .build("--help", BuildMode::Development, &cancel)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("invalid Blood entrypoint"));
    Ok(())
}

#[tokio::test]
async fn missing_and_incompatible_compilers() -> Result<()> {
    let cancel = CancellationToken::new();
    let dir = tempfile::tempdir()?;
    let err = Toolchain::discover(Some(&dir.path().join("missing")), &cancel)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("resolving Blood executable"));
    let other = std::env::current_exe()?;
    let err = Toolchain::discover(Some(Path::new(&other)), &cancel)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("expected Blood 0.0.22"), "{err:#}");
    Ok(())
}
