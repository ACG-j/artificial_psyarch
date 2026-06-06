pub mod app;
pub mod input;
pub mod render;

use std::time::Duration;

use ratatui::Terminal;
use ratatui::backend::TermwizBackend;
use ratatui::termwiz::input::InputEvent;
use ratatui::termwiz::terminal::Terminal as TermwizTerminal;

use self::app::AppState;
use self::render::render;

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let backend = TermwizBackend::new()?;
    let mut terminal = Terminal::new(backend)?;
    let result = run_app(&mut terminal);
    terminal.show_cursor()?;
    result
}

fn run_app(terminal: &mut Terminal<TermwizBackend>) -> Result<(), Box<dyn std::error::Error>> {
    let mut app = AppState::new();

    loop {
        if run_frame(terminal, &mut app)? {
            break;
        }
    }

    Ok(())
}

fn run_frame(
    terminal: &mut Terminal<TermwizBackend>,
    app: &mut AppState,
) -> Result<bool, Box<dyn std::error::Error>> {
    terminal.draw(|frame| render(frame, app))?;
    let input = poll_input(terminal)?;
    should_stop(terminal, app, input)
}

fn should_stop(
    terminal: &mut Terminal<TermwizBackend>,
    app: &mut AppState,
    input: Option<InputEvent>,
) -> Result<bool, Box<dyn std::error::Error>> {
    if app.should_quit {
        return Ok(true);
    }
    if let Some(input) = input {
        handle_terminal_event(terminal, app, input)?;
    }
    Ok(app.should_quit)
}

fn handle_terminal_event(
    terminal: &mut Terminal<TermwizBackend>,
    app: &mut AppState,
    input: InputEvent,
) -> Result<(), Box<dyn std::error::Error>> {
    if let InputEvent::Resized { cols, rows } = input {
        resize_terminal(terminal, cols, rows)?;
        app.handle_resize();
    } else {
        app.handle_input(input);
    }
    Ok(())
}

fn resize_terminal(
    terminal: &mut Terminal<TermwizBackend>,
    cols: usize,
    rows: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    terminal.resize(ratatui::layout::Rect::new(0, 0, cols as u16, rows as u16))?;
    terminal.clear()?;
    Ok(())
}

fn poll_input(
    terminal: &mut Terminal<TermwizBackend>,
) -> Result<Option<InputEvent>, Box<dyn std::error::Error>> {
    Ok(terminal
        .backend_mut()
        .buffered_terminal_mut()
        .terminal()
        .poll_input(Some(Duration::from_millis(200)))?)
}
