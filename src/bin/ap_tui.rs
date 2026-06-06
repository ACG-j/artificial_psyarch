use std::time::Duration;

use artificial_psyarch::ap::TeacherMode;
use artificial_psyarch::experiments::local_runner::{
    ExperimentRunConfig, run_all_experiment_records,
};
use artificial_psyarch::learning::{
    AgentLearningRequest, ArtifactKind, ArtifactRef, FeedbackPolicy, LearningInput,
    LearningMaterial, LearningSource, Lesson, LessonRunReport, LessonRunner, LlmBridge,
    PlannedLesson, read_learning_request, write_lesson_bundle,
};
use ratatui::backend::TermwizBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::termwiz::input::{InputEvent, KeyCode, KeyEvent, Modifiers};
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
    queue: Vec<Lesson>,
    reports: Vec<LessonRunReport>,
    trace: Vec<String>,
    artifacts: Vec<ArtifactRef>,
    summary: String,
    input_filter: InputFilter,
    should_quit: bool,
}

impl AppState {
    fn new() -> Self {
        Self {
            focus: FocusPane::Chat,
            input: String::new(),
            chat: vec![
                "AP TUI learning console".to_owned(),
                "Enter: queue typed lesson | Ctrl-L: llm | Ctrl-O: import | Ctrl-X: run | Ctrl-E: export | Ctrl-R: records | Tab: focus | Ctrl-Q/C: quit".to_owned(),
            ],
            queue: Vec::new(),
            reports: Vec::new(),
            trace: vec!["teacher-off phases are audited for no feedback and no memory writes".to_owned()],
            artifacts: vec![
                ArtifactRef::new("artifact-text-0", ArtifactKind::Text, "inline://chat"),
                ArtifactRef::new("artifact-image-slot", ArtifactKind::Image, "pending://termwiz-image"),
                ArtifactRef::new("artifact-audio-slot", ArtifactKind::Audio, "pending://audio-output"),
            ],
            summary: "No experiment run yet".to_owned(),
            input_filter: InputFilter::default(),
            should_quit: false,
        }
    }

    fn handle_input(&mut self, input: InputEvent) {
        match input {
            InputEvent::Key(event) => self.handle_key(event),
            InputEvent::Paste(text) => self.push_paste(&text),
            InputEvent::Resized { .. } => self.trace.push("terminal resized".to_owned()),
            _ => {}
        }
    }

