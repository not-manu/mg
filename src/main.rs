mod diff;
mod git;
mod highlight;
mod theme;
mod tree;

use std::collections::HashSet;
use std::time::Duration;

use anyhow::Result;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::execute;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use diff::{DiffLine, LineKind};
use git::{Change, Kind, Repo};
use highlight::Lang;
use theme::*;
use tree::Row;

const MAX_DIFF_LINES: usize = 5000;

#[derive(PartialEq)]
enum Focus {
    Tree,
    Diff,
}

struct App {
    repo: Repo,
    name: String,
    branch: String,
    changes: Vec<Change>,
    collapsed: HashSet<String>,
    rows: Vec<Row>,
    sel: usize,
    focus: Focus,
    diff: Vec<DiffLine>,
    highlight: highlight::Cache,
    hl_files: Vec<[Option<u64>; 2]>,
    scroll: usize,
    page: usize,
    pending_g: bool,
    error: Option<String>,
    quit: bool,
}

impl App {
    fn new() -> Result<Self> {
        let repo = Repo::discover()?;
        let mut app = App {
            name: repo.name(),
            branch: repo.branch(),
            repo,
            changes: Vec::new(),
            collapsed: HashSet::new(),
            rows: Vec::new(),
            sel: 0,
            focus: Focus::Tree,
            diff: Vec::new(),
            highlight: highlight::Cache::new(),
            hl_files: Vec::new(),
            scroll: 0,
            page: 20,
            pending_g: false,
            error: None,
            quit: false,
        };
        app.refresh();
        Ok(app)
    }

    fn refresh(&mut self) {
        let selected = self.rows.get(self.sel).map(|r| r.path.clone());
        self.branch = self.repo.branch();
        match self.repo.status() {
            Ok(changes) => self.changes = changes,
            Err(e) => self.error = Some(e.to_string()),
        }
        self.rebuild(selected);
    }

    fn rebuild(&mut self, selected: Option<String>) {
        self.rows = tree::rows(&self.changes, &self.collapsed);
        if let Some(path) = selected {
            if let Some(i) = self.rows.iter().position(|r| r.path == path) {
                self.sel = i;
            }
        }
        self.sel = self.sel.min(self.rows.len().saturating_sub(1));
        self.load_diff();
    }

    fn load_diff(&mut self) {
        self.diff.clear();
        self.hl_files.clear();
        self.highlight.next_generation();
        self.scroll = 0;
        let Some(row) = self.rows.get(self.sel) else { return };
        let files: Vec<usize> = match row.change {
            Some(i) => vec![i],
            None => {
                let prefix = format!("{}/", row.path);
                tree::rows(&self.changes, &HashSet::new())
                    .into_iter()
                    .filter_map(|r| r.change)
                    .filter(|&i| self.changes[i].path.starts_with(&prefix))
                    .collect()
            }
        };
        let headers = row.is_dir();
        for staged in [true, false] {
            let section: Vec<&Change> = files
                .iter()
                .map(|&i| &self.changes[i])
                .filter(|c| if staged { c.staged.is_some() } else { c.unstaged.is_some() })
                .collect();
            if section.is_empty() {
                continue;
            }
            if !self.diff.is_empty() {
                self.diff.push(DiffLine::plain(LineKind::Info, ""));
            }
            self.diff.push(DiffLine::plain(LineKind::Title, if staged { "staged changes" } else { "unstaged changes" }));
            for (n, change) in section.iter().enumerate() {
                if self.diff.len() > MAX_DIFF_LINES {
                    let more = section.len() - n;
                    self.diff.push(DiffLine::plain(LineKind::Info, format!("... {more} more files")));
                    break;
                }
                if headers {
                    self.diff.push(DiffLine::plain(LineKind::Info, ""));
                    self.diff.push(DiffLine::plain(LineKind::File, change.path.as_str()));
                }
                let (old, new) = if staged {
                    (self.repo.head_blob(&change.path), self.repo.index_blob(&change.path))
                } else {
                    (self.repo.index_blob(&change.path), self.repo.worktree_blob(&change.path))
                };
                let (old, new) = (old.unwrap_or_default(), new.unwrap_or_default());
                let lang = Lang::detect(&change.path);
                let keys = [&old, &new].map(|src| self.highlight.request(lang, src));
                self.hl_files.push(keys);
                diff::lines(&old, &new, self.hl_files.len() - 1, &mut self.diff);
            }
        }
    }

