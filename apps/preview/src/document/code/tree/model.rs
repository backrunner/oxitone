//! A path-only index of the open document. No folder scans or extra source buffers.
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

#[derive(Debug)]
pub(super) struct Row {
    pub path: String,
    pub label: String,
    search_key: String,
    pub depth: usize,
    pub directory: bool,
    pub entry: bool,
}

pub(super) fn name(path: &str) -> &str {
    Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
}

#[derive(Default)]
pub(super) struct Index {
    rows: Vec<Row>,
    visible: Vec<usize>,
    closed: HashSet<String>,
    query: Option<String>,
    saved_cursor: Option<String>,
    pub cursor: usize,
}

impl Index {
    pub fn rebuild<'a>(
        &mut self,
        root: &str,
        entry: Option<&str>,
        files: impl Iterator<Item = &'a str>,
    ) {
        // A watched insertion before the keyboard selection must not retarget Enter.
        let highlighted = self.row(self.cursor).map(|row| row.path.clone());
        let mut groups: HashMap<&str, Vec<Row>> = HashMap::new();
        let mut folders = HashSet::new();
        for file in files {
            let mut path = file;
            loop {
                let parent = Path::new(path)
                    .parent()
                    .filter(|p| p.starts_with(root))
                    .and_then(|p| p.to_str())
                    .unwrap_or(root);
                groups.entry(parent).or_default().push(Row {
                    path: path.to_owned(),
                    label: name(path).to_owned(),
                    search_key: if path == file {
                        path.strip_prefix(root).unwrap_or(path).to_lowercase()
                    } else {
                        String::new()
                    },
                    entry: Some(path) == entry,
                    directory: path != file,
                    depth: 0,
                });
                if parent == root || !folders.insert(parent) {
                    break;
                }
                path = parent;
            }
        }
        self.closed.retain(|s| folders.contains(s.as_str()));
        for children in groups.values_mut() {
            // Stack order. Folders first, then the entry and its sibling modules.
            children.sort_by_cached_key(|r| {
                (
                    r.directory,
                    r.entry,
                    std::cmp::Reverse(r.label.to_lowercase()),
                )
            });
        }
        let mut stack = groups.remove(root).unwrap_or_default();
        self.rows.clear();
        while let Some(row) = stack.pop() {
            if row.directory {
                let mut children = groups.remove(row.path.as_str()).unwrap_or_default();
                for child in &mut children {
                    child.depth = row.depth + 1;
                }
                stack.extend(children);
            }
            self.rows.push(row);
        }
        self.filter();
        if let Some(path) = highlighted {
            self.restore_cursor(&path);
        }
    }

    fn restore_cursor(&mut self, path: &str) {
        if let Some(index) = self.visible.iter().position(|&i| self.rows[i].path == path) {
            self.cursor = index;
        }
    }

    /// Search every declared module, including the ones in collapsed folders.
    /// Clearing the query restores the author's exact folder expansion choices.
    pub fn search(&mut self, query: Option<String>) {
        let query = query.map(|q| q.to_lowercase());
        if query == self.query {
            return;
        }
        if self.query.is_none() {
            self.saved_cursor = self.row(self.cursor).map(|row| row.path.clone());
        }
        self.query = query;
        self.cursor = 0;
        self.filter();
        if self.query.is_none() {
            if let Some(path) = self.saved_cursor.take() {
                self.restore_cursor(&path);
            }
        }
    }

    fn filter(&mut self) {
        self.visible.clear();
        if let Some(query) = &self.query {
            let terms: Vec<_> = query.split_whitespace().collect();
            for (i, row) in self.rows.iter().enumerate() {
                if row.directory {
                    continue;
                }
                if terms.iter().all(|term| row.search_key.contains(term)) {
                    self.visible.push(i);
                }
            }
            self.cursor = self.cursor.min(self.visible.len().saturating_sub(1));
            return;
        }
        let mut limit = usize::MAX;
        for (i, row) in self.rows.iter().enumerate() {
            if row.depth > limit {
                continue;
            }
            self.visible.push(i);
            limit = if self.closed.contains(&row.path) {
                row.depth
            } else {
                usize::MAX
            };
        }
        self.cursor = self.cursor.min(self.visible.len().saturating_sub(1));
    }

    pub fn reveal(&mut self, file: &str) {
        let mut changed = false;
        for dir in Path::new(file).ancestors().filter_map(Path::to_str) {
            changed |= self.closed.remove(dir);
        }
        if changed {
            self.filter();
        }
        self.restore_cursor(file);
    }

    pub fn len(&self) -> usize {
        self.visible.len()
    }

    pub fn row(&self, index: usize) -> Option<&Row> {
        self.visible.get(index).map(|&i| &self.rows[i])
    }

    pub fn closed(&self, row: &Row) -> bool {
        self.closed.contains(&row.path)
    }

    fn toggle(&mut self) {
        if let Some(row) = self.row(self.cursor).filter(|r| r.directory) {
            let path = row.path.clone();
            if !self.closed.remove(&path) {
                self.closed.insert(path);
            }
            self.filter();
        }
    }

    /// Navigate locally. Only an explicit activation may switch the live buffer.
    pub fn navigate(&mut self, key: &str) -> Option<String> {
        let row = self.row(self.cursor)?;
        let last = self.len() - 1;
        match key {
            "up" => self.cursor = self.cursor.saturating_sub(1),
            "down" => self.cursor = (self.cursor + 1).min(last),
            "home" => self.cursor = 0,
            "end" => self.cursor = last,
            "left" if row.directory && !self.closed(row) => self.toggle(),
            "left" => {
                if let Some(parent) = (0..self.cursor)
                    .rev()
                    .find(|&i| self.row(i).is_some_and(|r| r.depth < row.depth))
                {
                    self.cursor = parent;
                }
            }
            "right" if row.directory && self.closed(row) => self.toggle(),
            "right" if row.directory => self.cursor = (self.cursor + 1).min(last),
            "enter" | "space" if row.directory => self.toggle(),
            "enter" | "space" => return Some(row.path.clone()),
            _ => {}
        }
        None
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/document/code/tree/model.rs"]
mod tests;
