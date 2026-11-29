use crate::scan::Confidence;
use crate::tui::{Focus, Modal, Ui};
use crate::util;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Padding, Paragraph, Wrap};
use ratatui::Frame;

const AMBER: Color = Color::Rgb(232, 168, 88);
const AMBER_DIM: Color = Color::Rgb(150, 106, 56);
const TEXT: Color = Color::Rgb(214, 208, 198);
const DIM: Color = Color::Rgb(126, 118, 108);
const FAINT: Color = Color::Rgb(70, 64, 58);
const GOOD: Color = Color::Rgb(126, 178, 122);
const BAD: Color = Color::Rgb(214, 106, 92);
const BG: Color = Color::Rgb(20, 18, 16);
const PANEL: Color = Color::Rgb(28, 25, 22);

fn base() -> Style {
    Style::default().fg(TEXT).bg(BG)
}

fn panel_block(title: &str, focused: bool) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(if focused { AMBER } else { FAINT }))
        .title(Line::from(Span::styled(
            format!(" {} ", title),
            Style::default()
                .fg(if focused { AMBER } else { DIM })
                .add_modifier(Modifier::BOLD),
        )))
        .style(base())
}

pub fn draw(f: &mut Frame, ui: &mut Ui) {
    let area = f.area();
    f.render_widget(Block::default().style(base()), area);

    if area.width < 60 || area.height < 16 {
        f.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled("Prune", Style::default().fg(AMBER).add_modifier(Modifier::BOLD))),
                Line::from("This window is too small."),
                Line::from("Resize it to at least 60 by 16."),
            ])
            .style(base())
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true }),
            area,
        );
        return;
    }

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Min(6),
            Constraint::Length(if ui.error || !ui.status.is_empty() { 2 } else { 1 }),
        ])
        .split(area);

    draw_header(f, ui, rows[0]);
    let wide = area.width >= 104;
    if wide {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
            .split(rows[1]);
        draw_list(f, ui, cols[0]);
        draw_side(f, ui, cols[1]);
    } else {
        draw_list(f, ui, rows[1]);
    }
    draw_footer(f, ui, rows[2]);

    match &ui.modal {
        Some(Modal::Progress { .. }) | Some(Modal::Confirm { .. }) | Some(Modal::Leftovers { .. })
        | Some(Modal::Menu { .. }) | Some(Modal::Message { .. }) | Some(Modal::Help { .. }) => {
            draw_modal(f, ui, area);
        }
        None => {}
    }
}

fn draw_header(f: &mut Frame, ui: &Ui, area: Rect) {
    let title = Line::from(vec![
        Span::styled(" PRUNE", Style::default().fg(AMBER).add_modifier(Modifier::BOLD)),
        Span::styled("  Uninstall cleanly. Leave nothing behind.", Style::default().fg(DIM)),
    ]);
    let right = if ui.loading {
        " reading programs ".to_string()
    } else {
        format!(
            " {} shown / {} installed  {}  {} ",
            ui.view.len(),
            ui.apps.len(),
            ui.filter.label(),
            ui.sort.label()
        )
    };
    let mut left = vec![title];
    let query = if ui.query.is_empty() {
        Span::styled(
            "/  search by name or publisher",
            Style::default().fg(FAINT).add_modifier(Modifier::ITALIC),
        )
    } else {
        Span::styled(
            format!("/ {}", ui.query),
            Style::default().fg(if ui.searching { AMBER } else { TEXT }),
        )
    };
    left.push(Line::from(query));
    f.render_widget(Paragraph::new(left).style(base()), area);
    if area.width > right.chars().count() as u16 + 24 {
        f.render_widget(
            Paragraph::new(right)
                .style(Style::default().fg(DIM).bg(BG))
                .alignment(Alignment::Right),
            area,
        );
    }
}

