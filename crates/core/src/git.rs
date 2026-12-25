//! Pictures of the working tree, kept as Git trees in our own folder. The repository is only read.

use crate::{Error, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Camera {
    root: PathBuf,
    index: PathBuf,
    objects: PathBuf,
    borrowed: PathBuf,
}

fn command() -> Command {
    #[allow(unused_mut)]
    let mut git = Command::new(if cfg!(windows) { "git.exe" } else { "git" });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        git.creation_flags(CREATE_NO_WINDOW);
    }
    // Variables of a surrounding Git command would point us at the wrong repository.
    for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY", "GIT_COMMON_DIR", "GIT_PREFIX"] {
        git.env_remove(name);
    }
    git
}

fn run(mut git: Command) -> Result<Vec<u8>> {
    let out = git.output().map_err(|why| Error::Git(format!("it could not start: {why}")))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(Error::Git(String::from_utf8_lossy(&out.stderr).trim().into()))
    }
}

fn line(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).trim_end_matches(['\r', '\n']).into()
}

/// The repository a folder belongs to, always spelled the same way.
pub fn root(folder: &Path) -> Result<PathBuf> {
    let mut git = command();
    git.arg("-C").arg(folder).args(["rev-parse", "--show-toplevel"]);
    match run(git) {
        Ok(out) => Ok(PathBuf::from(line(out))),
        Err(Error::Git(why)) if why.contains("not a git repository") => Err(Error::NotARepository),
        Err(why) => Err(why),
    }
}

impl Camera {
    pub fn new(root: &Path, home: &Path) -> Result<Camera> {
        let inside = |name: &str| -> Result<PathBuf> {
            let mut git = command();
            git.arg("-C").arg(root).args(["rev-parse", "--path-format=absolute", "--git-path", name]);
            Ok(PathBuf::from(line(run(git)?)))
        };
        let name: String = root.to_string_lossy().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
        let own = home.join("trees").join(name);
        let objects = own.join("objects");
        std::fs::create_dir_all(&objects)?;
        let unique = format!("index-{}-{:?}", std::process::id(), std::thread::current().id());
        let index = own.join(unique.replace(['(', ')'], ""));
        // Starting from the user's index keeps its file times, so the first picture is quick too.
        let _ = std::fs::copy(inside("index")?, &index);
        Ok(Camera { root: root.into(), index, objects, borrowed: inside("objects")? })
    }

    pub(crate) fn git(&self, args: &[&str]) -> Result<Vec<u8>> {
        let mut git = command();
        git.arg("-C").arg(&self.root);
        // Hooks and background programs of the repository never run for us.
        for setting in [
            "core.fsmonitor=false",
            "core.hooksPath=",
            "core.untrackedCache=true",
            "core.safecrlf=false",
            "core.quotePath=false",
        ] {
            git.args(["-c", setting]);
        }
        git.args(args)
            .env("GIT_INDEX_FILE", &self.index)
            .env("GIT_OBJECT_DIRECTORY", &self.objects)
            .env("GIT_ALTERNATE_OBJECT_DIRECTORIES", &self.borrowed)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0");
        run(git)
    }

    /// The working tree as it is now, without ignored files.
    pub fn picture(&self) -> Result<String> {
        let take = || -> Result<String> {
            self.git(&["add", "-A", "--", "."])?;
            Ok(line(self.git(&["write-tree"])?))
        };
        // After a clean-up our index may name a file's contents that are gone. Reading every file again mends it.
        // A Git that died may have left the index locked. Only this process and thread use this index, and
        // its commands never overlap, so a lock here is always left over: without this, every picture after fails.
        take().or_else(|_| {
            let mut lock = self.index.clone().into_os_string();
            lock.push(".lock");
            let _ = std::fs::remove_file(lock);
            let _ = std::fs::remove_file(&self.index);
            take()
        })
    }

    /// Keeps only what these pictures need, packed, and drops the rest. Only safe while nothing is
    /// recording in this repository. Contents the repository itself has are never copied.
    pub fn keep_only(&self, trees: &[String]) -> Result<()> {
        let wanted = trees.join("\n") + "\n";
        let mut list = command();
        list.arg("-C").arg(&self.root).args(["rev-list", "--objects", "--no-object-names", "--stdin"]);
        let listed = self.feed(list, &wanted)?;
        let mut pack = command();
        let into = self.objects.join("pack").join("kept");
        std::fs::create_dir_all(self.objects.join("pack"))?;
        pack.arg("-C").arg(&self.root).args(["pack-objects", "--local", "-q"]).arg(&into);
        let written = line(self.feed(pack, &String::from_utf8_lossy(&listed))?);
        let keep = [format!("kept-{written}.pack"), format!("kept-{written}.idx"), format!("kept-{written}.rev")];
        for entry in std::fs::read_dir(&self.objects)?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.len() == 2 && name.chars().all(|c| c.is_ascii_hexdigit()) {
                std::fs::remove_dir_all(entry.path())?;
            }
        }
        for entry in std::fs::read_dir(self.objects.join("pack"))?.flatten() {
            if !keep.contains(&entry.file_name().to_string_lossy().into_owned()) {
                std::fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }

    fn feed(&self, mut git: Command, input: &str) -> Result<Vec<u8>> {
        use std::io::Write;
        use std::process::Stdio;
        git.env("GIT_OBJECT_DIRECTORY", &self.objects).env("GIT_ALTERNATE_OBJECT_DIRECTORIES", &self.borrowed);
        let mut child = git.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
        let mut stdin = child.stdin.take().expect("asked for a pipe");
        let input = input.to_string();
        let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
        let out = child.wait_with_output()?;
        let _ = writer.join();
        if out.status.success() {
            Ok(out.stdout)
        } else {
            Err(Error::Git(String::from_utf8_lossy(&out.stderr).trim().into()))
        }
    }

    /// Indexes left by bridges that crashed.
    pub fn forget_old_indexes(&self, older: std::time::Duration) {
        let Some(folder) = self.index.parent() else { return };
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age > older);
            if old && entry.file_name().to_string_lossy().starts_with("index-") && entry.path() != self.index {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    /// The tree of the last commit, or the empty one before any.
    pub fn committed(&self) -> Result<String> {
        let last = self.git(&["rev-parse", "--verify", "--quiet", "HEAD^{tree}"]);
        last.map(line).or_else(|_| self.nothing())
    }

    /// The tree with nothing in it.
    pub fn nothing(&self) -> Result<String> {
        Ok(line(self.git(&["mktree"])?))
    }

    pub fn changed(&self, from: &str, to: &str) -> Result<Vec<String>> {
        if from == to {
            return Ok(vec![]);
        }
        let out = self.git(&["diff-tree", "-r", "-z", "--name-only", "--no-renames", from, to])?;
        Ok(String::from_utf8_lossy(&out).split('\0').filter(|p| !p.is_empty()).map(String::from).collect())
    }

    pub fn diff(&self, from: &str, to: &str) -> Result<String> {
        let args = [
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--full-index",
            "-M",
            "-U3",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            from,
            to,
        ];
        Ok(String::from_utf8_lossy(&self.git(&args)?).into_owned())
    }

    /// A file as it was in a picture. None when it was not there.
    pub fn file(&self, tree: &str, path: &str) -> Option<String> {
        self.git(&["cat-file", "blob", &format!("{tree}:{path}")])
            .ok()
            .map(|b| String::from_utf8_lossy(&b).into_owned())
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.index);
    }
}
