pub mod app;
pub mod editor;
pub mod i18n;
pub mod input;
pub mod learning_commands;
pub mod panel_text;
pub mod render;
pub mod runtime_bridge;
pub mod text;
pub mod worker;

use std::time::Duration;

use ratatui::Terminal;
use ratatui::backend::TermwizBackend;
use ratatui::termwiz::input::InputEvent;
use ratatui::termwiz::surface::{Change, CursorShape};
use ratatui::termwiz::terminal::Terminal as TermwizTerminal;

use self::app::AppState;
use self::render::render;

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let backend = TermwizBackend::new()?;
    let mut terminal = Terminal::new(backend)?;
    set_cursor_shape(&mut terminal, CursorShape::SteadyBar)?;
    let result = run_app(&mut terminal);
    let restore = restore_cursor(&mut terminal);
    result.and(restore)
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
    app.poll_worker();
    draw_current_frame(terminal, app)?;
    let Some(input) = poll_input(terminal)? else {
        return Ok(false);
    };
    handle_terminal_event(terminal, app, input)?;
    redraw_after_event(terminal, app)
}

fn draw_current_frame(
    terminal: &mut Terminal<TermwizBackend>,
    app: &AppState,
) -> Result<(), Box<dyn std::error::Error>> {
    terminal.autoresize()?;
    terminal.draw(|frame| render(frame, app))?;
    Ok(())
}

fn redraw_after_event(
    terminal: &mut Terminal<TermwizBackend>,
    app: &AppState,
) -> Result<bool, Box<dyn std::error::Error>> {
    if app.should_quit {
        return Ok(true);
    }
    draw_current_frame(terminal, app)?;
    Ok(false)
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
        app.handle_input(input, input_width(terminal)?);
    }
    Ok(())
}

fn resize_terminal(
    terminal: &mut Terminal<TermwizBackend>,
    cols: usize,
    rows: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    terminal
        .backend_mut()
        .buffered_terminal_mut()
        .resize(cols, rows);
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

fn input_width(terminal: &Terminal<TermwizBackend>) -> Result<usize, Box<dyn std::error::Error>> {
    let size = terminal.size()?;
    Ok(size.width.saturating_sub(2).max(1) as usize)
}

fn restore_cursor(
    terminal: &mut Terminal<TermwizBackend>,
) -> Result<(), Box<dyn std::error::Error>> {
    set_cursor_shape(terminal, CursorShape::Default)?;
    terminal.show_cursor()?;
    Ok(())
}

fn set_cursor_shape(
    terminal: &mut Terminal<TermwizBackend>,
    shape: CursorShape,
) -> Result<(), Box<dyn std::error::Error>> {
    let buffered = terminal.backend_mut().buffered_terminal_mut();
    buffered.add_change(Change::CursorShape(shape));
    buffered.flush()?;
    Ok(())
}
