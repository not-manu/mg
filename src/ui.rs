use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

use crate::app::{App, Focus, MILK, View, ago};
use crate::ci::{self, State};
use crate::diff::LineKind;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
use crate::git::{Change, Commit, Kind, Sync};
use crate::popup::Popup;
use crate::theme::{self, *};
use crate::tree::{Row, TreeView};

pub fn draw(f: &mut Frame, app: &mut App) {
    let screen = f.area();
    f.render_widget(Paragraph::new("").style(Style::new().bg(PANEL)), screen);
    let body = Rect { width: screen.width.saturating_sub(2), height: screen.height.saturating_sub(1), ..screen };
    let [main, _, status] =
        Layout::vertical([Constraint::Fill(1), Constraint::Length(1), Constraint::Length(1)]).areas(body);
    let widest = app.status.rows.iter().map(row_width).max().unwrap_or(0) as u16;
    let left_width = (widest + 6).max(main.width * 3 / 10).clamp(44, (main.width * 2 / 5).max(44));
    let [left, _, diff] =
        Layout::horizontal([Constraint::Length(left_width), Constraint::Length(3), Constraint::Fill(1)]).areas(main);
    app.page = diff.height.saturating_sub(1) as usize;
    f.render_widget(Paragraph::new("").style(Style::new().bg(BLACK)), Rect { height: screen.height, ..left });
    let inner = Rect { y: left.y + 1, height: left.height.saturating_sub(1), ..left };
    let views = app.views();
    let weight = |v: &View| Constraint::Fill(if matches!(v, View::Branches | View::Actions) { 1 } else { 2 });
    let panels = Layout::vertical(views.iter().map(weight)).split(inner);
    for (view, &area) in views.into_iter().zip(panels.iter()) {
        draw_panel(f, app, view, area);
    }
    draw_diff(f, app, diff);
    draw_hints(f, app, status);
    if let Some(popup) = &app.popup {
        draw_popup(f, popup, app.error.as_deref(), f.area());
    }
}

fn draw_panel(f: &mut Frame, app: &App, view: View, area: Rect) {
    let active = app.view == view;
    let (n, name, sel, len) = match view {
        View::Status => ("1", "files", app.status.sel, app.status.rows.len()),
        View::Branches => ("2", "branches", app.branch_sel, app.branches.len()),
        View::Log => match &app.log.open {
            Some(tree) => ("3", "commit files", tree.sel, tree.rows.len()),
            None => ("3", "commits", app.log.sel, app.log.commits.len()),
        },
        View::Actions => ("4", "actions", app.ci_sel, app.ci.runs.len()),
    };
    let focus = match (active, &app.focus) {
        (true, Focus::List) => Some(true),
        (true, Focus::Diff) => Some(false),
        _ => None,
    };
    let mut title = vec![Span::raw("  ")];
    title.extend(panel_title(n, name, focus));
    if len > 0 {
        title.push(Span::styled(format!("  {} of {len}", sel + 1), Style::new().fg(TX3)));
    }
    f.render_widget(Paragraph::new(Line::from(title)), Rect { height: 1, ..area });
    if app.loading(view) {
        let dots = Paragraph::new(Line::styled(spinner(), Style::new().fg(TX2))).alignment(Alignment::Right);
        f.render_widget(dots, Rect { x: area.x + 1, width: area.width.saturating_sub(4), height: 1, ..area });
    }
    let list = Rect { x: area.x + 1, y: area.y + 1, width: area.width.saturating_sub(2), height: area.height.saturating_sub(2) };
    let cursor = match (active, &app.focus) {
        (true, Focus::List) => UI,
        (true, Focus::Diff) => UI_FAINT,
        _ => BLACK,
    };
    match view {
        View::Status => draw_tree(f, &app.status, false, cursor, list, if app.search.is_some() { "no matches" } else { "clean" }),
        View::Branches => draw_branches(f, app, cursor, list),
        View::Log => match &app.log.open {
            Some(tree) => draw_tree(f, tree, true, cursor, list, "no file changes"),
            None => draw_commits(f, app, cursor, list),
        },
        View::Actions => draw_actions(f, app, cursor, list),
    }
}

fn panel_title(n: &str, name: &str, focus: Option<bool>) -> [Span<'static>; 2] {
    let (num, label) = match focus {
        Some(true) => (Style::new().fg(BLUE_DARK).bold(), Style::new().fg(BLUE).bold()),
        Some(false) => (Style::new().fg(TX3), Style::new().fg(TX)),
        None => (Style::new().fg(TX3), Style::new().fg(TX2)),
    };
    [Span::styled(format!("{n} "), num), Span::styled(format!("{name} "), label)]
}

