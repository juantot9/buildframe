//! A picture of the working tree, kept as Git objects in our own folder. The repository is only read.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

pub struct Camera {
    root: PathBuf,
    index: PathBuf,
    objects: PathBuf,
    borrowed: PathBuf,
}

pub fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").arg("-C").arg(root).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

impl Camera {
    pub fn new(cwd: &Path, home: &Path) -> Option<Camera> {
        let root = PathBuf::from(git(cwd, &["rev-parse", "--show-toplevel"])?);
        let absolute = |name: &str| git(&root, &["rev-parse", "--path-format=absolute", "--git-path", name]).map(PathBuf::from);
        let borrowed = absolute("objects")?;
        let name: String = root.to_string_lossy().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
        let own = home.join("trees").join(name);
        let objects = own.join("objects");
        std::fs::create_dir_all(&objects).ok()?;
        let index = own.join(format!("index-{}", std::process::id()));
        // Starting from the user's index keeps its file times, so the first picture is quick too.
        let _ = std::fs::copy(absolute("index")?, &index);
        Some(Camera { root, index, objects, borrowed })
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn git(&self, args: &[&str]) -> Option<String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            // No hooks or background programs of the repository run for us.
            .args(["-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null", "-c", "core.untrackedCache=true", "-c", "core.safecrlf=false"])
            .args(args)
            .env("GIT_INDEX_FILE", &self.index)
            .env("GIT_OBJECT_DIRECTORY", &self.objects)
            .env("GIT_ALTERNATE_OBJECT_DIRECTORIES", &self.borrowed)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .output()
            .ok()?;
        if !out.status.success() {
            eprintln!("git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
            return None;
        }
        Some(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
    }
    /// The tree's name, and how long it took in microseconds.
    pub fn take(&self) -> Option<(String, i64)> {
        let start = Instant::now();
        self.git(&["add", "-A", "--", "."])?;
        let tree = self.git(&["write-tree"])?;
        Some((tree, start.elapsed().as_micros() as i64))
    }
    pub fn changed(&self, from: &str, to: &str) -> Vec<String> {
        self.git(&["diff-tree", "-r", "-M", "--name-only", from, to]).unwrap_or_default().lines().map(String::from).collect()
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.index);
    }
}
