//! Libraries: the folders Pelickan downloads into, as things you can see
//! and look after.
//!
//! A library is one folder (usually the one picked before a download) and
//! every queued or finished file under it. Pelickan remembers each library in
//! `libraries.json` in its data folder, can say how far along it is and how
//! much room its drive has, and can move the whole folder to another drive
//! without starting over: files are moved (or copied and checked, between
//! drives), the queue is pointed at the new place, and downloads carry on
//! there.
//!
//! While a library moves, or when its drive is not connected, its files are
//! held: nothing is written to the old place or to a drive that has gone.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::queue::{Job, JobState, Queue};
use crate::space;

const FILE: &str = "libraries.json";

/// One library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Library {
    /// Stable id: it does not change when the library moves.
    pub id: String,
    /// What people call it: the folder's name.
    pub name: String,
    /// Where it is.
    pub path: PathBuf,
    /// Set while a move is under way (or was cut short): where it is
    /// moving from. Files under either place are held until it finishes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moving_from: Option<PathBuf>,
    /// When it was added (seconds since 1970).
    #[serde(default)]
    pub added: u64,
}

/// How far along a library is, and how its drive is doing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Stats {
    pub files: u64,
    pub done: u64,
    /// Still to get.
    pub left: u64,
    /// Failed, waiting on a person, or on a host not yet allowed.
    pub stuck: u64,
    pub bytes_done: u64,
    /// Bytes still to get (known sizes only).
    pub bytes_left: u64,
    pub free: Option<u64>,
    /// Room Pelickan keeps spare on this drive.
    pub reserve: u64,
    /// What is left fits on the drive, leaving the spare room.
    pub fits: bool,
    /// The folder is not there (drive unplugged, or moved by hand).
    pub missing: bool,
    /// Sites with files in it.
    pub sites: Vec<String>,
}

/// Why a file is held back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hold {
    /// Its library is moving (or a move did not finish).
    Moving,
    /// Its library's folder is not there: the drive is unplugged or the
    /// folder was moved by hand.
    Missing(PathBuf),
}

impl std::fmt::Display for Hold {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Hold::Moving => write!(f, "its library is moving"),
            Hold::Missing(p) => write!(f, "{} is not there (is the drive connected?)", p.display()),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LibError {
    #[error("no library called {0}")]
    NotFound(String),
    #[error("{0} is not a folder")]
    NotAFolder(PathBuf),
    #[error("a library cannot move inside itself")]
    Inside,
    #[error("the library's folder is not there: {0}")]
    Missing(PathBuf),
    #[error("{0}")]
    NoRoom(space::Short),
    #[error("none of the library's files are in {0}")]
    NotThere(PathBuf),
    #[error("file error: {0}")]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Queue(#[from] crate::queue::QueueError),
}

/// What a move is doing, for a progress line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum MoveStep {
    /// Waiting for files that are downloading into it to finish.
    Waiting { files: usize },
    /// Copying between drives.
    Copying {
        files_done: u64,
        files: u64,
        bytes_done: u64,
        bytes: u64,
    },
    /// Pointing the queue at the new place.
    Updating,
}

/// How a move ended.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Moved {
    pub to: PathBuf,
    pub files: u64,
    pub bytes: u64,
    /// The whole folder was renamed in one step (same drive).
    pub renamed: bool,
    /// Files left in the old place because a different file of the same
    /// name was already in the new one.
    pub kept: Vec<PathBuf>,
}

// Process-wide state that downloads check before they write.
struct Registry {
    /// Libraries by data folder (one in the app; tests use many).
    libs: Vec<(PathBuf, Vec<Library>)>,
    held: Vec<PathBuf>,
    active: Vec<PathBuf>,
}

static REG: Mutex<Registry> = Mutex::new(Registry {
    libs: Vec::new(),
    held: Vec::new(),
    active: Vec::new(),
});

fn reg() -> std::sync::MutexGuard<'static, Registry> {
    REG.lock().unwrap_or_else(|e| e.into_inner())
}

/// Should a download to `dest` wait? Checked by [`crate::ops::run_job`].
pub fn guard(dest: &Path) -> Option<Hold> {
    let r = reg();
    if r.held.iter().any(|h| dest.starts_with(h)) {
        return Some(Hold::Moving);
    }
    let lib = r
        .libs
        .iter()
        .flat_map(|(_, v)| v.iter())
        .filter(|l| dest.starts_with(&l.path) || l.moving_from.as_ref().is_some_and(|f| dest.starts_with(f)))
        .max_by_key(|l| l.path.components().count())?;
    if lib.moving_from.is_some() {
        return Some(Hold::Moving);
    }
    if !lib.path.exists() {
        return Some(Hold::Missing(lib.path.clone()));
    }
    None
}