    fn line_highlights(&self, line: &DiffLine) -> Option<&[(usize, usize, Style)]> {
        let (new, index) = line.source_line()?;
        let key = self.hl_files.get(line.file)?[new as usize]?;
        Some(self.highlight.get(key)?.get(index)?.as_slice())
    }

    fn select(&mut self, i: usize) {
        let i = i.min(self.rows.len().saturating_sub(1));
        if i != self.sel {
            self.sel = i;
            self.load_diff();
        }
    }

    fn move_by(&mut self, delta: isize) {
        match self.focus {
            Focus::Tree => self.select(self.sel.saturating_add_signed(delta)),
            Focus::Diff => self.scroll_by(delta),
        }
    }

    fn scroll_by(&mut self, delta: isize) {
        let max = self.diff.len().saturating_sub(1);
        self.scroll = self.scroll.saturating_add_signed(delta).min(max);
    }

    fn jump(&mut self, end: bool) {
        match self.focus {
            Focus::Tree => self.select(if end { usize::MAX } else { 0 }),
            Focus::Diff => self.scroll = if end { self.diff.len().saturating_sub(self.page) } else { 0 },
        }
    }

    fn set_expanded(&mut self, expanded: bool) {
        let Some(row) = self.rows.get(self.sel) else { return };
        if row.is_dir() && row.expanded != expanded {
            let path = row.path.clone();
            if expanded {
                self.collapsed.remove(&path);
            } else {
                self.collapsed.insert(path.clone());
            }
            self.rebuild(Some(path));
        } else if !expanded {
            let depth = row.depth;
            if depth > 0 {
                let parent = self.rows[..self.sel].iter().rposition(|r| r.depth < depth);
                if let Some(p) = parent {
                    self.select(p);
                }
            }
        } else if !row.is_dir() {
            self.focus = Focus::Diff;
        }
    }

    fn toggle_stage(&mut self, all: bool) {
        let prefix = match self.rows.get(self.sel) {
            _ if all => String::new(),
            Some(row) if row.is_dir() => format!("{}/", row.path),
            Some(row) => row.path.clone(),
            None => return,
        };
        let is_dir = prefix.is_empty() || prefix.ends_with('/');
        let targets: Vec<&Change> = self
            .changes
            .iter()
            .filter(|c| if is_dir { c.path.starts_with(&prefix) } else { c.path == prefix })
            .collect();
        let unstaged: Vec<&str> = targets.iter().filter(|c| c.unstaged.is_some()).map(|c| c.path.as_str()).collect();
        let result = if !unstaged.is_empty() {
            self.repo.stage(&unstaged)
        } else {
            let staged: Vec<&str> = targets.iter().map(|c| c.path.as_str()).collect();
            self.repo.unstage(&staged)
        };
        if let Err(e) = result {
            self.error = Some(e.to_string());
        }
        self.refresh();
    }

    fn key(&mut self, key: KeyEvent) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let half = (self.page / 2).max(1) as isize;
        let g = std::mem::take(&mut self.pending_g);
        self.error = None;
        match key.code {
            KeyCode::Char('c') if ctrl => self.quit = true,
            KeyCode::Char('d') if ctrl => self.move_by(half),
            KeyCode::Char('u') if ctrl => self.move_by(-half),
            KeyCode::Char('e') if ctrl => self.scroll_by(1),
            KeyCode::Char('y') if ctrl => self.scroll_by(-1),
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char('j') | KeyCode::Down => self.move_by(1),
            KeyCode::Char('k') | KeyCode::Up => self.move_by(-1),
            KeyCode::Char('J') => self.scroll_by(1),
            KeyCode::Char('K') => self.scroll_by(-1),
            KeyCode::Char('g') if g => self.jump(false),
            KeyCode::Char('g') => self.pending_g = true,
            KeyCode::Char('G') => self.jump(true),
            KeyCode::Char('h') | KeyCode::Left if self.focus == Focus::Diff => self.focus = Focus::Tree,
            KeyCode::Esc => self.focus = Focus::Tree,
            KeyCode::Char('h') | KeyCode::Left => self.set_expanded(false),
            KeyCode::Char('l') | KeyCode::Right | KeyCode::Enter => self.set_expanded(true),
            KeyCode::Tab => {
                self.focus = if self.focus == Focus::Tree { Focus::Diff } else { Focus::Tree }
            }
            KeyCode::Char(' ') => self.toggle_stage(false),
            KeyCode::Char('a') => self.toggle_stage(true),
            KeyCode::Char('r') => self.refresh(),
            _ => {}
        }
    }
}

