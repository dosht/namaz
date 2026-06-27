//! All ratatui rendering. Pure functions of `App` state.

use crate::app::{self, App, Focus, Mode, View};
use crate::hijri;
use crate::prayer::{self, Prayer};
use chrono::{Datelike, NaiveDate};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, Borders, Cell, Clear, Gauge, List, ListItem, ListState, Paragraph, Row, Table,
    },
    Frame,
};

const ACCENT: Color = Color::Rgb(0x8e, 0xc0, 0x7c); // soft green
const DIM: Color = Color::Rgb(0x6b, 0x70, 0x89);
const HILITE: Color = Color::Rgb(0xe5, 0xc0, 0x7b); // gold

pub fn draw(f: &mut Frame, app: &App) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(1)])
        .split(f.area());

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(28), Constraint::Min(0)])
        .split(root[0]);

    draw_sidebar(f, app, cols[0]);
    match app.view {
        View::Today => draw_today(f, app, cols[1]),
        View::Month => draw_month(f, app, cols[1]),
    }
    draw_status(f, app, root[1]);

    if app.mode == Mode::Search {
        draw_search(f, app);
    }
    if app.show_help {
        draw_help(f);
    }
}

fn block(title: &str, focused: bool) -> Block<'_> {
    let border = if focused { ACCENT } else { DIM };
    Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(border))
        .title(Span::styled(
            format!(" {title} "),
            Style::default()
                .fg(if focused { ACCENT } else { Color::Gray })
                .add_modifier(Modifier::BOLD),
        ))
}

fn draw_sidebar(f: &mut Frame, app: &App, area: Rect) {
    let focused = app.focus == Focus::Sidebar;
    let items: Vec<ListItem> = app
        .cities
        .iter()
        .map(|c| {
            ListItem::new(Line::from(vec![
                Span::styled(c.name.clone(), Style::default().fg(Color::White)),
                Span::styled(format!("  {}", c.country), Style::default().fg(DIM)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(block("Cities [1]", focused))
        .highlight_style(
            Style::default()
                .bg(if focused { ACCENT } else { DIM })
                .fg(Color::Black)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▌");

    let mut state = ListState::default();
    if !app.cities.is_empty() {
        state.select(Some(app.selected));
    }
    f.render_stateful_widget(list, area, &mut state);
}

fn draw_today(f: &mut Frame, app: &App, area: Rect) {
    let focused = app.focus == Focus::Content;
    let outer = block("Today [2]", focused);
    let inner = outer.inner(area);
    f.render_widget(outer, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4), // header
            Constraint::Min(0),    // prayer list
            Constraint::Length(4), // gauge
        ])
        .split(inner);

    draw_today_header(f, app, rows[0]);
    draw_prayer_list(f, app, rows[1]);
    draw_gauge(f, app, rows[2]);
}

fn draw_today_header(f: &mut Frame, app: &App, area: Rect) {
    let date = app.local_date();
    let h = hijri::from_gregorian(date);
    let city = app
        .current_city()
        .map(|c| format!("{}, {}", c.name, c.country))
        .unwrap_or_else(|| "No city".into());

    let mut lines = vec![
        Line::from(vec![Span::styled(
            city,
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
        )]),
        Line::from(vec![
            Span::styled(
                date.format("%A, %d %B %Y").to_string(),
                Style::default().fg(Color::Gray),
            ),
            Span::raw("   "),
            Span::styled(h.format(), Style::default().fg(ACCENT)),
        ]),
    ];

    if let Some((d, ev)) = hijri::next_event(date) {
        let days = (d - date).num_days();
        let when = if days == 0 {
            "today".to_string()
        } else if days == 1 {
            "tomorrow".to_string()
        } else {
            format!("in {days} days")
        };
        lines.push(Line::from(vec![
            Span::styled("✦ ", Style::default().fg(HILITE)),
            Span::styled(ev, Style::default().fg(HILITE).add_modifier(Modifier::BOLD)),
            Span::styled(format!(" — {when}"), Style::default().fg(DIM)),
        ]));
    }

    f.render_widget(Paragraph::new(lines), area);
}

fn draw_prayer_list(f: &mut Frame, app: &App, area: Rect) {
    let status = app.prayer_status();
    let next = status.as_ref().map(|s| s.next);
    let current = status.as_ref().and_then(|s| s.current);

    let times = match app.today_times() {
        Some(t) => t,
        None => {
            f.render_widget(
                Paragraph::new("No city selected. Press / to search and add one.")
                    .style(Style::default().fg(DIM)),
                area,
            );
            return;
        }
    };

    let rows: Vec<Row> = Prayer::all()
        .iter()
        .map(|p| {
            let is_next = next == Some(*p);
            let is_current = current == Some(*p);
            let icon = prayer_icon(*p);
            let (style, marker) = if is_next {
                (
                    Style::default().fg(Color::Black).bg(HILITE).add_modifier(Modifier::BOLD),
                    "→",
                )
            } else if is_current {
                (Style::default().fg(ACCENT).add_modifier(Modifier::BOLD), "•")
            } else {
                (Style::default().fg(Color::White), " ")
            };
            Row::new(vec![
                Cell::from(format!(" {marker} {icon}")),
                Cell::from(p.name()),
                Cell::from(prayer::fmt_hm(times.get(*p))),
            ])
            .style(style)
        })
        .collect();

    let table = Table::new(
        rows,
        [Constraint::Length(6), Constraint::Min(10), Constraint::Length(8)],
    )
    .column_spacing(1);
    f.render_widget(table, area);
}

fn prayer_icon(p: Prayer) -> &'static str {
    match p {
        Prayer::Fajr => "☾",
        Prayer::Sunrise => "☼",
        Prayer::Dhuhr => "☀",
        Prayer::Asr => "⛅",
        Prayer::Maghrib => "☾",
        Prayer::Isha => "✦",
    }
}

fn draw_gauge(f: &mut Frame, app: &App, area: Rect) {
    let status = match app.prayer_status() {
        Some(s) => s,
        None => return,
    };
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(2)])
        .split(area);

    let total_min = (status.remaining_hours * 60.0).max(0.0);
    let hh = (total_min / 60.0).floor() as u32;
    let mm = (total_min % 60.0).floor() as u32;
    let suffix = if status.next_is_tomorrow { " (tomorrow)" } else { "" };
    let label = format!(
        "{}{} in {:02}h {:02}m",
        status.next.name(),
        suffix,
        hh,
        mm
    );

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("Next: ", Style::default().fg(DIM)),
            Span::styled(label, Style::default().fg(HILITE).add_modifier(Modifier::BOLD)),
        ])),
        rows[0],
    );

    // btop-style: color shifts green→gold→red as the window fills
    let p = status.progress;
    let color = if p < 0.6 {
        ACCENT
    } else if p < 0.85 {
        HILITE
    } else {
        Color::Rgb(0xe0, 0x6c, 0x75)
    };
    let gauge = Gauge::default()
        .gauge_style(Style::default().fg(color).bg(Color::Rgb(0x2a, 0x2d, 0x3a)))
        .ratio(p.clamp(0.0, 1.0))
        .label(format!("{:.0}%", p * 100.0));
    f.render_widget(gauge, rows[1]);
}

