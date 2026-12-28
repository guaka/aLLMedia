use media_finder::Library;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
pub enum Command {
    List {
        kind: String,
        query: String,
        offset: usize,
    },
    Folders,
    Children {
        root: usize,
        path: Vec<String>,
    },
    Add {
        root: usize,
        path: Vec<String>,
    },
    Remove {
        index: usize,
    },
    Refresh,
}

pub struct Catalog {
    pub library: Library,
    dirs: Vec<PathBuf>,
    roots: Vec<PathBuf>,
    total: usize,
}

type Error = Box<dyn std::error::Error + Send + Sync>;

fn check(dir: &Path) -> Result<PathBuf, Error> {
    if !dir.symlink_metadata()?.is_dir() {
        return Err("Expected a real directory".into());
    }
    Ok(dir.canonicalize()?)
}

fn label(dir: &Path) -> String {
    dir.file_name()
        .unwrap_or(dir.as_os_str())
        .to_string_lossy()
        .into_owned()
}

impl Catalog {
    pub fn new(dirs: Vec<PathBuf>, roots: Vec<PathBuf>) -> Result<Self, Error> {
        let roots = roots
            .iter()
            .map(|p| check(p))
            .collect::<Result<Vec<_>, _>>()?;
        let mut catalog = Self {
            library: Library::local_index(),
            dirs: vec![],
            roots,
            total: 0,
        };
        for dir in dirs {
            catalog.add(check(&dir)?)?;
        }
        Ok(catalog)
    }

    fn add(&mut self, dir: PathBuf) -> Result<(), Error> {
        if !self.dirs.contains(&dir) {
            self.total += self.library.add_paths(std::slice::from_ref(&dir), "any")?;
            self.dirs.push(dir);
        }
        Ok(())
    }

    fn resolve(&self, index: usize, parts: &[String]) -> Option<PathBuf> {
        if parts.len() > 64 {
            return None;
        }
        let mut dir = self.roots.get(index)?.clone();
        if dir.canonicalize().ok()? != dir {
            return None;
        }
        for part in parts {
            if part.starts_with('.')
                || !matches!(Path::new(part).components().collect::<Vec<_>>().as_slice(),
                [Component::Normal(name)] if *name == part.as_str())
            {
                return None;
            }
            dir.push(part);
            if !dir.symlink_metadata().ok()?.is_dir() {
                return None;
            }
        }
        (dir.canonicalize().ok()? == dir).then_some(dir)
    }

    pub fn run(&mut self, command: Command) -> Option<Value> {
        match command {
            Command::List {
                kind,
                query,
                offset,
            } => return self.library.browse(&kind, &query, offset),
            Command::Folders => (),
            Command::Children { root, path } => {
                let dir = self.resolve(root, &path)?;
                let mut names: Vec<_> = fs::read_dir(dir)
                    .ok()?
                    .flatten()
                    .filter_map(|entry| {
                        let name = entry.file_name().into_string().ok()?;
                        (!name.starts_with('.') && entry.file_type().ok()?.is_dir()).then_some(name)
                    })
                    .collect();
                names.sort();
                return Some(json!(names));
            }
            Command::Add { root, path } => self.add(self.resolve(root, &path)?).ok()?,
            Command::Refresh | Command::Remove { .. } => {
                let mut dirs = self.dirs.clone();
                if let Command::Remove { index } = command {
                    if index >= dirs.len() {
                        return None;
                    }
                    dirs.remove(index);
                }
                // Rebuild separately so a disconnected drive never leaves a half-indexed view.
                if dirs
                    .iter()
                    .chain(&self.roots)
                    .any(|p| check(p).ok().as_ref() != Some(p))
                {
                    return None;
                }
                *self = Self::new(dirs, self.roots.clone()).ok()?;
            }
        }
        Some(json!({
            "dirs": self.dirs.iter().map(|p| label(p)).collect::<Vec<_>>(),
            "roots": self.roots.iter().map(|p| label(p)).collect::<Vec<_>>(),
            "total": self.total
        }))
    }
}