/// Marks a file as downloading until dropped, so a move waits for it.
pub struct Active(PathBuf);

pub fn active(dest: &Path) -> Active {
    reg().active.push(dest.to_path_buf());
    Active(dest.to_path_buf())
}

impl Drop for Active {
    fn drop(&mut self) {
        let mut r = reg();
        if let Some(i) = r.active.iter().position(|p| *p == self.0) {
            r.active.swap_remove(i);
        }
    }
}

fn active_under(root: &Path) -> usize {
    reg().active.iter().filter(|p| p.starts_with(root)).count()
}

struct Held(Vec<PathBuf>);

fn hold(paths: &[&Path]) -> Held {
    let v: Vec<PathBuf> = paths.iter().map(|p| p.to_path_buf()).collect();
    reg().held.extend(v.iter().cloned());
    Held(v)
}

impl Drop for Held {
    fn drop(&mut self) {
        let mut r = reg();
        for p in &self.0 {
            if let Some(i) = r.held.iter().position(|h| h == p) {
                r.held.swap_remove(i);
            }
        }
    }
}

fn set_libs(data: &Path, list: &[Library]) {
    let mut r = reg();
    r.libs.retain(|(d, _)| d != data);
    r.libs.push((data.to_path_buf(), list.to_vec()));
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn new_id(path: &Path) -> String {
    use sha2::Digest;
    let h = sha2::Sha256::digest(format!("{}\n{}", path.display(), now()).as_bytes());
    h[..4].iter().map(|b| format!("{b:02x}")).collect()
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| path.display().to_string())
}

/// Is `dest` in this library (where it is, or where it is moving from)?
fn holds(l: &Library, dest: &Path) -> bool {
    dest.starts_with(&l.path) || l.moving_from.as_ref().is_some_and(|f| dest.starts_with(f))
}

/// How many folders a site's files sit below the folder picked for them:
/// the site's own folder, then its layout. For [`Libraries::adopt`].
pub fn layout_depth(t: &crate::template::Template) -> usize {
    1 + t.layout().split('/').filter(|s| !s.is_empty()).count()
}

/// The libraries Pelickan knows, kept in the data folder.
pub struct Libraries {
    data: PathBuf,
    list: Vec<Library>,
}