fn draw_month(f: &mut Frame, app: &App, area: Rect) {
    let focused = app.focus == Focus::Content;
    let mdate = app.month_date();
    let title = format!("{} [2]", mdate.format("%B %Y"));
    let outer = block(&title, focused);
    let inner = outer.inner(area);
    f.render_widget(outer, area);

    let header = Row::new(vec![
        Cell::from("Date"),
        Cell::from("Hijri"),
        Cell::from("Fajr"),
        Cell::from("Sunrise"),
        Cell::from("Dhuhr"),
        Cell::from("Asr"),
        Cell::from("Maghrib"),
        Cell::from("Isha"),
    ])
    .style(Style::default().fg(ACCENT).add_modifier(Modifier::BOLD));

    let dim = app::days_in_month(mdate);
    let today = app.local_date();
    let mut rows = Vec::new();
    for day in 1..=dim {
        let d = NaiveDate::from_ymd_opt(mdate.year(), mdate.month(), day).unwrap();
        let t = app.times_for(d);
        let h = hijri::from_gregorian(d);
        let is_today = d == today;
        let is_cursor = focused && (day as usize - 1) == app.month_cursor;
        let ev = hijri::event_for(&h).is_some();

        let date_cell = format!("{:>2} {}", day, d.format("%a"));
        let hijri_cell = format!("{} {}", h.day, &h.month_name()[..h.month_name().len().min(3)]);

        let cells = match t {
            Some(t) => vec![
                Cell::from(date_cell),
                Cell::from(hijri_cell),
                Cell::from(prayer::fmt_hm(t.fajr)),
                Cell::from(prayer::fmt_hm(t.sunrise)),
                Cell::from(prayer::fmt_hm(t.dhuhr)),
                Cell::from(prayer::fmt_hm(t.asr)),
                Cell::from(prayer::fmt_hm(t.maghrib)),
                Cell::from(prayer::fmt_hm(t.isha)),
            ],
            None => vec![Cell::from(date_cell), Cell::from(hijri_cell)],
        };

        let mut style = Style::default().fg(Color::White);
        if ev {
            style = style.fg(HILITE);
        }
        if is_today {
            style = style.add_modifier(Modifier::BOLD).fg(ACCENT);
        }
        if is_cursor {
            style = style.bg(Color::Rgb(0x3a, 0x3f, 0x52));
        }
        rows.push(Row::new(cells).style(style));
    }

    let table = Table::new(
        rows,
        [
            Constraint::Length(8),
            Constraint::Length(8),
            Constraint::Length(7),
            Constraint::Length(7),
            Constraint::Length(7),
            Constraint::Length(7),
            Constraint::Length(7),
            Constraint::Length(7),
        ],
    )
    .header(header)
    .column_spacing(1);

    f.render_widget(table, inner);
}