fn draw_branches(f: &mut Frame, app: &App, cursor: Color, area: Rect) {
    let height = area.height as usize;
    let top = window(app.branch_sel, app.branches.len(), height);
    let width = area.width as usize;
    let lines: Vec<Line> = app.branches[top..]
        .iter()
        .take(height)
        .enumerate()
        .map(|(i, b)| {
            let time = if app.pushing.as_deref() == Some(b.name.as_str()) { format!("{} pushing", spinner()) } else { ago(b.time) };
            let track = track_text(b.track);
            let room = width.saturating_sub(4 + track.chars().count() + time.chars().count() + 3);
            let name: String = b.name.chars().take(room).collect();
            let pad = room.saturating_sub(name.chars().count());
            let line = Line::from(vec![
                Span::styled(if b.current { "  * " } else { "    " }, Style::new().fg(BLUE)),
                Span::styled(name, Style::new().fg(if b.current { BLUE } else { TX })),
                Span::styled(track, Style::new().fg(TX2)),
                Span::raw(" ".repeat(pad + 1)),
                Span::styled(time, Style::new().fg(TX2)),
            ]);
            if top + i == app.branch_sel { line.style(Style::new().bg(cursor)) } else { line }
        })
        .collect();
    f.render_widget(Paragraph::new(lines), area);
}

fn window(sel: usize, len: usize, height: usize) -> usize {
    if sel < height { 0 } else { sel.saturating_sub(height / 2).min(len.saturating_sub(height)) }
}

fn row_width(row: &Row) -> usize {
    row.depth * 2 + 4 + row.name.chars().count() + 3
}

fn draw_tree(f: &mut Frame, tree: &TreeView, commit: bool, cursor: Color, area: Rect, empty: &str) {
    if tree.rows.is_empty() {
        f.render_widget(Paragraph::new(Line::styled(format!("  {empty}"), Style::new().fg(TX2))), area);
        return;
    }
    let height = area.height as usize;
    let top = window(tree.sel, tree.rows.len(), height);
    let lines: Vec<Line> = tree.rows[top..]
        .iter()
        .take(height)
        .enumerate()
        .map(|(i, row)| {
            let line = tree_line(row, &tree.changes, commit, area.width as usize);
            if top + i == tree.sel { line.style(Style::new().bg(cursor)) } else { line }
        })
        .collect();
    f.render_widget(Paragraph::new(lines), area);
}

fn tree_line<'a>(row: &'a Row, changes: &[Change], commit: bool, width: usize) -> Line<'a> {
    let mut spans = vec![Span::raw("  ")];
    for level in 0..row.depth {
        spans.push(if level == 0 { Span::raw("  ") } else { Span::styled("│ ", Style::new().fg(UI)) });
    }
    let Some(i) = row.change else {
        let staged = if commit { None } else { stage_color(changes.iter().filter(|c| row.contains(&c.path))) };
        let (marker, marker_fg) = if row.expanded { ("- ", BLUE) } else { ("+ ", GREY) };
        let name = Style::new().fg(staged.unwrap_or(BLUE));
        let name = if row.expanded { name.add_modifier(Modifier::BOLD) } else { name };
        spans.push(Span::styled(marker, Style::new().fg(staged.unwrap_or(marker_fg))));
        spans.push(Span::styled(row.name.as_str(), name));
        return Line::from(spans);
    };
    let change = &changes[i];
    spans.push(Span::raw("  "));
    let staged = if commit { None } else { stage_color(std::iter::once(change)) };
    match (staged, theme::ext_span(&row.name)) {
        (None, Some((start, ext_fg))) => {
            spans.push(Span::styled(&row.name[..start], Style::new().fg(TX)));
            spans.push(Span::styled(&row.name[start..], Style::new().fg(ext_fg)));
        }
        (fg, _) => spans.push(Span::styled(row.name.as_str(), Style::new().fg(fg.unwrap_or(TX)))),
    }
    if let Some(from) = &change.from {
        let dir = |p: &str| p.rsplit_once('/').map_or("", |(d, _)| d).to_string();
        let shown = if dir(from) == dir(&change.path) { from.rsplit('/').next().unwrap_or(from) } else { from.as_str() };
        spans.push(Span::styled(format!(" ← {shown}"), Style::new().fg(TX2)));
    }
    let used: usize = spans.iter().map(|s| s.width()).sum();
    spans.push(Span::raw(" ".repeat(width.saturating_sub(used + 3))));
    if commit {
        let kind = change.staged.unwrap_or(Kind::Modified);
        spans.push(Span::raw(" "));
        spans.push(Span::styled(kind.letter().to_string(), Style::new().fg(commit_color(kind))));
        return Line::from(spans);
    }
    let letter = |k: Option<Kind>| k.map_or(' ', Kind::letter);
    let (x, x_fg, y, y_fg) = match (change.staged, change.unstaged) {
        (_, Some(Kind::Conflict)) => ('U', ORANGE, 'U', ORANGE),
        (None, Some(Kind::Untracked)) => ('?', RED, '?', RED),
        (staged, unstaged) => (letter(staged), GREEN, letter(unstaged), RED),
    };
    spans.push(Span::styled(x.to_string(), Style::new().fg(x_fg)));
    spans.push(Span::styled(y.to_string(), Style::new().fg(y_fg)));
    Line::from(spans)
}