fn main() -> Result<()> {
    let mut app = App::new()?;
    let mut terminal = ratatui::init();
    execute!(std::io::stdout(), event::EnableFocusChange)?;
    let result = run(&mut terminal, &mut app);
    execute!(std::io::stdout(), event::DisableFocusChange)?;
    ratatui::restore();
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> Result<()> {
    let once = std::env::args().any(|a| a == "--once");
    while !app.quit {
        terminal.draw(|f| draw(f, app))?;
        if once {
            break;
        }
        if !app.highlight.is_pending() || event::poll(Duration::from_millis(10))? {
            match event::read()? {
                Event::Key(key) if key.kind != KeyEventKind::Release => app.key(key),
                Event::FocusGained => app.refresh(),
                _ => {}
            }
        }
        app.highlight.drain();
    }
    Ok(())
}

fn draw(f: &mut Frame, app: &mut App) {
    let [main, status] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(f.area());
    let widest = app.rows.iter().map(|r| row_width(r)).max().unwrap_or(0) as u16;
    let tree_width = (widest + 4).clamp(24, (main.width * 2 / 5).max(24));
    let [tree, _, diff] =
        Layout::horizontal([Constraint::Length(tree_width), Constraint::Length(2), Constraint::Fill(1)]).areas(main);
    app.page = diff.height as usize;
    draw_tree(f, app, tree);
    draw_diff(f, app, diff);
    draw_status(f, app, status);
}

fn row_width(row: &Row) -> usize {
    row.depth * 2 + 4 + row.name.chars().count() + 3
}

fn draw_tree(f: &mut Frame, app: &App, area: Rect) {
    let area = Rect { y: area.y + 1, height: area.height.saturating_sub(1), ..area };
    if app.rows.is_empty() {
        f.render_widget(Paragraph::new(Line::styled("  clean", Style::new().fg(TX2))), area);
        return;
    }
    let height = area.height as usize;
    let top = app.sel.saturating_sub(height.saturating_sub(1).min(height / 2)).min(app.rows.len().saturating_sub(height));
    let top = if app.sel < height { 0 } else { top };
    let cursor = if app.focus == Focus::Tree { UI } else { UI_FAINT };
    let lines: Vec<Line> = app.rows[top..]
        .iter()
        .take(height)
        .enumerate()
        .map(|(i, row)| {
            let line = tree_line(row, &app.changes, area.width as usize);
            if top + i == app.sel { line.style(Style::new().bg(cursor)) } else { line }
        })
        .collect();
    f.render_widget(Paragraph::new(lines), area);
}

fn tree_line<'a>(row: &'a Row, changes: &[Change], width: usize) -> Line<'a> {
    let mut spans = vec![Span::raw("  ")];
    for level in 0..row.depth {
        spans.push(if level == 0 { Span::raw("  ") } else { Span::styled("│ ", Style::new().fg(UI)) });
    }
    match row.change {
        None => {
            let prefix = format!("{}/", row.path);
            let staged = stage_color(changes.iter().filter(|c| c.path.starts_with(&prefix)));
            let (marker, marker_fg) = if row.expanded { ("- ", BLUE) } else { ("+ ", GREY) };
            let name = Style::new().fg(staged.unwrap_or(BLUE));
            let name = if row.expanded { name.add_modifier(Modifier::BOLD) } else { name };
            spans.push(Span::styled(marker, Style::new().fg(staged.unwrap_or(marker_fg))));
            spans.push(Span::styled(row.name.as_str(), name));
        }
        Some(i) => {
            let change = &changes[i];
            spans.push(Span::raw("  "));
            match (stage_color(std::iter::once(change)), theme::ext_span(&row.name)) {
                (None, Some((start, ext_fg))) => {
                    spans.push(Span::styled(&row.name[..start], Style::new().fg(TX)));
                    spans.push(Span::styled(&row.name[start..], Style::new().fg(ext_fg)));
                }
                (fg, _) => spans.push(Span::styled(row.name.as_str(), Style::new().fg(fg.unwrap_or(TX)))),
            }
            let used: usize = spans.iter().map(|s| s.width()).sum();
            spans.push(Span::raw(" ".repeat(width.saturating_sub(used + 3))));
            let letter = |k: Option<Kind>| k.map_or(' ', Kind::letter);
            let (x, x_fg, y, y_fg) = match (change.staged, change.unstaged) {
                (_, Some(Kind::Conflict)) => ('U', ORANGE, 'U', ORANGE),
                (None, Some(Kind::Untracked)) => ('?', RED, '?', RED),
                (staged, unstaged) => (letter(staged), GREEN, letter(unstaged), RED),
            };
            spans.push(Span::styled(x.to_string(), Style::new().fg(x_fg)));
            spans.push(Span::styled(y.to_string(), Style::new().fg(y_fg)));
        }
    }
    Line::from(spans)
}

