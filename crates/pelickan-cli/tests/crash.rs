//! A real process panics: the report is saved, scrubbed, and offered next time.

use std::process::Command;

fn pelickan(data: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_pelickan"))
        .args(args)
        .env("PELICKAN_DATA_DIR", data)
        .env("NO_COLOR", "1")
        .output()
        .unwrap()
}

#[test]
fn panic_saves_a_scrubbed_report_and_crash_prints_it() {
    let dir = tempfile::tempdir().unwrap();
    let out = pelickan(dir.path(), &["crash", "--test-panic"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("closed unexpectedly") && err.contains("Nothing has been sent"),
        "{err}"
    );

    let raw = std::fs::read_dir(dir.path().join("crashes"))
        .unwrap()
        .flatten()
        .filter(|f| {
            let n = f.file_name().to_string_lossy().to_string();
            n.starts_with("crash-") && n.ends_with(".json")
        })
        .map(|f| std::fs::read_to_string(f.path()).unwrap())
        .next()
        .expect("a report file");
    assert!(!raw.contains("secret.pdf") && !raw.contains("someone"), "{raw}");

    let shown = pelickan(dir.path(), &["crash", "--print"]);
    let text = String::from_utf8_lossy(&shown.stdout);
    assert!(
        text.contains("Panic: test panic on purpose") && text.contains("crates/pelickan-cli/src/cli.rs"),
        "{text}"
    );
}