fn draw_list(f: &mut Frame, ui: &mut Ui, area: Rect) {
    let focused = ui.focus == Focus::List && ui.modal.is_none();
    let block = panel_block("Programs", focused);
    let inner = block.inner(area);
    f.render_widget(block, area);
    ui.list_area = inner;
    if inner.width < 10 || inner.height < 2 {
        return;
    }

    let show_version = inner.width >= 92;
    let show_source = inner.width >= 74;
    let show_size = inner.width >= 84;
    let mut fixed = 4u16;
    if show_version {
        fixed += 10;
    }
    if show_source {
        fixed += 9;
    }
    if show_size {
        fixed += 9;
    }
    let name_w = inner.width.saturating_sub(fixed).max(8) as usize;

    let header = format!(
        "  {:<name_w$}{}{}{}",
        "NAME",
        if show_version { "  VERSION   " } else { "" },
        if show_source { " SOURCE   " } else { "" },
        if show_size { "     SIZE" } else { "" },
    );
    let visible = inner.height.saturating_sub(1) as usize;
    let sel = ui.sel.min(ui.view.len().saturating_sub(1));
    let start = if ui.view.len() <= visible {
        0
    } else {
        let half = visible / 3;
        sel.saturating_sub(half)
            .min(ui.view.len().saturating_sub(visible))
    };
    ui.list_offset = start;

    let mut lines: Vec<Line> = Vec::with_capacity(visible + 1);
    lines.push(Line::from(Span::styled(
        util::truncate(&header, inner.width as usize),
        Style::default().fg(FAINT).add_modifier(Modifier::BOLD),
    )));
    if ui.view.is_empty() {
        lines.push(Line::from(Span::styled(
            if ui.loading {
                "  Reading the registry and other install sources..."
            } else {
                "  Nothing matches. Press Esc to clear the search."
            },
            Style::default().fg(DIM).add_modifier(Modifier::ITALIC),
        )));
    }

    for row in start..ui.view.len().min(start + visible) {
        let app = &ui.apps[ui.view[row]];
        let marked = ui.marks.contains(&app.id);
        let is_sel = row == sel;
        let mut name = app.name.clone();
        if app.is_orphan() {
            name.push_str("  !");
        }
        let mut line = format!(
            "{} {:<name_w$}",
            if marked {
                "x"
            } else if is_sel {
                ">"
            } else {
                " "
            },
            util::truncate(&name, name_w),
        );
        if show_version {
            line.push_str(&format!(
                "  {:<10}",
                util::truncate(app.version.as_deref().unwrap_or("—"), 10)
            ));
        }
        if show_source {
            line.push_str(&format!(" {:<8}", app.source.label()));
        }
        if show_size {
            line.push_str(&format!(" {:>8}", app.size_display()));
        }
        let style = if is_sel {
            Style::default().fg(BG).bg(AMBER).add_modifier(Modifier::BOLD)
        } else if marked {
            Style::default().fg(AMBER)
        } else if app.is_orphan() {
            Style::default().fg(Color::Rgb(196, 150, 126))
        } else {
            base()
        };
        lines.push(Line::from(Span::styled(
            util::truncate(&line, inner.width as usize),
            style,
        )));
    }

    f.render_widget(Paragraph::new(lines).style(base()), inner);
}

fn draw_side(f: &mut Frame, ui: &Ui, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(area);
    draw_detail(f, ui, rows[0]);
    draw_actions(f, ui, rows[1]);
}

fn draw_detail(f: &mut Frame, ui: &Ui, area: Rect) {
    let block = panel_block("Details", false);
    let inner = block.inner(area);
    f.render_widget(block, area);
    let Some(app) = ui.selected_app() else {
        f.render_widget(
            Paragraph::new("Select a program to see what Prune knows about it.")
                .style(Style::default().fg(DIM).add_modifier(Modifier::ITALIC))
                .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    };
    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(Span::styled(
        app.name.clone(),
        Style::default().fg(AMBER).add_modifier(Modifier::BOLD),
    )));
    if let Some(p) = &app.publisher {
        lines.push(Line::from(Span::styled(p.clone(), Style::default().fg(DIM))));
    }
    lines.push(Line::from(""));
    let field = |k: &'static str, v: String| {
        Line::from(vec![
            Span::styled(format!("{:<13}", k), Style::default().fg(DIM)),
            Span::styled(v, Style::default().fg(TEXT)),
        ])
    };
    lines.push(field("Version", app.version.clone().unwrap_or_else(|| "—".into())));
    lines.push(field("Installed", app.install_date_display()));
    lines.push(field("Size", app.size_display()));
    lines.push(field("Source", app.source.label().to_string()));
    lines.push(field("Installer", app.installer.label().to_string()));
    lines.push(field(
        "Uninstaller",
        if app.has_uninstaller() { "registered".into() } else { "none".into() },
    ));
    if let Some(loc) = &app.install_location {
        lines.push(field("Location", util::truncate(loc, inner.width.saturating_sub(16) as usize)));
    }
    let issues = app.issues();
    if !issues.is_empty() {
        lines.push(Line::from(""));
        for i in issues {
            lines.push(Line::from(Span::styled(
                format!("! {}", i),
                Style::default().fg(BAD),
            )));
        }
    }
    let max = inner.height as usize;
    if lines.len() > max {
        lines.truncate(max.max(1));
    }
    f.render_widget(Paragraph::new(lines).style(base()), inner);
}