fn commit_color(kind: Kind) -> Color {
    match kind {
        Kind::Added | Kind::Untracked => GREEN,
        Kind::Deleted => RED,
        Kind::Copied => CYAN,
        Kind::TypeChange => MAGENTA,
        Kind::Conflict => ORANGE,
        Kind::Modified | Kind::Renamed => YELLOW,
    }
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

fn draw_commits(f: &mut Frame, app: &App, cursor: Color, area: Rect) {
    let commits = &app.log.commits;
    if commits.is_empty() {
        f.render_widget(Paragraph::new(Line::styled("  no commits", Style::new().fg(TX2))), area);
        return;
    }
    let height = area.height as usize;
    let top = window(app.log.sel, commits.len(), height);
    let width = area.width as usize;
    let lines: Vec<Line> = commits[top..]
        .iter()
        .take(height)
        .enumerate()
        .map(|(i, c)| {
            let line = commit_line(app, c, app.log.graph.rows.get(top + i), width);
            if top + i == app.log.sel { line.style(Style::new().bg(cursor)) } else { line }
        })
        .collect();
    f.render_widget(Paragraph::new(lines), area);
}

fn draw_actions(f: &mut Frame, app: &App, cursor: Color, area: Rect) {
    let runs = &app.ci.runs;
    let height = area.height as usize;
    let top = window(app.ci_sel, runs.len(), height);
    let width = area.width as usize;
    let lines: Vec<Line> = runs[top..]
        .iter()
        .take(height)
        .enumerate()
        .map(|(i, r)| {
            let time = ago(r.created);
            let room = width.saturating_sub(4 + r.workflow.width() + 3 + time.len() + 2);
            let mut used = 0;
            let title: String = r.title.chars().take_while(|ch| { used += ch.width().unwrap_or(0); used <= room }).collect();
            let pad = room - title.width();
            let line = Line::from(vec![
                Span::raw("  "),
                state_glyph(r.state),
                Span::raw(" "),
                Span::styled(title, Style::new().fg(TX)),
                Span::raw(" ".repeat(pad + 2)),
                Span::styled(r.workflow.as_str(), Style::new().fg(TX2)),
                Span::raw(" "),
                Span::styled(time, Style::new().fg(TX2)),
            ]);
            if top + i == app.ci_sel { line.style(Style::new().bg(cursor)) } else { line }
        })
        .collect();
    f.render_widget(Paragraph::new(lines), area);
}

fn sync_color(sync: Sync) -> Color {
    match sync {
        Sync::Unpushed => RED,
        Sync::Pushed => YELLOW,
        Sync::Merged => GREEN,
    }
}

fn state_glyph(state: State) -> Span<'static> {
    let (glyph, fg) = match state {
        State::Success => ('✓', GREEN),
        State::Failure => ('✗', RED),
        State::Running => (pulse(), YELLOW),
        State::Queued => ('○', YELLOW),
        State::Cancelled => ('-', TX2),
        State::Skipped => ('-', TX3),
    };
    Span::styled(glyph.to_string(), Style::new().fg(fg))
}

fn ci_spans(app: &App, id: &gix::ObjectId) -> Vec<Span<'static>> {
    if app.ci.runs.is_empty() {
        return Vec::new();
    }
    vec![Span::raw(" "), app.ci.state(id).map_or(Span::raw(" "), state_glyph)]
}

fn tag_spans<'a>(app: &'a App, id: &gix::ObjectId) -> Vec<Span<'a>> {
    app.tags.get(id).map_or(Vec::new(), |tags| {
        tags.iter()
            .flat_map(|t| [Span::styled(format!(" {t} "), Style::new().fg(TAG).bg(TAG_BG).bold()), Span::raw(" ")])
            .collect()
    })
}

fn spans_width(spans: &[Span]) -> usize {
    spans.iter().map(Span::width).sum()
}

fn commit_line<'a>(app: &'a App, c: &'a Commit, graph: Option<&'a Vec<(char, usize)>>, width: usize) -> Line<'a> {
    let time = ago(c.time);
    let graph = graph.map_or(&[][..], |r| r.as_slice());
    let (ci, tags) = (ci_spans(app, &c.id), tag_spans(app, &c.id));
    let room = width.saturating_sub(2 + c.short.len() + spans_width(&ci) + 6 + graph.len() + 1 + spans_width(&tags) + time.len() + 3);
    let subject: String = c.subject.chars().take(room).collect();
    let pad = room.saturating_sub(subject.chars().count());
    let mut spans = vec![Span::raw("  "), Span::styled(c.short.as_str(), Style::new().fg(sync_color(c.sync)))];
    spans.extend(ci);
    spans.push(Span::raw("  "));
    match app.avatars.cells(&c.email) {
        Some(cells) => spans.extend(cells.map(|(s, fg)| Span::styled(s, Style::new().fg(fg)))),
        None => spans.push(Span::styled(theme::initials(&c.author), Style::new().fg(theme::author_color(&c.author)))),
    }
    spans.push(Span::raw("  "));
    spans.extend(graph.iter().map(|&(ch, lane)| Span::styled(ch.to_string(), Style::new().fg(theme::lane_color(lane)))));
    spans.push(Span::raw(" "));
    spans.extend(tags);
    spans.extend([
        Span::styled(subject, Style::new().fg(TX)),
        Span::raw(" ".repeat(pad + 1)),
        Span::styled(time, Style::new().fg(TX2)),
    ]);
    Line::from(spans)
}

