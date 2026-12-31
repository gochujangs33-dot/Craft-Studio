//! The two in-process editions install data, never an upstream installer or remote script.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
};

pub fn pack(id: &str) -> Option<&'static [u8]> {
    match id {
        "aicraft" => Some(include_bytes!("../ai/aicraft.json")),
        "cinemacraft" => Some(include_bytes!("../ai/cinemacraft.json")),
        _ => None,
    }
}

pub fn install(folder: &Path, id: &str) -> io::Result<()> {
    let bytes = pack(id).ok_or(io::ErrorKind::InvalidInput)?;
    let mut tmp = tempfile::NamedTempFile::new_in(folder)?;
    tmp.write_all(bytes)?;
    tmp.persist(folder.join("studio.json"))?;
    Ok(())
}

pub fn installed(folder: &Path, id: &str) -> Option<PathBuf> {
    let file = folder.join("studio.json");
    let size = fs::metadata(&file).ok()?.len();
    if size > 512_000 || pack(id).is_none() {
        return None;
    }
    serde_json::from_slice::<Edition>(&fs::read(&file).ok()?).ok()?;
    Some(file)
}

#[derive(Deserialize, Default)]
pub struct Edition {
    pub groups: Vec<Group>,
    pub plans: Vec<Plan>,
}
#[derive(Deserialize)]
pub struct Group {
    pub name: String,
    pub options: Vec<Choice>,
}
#[derive(Deserialize)]
pub struct Choice {
    pub label: String,
    pub text: String,
}
#[derive(Deserialize)]
pub struct Plan {
    pub label: String,
    pub shots: Vec<Choice>,
}

#[derive(Deserialize, Serialize)]
pub struct Model {
    pub id: String,
    pub title: String,
    pub repo: String,
    pub revision: String,
    license: String,
    files: Vec<File>,
}
#[derive(Deserialize, Serialize, PartialEq)]
struct File {
    path: String,
    size: u64,
    digest: String,
}

pub fn models() -> &'static [Model] {
    static CATALOG: std::sync::OnceLock<Vec<Model>> = std::sync::OnceLock::new();
    CATALOG.get_or_init(|| serde_json::from_str(include_str!("../ai/models.json")).unwrap())
}
impl Model {
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
    // Keep mutable configuration files independent. Only reuse identical pinned weights.
    fn shared_weights<'a>(&'a self, other: &'a Model) -> impl Iterator<Item = &'a File> {
        self.files.iter().filter(move |f| {
            self.id != other.id && f.path.ends_with(".safetensors") && other.files.contains(f)
        })
    }

    pub fn shared_bytes(&self, other: &Model) -> u64 {
        self.shared_weights(other).map(|f| f.size).sum()
    }

    pub fn install_job(&self, root: &Path) -> serde_json::Value {
        let mut reuse = std::collections::HashMap::new();
        for other in models().iter().filter(|m| m.id != self.id && m.ready(root)) {
            for file in self.shared_weights(other) {
                reuse.insert(&file.path, &other.id);
            }
        }
        serde_json::json!({"action":"install", "model":self, "reuse":reuse})
    }
    pub fn ready(&self, root: &Path) -> bool {
        let folder = root.join(&self.id);
        fs::read_to_string(folder.join(".verified")).is_ok_and(|v| v == self.revision)
            && self
                .files
                .iter()
                .all(|f| fs::metadata(folder.join(&f.path)).is_ok_and(|m| m.len() == f.size))
    }
}

