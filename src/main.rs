mod app;
mod cities;
mod config;
mod hijri;
mod location;
mod prayer;
mod ui;

use app::{App, Focus, Mode, View};
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::{
    io,
    time::{Duration, Instant},
};

fn main() -> io::Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new();
    let res = run(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    app.save();
    res
}

fn run<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
) -> io::Result<()> {
    let tick = Duration::from_millis(1000);
    let mut last = Instant::now();
    loop {
        terminal.draw(|f| ui::draw(f, app))?;

        let timeout = tick.saturating_sub(last.elapsed());
        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                handle_key(app, key.code, key.modifiers);
            }
        }
        if last.elapsed() >= tick {
            last = Instant::now();
        }
        if app.should_quit {
            return Ok(());
        }
    }
}

fn handle_key(app: &mut App, code: KeyCode, mods: KeyModifiers) {
    if matches!(code, KeyCode::Char('c')) && mods.contains(KeyModifiers::CONTROL) {
        app.should_quit = true;
        return;
    }

    if app.mode == Mode::Search {
        handle_search_key(app, code, mods);
        return;
    }

    if app.show_help {
        app.show_help = false;
        return;
    }

    match code {
        KeyCode::Char('q') => app.should_quit = true,
        KeyCode::Char('j') | KeyCode::Down => app.move_down(),
        KeyCode::Char('k') | KeyCode::Up => app.move_up(),
        KeyCode::Char('h') | KeyCode::Left => {
            if app.view == View::Month && app.focus == Focus::Content {
                app.prev_month();
            } else {
                app.focus = Focus::Sidebar;
            }
        }
        KeyCode::Char('l') | KeyCode::Right => {
            if app.view == View::Month && app.focus == Focus::Content {
                app.next_month();
            } else {
                app.focus = Focus::Content;
            }
        }
        KeyCode::Tab => app.toggle_focus(),
        KeyCode::Char('1') => app.view = View::Today,
        KeyCode::Char('2') => {
            app.view = View::Month;
            app.focus = Focus::Content;
        }
        KeyCode::Char('[') => app.prev_month(),
        KeyCode::Char(']') => app.next_month(),
        KeyCode::Char('/') | KeyCode::Char('a') => app.open_search(),
        KeyCode::Char('d') | KeyCode::Char('x') => app.delete_city(),
        KeyCode::Char('M') => app.cycle_method(),
        KeyCode::Char('A') => app.cycle_asr(),
        KeyCode::Char('r') => app.auto_detect(),
        KeyCode::Char('?') => app.show_help = true,
        KeyCode::Enter => app.view = View::Today,
        _ => {}
    }
}

fn handle_search_key(app: &mut App, code: KeyCode, mods: KeyModifiers) {
    match code {
        KeyCode::Esc => app.close_search(),
        KeyCode::Enter => app.confirm_search(),
        KeyCode::Backspace => app.search_pop(),
        KeyCode::Down => app.move_down(),
        KeyCode::Up => app.move_up(),
        KeyCode::Char('j') if mods.contains(KeyModifiers::CONTROL) => app.move_down(),
        KeyCode::Char('k') if mods.contains(KeyModifiers::CONTROL) => app.move_up(),
        KeyCode::Char('n') if mods.contains(KeyModifiers::CONTROL) => app.move_down(),
        KeyCode::Char('p') if mods.contains(KeyModifiers::CONTROL) => app.move_up(),
        KeyCode::Char(c) => app.search_push(c),
        _ => {}
    }
}