const BAR: usize = 10;

struct BranchCols {
    name: usize,
    files: usize,
    add: usize,
    del: usize,
    most: u32,
    graph: usize,
    wide: bool,
}

impl BranchCols {
    fn of(app: &App, width: usize) -> Self {
        let stats = || app.branch_log.iter().filter_map(|c| app.branch_stats.get(&c.id));
        let digits = |n: u32| n.to_string().len() + 1;
        let mut cols = BranchCols {
            name: app.branch_log.iter().map(|c| who(c).0.width() + who(c).1.len()).max().unwrap_or(0),
            files: stats().map(|s| files_text(s.files).len()).max().unwrap_or(0),
            add: stats().map(|s| digits(s.adds)).max().unwrap_or(0),
            del: stats().map(|s| digits(s.dels)).max().unwrap_or(0),
            most: stats().map(|s| s.adds + s.dels).max().unwrap_or(1).max(1),
            graph: app.branch_graph.rows.iter().map(Vec::len).max().unwrap_or(0).min(width / 4),
            wide: false,
        };
        cols.wide = cols.subject(width) >= 24;
        cols
    }

    fn right(&self) -> usize {
        self.name + 2 + self.files + 2 + self.add + 1 + self.del + 2 + BAR + 2 + 3
    }

    fn subject(&self, width: usize) -> usize {
        width.saturating_sub(2 + self.graph + 1 + self.right() + 4)
    }
}

fn files_text(n: u32) -> String {
    if n == 1 { "1 file".into() } else { format!("{n} files") }
}

fn who(c: &Commit) -> (String, String) {
    let co = c.message.lines().filter(|l| l.to_ascii_lowercase().starts_with("co-authored-by:")).count();
    let mut used = 0;
    let name: String = c.author.chars().take_while(|ch| { used += ch.width().unwrap_or(0); used <= 18 }).collect();
    (name, if co > 0 { format!(" +{co}") } else { String::new() })
}

fn branch_row<'a>(app: &'a App, c: &'a Commit, row: Option<&'a Vec<(char, usize)>>, width: usize, cols: &BranchCols) -> Line<'a> {
    if !cols.wide {
        return commit_line(app, c, row, width);
    }
    let graph = &row.map_or(&[][..], |r| r.as_slice())[..row.map_or(0, |r| r.len().min(cols.graph))];
    let stat = app.branch_stats.get(&c.id);
    let (ci, tags) = (ci_spans(app, &c.id), tag_spans(app, &c.id));
    let room = cols.subject(width).saturating_sub(spans_width(&ci) + spans_width(&tags));
    let mut used = 0;
    let subject: String = c.subject.chars().take_while(|ch| { used += ch.width().unwrap_or(0); used <= room }).collect();
    let pad = room - subject.width();
    let (name, co) = who(c);
    let name_pad = cols.name - name.width() - co.len();
    let mut spans = vec![Span::raw("  ")];
    spans.extend(graph.iter().map(|&(ch, lane)| Span::styled(ch.to_string(), Style::new().fg(theme::lane_color(lane)))));
    spans.push(Span::raw(" ".repeat(cols.graph - graph.len())));
    spans.extend(ci);
    spans.push(Span::raw(" "));
    spans.extend(tags);
    spans.extend([
        Span::styled(subject, Style::new().fg(TX)),
        Span::raw(" ".repeat(pad + 4)),
        Span::styled(name, Style::new().fg(theme::author_color(&c.author))),
        Span::styled(co, Style::new().fg(TX2)),
        Span::raw(" ".repeat(name_pad + 2)),
    ]);
    match stat {
        Some(s) if s.files > 0 => {
            let total = s.adds + s.dels;
            let len = if total == 0 { 0 } else { ((BAR as f64) * (total as f64).ln_1p() / (cols.most as f64).ln_1p()).ceil() as usize };
            let green = if total == 0 { 0 } else { (len * s.adds as usize).div_ceil(total as usize).min(len) };
            spans.extend([
                Span::styled(format!("{:<w$}", files_text(s.files), w = cols.files), Style::new().fg(TX2)),
                Span::styled(format!("  {:>w$}", format!("+{}", s.adds), w = cols.add), Style::new().fg(if s.adds > 0 { GREEN } else { TX2 })),
                Span::styled(format!(" {:>w$}", format!("-{}", s.dels), w = cols.del), Style::new().fg(if s.dels > 0 { RED } else { TX2 })),
                Span::raw("  "),
                Span::styled("━".repeat(green), Style::new().fg(GREEN)),
                Span::styled("━".repeat(len - green), Style::new().fg(RED)),
                Span::styled("─".repeat(BAR - len), Style::new().fg(UI)),
            ]);
        }
        Some(_) => spans.push(Span::styled(format!("{:<w$}", "merge", w = cols.files + 2 + cols.add + 1 + cols.del + 2 + BAR), Style::new().fg(TX2))),
        None => spans.push(Span::raw(" ".repeat(cols.files + 2 + cols.add + 1 + cols.del + 2 + BAR))),
    }
    spans.push(Span::styled(format!("  {:>3}", ago(c.time)), Style::new().fg(TX2)));
    Line::from(spans)
}