fn draw_actions(f: &mut Frame, ui: &Ui, area: Rect) {
    let focused = ui.focus == Focus::Actions && ui.modal.is_none();
    let block = panel_block("Actions", focused);
    let inner = block.inner(area);
    f.render_widget(block, area);
    let actions = ui.actions();
    let mut lines = Vec::new();
    for (i, a) in actions.iter().enumerate() {
        let selected = focused && i == ui.action;
        let style = if selected {
            Style::default().fg(BG).bg(AMBER)
        } else if a.enabled {
            base()
        } else {
            Style::default().fg(FAINT)
        };
        let line = format!(" {:<24} {}", util::truncate(a.label, 24), a.hint);
        lines.push(Line::from(Span::styled(
            util::truncate(&line, inner.width as usize),
            style,
        )));
    }
    lines.truncate(inner.height as usize);
    f.render_widget(Paragraph::new(lines).style(base()), inner);
}

fn draw_footer(f: &mut Frame, ui: &Ui, area: Rect) {
    let hint = if ui.searching {
        "typing searches   Enter keep filter   Esc clear"
    } else if ui.focus == Focus::Actions {
        "↑↓ choose action   Enter run   Tab back to the list"
    } else {
        "↑↓ move   / search   Tab panes   u uninstall   F force   s scan   b batch   q quarantine   ? help"
    };
    let keys = Line::from(Span::styled(
        util::truncate(hint, area.width as usize),
        Style::default().fg(DIM),
    ));
    let mut lines = vec![keys];
    if ui.error || !ui.status.is_empty() {
        lines.push(Line::from(Span::styled(
            format!(" {}", util::truncate(&ui.status, area.width.saturating_sub(2) as usize)),
            Style::default().fg(if ui.error { BAD } else { GOOD }),
        )));
    }
    f.render_widget(Paragraph::new(lines).style(base()), area);
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let w = width.min(area.width.saturating_sub(2)).max(20);
    let h = height.min(area.height.saturating_sub(2)).max(5);
    Rect {
        x: area.x + (area.width.saturating_sub(w)) / 2,
        y: area.y + (area.height.saturating_sub(h)) / 2,
        width: w,
        height: h,
    }
}