pub fn interpreter(root: &Path) -> PathBuf {
    root.join(if cfg!(windows) {
        "runtime/Scripts/python.exe"
    } else {
        "runtime/bin/python"
    })
}
pub fn ready(root: &Path) -> bool {
    root.join("runtime/.ready").is_file() && interpreter(root).is_file()
}
fn python(root: &Path, render: bool) -> Command {
    let mut exe = interpreter(root);
    if !render {
        #[cfg(windows)]
        {
            let local = std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_default();
            exe = ["312", "311", "313"]
                .iter()
                .map(|v| local.join(format!("Programs/Python/Python{v}/python.exe")))
                .find(|p| p.is_file())
                .unwrap_or_else(|| PathBuf::from("python.exe"));
        }
        #[cfg(not(windows))]
        {
            exe = [
                "/opt/homebrew/bin/python3.12",
                "/opt/homebrew/bin/python3.11",
                "/usr/local/bin/python3.12",
                "/usr/local/bin/python3.11",
                "/opt/homebrew/bin/python3",
                "/usr/local/bin/python3",
            ]
            .iter()
            .map(PathBuf::from)
            .find(|p| p.is_file())
            .unwrap_or_else(|| PathBuf::from("python3"));
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new(exe);
        cmd.creation_flags(0x08000000);
        cmd
    }
    #[cfg(not(windows))]
    Command::new(exe)
}

pub enum Event {
    Progress(f32, String),
    End(Result<String, String>),
}

pub fn run(root: PathBuf, mut job: serde_json::Value) -> mpsc::Receiver<Event> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let res = worker(&root, &mut job, &tx).map_err(|e| e.to_string());
        let _ = tx.send(Event::End(res));
    });
    rx
}
fn worker(
    root: &Path,
    job: &mut serde_json::Value,
    tx: &mpsc::Sender<Event>,
) -> io::Result<String> {
    let mut script = tempfile::Builder::new().suffix(".py").tempfile()?;
    script.write_all(include_bytes!("../ai/runtime.py"))?;
    let log = tempfile::NamedTempFile::new()?;
    job["root"] = serde_json::json!(root);
    let mut child = python(root, job["action"] == "render")
        .args(["-I", "-X", "utf8", "-u"])
        .arg(script.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(log.reopen()?)
        .spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(job.to_string().as_bytes())?;
    for line in io::BufReader::new(child.stdout.take().unwrap()).lines() {
        let line = line?;
        if let Some((number, detail)) = line
            .strip_prefix("PROGRESS ")
            .and_then(|s| s.split_once(' '))
        {
            let _ = tx.send(Event::Progress(
                number.parse().unwrap_or(0.),
                detail.to_string(),
            ));
        }
    }
    if !child.wait()?.success() {
        let err = fs::read_to_string(log.path()).unwrap_or_default();
        let why = err
            .lines()
            .rev()
            .find(|l| l.contains("Error:") || l.starts_with("ERROR:"))
            .or_else(|| err.lines().last())
            .unwrap_or("Python worker failed");
        return Err(io::Error::other(why.chars().take(480).collect::<String>()));
    }
    Ok(job["output"].as_str().unwrap_or_default().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_matching_binary_weights_are_shared_in_both_directions() {
        let catalog = models();
        for (a, b) in [(&catalog[0], &catalog[1]), (&catalog[1], &catalog[0])] {
            assert_eq!(a.shared_bytes(b), 11_361_851_208);
            assert_eq!(a.shared_weights(b).count(), 3);
            let dir = tempfile::tempdir().unwrap();
            assert!(a.install_job(dir.path())["reuse"]
                .as_object()
                .unwrap()
                .is_empty());
        }
    }

    #[test]
    fn isolated_worker_handles_unicode_and_does_not_fetch_other_models() {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().join("영상 파일");
        let job = serde_json::json!({
            "action":"install","model":{"id":"qa","files":[],"revision":"verified"}
        });
        let rx = run(root.clone(), job);
        match rx.recv_timeout(std::time::Duration::from_secs(45)).unwrap() {
            Event::End(result) => {
                result.unwrap();
            }
            _ => panic!("unexpected download"),
        }
        assert_eq!(
            fs::read_to_string(root.join("qa/.verified")).unwrap(),
            "verified"
        );
        for m in models() {
            assert!(!root.join(&m.id).exists());
        }
        assert!(!ready(&root));
    }
}