fn stage_color<'a>(changes: impl Iterator<Item = &'a Change>) -> Option<Color> {
    let (mut staged, mut unstaged) = (false, false);
    for change in changes {
        staged |= change.staged.is_some();
        unstaged |= change.unstaged.is_some();
    }
    match (staged, unstaged) {
        (true, false) => Some(GREEN),
        (true, true) => Some(YELLOW),
        _ => None,
    }
}

fn draw_diff(f: &mut Frame, app: &App, area: Rect) {
    let title = app.rows.get(app.sel).map(|r| r.path.as_str()).unwrap_or_default();
    f.render_widget(Paragraph::new(Line::styled(title, Style::new().fg(TX2))), Rect { height: 1, ..area });
    let area = Rect { y: area.y + 1, height: area.height.saturating_sub(1), ..area };
    let num = |n: Option<u32>| n.map_or("    ".to_string(), |n| format!("{n:>4}"));
    let lines: Vec<Line> = app.diff[app.scroll.min(app.diff.len())..]
        .iter()
        .take(area.height as usize)
        .map(|l| match l.kind {
            LineKind::Title => Line::styled(l.text.as_str(), Style::new().fg(TX2).add_modifier(Modifier::BOLD)),
            LineKind::File | LineKind::Info =>Line::styled(l.text.as_str(), Style::new().fg(TX2)),
            LineKind::Hunk => Line::styled(l.text.as_str(), Style::new().fg(TX2)),
            LineKind::Context | LineKind::Add | LineKind::Del => {
                let (sign, fg, bg, word_bg) = match l.kind {
                    LineKind::Add => ("+", GREEN, ADD_BG, ADD_WORD_BG),
                    LineKind::Del => ("-", RED, DEL_BG, DEL_WORD_BG),
                    _ => (" ", TX, Color::Reset, Color::Reset),
                };
                let mut spans = vec![
                    Span::styled(format!("{} {} ", num(l.old), num(l.new)), Style::new().fg(TX2)),
                    Span::styled(sign, Style::new().fg(fg)),
                ];
                spans.extend(code_spans(&l.text, app.line_highlights(l).unwrap_or_default(), l.emph.as_ref(), word_bg));
                Line::from(spans).style(Style::new().bg(bg))
            }
        })
        .collect();
    f.render_widget(Paragraph::new(lines), area);
}

fn code_spans<'a>(
    text: &'a str,
    highlights: &[(usize, usize, Style)],
    emph: Option<&std::ops::Range<usize>>,
    word_bg: Color,
) -> Vec<Span<'a>> {
    let mut cuts = vec![0, text.len()];
    for &(start, end, _) in highlights {
        cuts.extend([start, end]);
    }
    if let Some(r) = emph {
        cuts.extend([r.start, r.end]);
    }
    cuts.retain(|&c| c <= text.len() && text.is_char_boundary(c));
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .map(|w| {
            let (start, end) = (w[0], w[1]);
            let style = highlights
                .iter()
                .rev()
                .find(|(s, e, _)| *s <= start && end <= *e)
                .map_or(Style::new().fg(TX), |(_, _, style)| *style);
            let style = if emph.is_some_and(|r| r.start <= start && end <= r.end) { style.bg(word_bg) } else { style };
            let piece = &text[start..end];
            if piece.contains('\t') { Span::styled(piece.replace('\t', "    "), style) } else { Span::styled(piece, style) }
        })
        .collect()
}

fn draw_status(f: &mut Frame, app: &App, area: Rect) {
    let right = format!("{}@{} ", app.name, app.branch);
    let left = match &app.error {
        Some(e) => Line::styled(format!(" {e}"), Style::new().fg(RED)),
        None => Line::from(
            [("space", "stage"), ("a", "all"), ("tab", "diff"), ("q", "quit")]
                .iter()
                .flat_map(|(key, action)| {
                    [Span::styled(format!(" {key} "), Style::new().fg(TX)), Span::styled(format!("{action} "), Style::new().fg(TX2))]
                })
                .collect::<Vec<_>>(),
        ),
    };
    let [l, r] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(right.len() as u16)]).areas(area);
    f.render_widget(Paragraph::new(left), l);
    f.render_widget(Paragraph::new(Line::styled(right, Style::new().fg(TX2))), r);
}
