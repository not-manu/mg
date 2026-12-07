use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};

use crate::app::{App, Focus, View, ago};
use crate::diff::LineKind;
use crate::avatar;
use crate::git::{Change, Kind, Sync};
use crate::popup::Popup;
use crate::theme::{self, *};
use crate::tree::{Row, TreeView};

pub fn draw(f: &mut Frame, app: &mut App) {
    let [main, status] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(f.area());
    let widest = app.status.rows.iter().map(row_width).max().unwrap_or(0) as u16;
    let left_width = (widest + 4).clamp(40, (main.width * 2 / 5).max(40));
    let [left, _, diff] =
        Layout::horizontal([Constraint::Length(left_width), Constraint::Length(2), Constraint::Fill(1)]).areas(main);
    app.page = diff.height.saturating_sub(1) as usize;
    let panels: [Rect; 3] = Layout::vertical([Constraint::Fill(2), Constraint::Fill(1), Constraint::Fill(2)]).areas(left);
    for (view, area) in View::ALL.into_iter().zip(panels) {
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
    };
    let bg = if active { UI } else { Color::Reset };
    let mut title = vec![
        Span::raw(" "),
        Span::styled(format!(" {n} "), Style::new().fg(if active { TX2 } else { TX3 }).bg(bg)),
        Span::styled(format!("{name} "), Style::new().fg(if active { TAB } else { TX2 }).bg(bg)),
    ];
    if len > 0 {
        title.push(Span::styled(format!(" {} of {len}", sel + 1), Style::new().fg(TX3)));
    }
    f.render_widget(Paragraph::new(Line::from(title)), Rect { height: 1, ..area });
    let list = Rect { y: area.y + 1, height: area.height.saturating_sub(2), ..area };
    let cursor = match (active, &app.focus) {
        (true, Focus::List) => UI,
        (true, Focus::Diff) => UI_FAINT,
        _ => Color::Reset,
    };
    match view {
        View::Status => draw_tree(f, &app.status, false, cursor, list, "clean"),
        View::Branches => draw_branches(f, app, cursor, list),
        View::Log => match &app.log.open {
            Some(tree) => draw_tree(f, tree, true, cursor, list, "no file changes"),
            None => draw_commits(f, app, cursor, list),
        },
    }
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
            let time = if app.pushing.as_deref() == Some(b.name.as_str()) { "pushing".to_string() } else { ago(b.time) };
            let track = track_text(b.track);
            let room = width.saturating_sub(4 + track.len() + time.len() + 2);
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
            let time = ago(c.time);
            let room = width.saturating_sub(2 + c.short.len() + 4 + time.len() + 2);
            let subject: String = c.subject.chars().take(room).collect();
            let pad = room.saturating_sub(subject.chars().count());
            let hash = match c.sync {
                Sync::Unpushed => RED,
                Sync::Pushed => YELLOW,
                Sync::Merged => GREEN,
            };
            let line = Line::from(vec![
                Span::raw("  "),
                Span::styled(c.short.as_str(), Style::new().fg(hash)),
                Span::raw(" "),
                Span::styled(theme::initials(&c.author), Style::new().fg(theme::author_color(&c.author))),
                Span::raw(" "),
                Span::styled(subject, Style::new().fg(TX)),
                Span::raw(" ".repeat(pad + 1)),
                Span::styled(time, Style::new().fg(TX2)),
            ]);
            if top + i == app.log.sel { line.style(Style::new().bg(cursor)) } else { line }
        })
        .collect();
    f.render_widget(Paragraph::new(lines), area);
}

