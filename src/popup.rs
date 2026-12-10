use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::git::Change;

#[derive(Clone)]
pub enum Action {
    Discard { files: Vec<Change>, unstaged_only: bool },
    Commit,
    Reword { id: gix::ObjectId, body: String },
    Drop { id: gix::ObjectId, parent: gix::ObjectId },
}

impl Action {
    pub fn verb(&self) -> &'static str {
        match self {
            Action::Discard { .. } => "discard",
            Action::Commit => "commit",
            Action::Reword { .. } => "reword",
            Action::Drop { .. } => "drop",
        }
    }

    pub fn danger(&self) -> bool {
        matches!(self, Action::Discard { .. } | Action::Drop { .. })
    }
}

pub struct Item {
    pub key: char,
    pub label: String,
    pub action: Action,
}

pub enum Popup {
    Menu { title: String, items: Vec<Item>, sel: usize },
    Input { title: String, text: String, action: Action },
}

pub enum Outcome {
    Stay,
    Close,
    Run(Action, String),
}

impl Popup {
    pub fn key(&mut self, key: KeyEvent) -> Outcome {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match self {
            Popup::Menu { items, sel, .. } => match key.code {
                KeyCode::Esc | KeyCode::Char('q') => Outcome::Close,
                KeyCode::Char('c') if ctrl => Outcome::Close,
                KeyCode::Char('j') | KeyCode::Down => {
                    *sel = (*sel + 1).min(items.len().saturating_sub(1));
                    Outcome::Stay
                }
                KeyCode::Char('k') | KeyCode::Up => {
                    *sel = sel.saturating_sub(1);
                    Outcome::Stay
                }
                KeyCode::Enter => items.get(*sel).map_or(Outcome::Close, |i| Outcome::Run(i.action.clone(), String::new())),
                KeyCode::Char(c) => match items.iter().find(|i| i.key == c) {
                    Some(item) => Outcome::Run(item.action.clone(), String::new()),
                    None => Outcome::Stay,
                },
                _ => Outcome::Stay,
            },
            Popup::Input { text, action, .. } => {
                match key.code {
                    KeyCode::Esc => return Outcome::Close,
                    KeyCode::Char('c') if ctrl => return Outcome::Close,
                    KeyCode::Char('u') if ctrl => text.clear(),
                    KeyCode::Char('w') if ctrl => {
                        let keep = text.trim_end().rfind(' ').map_or(0, |i| i + 1);
                        text.truncate(keep);
                    }
                    KeyCode::Backspace => {
                        text.pop();
                    }
                    KeyCode::Enter | KeyCode::Char('j' | 'm') if key.code == KeyCode::Enter || ctrl => {
                        if !text.trim().is_empty() {
                            return Outcome::Run(action.clone(), text.clone());
                        }
                    }
                    KeyCode::Char(_) if ctrl => {}
                    KeyCode::Char(c) => text.push(c),
                    _ => {}
                }
                Outcome::Stay
            }
        }
    }
}
