//! Interactive terminal UI for runnerctl (`runnerctl tui`).

mod app;
mod render;

use std::io::{IsTerminal, Write};
use std::panic;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use crossterm::{execute, queue};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use runnerctl_error::{Error, Result};
use tokio::sync::mpsc;

use app::{Action, App, AppEvent};

/// How long the event loop waits for a crossterm event before ticking.
const TICK: Duration = Duration::from_millis(100);

/// Runs the TUI. Requires an interactive terminal on stdin/stdout.
pub async fn run() -> Result<()> {
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        return Err(Error::Cli(
            "the `tui` subcommand requires a terminal (stdin and stdout must be a TTY)".to_string(),
        ));
    }
    let (tx, mut rx) = mpsc::channel::<AppEvent>(16);
    let mut app = App::new(tx.clone());
    app.start_background_jobs();

    let mut stdout = std::io::stdout();
    enable_raw_mode().map_err(Error::Io)?;
    execute!(stdout, EnterAlternateScreen).map_err(Error::Io)?;
    // Restore the terminal even if the app panics mid-render.
    let previous_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        let _ = restore_terminal();
        previous_hook(info);
    }));

    let result = run_loop(&mut app, &mut rx, &mut stdout);

    let _ = restore_terminal();
    let _ = panic::take_hook();
    result
}

/// Disables raw mode, leaves the alternate screen and shows the cursor.
fn restore_terminal() -> Result<()> {
    disable_raw_mode().map_err(Error::Io)?;
    execute!(std::io::stdout(), LeaveAlternateScreen).map_err(Error::Io)?;
    let mut stdout = std::io::stdout();
    queue!(stdout, crossterm::cursor::Show).map_err(Error::Io)?;
    stdout.flush().map_err(Error::Io)?;
    Ok(())
}

/// The render loop: poll events with a timeout tick, drain the channel,
/// dispatch actions to the app and redraw every iteration.
fn run_loop(
    app: &mut App,
    rx: &mut mpsc::Receiver<AppEvent>,
    stdout: &mut std::io::Stdout,
) -> Result<()> {
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend).map_err(Error::Io)?;
    loop {
        terminal.draw(|frame| render::draw(frame, app)).map_err(Error::Io)?;
        if event::poll(TICK).map_err(Error::Io)? {
            match event::read().map_err(Error::Io)? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    if let Some(action) = key_to_action(key) {
                        if matches!(action, Action::Quit) {
                            return Ok(());
                        }
                        app.update(action);
                    }
                }
                _ => {}
            }
        }
        while let Ok(event) = rx.try_recv() {
            app.update(event.into());
        }
    }
}

/// Maps a key press to an [`Action`].
fn key_to_action(key: KeyEvent) -> Option<Action> {
    if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
        return Some(Action::Quit);
    }
    match key.code {
        KeyCode::Tab => Some(Action::NextScreen),
        KeyCode::Up => Some(Action::MoveUp),
        KeyCode::Down => Some(Action::MoveDown),
        KeyCode::Enter => Some(Action::OpenDetail),
        KeyCode::Esc => Some(Action::Back),
        KeyCode::Char('q') => Some(Action::Quit),
        KeyCode::Char('r') => Some(Action::Reload),
        _ => None,
    }
}

// Keep `Write` in scope for the queue!/execute! macros above.
#[allow(unused_imports)]
use std::io::Write as _;