fn draw_diff(f: &mut Frame, app: &App, area: Rect) {
    let path = app.tree().and_then(|t| t.selected()).map(|r| r.path.as_str()).unwrap_or_default();
    let title = match (app.view, app.log.selected()) {
        (View::Log, Some(commit)) if app.log.open.is_some() => format!("{}  {path}", commit.short),
        (View::Log, _) => String::new(),
        _ => path.to_string(),
    };
    f.render_widget(Paragraph::new(Line::styled(title, Style::new().fg(TX2))), Rect { height: 1, ..area });
    let area = Rect { y: area.y + 1, height: area.height.saturating_sub(1), ..area };
    let num = |n: Option<u32>| n.map_or("    ".to_string(), |n| format!("{n:>4}"));
    let lines: Vec<Line> = app.diff[app.scroll.min(app.diff.len())..]
        .iter()
        .take(area.height as usize)
        .map(|l| match l.kind {
            LineKind::Title => Line::styled(l.text.as_str(), Style::new().fg(TX2).add_modifier(Modifier::BOLD)),
            LineKind::Message => Line::styled(l.text.as_str(), Style::new().fg(TX)),
            LineKind::File | LineKind::Info | LineKind::Hunk => Line::styled(l.text.as_str(), Style::new().fg(TX2)),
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
    if let (View::Log, None, 0, Some(commit)) = (app.view, &app.log.open, app.scroll, app.log.selected()) {
        if let Some(pixels) = app.avatars.get(&commit.email) {
            draw_avatar(f, pixels, area);
        }
    }
}

fn draw_avatar(f: &mut Frame, pixels: &[[u8; 3]], area: Rect) {
    let size = avatar::SIZE as usize;
    let (width, height) = (size as u16, (size / 2) as u16);
    if area.width < width + 40 || area.height < height {
        return;
    }
    let rgb = |p: [u8; 3]| Color::Rgb(p[0], p[1], p[2]);
    let lines: Vec<Line> = (0..size / 2)
        .map(|row| {
            Line::from(
                (0..size)
                    .map(|x| {
                        let (top, bottom) = (pixels[row * 2 * size + x], pixels[(row * 2 + 1) * size + x]);
                        Span::styled("▀", Style::new().fg(rgb(top)).bg(rgb(bottom)))
                    })
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    let spot = Rect { x: area.x + area.width - width - 1, y: area.y, width, height };
    f.render_widget(Clear, spot);
    f.render_widget(Paragraph::new(lines), spot);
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

fn hint_spans(hints: &[(&str, &str)]) -> Vec<Span<'static>> {
    hints
        .iter()
        .flat_map(|(key, action)| {
            [Span::styled(format!(" {key} "), Style::new().fg(TX)), Span::styled(format!("{action} "), Style::new().fg(TX2))]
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
    let pushing = if app.pushing.is_some() { " pushing" } else { "" };
    let right = format!("{}@{}{track}{pushing} ", app.name, app.branch);
    let hints: &[(&str, &str)] = match (app.view, app.log.open.is_some()) {
        (View::Status, _) => &[("space", "stage"), ("a", "all"), ("c", "commit"), ("d", "discard"), ("p", "pull"), ("P", "push"), ("tab", "panel"), ("0", "diff"), ("q", "quit")],
        (View::Branches, _) => &[("space", "checkout"), ("tab", "panel"), ("0", "diff"), ("q", "quit")],
        (View::Log, false) => &[("enter", "files"), ("tab", "panel"), ("0", "diff"), ("q", "quit")],
        (View::Log, true) => &[("esc", "commits"), ("tab", "panel"), ("0", "diff"), ("q", "quit")],
    };
    let left = match (&app.error, &app.job) {
        (_, Some((job, _))) => Line::styled(format!(" {job}..."), Style::new().fg(TX2)),
        (Some(e), _) => Line::styled(format!(" {e}"), Style::new().fg(RED)),
        (None, _) => Line::from(hint_spans(hints)),
    };
    let [l, r] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(right.len() as u16)]).areas(area);
    f.render_widget(Paragraph::new(left), l);
    f.render_widget(Paragraph::new(Line::styled(right, Style::new().fg(TX2))), r);
}

fn track_text(track: Option<(usize, usize)>) -> String {
    let Some((ahead, behind)) = track else { return String::new() };
    let mut out = String::new();
    if ahead > 0 {
        out += &format!(" ^{ahead}");
    }
    if behind > 0 {
        out += &format!(" v{behind}");
    }
    out
}