fn branch_header(app: &App) -> Line<'_> {
    let Some(b) = app.branches.get(app.branch_sel) else { return Line::default() };
    let mut spans = vec![Span::styled(format!("  {}", b.name), Style::new().fg(BLUE).add_modifier(Modifier::BOLD))];
    if let Some((ahead, behind)) = b.track {
        spans.push(Span::styled(
            if ahead == 0 && behind == 0 { "  ✓".to_string() } else { format!(" {}", track_text(b.track)) },
            Style::new().fg(if behind > 0 { YELLOW } else { GREEN }),
        ));
    }
    if b.current {
        spans.push(Span::styled("  checked out", Style::new().fg(TX2)));
    }
    spans.push(Span::styled(format!("  ·  {}{} commits  ·  {}", app.branch_log.len(), if app.branch_done { "" } else { "+" }, ago(b.time)), Style::new().fg(TX2)));
    Line::from(spans)
}

fn draw_diff(f: &mut Frame, app: &App, area: Rect) {
    let path = app.tree().and_then(|t| t.selected()).map(|r| r.path.as_str()).unwrap_or_default();
    let title = match (app.view, app.log.selected()) {
        (View::Log, Some(commit)) if app.log.open.is_some() => format!("{}  {path}", commit.short),
        (View::Log, _) => String::new(),
        _ => path.to_string(),
    };
    f.render_widget(Paragraph::new(Line::styled(title, Style::new().fg(TX2))), Rect { height: 1, ..area });
    let badge = Line::from(Vec::from(panel_title("0", "diff", (app.focus == Focus::Diff).then_some(true))));
    f.render_widget(Paragraph::new(badge).alignment(Alignment::Right).style(Style::new().bg(PANEL)), Rect { x: area.x + area.width.saturating_sub(8), width: 8.min(area.width), height: 1, ..area });
    let area = Rect { y: area.y + 1, height: area.height.saturating_sub(1), ..area };
    if app.clean() {
        return draw_clean(f, app, area);
    }
    let num =|n: Option<u32>| n.map_or("    ".to_string(), |n| format!("{n:>4}"));
    let stats = StatWidths::of(&app.diff);
    let cols = BranchCols::of(app, area.width as usize);
    let lines: Vec<Line> = app.diff[app.scroll.min(app.diff.len())..]
        .iter()
        .take(area.height as usize)
        .map(|l| match l.kind {
            LineKind::Title => Line::styled(l.text.as_str(), Style::new().fg(TX2).add_modifier(Modifier::BOLD)),
            LineKind::Message => Line::styled(l.text.as_str(), Style::new().fg(TX)),
            LineKind::File => {
                let mut spans = vec![Span::styled(l.text.as_str(), Style::new().fg(BLUE).add_modifier(Modifier::BOLD))];
                if let (Some(a), Some(d)) = (l.old, l.new) {
                    spans.push(Span::styled(format!("  +{a}"), Style::new().fg(GREEN)));
                    spans.push(Span::styled(format!(" -{d}"), Style::new().fg(RED)));
                }
                Line::from(spans)
            }
            LineKind::Meta => {
                let (author, when) = l.text.split_once('\u{1f}').unwrap_or((&l.text, ""));
                let Some(c) = app.log.selected() else { return Line::default() };
                let mut spans = vec![Span::styled(format!("  {}  ", c.short), Style::new().fg(sync_color(c.sync)))];
                spans.extend(tag_spans(app, &c.id));
                spans.extend([
                    Span::styled(author, Style::new().fg(theme::author_color(author))),
                    Span::styled(format!("  {when}"), Style::new().fg(TX2)),
                ]);
                Line::from(spans)
            }
            LineKind::Check => {
                let (depth, state) = (l.file / 8, State::from_u32((l.file % 8) as u32));
                let (name, extra) = l.text.split_once('\u{1f}').unwrap_or((&l.text, ""));
                let fg = match (depth, state) {
                    (_, State::Skipped | State::Cancelled) => TX3,
                    (2, State::Failure) => RED,
                    (2, _) => TX2,
                    _ => TX,
                };
                let style = Style::new().fg(fg).add_modifier(if depth == 0 { Modifier::BOLD } else { Modifier::empty() });
                let took = ci::duration(l.old.unwrap_or(0) as i64, l.new.unwrap_or(0) as i64);
                Line::from(vec![
                    Span::raw(" ".repeat(2 + depth * 4)),
                    state_glyph(state),
                    Span::raw(" "),
                    Span::styled(name, style),
                    Span::styled(format!("  {took:>6}"), Style::new().fg(TX2)),
                    Span::styled(if extra.is_empty() { String::new() } else { format!("  {extra}") }, Style::new().fg(TX2)),
                ])
            }
            LineKind::Branch => branch_header(app),
            LineKind::LogRow => match app.branch_log.get(l.file) {
                Some(c) => branch_row(app, c, app.branch_graph.rows.get(l.file), area.width as usize, &cols),
                None => Line::default(),
            },
            LineKind::Subject => Line::styled(l.text.as_str(), Style::new().fg(TX).add_modifier(Modifier::BOLD)),
            LineKind::Stat => {
                let (a, d) = (l.old.unwrap_or(0), l.new.unwrap_or(0));
                let total = l.file == usize::MAX;
                let mut spans = vec![
                    Span::styled(l.text.as_str(), Style::new().fg(if total { TX2 } else { TX })),
                    Span::styled(format!("  {:>w$}", format!("+{a}"), w = stats.add_width), Style::new().fg(GREEN)),
                    Span::styled(format!(" {:<w$}", format!("-{d}"), w = stats.del_width), Style::new().fg(RED)),
                ];
                if !total {
                    let used = l.text.chars().count() + 3 + stats.add_width + stats.del_width + 2;
                    let room = (area.width as usize).saturating_sub(used + 2).max(1) as u32;
                    let room = room.min(60);
                    let scale = |n: u32| (n * room).div_ceil(stats.most);
                    spans.push(Span::raw("  "));
                    spans.push(Span::styled("━".repeat(scale(a) as usize), Style::new().fg(GREEN)));
                    spans.push(Span::styled("━".repeat(scale(d) as usize), Style::new().fg(RED)));
                }
                Line::from(spans)
            }
            LineKind::Info | LineKind::Hunk => Line::styled(l.text.as_str(), Style::new().fg(TX2)),
            LineKind::Context | LineKind::Add | LineKind::Del => {
                let (sign, fg, bg, word_bg) = match l.kind {
                    LineKind::Add => ("+", GREEN, ADD_BG, ADD_WORD_BG),
                    LineKind::Del => ("-", RED, DEL_BG, DEL_WORD_BG),
                    _ => (" ", TX, PANEL, PANEL),
                };
                let mut spans = vec![
                    Span::styled(format!("{} {} ", num(l.old), num(l.new)), Style::new().fg(TX2)),
                    Span::styled(sign, Style::new().fg(fg)),
                ];
                let found = match (&app.search, app.view) {
                    (Some(s), View::Status) => crate::search::find(&l.text, &s.term),
                    _ => Vec::new(),
                };
                spans.extend(code_spans(&l.text, app.line_highlights(l).unwrap_or_default(), l.emph.as_ref(), word_bg, &found));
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
    found: &[std::ops::Range<usize>],
) -> Vec<Span<'a>> {
    let mut cuts = vec![0, text.len()];
    for r in found {
        cuts.extend([r.start, r.end]);
    }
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
            let style = if found.iter().any(|r| r.start <= start && end <= r.end) { style.fg(BLACK).bg(YELLOW) } else { style };
            let piece = &text[start..end];
            if piece.contains('\t') { Span::styled(piece.replace('\t', "    "), style) } else { Span::styled(piece, style) }
        })
        .collect()
}