impl Libraries {
    /// Read `libraries.json` (none yet is an empty list).
    pub fn open(data: &Path) -> Libraries {
        let list: Vec<Library> = std::fs::read(data.join(FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        set_libs(data, &list);
        Libraries {
            data: data.to_path_buf(),
            list,
        }
    }

    fn save(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.data)?;
        let tmp = self.data.join(format!("{FILE}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(&self.list).expect("json"))?;
        std::fs::rename(&tmp, self.data.join(FILE))?;
        set_libs(&self.data, &self.list);
        Ok(())
    }

    pub fn list(&self) -> &[Library] {
        &self.list
    }

    /// The library that holds `dest`, the innermost if they nest.
    pub fn containing(&self, dest: &Path) -> Option<&Library> {
        self.list
            .iter()
            .filter(|l| holds(l, dest))
            .max_by_key(|l| l.path.components().count())
    }

    /// Find by id, by name (any case) or by path.
    pub fn find(&self, key: &str) -> Option<&Library> {
        let p = Path::new(key);
        self.list
            .iter()
            .find(|l| l.id == key)
            .or_else(|| self.list.iter().find(|l| l.name.eq_ignore_ascii_case(key)))
            .or_else(|| self.list.iter().find(|l| l.path == p))
    }

    /// Remember `path` as a library (or the one it is already inside).
    pub fn add(&mut self, path: &Path) -> std::io::Result<Library> {
        if let Some(l) = self.list.iter().find(|l| path.starts_with(&l.path)) {
            return Ok(l.clone());
        }
        let l = Library {
            id: new_id(path),
            name: name_of(path),
            path: path.to_path_buf(),
            moving_from: None,
            added: now(),
        };
        self.list.push(l.clone());
        self.save()?;
        Ok(l)
    }

    /// Give a library for every queued or finished file that has none yet,
    /// as from an older version. `depth(site)` is how many folders a site's
    /// files sit below the folder picked for them (its layout, plus the
    /// site's own folder). Returns how many were added.
    pub fn adopt(&mut self, jobs: &[Job], depth: &dyn Fn(&str) -> usize) -> std::io::Result<usize> {
        let mut added = 0;
        for j in jobs {
            if self.containing(&j.dest).is_some() {
                continue;
            }
            let d = depth(&j.site_id).max(1);
            let root = j
                .dest
                .ancestors()
                .nth(d)
                .filter(|r| r.parent().is_some())
                .or_else(|| j.dest.parent())
                .map(Path::to_path_buf);
            if let Some(root) = root {
                self.list.push(Library {
                    id: new_id(&root),
                    name: name_of(&root),
                    path: root,
                    moving_from: None,
                    added: now(),
                });
                added += 1;
            }
        }
        if added > 0 {
            self.save()?;
        }
        Ok(added)
    }

    /// Every library with its numbers, from one read of the queue.
    pub fn stats(&self, jobs: &[Job]) -> Vec<(Library, Stats)> {
        let mut out: Vec<(Library, Stats)> =
            self.list.iter().map(|l| (l.clone(), Stats::default())).collect();
        for j in jobs {
            let Some(i) = out
                .iter()
                .enumerate()
                .filter(|(_, (l, _))| holds(l, &j.dest))
                .max_by_key(|(_, (l, _))| l.path.components().count())
                .map(|(i, _)| i)
            else {
                continue;
            };
            let s = &mut out[i].1;
            s.files += 1;
            let size = j.size.unwrap_or(0);
            match j.state {
                JobState::Done => {
                    s.done += 1;
                    s.bytes_done += size;
                }
                JobState::Queued => {
                    s.left += 1;
                    s.bytes_left += size;
                }
                _ => s.stuck += 1,
            }
            if !s.sites.contains(&j.site_id) {
                s.sites.push(j.site_id.clone());
            }
        }
        for (l, s) in &mut out {
            s.missing = !l.path.exists();
            if !s.missing {
                let fit = space::fit(&l.path, s.bytes_left);
                s.free = fit.free;
                s.reserve = fit.reserve;
                s.fits = fit.fits;
            }
        }
        out
    }

    fn get(&self, id: &str) -> Result<Library, LibError> {
        self.find(id)
            .cloned()
            .ok_or_else(|| LibError::NotFound(id.to_string()))
    }

    /// Stop getting the rest: drop the library's files that are not done
    /// from the queue. Files on disk stay. Returns how many were dropped.
    pub fn forget_rest(&self, id: &str) -> Result<usize, LibError> {
        let l = self.get(id)?;
        let q = Queue::open(&self.data)?;
        let mut n = 0;
        for j in q.list(None, &[])? {
            if j.state != JobState::Done && holds(&l, &j.dest) {
                q.remove(j.id)?;
                n += 1;
            }
        }
        Ok(n)
    }

    /// Remove a library from Pelickan: drop all its files from the queue
    /// and forget it. Files on disk stay where they are.
    pub fn forget(&mut self, id: &str) -> Result<usize, LibError> {
        let l = self.get(id)?;
        let q = Queue::open(&self.data)?;
        let mut n = 0;
        for j in q.list(None, &[])? {
            if holds(&l, &j.dest) {
                q.remove(j.id)?;
                n += 1;
            }
        }
        self.list.retain(|x| x.id != l.id);
        self.save()?;
        Ok(n)
    }

    /// The library's folder is somewhere else now (moved by hand, or the
    /// drive came back under another name): point it at `at`, which is the
    /// folder itself or the folder that holds it. Checks that its finished
    /// files are there. Returns how many were found.
    pub fn relink(&mut self, id: &str, at: &Path) -> Result<u64, LibError> {
        let l = self.get(id)?;
        if !at.is_dir() {
            return Err(LibError::NotAFolder(at.to_path_buf()));
        }
        let q = Queue::open(&self.data)?;
        let jobs: Vec<Job> = q
            .list(None, &[])?
            .into_iter()
            .filter(|j| holds(&l, &j.dest))
            .collect();
        let found_in = |root: &Path| {
            jobs.iter()
                .filter(|j| j.state == JobState::Done)
                .filter_map(|j| j.dest.strip_prefix(&l.path).ok())
                .filter(|rest| root.join(rest).exists())
                .count() as u64
        };
        let done = jobs.iter().filter(|j| j.state == JobState::Done).count();
        let candidates = [at.to_path_buf(), at.join(&l.name)];
        let (root, found) = candidates
            .iter()
            .map(|c| (c.clone(), found_in(c)))
            .max_by_key(|(_, n)| *n)
            .expect("two candidates");
        if done > 0 && found == 0 {
            return Err(LibError::NotThere(at.to_path_buf()));
        }
        let root = if found == 0 { at.to_path_buf() } else { root };
        for j in &jobs {
            if let Ok(rest) = j.dest.strip_prefix(&l.path) {
                q.set_dest(j.id, &root.join(rest))?;
            }
        }
        if let Some(x) = self.list.iter_mut().find(|x| x.id == l.id) {
            x.path = root;
            x.name = name_of(&x.path);
            x.moving_from = None;
        }
        self.save()?;
        Ok(found)
    }

    /// Move a library into the folder `into` (it keeps its name there), or
    /// finish a move that was cut short (then `into` is not used). Waits for
    /// files downloading into it to finish, holds the rest, moves the files
    /// (one rename on the same drive; copy, check and delete between drives),
    /// then points the queue at the new place. Blocking: run it off the UI.
    pub fn move_to(
        &mut self,
        id: &str,
        into: &Path,
        on: &mut dyn FnMut(MoveStep),
    ) -> Result<Moved, LibError> {
        let l = self.get(id)?;
        let (from, to) = match &l.moving_from {
            Some(f) => (f.clone(), l.path.clone()),
            None => {
                if !into.is_dir() {
                    return Err(LibError::NotAFolder(into.to_path_buf()));
                }
                (l.path.clone(), into.join(&l.name))
            }
        };
        if !from.exists() {
            if l.moving_from.is_some() {
                // Everything had already moved: just finish the books.
                return self.finish_move(
                    &l,
                    &from,
                    &to,
                    Moved {
                        to: to.clone(),
                        ..Default::default()
                    },
                    on,
                );
            }
            return Err(LibError::Missing(from));
        }
        if to == from || to.starts_with(&from) || from.starts_with(&to) {
            return Err(LibError::Inside);
        }
        let _held = hold(&[&from, &to]);
        loop {
            let n = active_under(&from);
            if n == 0 {
                break;
            }
            on(MoveStep::Waiting { files: n });
            std::thread::sleep(Duration::from_millis(300));
        }
        // Remember the move first, so one cut short is finished later, not
        // forgotten (and nothing downloads to either place meanwhile).
        if l.moving_from.is_none() {
            let x = self.list.iter_mut().find(|x| x.id == l.id).expect("found above");
            x.moving_from = Some(from.clone());
            x.path = to.clone();
            self.save()?;
        }
        let mut moved = Moved {
            to: to.clone(),
            ..Default::default()
        };
        if !to.exists() {
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent)?;
            }
            if std::fs::rename(&from, &to).is_ok() {
                moved.renamed = true;
                let files = walk(&to)?;
                moved.files = files.len() as u64;
                moved.bytes = files.iter().map(|(_, n)| n).sum();
                return self.finish_move(&l, &from, &to, moved, on);
            }
        }
        let files = walk(&from)?;
        let total: u64 = files.iter().map(|(_, n)| n).sum();
        if let Err(short) = space::check(&to, total) {
            self.undo_start(&l)?;
            return Err(LibError::NoRoom(short));
        }
        let count = files.len() as u64;
        for (rel, len) in files {
            let src = from.join(&rel);
            let dst = to.join(&rel);
            on(MoveStep::Copying {
                files_done: moved.files,
                files: count,
                bytes_done: moved.bytes,
                bytes: total,
            });
            if let Some(p) = dst.parent() {
                std::fs::create_dir_all(p)?;
            }
            if let Ok(m) = std::fs::metadata(&dst) {
                let partial = rel.extension().is_some_and(|e| e == "part");
                if m.len() == len || (partial && m.len() >= len) {
                    std::fs::remove_file(&src)?;
                } else if partial {
                    move_file(&src, &dst, len)?;
                } else {
                    moved.kept.push(rel.clone());
                    continue;
                }
            } else {
                move_file(&src, &dst, len)?;
            }
            moved.files += 1;
            moved.bytes += len;
        }
        remove_empty_dirs(&from);
        self.finish_move(&l, &from, &to, moved, on)
    }

    fn undo_start(&mut self, l: &Library) -> std::io::Result<()> {
        if l.moving_from.is_none() {
            if let Some(x) = self.list.iter_mut().find(|x| x.id == l.id) {
                x.path = l.path.clone();
                x.moving_from = None;
            }
            self.save()?;
        }
        Ok(())
    }

    fn finish_move(
        &mut self,
        l: &Library,
        from: &Path,
        to: &Path,
        moved: Moved,
        on: &mut dyn FnMut(MoveStep),
    ) -> Result<Moved, LibError> {
        on(MoveStep::Updating);
        let q = Queue::open(&self.data)?;
        for j in q.list(None, &[])? {
            if let Ok(rest) = j.dest.strip_prefix(from) {
                let new = to.join(rest);
                // A file left behind (a different one was already there)
                // stays where it is, and so does its queue entry.
                if j.state == JobState::Done && j.dest.exists() && moved.kept.iter().any(|k| k == rest) {
                    continue;
                }
                q.set_dest(j.id, &new)?;
            }
        }
        if let Some(x) = self.list.iter_mut().find(|x| x.id == l.id) {
            x.path = to.to_path_buf();
            x.moving_from = None;
        }
        self.save()?;
        Ok(moved)
    }
}

/// Every file under `root`, relative, with its size.
fn walk(root: &Path) -> std::io::Result<Vec<(PathBuf, u64)>> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir)? {
            let e = e?;
            let t = e.file_type()?;
            let p = e.path();
            if t.is_dir() {
                stack.push(p);
            } else if t.is_file() {
                let rel = p.strip_prefix(root).expect("under root").to_path_buf();
                out.push((rel, e.metadata()?.len()));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Move one file: rename if the drive allows, else copy to a temporary
/// name, check the size, put it in place and delete the original.
fn move_file(src: &Path, dst: &Path, len: u64) -> Result<(), LibError> {
    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    let tmp = dst.with_extension(format!(
        "{}pelickan-moving",
        dst.extension()
            .map(|e| format!("{}.", e.to_string_lossy()))
            .unwrap_or_default()
    ));
    let copied = std::fs::copy(src, &tmp).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        if space::is_disk_full(&e) {
            LibError::NoRoom(space::Short {
                need: len,
                free: space::free(dst).unwrap_or(0),
                reserve: 0,
                at: dst.parent().unwrap_or(dst).to_path_buf(),
            })
        } else {
            LibError::Io(e)
        }
    })?;
    if copied != len || std::fs::metadata(&tmp)?.len() != len {
        let _ = std::fs::remove_file(&tmp);
        return Err(LibError::Io(std::io::Error::other(format!(
            "copy of {} came out the wrong size",
            src.display()
        ))));
    }
    std::fs::rename(&tmp, dst)?;
    std::fs::remove_file(src)?;
    Ok(())
}