    fn handle_key(&mut self, event: KeyEvent) {
        match AppCommand::from_key(event) {
            command if self.apply_session_command(command) => {}
            command if self.apply_queue_command(command) => {}
            command if self.apply_action_command(command) => {}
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

    fn apply_queue_command(&mut self, command: AppCommand) -> bool {
        match command {
            AppCommand::QueueUserLesson => self.enqueue_user_lesson(),
            AppCommand::QueueLlmLesson => self.enqueue_llm_lesson(),
            AppCommand::ImportAgentRequest => self.import_agent_request(),
            _ => return false,
        }
        true
    }

    fn apply_action_command(&mut self, command: AppCommand) -> bool {
        match command {
            AppCommand::RunQueuedLessons => self.run_queued_lessons(),
            AppCommand::ExportLastReport => self.export_last_report(),
            AppCommand::RunLocalRecords => self.run_local_records(),
            _ => return false,
        }
        true
    }

    fn apply_edit_command(&mut self, command: AppCommand) {
        match command {
            AppCommand::Backspace => self.input_filter.backspace(&mut self.input),
            AppCommand::Insert(c) => self.input_filter.push_key_char(&mut self.input, c),
            AppCommand::StartEscapeSequence => self.input_filter.start_escape_sequence(),
            _ => {}
        }
    }

    fn push_paste(&mut self, text: &str) {
        self.input.push_str(&sanitized_text(text));
    }

    fn enqueue_user_lesson(&mut self) {
        self.input_filter.flush_pending_text(&mut self.input);
        if self.input.trim().is_empty() {
            return;
        }
        let goal = self.input.trim().to_owned();
        let request =
            AgentLearningRequest::user_text(format!("tui-{}", self.queue.len()), goal.clone());
        self.queue_response(PlannedLesson.plan_lesson(request));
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
        self.queue
            .push(input.into_lesson(format!("llm-{}", self.queue.len())));
        self.chat.push("llm lesson adapter queued".to_owned());
        self.trace
            .push("LLM role: curriculum/feedback helper, not teacher-off answer path".to_owned());
    }

    fn import_agent_request(&mut self) {
        match read_learning_request("target/ap-learning-request.json") {
            Ok(request) => self.queue_response(PlannedLesson.plan_lesson(request)),
            Err(error) => self.trace.push(format!("agent import failed: {error}")),
        }
    }

    fn queue_response(&mut self, response: artificial_psyarch::learning::AgentLearningResponse) {
        self.trace.push(format!(
            "planned lesson from request {}",
            response.request_id
        ));
        self.artifacts.extend(response.artifacts);
        self.queue.push(response.lesson);
    }

    fn run_queued_lessons(&mut self) {
        let runner = LessonRunner::new("interactive");
        let reports: Vec<_> = self.queue.iter().map(|lesson| runner.run(lesson)).collect();
        self.chat
            .push(format!("ran {} queued lesson(s)", reports.len()));
        self.trace.extend(reports.iter().map(report_summary));
        self.reports.extend(reports);
    }

    fn export_last_report(&mut self) {
        match self.reports.last().cloned() {
            Some(report) => self.write_last_report(report),
            None => self.trace.push("no lesson report to export".to_owned()),
        }
    }

    fn write_last_report(&mut self, report: LessonRunReport) {
        match write_lesson_bundle("target/ap-tui-last-run.json", &report) {
            Ok(()) => self
                .trace
                .push("exported target/ap-tui-last-run.json".to_owned()),
            Err(error) => self.trace.push(format!("export failed: {error}")),
        }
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

fn report_summary(report: &LessonRunReport) -> String {
    format!(
        "{} train={:.2} holdout={:.2} status={:?}",
        report.lesson_id,
        report.skill_report.train_accuracy(),
        report.skill_report.holdout_accuracy(),
        report.skill_report.status
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AppCommand {
    Quit,
    NextFocus,
    QueueUserLesson,
    Backspace,
    QueueLlmLesson,
    ImportAgentRequest,
    RunQueuedLessons,
    ExportLastReport,
    RunLocalRecords,
    Insert(char),
    StartEscapeSequence,
    Ignore,
}

impl AppCommand {
    fn from_key(event: KeyEvent) -> Self {
        if let Some(command) = Self::control_command(&event) {
            return command;
        }
        Self::editing_command(event.key)
    }

    fn editing_command(key: KeyCode) -> Self {
        if let Some(command) = Self::editing_control_command(key) {
            return command;
        }
        Self::insert_command(key)
    }

    fn editing_control_command(key: KeyCode) -> Option<Self> {
        command_for_key(key, &EDIT_CONTROL_COMMANDS)
    }

    fn control_command(event: &KeyEvent) -> Option<Self> {
        if !has_control_modifier(event.modifiers) {
            return None;
        }
        control_char(event).and_then(command_for_control_char)
    }

    fn insert_command(key: KeyCode) -> Self {
        match key {
            KeyCode::Char(c) if is_text_char(c) => Self::Insert(c),
            _ => Self::Ignore,
        }
    }
}

const EDIT_CONTROL_COMMANDS: [(KeyCode, AppCommand); 4] = [
    (KeyCode::Tab, AppCommand::NextFocus),
    (KeyCode::Enter, AppCommand::QueueUserLesson),
    (KeyCode::Backspace, AppCommand::Backspace),
    (KeyCode::Escape, AppCommand::StartEscapeSequence),
];

const CONTROL_CHAR_COMMANDS: [(char, AppCommand); 7] = [
    ('q', AppCommand::Quit),
    ('c', AppCommand::Quit),
    ('l', AppCommand::QueueLlmLesson),
    ('o', AppCommand::ImportAgentRequest),
    ('x', AppCommand::RunQueuedLessons),
    ('e', AppCommand::ExportLastReport),
    ('r', AppCommand::RunLocalRecords),
];

fn command_for_key(key: KeyCode, commands: &[(KeyCode, AppCommand)]) -> Option<AppCommand> {
    commands
        .iter()
        .find(|(candidate, _)| *candidate == key)
        .map(|(_, command)| *command)
}

fn command_for_control_char(c: char) -> Option<AppCommand> {
    CONTROL_CHAR_COMMANDS
        .iter()
        .find(|(candidate, _)| *candidate == c)
        .map(|(_, command)| *command)
}

fn control_char(event: &KeyEvent) -> Option<char> {
    match event.key {
        KeyCode::Char(c) => Some(c),
        _ => None,
    }
}

fn has_control_modifier(modifiers: Modifiers) -> bool {
    modifiers.intersects(Modifiers::CTRL | Modifiers::LEFT_CTRL | Modifiers::RIGHT_CTRL)
}

fn is_text_char(c: char) -> bool {
    !c.is_control()
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct InputFilter {
    state: InputFilterState,
}

impl InputFilter {
    fn push_key_char(&mut self, input: &mut String, c: char) {
        STATE_HANDLERS[self.state.index()](self, input, c);
    }

    fn start_escape_sequence(&mut self) {
        self.state = InputFilterState::SawEscape;
    }

    fn backspace(&mut self, input: &mut String) {
        if self.state == InputFilterState::Normal {
            input.pop();
        } else {
            self.state = InputFilterState::Normal;
        }
    }

    fn flush_pending_text(&mut self, input: &mut String) {
        if self.state == InputFilterState::SawLeadingBracket {
            input.push('[');
        } else if self.state == InputFilterState::SawMouseMarker {
            input.push('<');
        }
        self.state = InputFilterState::Normal;
    }

    fn push_normal(&mut self, input: &mut String, c: char) {
        if self.capture_leading_marker(input, c) {
            return;
        }
        push_visible_char(input, c);
    }

    fn capture_leading_marker(&mut self, input: &str, c: char) -> bool {
        if !input.is_empty() {
            return false;
        }
        match leading_marker_state(c) {
            Some(state) => {
                self.state = state;
                true
            }
            None => false,
        }
    }

    fn after_escape(&mut self, input: &mut String, c: char) {
        if c == '[' {
            self.state = InputFilterState::DiscardCsi;
        } else {
            self.replay_with_prefix_removed(input, c);
        }
    }

    fn after_leading_bracket(&mut self, input: &mut String, c: char) {
        if c == '<' {
            self.state = InputFilterState::DiscardCsi;
        } else {
            replay_with_prefix(self, input, '[', c);
        }
    }

    fn after_mouse_marker(&mut self, input: &mut String, c: char) {
        if is_mouse_report_body(c) {
            self.state = InputFilterState::DiscardCsi;
        } else {
            replay_with_prefix(self, input, '<', c);
        }
    }

    fn replay_with_prefix_removed(&mut self, input: &mut String, c: char) {
        self.state = InputFilterState::Normal;
        self.push_key_char(input, c);
    }

    fn discard_csi(&mut self, c: char) {
        if is_csi_final_byte(c) {
            self.state = InputFilterState::Normal;
        }
    }
}

type InputHandler = fn(&mut InputFilter, &mut String, char);

const STATE_HANDLERS: [InputHandler; 5] = [
    InputFilter::push_normal,
    InputFilter::after_escape,
    InputFilter::after_leading_bracket,
    InputFilter::after_mouse_marker,
    discard_csi_input,
];

fn discard_csi_input(filter: &mut InputFilter, _input: &mut String, c: char) {
    filter.discard_csi(c);
}

fn replay_with_prefix(filter: &mut InputFilter, input: &mut String, prefix: char, c: char) {
    input.push(prefix);
    filter.state = InputFilterState::Normal;
    filter.push_key_char(input, c);
}

fn push_visible_char(input: &mut String, c: char) {
    if is_text_char(c) {
        input.push(c);
    }
}

fn leading_marker_state(c: char) -> Option<InputFilterState> {
    match c {
        '[' => Some(InputFilterState::SawLeadingBracket),
        '<' => Some(InputFilterState::SawMouseMarker),
        _ => None,
    }
}

fn is_mouse_report_body(c: char) -> bool {
    c.is_ascii_digit() || c == ';'
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum InputFilterState {
    #[default]
    Normal,
    SawEscape,
    SawLeadingBracket,
    SawMouseMarker,
    DiscardCsi,
}

impl InputFilterState {
    fn index(self) -> usize {
        self as usize
    }
}

fn sanitized_text(text: &str) -> String {
    let mut input = String::new();
    let mut filter = InputFilter::default();
    for c in text.chars() {
        if c == '\x1b' {
            filter.start_escape_sequence();
        } else {
            filter.push_key_char(&mut input, c);
        }
    }
    filter.flush_pending_text(&mut input);
    input
}

fn is_csi_final_byte(c: char) -> bool {
    matches!(c, '@'..='~')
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
        Line::from(format!("lesson reports: {}", app.reports.len())),
        Line::from(format!("summary: {}", app.summary)),
        Line::from("agent bridge: JSON request -> planned lesson -> runner -> report"),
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
        "backend=termwiz | focus={} | lessons={} | artifacts={} | Ctrl-Q/C quit",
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

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: KeyCode) -> KeyEvent {
        KeyEvent {
            key,
            modifiers: Modifiers::NONE,
        }
    }

    fn ctrl(c: char) -> KeyEvent {
        KeyEvent {
            key: KeyCode::Char(c),
            modifiers: Modifiers::CTRL,
        }
    }

    #[test]
    fn plain_q_is_text_and_ctrl_q_quits() {
        let mut app = AppState::new();

        app.handle_key(key(KeyCode::Char('q')));
        assert_eq!(app.input, "q");
        assert!(!app.should_quit);

        app.handle_key(ctrl('q'));
        assert!(app.should_quit);
    }

    #[test]
    fn plain_command_letters_are_text() {
        let mut app = AppState::new();

        for c in ['l', 'o', 'x', 'e', 'r'] {
            app.handle_key(key(KeyCode::Char(c)));
        }

        assert_eq!(app.input, "loxer");
        assert!(app.queue.is_empty());
        assert!(app.reports.is_empty());
    }

    #[test]
    fn filters_mouse_escape_fragments_from_input() {
        assert_eq!(sanitized_text("\x1b[<35;57;38Mhello"), "hello");
        assert_eq!(sanitized_text("<35;57;38Mhello"), "hello");
    }

    #[test]
    fn keeps_normal_angle_and_bracket_text() {
        assert_eq!(sanitized_text("<hello [world]"), "<hello [world]");
    }
}