fn search_line(app: &App) -> Line<'static> {
    let Some(s) = &app.search else { return Line::default() };
    let mut spans = vec![Span::styled(" /", Style::new().fg(CYAN)), Span::styled(s.term.clone(), Style::new().fg(TX))];
    if s.typing {
        spans.push(Span::styled("▏", Style::new().fg(CYAN)));
    }
    let status = match (s.pending(), &s.hits) {
        (true, _) => format!("  {}", spinner()),
        (_, Some(h)) if h.len() == 1 => "  1 file".into(),
        (_, Some(h)) => format!("  {} files", h.len()),
        _ => String::new(),
    };
    spans.push(Span::styled(status, Style::new().fg(TX2)));
    let keys: &[(&str, &str)] = if s.typing { &[("enter", "keep"), ("esc", "cancel")] } else { &[("n/N", "next match"), ("/", "new search"), ("esc", "clear")] };
    spans.push(Span::raw("  "));
    spans.extend(hint_spans(keys));
    Line::from(spans)
}

fn hint_spans(hints: &[(&str, &str)]) -> Vec<Span<'static>> {
    hints
        .iter()
        .flat_map(|(key, action)| {
            [Span::styled(format!(" {key} "), Style::new().fg(CYAN)), Span::styled(format!("{action} "), Style::new().fg(TX))]
        })
        .collect()
}