/// Remove folders left empty under (and including) `root`.
fn remove_empty_dirs(root: &Path) {
    fn go(d: &Path) -> bool {
        let Ok(rd) = std::fs::read_dir(d) else {
            return false;
        };
        let mut empty = true;
        for e in rd.flatten() {
            let p = e.path();
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) && go(&p) {
                continue;
            }
            empty = false;
        }
        empty && std::fs::remove_dir(d).is_ok()
    }
    go(root);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queue::NewJob;

    fn job(q: &Queue, dest: &Path, done: bool) -> i64 {
        let id = q
            .enqueue(&NewJob {
                site_id: "s".into(),
                dataset: "d".into(),
                label: "f".into(),
                link: Some("https://example.org/f".into()),
                dest: dest.to_path_buf(),
                size: Some(5),
                size_estimated: false,
            })
            .unwrap();
        if done {
            q.set_state(id, JobState::Done, None).unwrap();
        }
        id
    }

    #[test]
    fn a_library_moves_with_its_queue() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("data");
        let old = t.path().join("wrong-drive/Pelickan");
        let newer = t.path().join("big-drive");
        std::fs::create_dir_all(old.join("gsq/mining/d1")).unwrap();
        std::fs::create_dir_all(&newer).unwrap();
        std::fs::write(old.join("gsq/mining/d1/a.pdf"), b"12345").unwrap();
        std::fs::write(old.join("gsq/mining/d1/b.pdf.part"), b"12").unwrap();
        let q = Queue::open(&data).unwrap();
        job(&q, &old.join("gsq/mining/d1/a.pdf"), true);
        job(&q, &old.join("gsq/mining/d1/b.pdf"), false);
        let mut libs = Libraries::open(&data);
        let l = libs.add(&old).unwrap();
        assert_eq!(l.name, "Pelickan");
        assert_eq!(guard(&old.join("gsq/x")), None);

        let mut steps = Vec::new();
        let m = libs.move_to(&l.id, &newer, &mut |s| steps.push(s)).unwrap();
        let to = newer.join("Pelickan");
        assert_eq!(m.to, to);
        assert!(to.join("gsq/mining/d1/a.pdf").exists());
        assert!(to.join("gsq/mining/d1/b.pdf.part").exists());
        assert!(!old.exists());
        let dests: Vec<PathBuf> = q.list(None, &[]).unwrap().into_iter().map(|j| j.dest).collect();
        assert!(dests.iter().all(|d| d.starts_with(&to)), "{dests:?}");
        let again = Libraries::open(&data);
        assert_eq!(again.list()[0].path, to);
        assert_eq!(again.list()[0].moving_from, None);
        let s = again.stats(&q.list(None, &[]).unwrap());
        assert_eq!((s[0].1.done, s[0].1.left, s[0].1.files), (1, 1, 2));
    }

    #[test]
    fn moving_into_a_folder_that_has_some_already_merges() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("data");
        let old = t.path().join("a/Lib");
        let into = t.path().join("b");
        std::fs::create_dir_all(old.join("x")).unwrap();
        std::fs::create_dir_all(into.join("Lib/x")).unwrap();
        std::fs::write(old.join("x/same.pdf"), b"12345").unwrap();
        std::fs::write(into.join("Lib/x/same.pdf"), b"12345").unwrap();
        std::fs::write(old.join("x/other.pdf"), b"abc").unwrap();
        let q = Queue::open(&data).unwrap();
        job(&q, &old.join("x/same.pdf"), true);
        job(&q, &old.join("x/other.pdf"), true);
        let mut libs = Libraries::open(&data);
        let l = libs.add(&old).unwrap();
        let m = libs.move_to(&l.id, &into, &mut |_| {}).unwrap();
        assert!(!m.renamed);
        assert_eq!(m.files, 2);
        assert!(into.join("Lib/x/other.pdf").exists());
        assert!(!old.exists());
    }

    #[test]
    fn a_missing_library_holds_its_files_and_can_be_found_again() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("data");
        let old = t.path().join("usb/Lib");
        std::fs::create_dir_all(old.join("d")).unwrap();
        std::fs::write(old.join("d/a.pdf"), b"12345").unwrap();
        let q = Queue::open(&data).unwrap();
        job(&q, &old.join("d/a.pdf"), true);
        job(&q, &old.join("d/b.pdf"), false);
        let mut libs = Libraries::open(&data);
        let l = libs.add(&old).unwrap();
        // Moved by hand.
        let elsewhere = t.path().join("other");
        std::fs::create_dir_all(&elsewhere).unwrap();
        std::fs::rename(&old, elsewhere.join("Lib")).unwrap();
        assert_eq!(guard(&old.join("d/b.pdf")), Some(Hold::Missing(old.clone())));
        assert!(matches!(libs.relink(&l.id, t.path()), Err(LibError::NotThere(_))));
        assert_eq!(libs.relink(&l.id, &elsewhere).unwrap(), 1);
        assert_eq!(libs.list()[0].path, elsewhere.join("Lib"));
        assert_eq!(guard(&elsewhere.join("Lib/d/b.pdf")), None);
    }

    #[test]
    fn older_queues_get_libraries() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("data");
        let q = Queue::open(&data).unwrap();
        let root = t.path().join("Drive/Pelickan");
        job(&q, &root.join("gsq/col/ds/a.pdf"), false);
        job(&q, &root.join("gsq/col/ds2/b.pdf"), false);
        let mut libs = Libraries::open(&data);
        let n = libs.adopt(&q.list(None, &[]).unwrap(), &|_| 4).unwrap();
        assert_eq!(n, 1);
        assert_eq!(libs.list()[0].path, root);
        assert_eq!(libs.forget_rest(&libs.list()[0].id.clone()).unwrap(), 2);
    }

    #[test]
    fn a_library_cannot_move_into_itself() {
        let t = tempfile::tempdir().unwrap();
        let data = t.path().join("data");
        let old = t.path().join("Lib");
        std::fs::create_dir_all(old.join("sub")).unwrap();
        let mut libs = Libraries::open(&data);
        let l = libs.add(&old).unwrap();
        assert!(matches!(
            libs.move_to(&l.id, &old.join("sub"), &mut |_| {}),
            Err(LibError::Inside)
        ));
    }
}
