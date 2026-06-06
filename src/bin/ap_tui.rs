use std::time::Duration;

use artificial_psyarch::ap::TeacherMode;
use artificial_psyarch::experiments::local_runner::{
    ExperimentRunConfig, run_all_experiment_records,
};
use artificial_psyarch::learning::{
    ArtifactKind, ArtifactRef, FeedbackPolicy, LearningInput, LearningMaterial, LearningSource,
};
use ratatui::backend::TermwizBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::termwiz::input::{InputEvent, KeyCode, KeyEvent};
use ratatui::termwiz::terminal::Terminal as TermwizTerminal;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap};
use ratatui::{Frame, Terminal};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let backend = TermwizBackend::new()?;
    let mut terminal = Terminal::new(backend)?;
    let result = run_app(&mut terminal);
    terminal.show_cursor()?;
    result
}

fn run_app(terminal: &mut Terminal<TermwizBackend>) -> Result<(), Box<dyn std::error::Error>> {
    let mut app = AppState::new();

    loop {
        terminal.draw(|frame| render(frame, &app))?;
        if should_stop(&mut app, poll_input(terminal)?) {
            break;
        }
    }

    Ok(())
}

fn should_stop(app: &mut AppState, input: Option<InputEvent>) -> bool {
    if app.should_quit {
        return true;
    }
    if let Some(input) = input {
        app.handle_input(input);
    }
    app.should_quit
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

#[derive(Debug, Clone)]
struct AppState {
    focus: FocusPane,
    input: String,
    chat: Vec<String>,
    queue: Vec<LearningInput>,
    trace: Vec<String>,
    artifacts: Vec<ArtifactRef>,
    summary: String,
    should_quit: bool,
}

impl AppState {
    fn new() -> Self {
        Self {
            focus: FocusPane::Chat,
            input: String::new(),
            chat: vec![
                "AP TUI learning console".to_owned(),
                "Enter: enqueue user lesson | l: llm lesson | r: run local records | Tab: focus | q: quit".to_owned(),
            ],
            queue: Vec::new(),
            trace: vec!["teacher-off phases are audited for no feedback and no memory writes".to_owned()],
            artifacts: vec![
                ArtifactRef::new("artifact-text-0", ArtifactKind::Text, "inline://chat"),
                ArtifactRef::new("artifact-image-slot", ArtifactKind::Image, "pending://termwiz-image"),
                ArtifactRef::new("artifact-audio-slot", ArtifactKind::Audio, "pending://audio-output"),
            ],
            summary: "No experiment run yet".to_owned(),
            should_quit: false,
        }
    }

    fn handle_input(&mut self, input: InputEvent) {
        match input {
            InputEvent::Key(KeyEvent { key, .. }) => self.handle_key(key),
            InputEvent::Paste(text) => self.input.push_str(&text),
            InputEvent::Resized { .. } => self.trace.push("terminal resized".to_owned()),
            _ => {}
        }
    }

    fn handle_key(&mut self, key: KeyCode) {
        match AppCommand::from_key(key, self.input.is_empty()) {
            command if self.apply_session_command(command) => {}
            command if self.apply_learning_command(command) => {}
            command => self.apply_edit_command(command),
        }
    }

    fn apply_session_command(&mut self, command: AppCommand) -> bool {
        match command {
            AppCommand::Quit => self.should_quit = true,
            AppCommand::NextFocus => self.focus = self.focus.next(),
            _ => return false,
        }
        true
    }

    fn apply_learning_command(&mut self, command: AppCommand) -> bool {
        match command {
            AppCommand::QueueUserLesson => self.enqueue_user_lesson(),
            AppCommand::QueueLlmLesson => self.enqueue_llm_lesson(),
            AppCommand::RunLocalRecords => self.run_local_records(),
            _ => return false,
        }
        true
    }

    fn apply_edit_command(&mut self, command: AppCommand) {
        match command {
            AppCommand::Backspace => {
                self.input.pop();
            }
            AppCommand::Insert(c) => self.input.push(c),
            _ => {}
        }
    }

    fn enqueue_user_lesson(&mut self) {
        if self.input.trim().is_empty() {
            return;
        }
        let goal = self.input.trim().to_owned();
        let input = LearningInput::new(
            LearningSource::User,
            LearningMaterial::text(goal.clone()),
            goal.clone(),
            TeacherMode::FeedbackOnly,
            FeedbackPolicy::UserScored,
        );
        self.queue.push(input);
        self.chat.push(format!("user lesson queued: {goal}"));
        self.trace
            .push("queued user-scored feedback-only lesson".to_owned());
        self.input.clear();
    }

    fn enqueue_llm_lesson(&mut self) {
        let input = LearningInput::new(
            LearningSource::Llm {
                provider: "adapter".to_owned(),
                model: "pending".to_owned(),
            },
            LearningMaterial::text(
                "LLM will transform source material into AP lesson tasks".to_owned(),
            ),
            "prepare AP learning curriculum",
            TeacherMode::FeedbackOnly,
            FeedbackPolicy::LlmScored,
        );
        self.queue.push(input);
        self.chat.push("llm lesson adapter queued".to_owned());
        self.trace
            .push("LLM role: curriculum/feedback helper, not teacher-off answer path".to_owned());
    }

    fn run_local_records(&mut self) {
        let records = run_all_experiment_records(ExperimentRunConfig { train_repeats: 8 });
        self.summary = format!(
            "{} experiments, {} events, holdouts_passed={}, validation_errors={}",
            records.summary.experiment_count,
            records.summary.event_count,
            records.summary.all_holdouts_passed,
            records.validation_errors.len()
        );
        self.chat.push("local AP-Core records refreshed".to_owned());
        self.trace.push(self.summary.clone());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppCommand {
    Quit,
    NextFocus,
    QueueUserLesson,
    Backspace,
    QueueLlmLesson,
    RunLocalRecords,
    Insert(char),
    Ignore,
}

impl AppCommand {
    fn from_key(key: KeyCode, input_empty: bool) -> Self {
        if input_empty {
            Self::empty_input_command(key)
        } else {
            Self::editing_command(key)
        }
    }

    fn empty_input_command(key: KeyCode) -> Self {
        match key {
            KeyCode::Char('q') => Self::Quit,
            KeyCode::Char('l') => Self::QueueLlmLesson,
            KeyCode::Char('r') => Self::RunLocalRecords,
            _ => Self::editing_command(key),
        }
    }

    fn editing_command(key: KeyCode) -> Self {
        if let Some(command) = Self::editing_control_command(key) {
            return command;
        }
        Self::insert_command(key)
    }

    fn editing_control_command(key: KeyCode) -> Option<Self> {
        match key {
            KeyCode::Tab => Some(Self::NextFocus),
            KeyCode::Enter => Some(Self::QueueUserLesson),
            KeyCode::Backspace => Some(Self::Backspace),
            _ => None,
        }
    }

    fn insert_command(key: KeyCode) -> Self {
        match key {
            KeyCode::Char(c) => Self::Insert(c),
            _ => Self::Ignore,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FocusPane {
    Chat,
    Queue,
    State,
    Trace,
    Artifacts,
}

const FOCUS_PANES: [FocusPane; 5] = [
    FocusPane::Chat,
    FocusPane::Queue,
    FocusPane::State,
    FocusPane::Trace,
    FocusPane::Artifacts,
];

impl FocusPane {
    fn next(self) -> Self {
        let current = FOCUS_PANES
            .iter()
            .position(|pane| *pane == self)
            .unwrap_or_default();
        FOCUS_PANES[(current + 1) % FOCUS_PANES.len()]
    }

    fn title(self) -> &'static str {
        FOCUS_TITLES[self.index()]
    }

    fn index(self) -> usize {
        FOCUS_PANES
            .iter()
            .position(|pane| *pane == self)
            .unwrap_or_default()
    }
}

const FOCUS_TITLES: [&str; 5] = [
    "Chat",
    "Learning Queue",
    "AP State",
    "Trace / Audit",
    "Artifacts",
];

fn render(frame: &mut Frame<'_>, app: &AppState) {
    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(12),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .split(frame.area());
    let main = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(34),
            Constraint::Percentage(33),
            Constraint::Percentage(33),
        ])
        .split(root[0]);
    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(main[2]);

    render_chat(frame, main[0], app);
    render_queue(frame, main[1], app);
    render_state(frame, right[0], app);
    render_trace(frame, right[1], app);
    render_input(frame, root[1], app);
    render_status(frame, root[2], app);
}

fn render_chat(frame: &mut Frame<'_>, area: Rect, app: &AppState) {
    let lines = app.chat.iter().map(|line| ListItem::new(line.as_str()));
    frame.render_widget(
        List::new(lines).block(block(FocusPane::Chat, app.focus)),
        area,
    );
}

fn render_queue(frame: &mut Frame<'_>, area: Rect, app: &AppState) {
    let items = app.queue.iter().enumerate().map(|(index, input)| {
        ListItem::new(format!(
            "{}. {:?} | {:?} | {}",
            index + 1,
            input.source,
            input.feedback_policy,
            input.goal
        ))
    });
    frame.render_widget(
        List::new(items).block(block(FocusPane::Queue, app.focus)),
        area,
    );
}

fn render_state(frame: &mut Frame<'_>, area: Rect, app: &AppState) {
    let lines = vec![
        Line::from(vec![
            Span::styled("focus: ", Style::default().fg(Color::Gray)),
            Span::raw(app.focus.title()),
        ]),
        Line::from(format!("queued lessons: {}", app.queue.len())),
        Line::from(format!("summary: {}", app.summary)),
        Line::from(
            "learning path: material -> lesson -> attempt -> feedback -> memory -> teacher-off",
        ),
        Line::from("media outputs: text now, image/audio artifact refs reserved"),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .block(block(FocusPane::State, app.focus)),
        area,
    );
}

fn render_trace(frame: &mut Frame<'_>, area: Rect, app: &AppState) {
    let items = app
        .trace
        .iter()
        .rev()
        .map(|line| ListItem::new(line.as_str()));
    frame.render_widget(
        List::new(items).block(block(FocusPane::Trace, app.focus)),
        area,
    );
}

fn render_input(frame: &mut Frame<'_>, area: Rect, app: &AppState) {
    let input = if app.input.is_empty() {
        "type a lesson goal, Enter to queue".to_owned()
    } else {
        app.input.clone()
    };
    frame.render_widget(
        Paragraph::new(input).block(Block::default().borders(Borders::ALL).title("Input")),
        area,
    );
}

fn render_status(frame: &mut Frame<'_>, area: Rect, app: &AppState) {
    let artifact_count = app.artifacts.len();
    let status = format!(
        "backend=termwiz | focus={} | lessons={} | artifacts={} | q quit",
        app.focus.title(),
        app.queue.len(),
        artifact_count
    );
    frame.render_widget(Paragraph::new(status).style(Color::DarkGray), area);
}

fn block(pane: FocusPane, focus: FocusPane) -> Block<'static> {
    let style = if pane == focus {
        Style::default()
            .fg(Color::Cyan)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::Gray)
    };
    Block::default()
        .borders(Borders::ALL)
        .title(pane.title())
        .border_style(style)
}