pub fn draw_popup(f: &mut Frame, popup: &Popup, error: Option<&str>, screen: Rect) {
    let width = 64.min(screen.width.saturating_sub(4));
    let inner = width.saturating_sub(4) as usize;
    let (title, hints): (&str, &[(&str, &str)]) = match popup {
        Popup::Menu { title, .. } => (title, &[("enter", "select"), ("esc", "cancel")]),
        Popup::Input { title, .. } => (title, &[("enter", "confirm"), ("esc", "cancel")]),
    };
    let mut lines = vec![Line::styled(format!("  {title}"), Style::new().fg(TX2)), Line::raw("")];
    let mut cursor = None;
    match popup {
        Popup::Menu { items, sel, .. } => {
            for (i, item) in items.iter().enumerate() {
                let line = Line::from(vec![
                    Span::styled(format!("  {}  ", item.key), Style::new().fg(ORANGE)),
                    Span::styled(item.label.clone(), Style::new().fg(TX)),
                ]);
                lines.push(if i == *sel { line.style(Style::new().bg(UI)) } else { line });
            }
        }
        Popup::Input { text, .. } => {
            let skip = text.chars().count().saturating_sub(inner);
            let shown: String = text.chars().skip(skip).collect();
            cursor = Some((2 + shown.chars().count() as u16, lines.len() as u16));
            lines.push(Line::styled(format!("  {shown}"), Style::new().fg(TX)));
        }
    }
    lines.push(Line::raw(""));
    lines.push(match error {
        Some(e) => Line::styled(format!("  {e}"), Style::new().fg(RED)),
        None => Line::from([vec![Span::raw(" ")], hint_spans(hints)].concat()),
    });
    let height = (lines.len() as u16 + 2).min(screen.height);
    let area = Rect {
        x: screen.x + screen.width.saturating_sub(width) / 2,
        y: screen.y + screen.height.saturating_sub(height) / 3,
        width,
        height,
    };
    f.render_widget(Clear, area);
    f.render_widget(Paragraph::new("").style(Style::new().bg(UI_FAINT)), area);
    let body = Rect { y: area.y + 1, height: area.height.saturating_sub(1), ..area };
    f.render_widget(Paragraph::new(lines).style(Style::new().bg(UI_FAINT)), body);
    if let Some((x, y)) = cursor {
        f.set_cursor_position((body.x + x, body.y + y));
    }
}

fn draw_hints(f: &mut Frame, app: &App, area: Rect) {
    let track = app.branches.iter().find(|b| b.current).map_or(String::new(), |b| track_text(b.track));
    let pushing = if app.pushing.is_some() { format!(" {} pushing", spinner()) } else { String::new() };
    let right = Line::styled(format!(" {}@{}{track}{pushing} ", app.name, app.branch), Style::new().fg(TX2));
    let left = match (&app.error, &app.job) {
        (None, None) if app.search.is_some() => search_line(app),
        (_, Some((job, _))) => Line::styled(format!(" {} {job} ", spinner()), Style::new().fg(TX2)),
        (Some(e), _) => Line::styled(format!(" {e} "), Style::new().fg(RED)),
        (None, _) if app.focus == Focus::Diff => Line::from(hint_spans(&diff_keys(app.view))),
        (None, _) => Line::from(hint_spans(keys(app))),
    };
    let right_width = right.width() as u16;
    let [l, _, r] =
        Layout::horizontal([Constraint::Fill(1), Constraint::Length(2), Constraint::Length(right_width)]).areas(area);
    let l = Rect { x: l.x + 1, width: (left.width() as u16).min(l.width.saturating_sub(1)), ..l };
    f.render_widget(Paragraph::new(left).style(Style::new().bg(UI_FAINT)), l);
    f.render_widget(Paragraph::new(right).style(Style::new().bg(UI_FAINT)), r);
}

fn diff_keys(view: View) -> [(&'static str, &'static str); 4] {
    let back = match view {
        View::Status => "1",
        View::Branches => "2",
        View::Log => "3",
        View::Actions => "4",
    };
    [("j/k", "scroll"), ("ctrl-d/u", "page"), (back, "back to list"), ("q", "quit")]
}