fn draw_modal(f: &mut Frame, ui: &Ui, area: Rect) {
    let Some(modal) = &ui.modal else { return };
    match modal {
        Modal::Progress { title, log, done, .. } => {
            let h = (log.len() as u16 + 6).min(area.height.saturating_sub(4));
            let rect = centered(area, 66, h);
            f.render_widget(Clear, rect);
            let block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(AMBER))
                .title(Span::styled(
                    format!(" {} ", util::truncate(title, 58)),
                    Style::default().fg(AMBER).add_modifier(Modifier::BOLD),
                ))
                .style(base());
            let inner = block.inner(rect);
            f.render_widget(block, rect);
            let mut lines: Vec<Line> = log
                .iter()
                .map(|l| Line::from(Span::styled(format!("  {}", util::truncate(l, 58)), Style::default().fg(DIM))))
                .collect();
            if !done {
                let dots = ["   ", ".  ", ".. ", "..."][ui.tick / 4 % 4];
                lines.push(Line::from(Span::styled(
                    format!("  working{}", dots),
                    Style::default().fg(AMBER),
                )));
            }
            f.render_widget(Paragraph::new(lines).style(base()), inner);
        }
        Modal::Confirm { title, body, danger, .. } => {
            let rect = centered(area, 74, body.len() as u16 + 6);
            f.render_widget(Clear, rect);
            let accent = if *danger { BAD } else { AMBER };
            let block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(accent))
                .title(Span::styled(
                    format!(" {} ", util::truncate(title, 64)),
                    Style::default().fg(accent).add_modifier(Modifier::BOLD),
                ))
                .style(base())
                .padding(Padding::horizontal(1));
            let inner = block.inner(rect);
            f.render_widget(block, rect);
            let mut lines: Vec<Line> = body
                .iter()
                .map(|l| Line::from(Span::styled(util::truncate(l, 68), Style::default().fg(TEXT))))
                .collect();
            lines.push(Line::from(""));
            lines.push(Line::from(vec![
                Span::styled("  Enter / y  confirm", Style::default().fg(accent).add_modifier(Modifier::BOLD)),
                Span::styled("        Esc / n  cancel", Style::default().fg(DIM)),
            ]));
            f.render_widget(Paragraph::new(lines).style(base()).wrap(Wrap { trim: false }), inner);
        }
        Modal::Leftovers {
            items,
            cursor,
            permanent,
            app_name,
            action,
            ..
        } => {
            let rect = centered(area, 96, (area.height * 3 / 4).max(12));
            f.render_widget(Clear, rect);
            let chosen = items
                .iter()
                .filter(|i| i.selected && i.confidence != Confidence::Weak)
                .count();
            let total: u64 = items
                .iter()
                .filter(|i| i.selected && i.confidence != Confidence::Weak)
                .map(|i| i.size)
                .sum();
            let block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(AMBER))
                .title(Span::styled(
                    format!(
                        " Leftovers from {} — {} of {} selected ({}) ",
                        util::truncate(app_name, 32),
                        chosen,
                        items.len(),
                        util::human_size(total)
                    ),
                    Style::default().fg(AMBER).add_modifier(Modifier::BOLD),
                ))
                .style(base());
            let inner = block.inner(rect);
            f.render_widget(block, rect);
            if inner.height < 3 {
                return;
            }
            let visible = inner.height.saturating_sub(2) as usize;
            let start = if *cursor >= visible {
                cursor + 1 - visible
            } else {
                0
            };
            let mut lines: Vec<Line> = Vec::new();
            lines.push(Line::from(vec![
                Span::styled("  [ ]  ", Style::default().fg(DIM)),
                Span::styled("TYPE  ", Style::default().fg(FAINT)),
                Span::styled("WHAT IT IS / WHERE IT IS", Style::default().fg(FAINT)),
                Span::styled("  SIZE", Style::default().fg(FAINT)),
            ]));
            for (i, item) in items.iter().enumerate().skip(start).take(visible) {
                let selected = i == *cursor;
                let locked = item.confidence == Confidence::Weak;
                let box_ = if locked {
                    "[~]"
                } else if item.selected {
                    "[x]"
                } else {
                    "[ ]"
                };
                let mut text = format!(
                    "{}  {}  {}",
                    box_,
                    item.kind.tag(),
                    util::truncate(&item.path, inner.width.saturating_sub(22) as usize)
                );
                text.push_str(&format!("  {:>8}", util::human_size(item.size)));
                let style = if selected {
                    Style::default().fg(BG).bg(AMBER).add_modifier(Modifier::BOLD)
                } else if locked {
                    Style::default().fg(FAINT)
                } else if item.selected {
                    Style::default().fg(TEXT)
                } else {
                    Style::default().fg(DIM)
                };
                lines.push(Line::from(Span::styled(util::truncate(&text, inner.width as usize), style)));
                let ev = format!(
                    "        {} · {}{}",
                    item.evidence,
                    item.confidence.label(),
                    if item.note.is_empty() {
                        String::new()
                    } else {
                        format!(" · {}", item.note)
                    }
                );
                lines.push(Line::from(Span::styled(
                    util::truncate(&ev, inner.width as usize),
                    Style::default().fg(FAINT),
                )));
            }
            let foot = format!(
                " space toggle   a all   n none   p {}   Enter remove   Esc cancel",
                if *permanent { "keep copies (off)" } else { "keep copies (on)" }
            );
            if lines.len() + 2 < inner.height as usize {
                lines.push(Line::from(Span::styled(foot, Style::default().fg(DIM))));
            }
            if *action == crate::ops::Action::ForceRemove {
                lines.push(Line::from(Span::styled(
                    " Forced removal also stops processes running from this folder.",
                    Style::default().fg(BAD),
                )));
            }
            f.render_widget(Paragraph::new(lines).style(base()), inner);
        }
        Modal::Menu { title, items, cursor, filter, .. } => {
            let rect = centered(area, 84, (items.len() as u16 + 6).min(area.height.saturating_sub(4)));
            f.render_widget(Clear, rect);
            let block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(AMBER))
                .title(Span::styled(
                    format!(" {} ", util::truncate(title, 74)),
                    Style::default().fg(AMBER).add_modifier(Modifier::BOLD),
                ))
                .style(base());
            let inner = block.inner(rect);
            f.render_widget(block, rect);
            let mut lines: Vec<Line> = Vec::new();
            if !filter.is_empty() {
                lines.push(Line::from(Span::styled(
                    format!("  search: {}", filter),
                    Style::default().fg(AMBER),
                )));
            }
            let visible = inner.height.saturating_sub(2) as usize;
            let start = if *cursor >= visible { cursor + 1 - visible } else { 0 };
            for (i, item) in items.iter().enumerate().skip(start).take(visible) {
                let selected = i == *cursor;
                let style = if selected {
                    Style::default().fg(BG).bg(AMBER)
                } else if item.danger {
                    Style::default().fg(BAD)
                } else {
                    base()
                };
                lines.push(Line::from(Span::styled(
                    util::truncate(&format!("  {}", item.label), inner.width as usize),
                    style,
                )));
                if !item.detail.is_empty() {
                    lines.push(Line::from(Span::styled(
                        util::truncate(&format!("      {}", item.detail), inner.width as usize),
                        Style::default().fg(FAINT),
                    )));
                }
            }
            lines.push(Line::from(Span::styled(
                "  Enter choose   Esc close",
                Style::default().fg(DIM),
            )));
            f.render_widget(Paragraph::new(lines).style(base()), inner);
        }
        Modal::Message { title, body, error, scroll } => {
            let rect = centered(area, 76, body.len() as u16 + 6);
            f.render_widget(Clear, rect);
            let accent = if *error { BAD } else { GOOD };
            let block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(accent))
                .title(Span::styled(
                    format!(" {} ", util::truncate(title, 66)),
                    Style::default().fg(accent).add_modifier(Modifier::BOLD),
                ))
                .style(base());
            let inner = block.inner(rect);
            f.render_widget(block, rect);
            let mut lines: Vec<Line> = body
                .iter()
                .skip(*scroll as usize)
                .map(|l| Line::from(Span::styled(util::truncate(l, 70), Style::default().fg(TEXT))))
                .collect();
            lines.push(Line::from(Span::styled("  Enter / Esc close", Style::default().fg(DIM))));
            f.render_widget(Paragraph::new(lines).style(base()).wrap(Wrap { trim: false }), inner);
        }
        Modal::Help { .. } => {
            let rect = centered(area, 86, (area.height * 4 / 5).max(14));
            f.render_widget(Clear, rect);
            let block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(AMBER))
                .title(Span::styled(
                    " Prune help ",
                    Style::default().fg(AMBER).add_modifier(Modifier::BOLD),
                ))
                .style(base());
            let inner = block.inner(rect);
            f.render_widget(block, rect);
            let help: Vec<(&str, &str)> = vec![
                ("Type", "Search names and publishers as you type"),
                ("/", "Start or restart a search"),
                ("Esc", "Clear the search, then leave the search box"),
                ("↑ ↓ / j k", "Move through the list"),
                ("PgUp / PgDn", "Jump a screen at a time"),
                ("Home / End", "Jump to the first or last program"),
                ("Tab", "Switch between the list and the actions pane"),
                ("Space", "Mark a program for batch work"),
                ("f", "Cycle filters: all, desktop, store, packages, orphans"),
                ("t", "Cycle sorting: name, size, date, publisher"),
                ("u / Enter", "Run the program's own uninstaller"),
                ("F", "Forced removal: find and confirm leftovers by hand"),
                ("s", "Scan for leftover files, folders, shortcuts and keys"),
                ("o", "Open the install folder in Explorer"),
                ("d", "Remove a broken uninstall entry from the registry"),
                ("b", "Uninstall every marked program in turn"),
                ("q", "Quarantine: restore or delete removed items"),
                ("i", "Activity history"),
                ("Ctrl+P", "Command palette"),
                ("Mouse", "Wheel scrolls; click selects"),
                ("F5", "Rescan installed programs"),
                ("?", "This help"),
                ("q / Ctrl+Q", "Quit"),            ];
            let mut lines = Vec::new();
            for (k, v) in help {
                lines.push(Line::from(vec![
                    Span::styled(format!("  {:<14}", k), Style::default().fg(AMBER)),
                    Span::styled(v, Style::default().fg(TEXT)),
                ]));
            }
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "  Prune never deletes without showing you the exact list first.",
                Style::default().fg(GOOD),
            )));
            lines.push(Line::from(Span::styled(
                "  Removed items are copied to quarantine and can be restored.",
                Style::default().fg(GOOD),
            )));
            lines.push(Line::from(Span::styled(
                "  Esc close help",
                Style::default().fg(DIM),
            )));
            f.render_widget(Paragraph::new(lines).style(base()), inner);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{App, Source};
    use crate::ops::Action;
    use crate::scan::{Confidence, ItemKind, Leftover};
    use crate::tui::Ui;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn screen(term: &Terminal<TestBackend>) -> String {
        let b = term.backend().buffer();
        let a = b.area();
        let mut out = String::new();
        for y in a.y..a.y + a.height {
            for x in a.x..a.x + a.width {
                out.push_str(b[(x, y)].symbol());
            }
            out.push('\n');
        }
        out
    }

    fn sample_ui() -> Ui {
        let mut ui = Ui::new();
        ui.modal = None;
        ui.loading = false;
        let mut a = App::new("Sample Program".into(), Source::Registry);
        a.version = Some("2.5".into());
        a.publisher = Some("Sample Corp".into());
        a.install_location = Some(r"C:\Users\Example\AppData\Local\Programs\Sample".into());
        a.uninstall_string = Some(r"C:\Program Files\Sample\unins000.exe".into());
        a.size_bytes = Some(5 * 1024 * 1024);
        ui.apps.push(a);
        let mut b = App::new("Broken Thing".into(), Source::Registry);
        b.install_location = Some(r"C:\Gone\Broken".into());
        ui.apps.push(b);
        ui.rebuild();
        ui
    }

    #[test]
    fn draws_list_and_details() {
        let mut term = Terminal::new(TestBackend::new(120, 40)).unwrap();
        let mut ui = sample_ui();
        ui.sel = ui
            .view
            .iter()
            .position(|i| ui.apps[*i].name == "Sample Program")
            .unwrap();
        term.draw(|f| draw(f, &mut ui)).unwrap();
        let text = screen(&term);
        assert!(text.contains("PRUNE"), "logo missing");
        assert!(text.contains("Sample Program"), "program missing");
        assert!(text.contains("Sample Corp"), "publisher missing");
        assert!(text.contains("Actions"), "actions pane missing");
        assert!(text.contains("broken") || text.contains("Broken"), "orphan missing");
    }

    #[test]
    fn draws_narrow_layout() {
        let mut term = Terminal::new(TestBackend::new(80, 24)).unwrap();
        let mut ui = sample_ui();
        ui.sel = 1;
        term.draw(|f| draw(f, &mut ui)).unwrap();
        let text = screen(&term);
        assert!(text.contains("Sample Program"));
        assert!(text.contains("Broken Thing"));
        assert!(!text.contains("Actions"), "side pane should be hidden when narrow");
    }

    #[test]
    fn refuses_to_draw_in_a_tiny_window() {
        let mut term = Terminal::new(TestBackend::new(40, 10)).unwrap();
        let mut ui = sample_ui();
        term.draw(|f| draw(f, &mut ui)).unwrap();
        assert!(screen(&term).contains("too small"));
    }

    #[test]
    fn draws_the_leftover_checklist() {
        let mut term = Terminal::new(TestBackend::new(110, 36)).unwrap();
        let mut ui = sample_ui();
        let item = Leftover {
            kind: ItemKind::Folder,
            path: r"C:\Users\Example\AppData\Roaming\Sample".into(),
            evidence: "Folder name matches this program".into(),
            confidence: Confidence::Strong,
            selected: true,
            size: 4096,
            note: String::new(),
            reg: None,
            service: None,
        };
        ui.modal = Some(Modal::Leftovers {
            items: vec![item],
            cursor: 0,
            permanent: false,
            app_name: "Sample Program".into(),
            entry: None,
            kill_root: None,
            action: Action::Clean,
        });
        term.draw(|f| draw(f, &mut ui)).unwrap();
        let text = screen(&term);
        assert!(text.contains("Leftovers from Sample Program"));
        assert!(text.contains("[x]"));
        assert!(text.contains("keep copies"));
    }

    #[test]
    fn confirm_dialog_states_the_command() {
        let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        let mut ui = sample_ui();
        ui.modal = Some(Modal::Confirm {
            title: "Uninstall Sample Program".into(),
            body: vec![
                "Prune will start the program's own uninstaller.".into(),
                String::new(),
                "Command: unins000.exe".into(),
            ],
            danger: true,
            intent: crate::tui::Intent::Dismiss,
        });
        term.draw(|f| draw(f, &mut ui)).unwrap();
        let text = screen(&term);
        assert!(text.contains("Uninstall Sample Program"));
        assert!(text.contains("confirm"));
        assert!(text.contains("unins000.exe"));
    }
}
