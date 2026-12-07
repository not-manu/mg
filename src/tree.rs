use std::collections::{BTreeMap, HashSet};

use crate::git::Change;

#[derive(Default)]
struct Dir {
    dirs: BTreeMap<String, Dir>,
    files: Vec<(String, usize)>,
}

pub struct Row {
    pub depth: usize,
    pub name: String,
    pub path: String,
    pub change: Option<usize>,
    pub expanded: bool,
}

impl Row {
    pub fn is_dir(&self) -> bool {
        self.change.is_none()
    }
}

pub fn rows(changes: &[Change], collapsed: &HashSet<String>) -> Vec<Row> {
    let mut root = Dir::default();
    for (i, change) in changes.iter().enumerate() {
        let mut parts: Vec<&str> = change.path.split('/').collect();
        let file = parts.pop().unwrap_or_default();
        let mut dir = &mut root;
        for part in parts {
            dir = dir.dirs.entry(part.to_string()).or_default();
        }
        dir.files.push((file.to_string(), i));
    }
    let mut out = Vec::new();
    flatten(&root, "", 0, changes, collapsed, &mut out);
    out
}

fn flatten(dir: &Dir, prefix: &str, depth: usize, changes: &[Change], collapsed: &HashSet<String>, out: &mut Vec<Row>) {
    for (name, child) in &dir.dirs {
        let path = format!("{prefix}{name}");
        let expanded = !collapsed.contains(&path);
        out.push(Row { depth, name: format!("{name}/"), path: path.clone(), change: None, expanded });
        if expanded {
            flatten(child, &format!("{path}/"), depth + 1, changes, collapsed, out);
        }
    }
    let mut files = dir.files.clone();
    files.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    for (name, i) in files {
        out.push(Row { depth, name, path: changes[i].path.clone(), change: Some(i), expanded: false });
    }
}