fn keys(app: &App) -> &'static [(&'static str, &'static str)] {
    match (app.view, app.log.open.is_some()) {
        (View::Status, _) => &[
            ("space", "stage"),
            ("a", "all"),
            ("c", "commit"),
            ("d", "discard"),
            ("/", "grep"),
            ("p", "pull"),
            ("P", "push"),
            ("tab", "panel"),
            ("0", "diff"),
            ("q", "quit"),
        ],
        (View::Branches, _) => &[("space", "checkout"), ("p", "pull"), ("P", "push"), ("tab", "panel"), ("0", "diff"), ("q", "quit")],
        (View::Log, false) => &[("enter", "files"), ("r", "reword"), ("o", "checks on github"), ("p", "pull"), ("P", "push"), ("tab", "panel"), ("0", "diff"), ("q", "quit")],
        (View::Log, true) => &[("esc", "commits"), ("tab", "panel"), ("0", "diff"), ("q", "quit")],
        (View::Actions, _) => &[("enter", "jobs"), ("o", "open on github"), ("r", "refresh"), ("tab", "panel"), ("0", "diff"), ("q", "quit")],
    }
}

fn track_text(track: Option<(usize, usize)>) -> String {
    let Some((ahead, behind)) = track else { return String::new() };
    match (ahead, behind) {
        (0, 0) => String::new(),
        (a, 0) => format!(" ↑{a}"),
        (0, b) => format!(" ↓{b}"),
        (a, b) => format!(" ↑{a}↓{b}"),
    }
}

fn draw_clean(f: &mut Frame, app: &App, area: Rect) {
    let mut lines = match app.cat.as_ref().and_then(|c| c.milk) {
        Some(start) => milk_cat(start.elapsed().as_millis()),
        None => sleepy_cat(millis()),
    };
    lines.push(Line::default());
    lines.push(Line::styled(" all clean", Style::new().fg(TX2)));
    let width = 16;
    let height = lines.len() as u16;
    let x = area.x + area.width.saturating_sub(width) / 2;
    let y = area.y + area.height.saturating_sub(height) / 2;
    f.render_widget(Paragraph::new(lines), Rect { x, y, width: width.min(area.width), height: height.min(area.height) });
}

fn sleepy_cat(now: u128) -> Vec<Line<'static>> {
    const CAT: [&str; 4] = [r"  /\_/\   ", r" ( -.- )  ", r" /  ^  \  ", r"(_/   \_)"];
    const ZS: [(usize, &str); 3] = [(2, "         z"), (1, "           z"), (0, "             Z")];
    let tick = (now / 450) as usize;
    let mut lines = vec![Line::default(); 3];
    for (i, &(row, z)) in ZS.iter().enumerate() {
        if i < tick % 5 {
            lines[row] = Line::styled(z, Style::new().fg(if i == 2 { CYAN } else { TX2 }));
        }
    }
    let tail = if tick % 4 < 2 { "~ " } else { "_/" };
    for (i, row) in CAT.iter().enumerate() {
        let mut spans = vec![Span::styled(*row, Style::new().fg(TX))];
        if i == CAT.len() - 1 {
            spans.push(Span::styled(tail, Style::new().fg(TX)));
        }
        lines.push(Line::from(spans));
    }
    lines
}

fn milk_cat(elapsed: u128) -> Vec<Line<'static>> {
    let milk = 3 - (elapsed * 4 / MILK.as_millis()).min(3) as usize;
    let lapping = milk > 0 && (elapsed / 450) % 3 == 2;
    let cat = Style::new().fg(TX);
    let mut lines = vec![Line::default(); 3];
    lines.push(Line::from(vec![
        Span::styled(r"  /\_/\   ", cat),
        Span::styled(if lapping { "lap" } else { "" }, Style::new().fg(CYAN)),
    ]));
    lines.push(Line::styled(if lapping { r" ( -w- )" } else { r" ( ^.^ )" }, cat));
    lines.push(Line::from(vec![
        Span::styled(r" /  ^  \ .", cat),
        Span::styled(format!("{:<3}", "~".repeat(milk)), Style::new().fg(TX)),
        Span::styled(".", cat),
    ]));
    lines.push(Line::styled(r"(_/   \_)\___/", cat));
    lines
}

fn millis() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

fn spinner() -> &'static str {
    const FRAMES: [&str; 4] = ["●∙∙", "∙●∙", "∙∙●", "∙●∙"];
    FRAMES[(millis() / 180) as usize % FRAMES.len()]
}

fn pulse() -> char {
    if (millis() / 360).is_multiple_of(2) { '●' } else { '∙' }
}

struct StatWidths {
    add_width: usize,
    del_width: usize,
    most: u32,
}

impl StatWidths {
    fn of(lines: &[crate::diff::DiffLine]) -> Self {
        let stats: Vec<(u32, u32)> = lines
            .iter()
            .take_while(|l| l.kind != LineKind::File)
            .filter(|l| l.kind == LineKind::Stat)
            .map(|l| (l.old.unwrap_or(0), l.new.unwrap_or(0)))
            .collect();
        StatWidths {
            add_width: stats.iter().map(|s| s.0.to_string().len() + 1).max().unwrap_or(0),
            del_width: stats.iter().map(|s| s.1.to_string().len() + 1).max().unwrap_or(0),
            most: stats.iter().filter(|s| s.0 + s.1 > 0).map(|s| s.0 + s.1).max().unwrap_or(1).max(1),
        }
    }
}
