use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::{Context, Result};
use gix::bstr::{BStr, ByteSlice};
use gix::index::entry::{Flags, Mode, Stat};
use gix::objs::tree::EntryKind;
use gix::status::index_worktree::iter::Summary;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Added,
    Modified,
    Deleted,
    TypeChange,
    Conflict,
    Untracked,
}

impl Kind {
    pub fn letter(self) -> char {
        match self {
            Kind::Added => 'A',
            Kind::Modified => 'M',
            Kind::Deleted => 'D',
            Kind::TypeChange => 'T',
            Kind::Conflict => 'U',
            Kind::Untracked => '?',
        }
    }
}

#[derive(Clone, Debug)]
pub struct Change {
    pub path: String,
    pub staged: Option<Kind>,
    pub unstaged: Option<Kind>,
}

pub struct Repo {
    repo: gix::Repository,
    index: gix::index::File,
}

impl Repo {
    pub fn discover() -> Result<Self> {
        let repo = gix::discover(std::env::current_dir()?).context("not a git repository")?;
        let index = load_index(&repo)?;
        Ok(Self { repo, index })
    }

    pub fn name(&self) -> String {
        self.workdir()
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub fn branch(&self) -> String {
        match self.repo.head_name() {
            Ok(Some(name)) => name.shorten().to_string(),
            _ => self
                .repo
                .head_id()
                .map(|id| id.to_hex_with_len(7).to_string())
                .unwrap_or_else(|_| "HEAD".into()),
        }
    }

    fn workdir(&self) -> PathBuf {
        self.repo.workdir().map(PathBuf::from).unwrap_or_default()
    }

    pub fn status(&mut self) -> Result<Vec<Change>> {
        use gix::status::Item;
        self.index = load_index(&self.repo)?;
        let iter = self
            .repo
            .status(gix::progress::Discard)?
            .untracked_files(gix::status::UntrackedFiles::Files)
            .index_worktree_rewrites(None)
            .tree_index_track_renames(gix::status::tree_index::TrackRenames::Disabled)
            .into_iter(Vec::new())?;
        let mut map: BTreeMap<String, Change> = BTreeMap::new();
        for item in iter {
            let item = item?;
            let path = item.location().to_str_lossy().into_owned();
            let (staged, kind) = match &item {
                Item::IndexWorktree(i) => {
                    let Some(summary) = i.summary() else { continue };
                    (false, worktree_kind(summary))
                }
                Item::TreeIndex(c) => (true, tree_kind(c)),
            };
            let entry = map.entry(path.clone()).or_insert(Change {
                path,
                staged: None,
                unstaged: None,
            });
            if staged {
                entry.staged = Some(kind);
            } else {
                entry.unstaged = Some(kind);
            }
        }
        Ok(map.into_values().collect())
    }

    pub fn stage(&mut self, paths: &[&str]) -> Result<()> {
        let (mut pipeline, _) = self.repo.filter_pipeline(None)?;
        let mut objects = Vec::with_capacity(paths.len());
        for path in paths {
            let obj = pipeline.worktree_file_to_object(path.as_bytes().as_bstr(), &self.index)?;
            let entry = match obj {
                Some((id, kind, _)) => {
                    let md = gix::index::fs::Metadata::from_path_no_follow(&self.workdir().join(path))?;
                    Some((Stat::from_fs(&md)?, id, mode(kind)))
                }
                None => None,
            };
            objects.push((*path, entry));
        }
        drop(pipeline);
        self.replace(objects)
    }

    pub fn unstage(&mut self, paths: &[&str]) -> Result<()> {
        let tree = self.repo.head_tree().ok();
        let mut objects = Vec::with_capacity(paths.len());
        for path in paths {
            let entry = match &tree {
                Some(tree) => tree
                    .lookup_entry_by_path(path)?
                    .map(|e| (Stat::default(), e.object_id(), mode(e.mode().kind()))),
                None => None,
            };
            objects.push((*path, entry));
        }
        drop(tree);
        self.replace(objects)
    }

    fn replace(&mut self, objects: Vec<(&str, Option<(Stat, gix::ObjectId, Mode)>)>) -> Result<()> {
        let mut index = self.repo.open_index()?;
        let targets: Vec<&BStr> = objects.iter().map(|(p, _)| p.as_bytes().as_bstr()).collect();
        index.remove_entries(|_, path, _| targets.contains(&path));
        for (path, entry) in &objects {
            if let Some((stat, id, mode)) = entry {
                index.dangerously_push_entry(*stat, *id, Flags::empty(), *mode, path.as_bytes().as_bstr());
            }
        }
        index.sort_entries();
        index.write(Default::default(), gix::fs::SharedPermissions::Umask)?;
        self.index = index;
        Ok(())
    }

    pub fn head_blob(&self, path: &str) -> Option<Vec<u8>> {
        let tree = self.repo.head_tree().ok()?;
        let entry = tree.lookup_entry_by_path(path).ok()??;
        Some(entry.object().ok()?.detach().data)
    }

    pub fn index_blob(&self, path: &str) -> Option<Vec<u8>> {
        let entry = self.index.entry_by_path(path.as_bytes().as_bstr())?;
        Some(self.repo.find_blob(entry.id).ok()?.detach().data)
    }

    pub fn worktree_blob(&self, path: &str) -> Option<Vec<u8>> {
        let full = self.workdir().join(path);
        let md = std::fs::symlink_metadata(&full).ok()?;
        if md.is_symlink() {
            return Some(std::fs::read_link(&full).ok()?.to_string_lossy().into_owned().into_bytes());
        }
        if !md.is_file() {
            return None;
        }
        std::fs::read(&full).ok()
    }
}

fn load_index(repo: &gix::Repository) -> Result<gix::index::File> {
    Ok(match repo.open_index() {
        Ok(index) => index,
        Err(_) => gix::index::File::from_state(
            gix::index::State::new(repo.object_hash()),
            repo.index_path(),
        ),
    })
}

fn mode(kind: EntryKind) -> Mode {
    match kind {
        EntryKind::BlobExecutable => Mode::FILE_EXECUTABLE,
        EntryKind::Link => Mode::SYMLINK,
        EntryKind::Commit => Mode::COMMIT,
        EntryKind::Tree => Mode::DIR,
        EntryKind::Blob => Mode::FILE,
    }
}

fn worktree_kind(summary: Summary) -> Kind {
    match summary {
        Summary::Added => Kind::Untracked,
        Summary::Removed => Kind::Deleted,
        Summary::TypeChange => Kind::TypeChange,
        Summary::Conflict => Kind::Conflict,
        Summary::IntentToAdd => Kind::Added,
        _ => Kind::Modified,
    }
}

fn tree_kind(change: &gix::diff::index::Change) -> Kind {
    use gix::diff::index::ChangeRef;
    match change {
        ChangeRef::Addition { .. } => Kind::Added,
        ChangeRef::Deletion { .. } => Kind::Deleted,
        _ => Kind::Modified,
    }
}
