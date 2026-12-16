//! `pelickan library`: the folders Pelickan downloads into, listed with
//! their numbers, and stopping or forgetting one.

use std::path::Path;
use std::process::Command;

use pelickan_core::library::Libraries;
use pelickan_core::ops::FileJob;
use pelickan_core::queue::{JobState, Queue};
use pelickan_core::{runner, space, Size};

fn pelickan(data: &Path, free: u64, args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_pelickan"))
        .args(args)
        .env("PELICKAN_DATA_DIR", data)
        .env(space::FAKE_FREE_ENV, free.to_string())
        .env("NO_COLOR", "1")
        .output()
        .unwrap();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

fn job(lib: &Path, i: u32) -> FileJob {
    FileJob {
        dataset_name: format!("qmj{i}"),
        label: format!("issue-{i}.pdf"),
        link: None,
        dest: lib.join(format!("gsq/j/qmj{i}/issue-{i}.pdf")),
        size: Some(Size::Exact(1_000_000)),
    }
}

#[test]
fn list_stop_and_forget() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let lib = dir.path().join("Journals");
    std::fs::create_dir_all(&lib).unwrap();
    Libraries::open(&data).add(&lib).unwrap();
    let jobs: Vec<FileJob> = (0..3).map(|i| job(&lib, i)).collect();
    runner::enqueue(&data, "gsq", &jobs).unwrap();
    let q = Queue::open(&data).unwrap();
    let first = q.list(None, &[]).unwrap()[0].id;
    q.set_state(first, JobState::Done, None).unwrap();

    // Plenty of room: ok.
    let (ok, out, err) = pelickan(&data, 100 << 30, &["library", "list"]);
    assert!(ok, "{err}");
    assert!(
        out.contains("Journals") && out.contains("1/3") && out.contains(" ok "),
        "{out}"
    );

    // Less free than the spare room: nearly full, with what to do.
    let (ok, out, _) = pelickan(&data, 1000, &["library", "ls"]);
    assert!(ok);
    assert!(
        out.contains("nearly full") && out.contains("pelickan library move"),
        "{out}"
    );

    let (ok, out, _) = pelickan(&data, 1000, &["library", "list", "--json"]);
    assert!(ok);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v[0]["name"], "Journals");
    assert_eq!(v[0]["status"], "nearly-full");
    assert_eq!(
        (v[0]["done"].as_u64(), v[0]["files"].as_u64()),
        (Some(1), Some(3))
    );

    // Stop getting the rest: the two not done leave the queue.
    let (ok, out, err) = pelickan(&data, 100 << 30, &["library", "stop", "journals"]);
    assert!(ok, "{err}");
    assert_eq!(
        out.trim(),
        "Stopped getting the rest of Journals: 2 files dropped from the queue. Files already downloaded stay."
    );
    assert_eq!(q.list(None, &[]).unwrap().len(), 1);

    let (ok, _, err) = pelickan(&data, 100 << 30, &["library", "stop", "nope"]);
    assert!(!ok && err.contains("no library called “nope”"), "{err}");

    // Forget: Pelickan lets go of it; the folder stays.
    let (ok, out, _) = pelickan(&data, 100 << 30, &["library", "forget", "Journals"]);
    assert!(ok && out.contains("Removed Journals from Pelickan"), "{out}");
    assert!(lib.exists());
    let (_, out, _) = pelickan(&data, 100 << 30, &["library", "list"]);
    assert!(out.contains("No libraries yet"), "{out}");
}

#[test]
fn a_missing_drive_says_not_connected() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let lib = dir.path().join("USB/Pelickan");
    std::fs::create_dir_all(&lib).unwrap();
    Libraries::open(&data).add(&lib).unwrap();
    runner::enqueue(&data, "gsq", &[job(&lib, 1)]).unwrap();
    std::fs::remove_dir_all(dir.path().join("USB")).unwrap();
    let (ok, out, _) = pelickan(&data, 100 << 30, &["library", "list"]);
    assert!(ok);
    assert!(
        out.contains("not connected") && out.contains("pelickan library find"),
        "{out}"
    );
}

#[test]
fn move_takes_the_files_and_the_queue_along() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let lib = dir.path().join("Journals");
    let bigger = dir.path().join("Bigger");
    std::fs::create_dir_all(&bigger).unwrap();
    let jobs: Vec<FileJob> = (0..2).map(|i| job(&lib, i)).collect();
    std::fs::create_dir_all(jobs[0].dest.parent().unwrap()).unwrap();
    std::fs::write(&jobs[0].dest, b"%PDF").unwrap();
    Libraries::open(&data).add(&lib).unwrap();
    runner::enqueue(&data, "gsq", &jobs).unwrap();
    let q = Queue::open(&data).unwrap();
    let first = q.list(None, &[]).unwrap()[0].id;
    q.set_state(first, JobState::Done, None).unwrap();

    let (ok, out, err) = pelickan(
        &data,
        100 << 30,
        &["library", "move", "Journals", bigger.to_str().unwrap()],
    );
    assert!(ok, "{err}");
    assert!(out.contains("Moved Journals to"), "{out}");
    assert!(bigger.join("Journals/gsq/j/qmj0/issue-0.pdf").exists());
    assert!(!jobs[0].dest.exists());
    assert!(q
        .list(None, &[])
        .unwrap()
        .iter()
        .all(|j| j.dest.starts_with(bigger.join("Journals"))));

    // Into a folder that is not there: plain words, nothing moved.
    let (ok, _, err) = pelickan(
        &data,
        100 << 30,
        &["library", "move", "Journals", "/no/such/folder"],
    );
    assert!(!ok && err.contains("is not a folder"), "{err}");
}