fn draw_status(f: &mut Frame, app: &App, area: Rect) {
    let hint = match app.mode {
        Mode::Search => "type to search · ↑↓/Ctrl-jk move · Enter add · Esc cancel",
        Mode::Normal => match app.view {
            View::Today => "j/k move · Tab focus · 2 month · / add · d del · M method · A asr · ? help · q quit",
            View::Month => "j/k day · h/l month · Tab focus · 1 today · / add · ? help · q quit",
        },
    };
    let left = Span::styled(format!(" {}", app.status), Style::default().fg(HILITE));
    let right = Span::styled(hint, Style::default().fg(DIM));
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(35), Constraint::Percentage(65)])
        .split(area);
    f.render_widget(Paragraph::new(Line::from(left)), cols[0]);
    f.render_widget(
        Paragraph::new(Line::from(right)).alignment(Alignment::Right),
        cols[1],
    );
}

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    Rect {
        x,
        y,
        width: w.min(area.width),
        height: h.min(area.height),
    }
}

fn draw_search(f: &mut Frame, app: &App) {
    let area = centered(f.area(), 60, 20);
    f.render_widget(Clear, area);
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(ACCENT))
        .title(Span::styled(
            " Search city ",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ));
    let inner = outer.inner(area);
    f.render_widget(outer, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(0)])
        .split(inner);

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("/ ", Style::default().fg(HILITE)),
            Span::styled(
                app.search_query.clone(),
                Style::default().fg(Color::White),
            ),
            Span::styled("█", Style::default().fg(ACCENT)),
        ])),
        rows[0],
    );

    let items: Vec<ListItem> = app
        .search_results
        .iter()
        .map(|c| {
            ListItem::new(Line::from(vec![
                Span::styled(c.name.clone(), Style::default().fg(Color::White)),
                Span::styled(
                    format!("  {}  {}", c.country, c.tz),
                    Style::default().fg(DIM),
                ),
            ]))
        })
        .collect();

    let list = List::new(items)
        .highlight_style(
            Style::default()
                .bg(ACCENT)
                .fg(Color::Black)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▌");
    let mut state = ListState::default();
    if !app.search_results.is_empty() {
        state.select(Some(app.search_cursor));
    }
    f.render_stateful_widget(list, rows[1], &mut state);
}

fn draw_help(f: &mut Frame) {
    let area = centered(f.area(), 52, 20);
    f.render_widget(Clear, area);
    let lines = vec![
        Line::from(Span::styled(
            "namaz — keybindings",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        kv("j / k  ↓ / ↑", "move selection"),
        kv("h / l", "prev / next month (month view)"),
        kv("Tab", "switch focus (cities ↔ content)"),
        kv("1 / 2", "Today view / Month view"),
        kv("/", "fuzzy-search & add a city"),
        kv("d / x", "remove selected city"),
        kv("M", "cycle calculation method"),
        kv("A", "toggle Asr school (Std/Hanafi)"),
        kv("r", "re-detect location"),
        kv("?", "toggle this help"),
        kv("q", "quit"),
    ];
    let p = Paragraph::new(lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(ACCENT))
            .title(" Help "),
    );
    f.render_widget(p, area);
}

fn kv(k: &'static str, v: &'static str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {:<14}", k), Style::default().fg(HILITE)),
        Span::styled(v, Style::default().fg(Color::Gray)),
    ])
}
