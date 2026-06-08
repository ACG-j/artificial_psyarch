use crate::ap::TeacherMode;
use crate::experiments::local_runner::ExperimentRunConfig;
use crate::experiments::records::ExperimentRecords;
use crate::gl::{GlExecutionResult, GlOrchestrator, GlPlan, GlRequest, GlRequestKind};
use crate::learning::{
    AgentLearningRequest, ArtifactRef, FeedbackPolicy, LearningInput, LearningMaterial,
    LearningSession, LearningSource, Lesson, LessonRunReport, LlmAdapter, LlmBridge, MediaOutput,
    PlannedLesson, read_learning_request, reserved_media_artifacts, write_lesson_bundle,
};
use crate::runtime::{APV21Runtime, RuntimeTickTrace};
use crate::workspace::{WorkspacePaths, ensure_parent};
use ratatui::termwiz::input::InputEvent;
use std::path::PathBuf;

use super::editor::TextInput;
use super::i18n::{UiLanguage, UiText};
use super::input::{AppCommand, InputFilter};
use super::language_bridge::LanguageDialogBridge;
use super::learning_commands;
use super::runtime_bridge::{apply_text_command_line, default_runtime_actions};
use super::worker::{
    MathReportJob, MathReportResult, QueuedLessonsJob, QueuedLessonsResult, TuiWorker, WorkerEvent,
    WorkerRequest,
};

type AppAction = fn(&mut AppState);
type CursorAction = fn(&mut TextInput, usize);

const CURSOR_COMMANDS: [(AppCommand, CursorAction); 7] = [
    (AppCommand::Delete, delete_input),
    (AppCommand::MoveLeft, move_input_left),
    (AppCommand::MoveRight, move_input_right),
    (AppCommand::MoveUp, move_input_up),
    (AppCommand::MoveDown, move_input_down),
    (AppCommand::MoveHome, move_input_home),
    (AppCommand::MoveEnd, move_input_end),
];

const APP_ACTIONS: [(AppCommand, AppAction); 4] = [
    (AppCommand::RunQueuedLessons, AppState::run_queued_lessons),
    (AppCommand::ProbeAgent, AppState::probe_input),
    (AppCommand::ExportLastReport, AppState::export_last_report),
    (AppCommand::RunLocalRecords, AppState::run_local_records),
];

#[derive(Debug)]
pub struct AppState {
    pub focus: FocusPane,
    pub input: TextInput,
    pub chat: Vec<String>,
    pub queue: Vec<Lesson>,
    pub reports: Vec<LessonRunReport>,
    pub trace: Vec<String>,
    pub artifacts: Vec<ArtifactRef>,
    pub summary: String,
    pub input_filter: InputFilter,
    pub learning: LearningSession,
    pub runtime: APV21Runtime,
    pub runtime_traces: Vec<RuntimeTickTrace>,
    pub runtime_actions: Vec<String>,
    pub gl: GlOrchestrator,
    pub language_dialog: LanguageDialogBridge,
    pub language: UiLanguage,
    pub workspace: WorkspacePaths,
    pub skill_path: PathBuf,
    pub should_quit: bool,
    pub busy_jobs: usize,
    worker: TuiWorker,
}

impl AppState {
    pub fn new() -> Self {
        let workspace = WorkspacePaths::from_env();
        let skill_path = workspace.interactive_skill_current();
        let (learning, persistence_trace) = load_learning_session(&skill_path);
        let language = UiLanguage::detect();
        let text = UiText::new(language);
        Self {
            focus: FocusPane::Chat,
            input: TextInput::default(),
            chat: vec![text.app_title().to_owned(), text.help_line().to_owned()],
            queue: Vec::new(),
            reports: Vec::new(),
            trace: initial_trace(persistence_trace, text),
            artifacts: reserved_media_artifacts(),
            summary: text.no_experiment_yet().to_owned(),
            input_filter: InputFilter::default(),
            learning,
            runtime: APV21Runtime::default(),
            runtime_traces: Vec::new(),
            runtime_actions: default_runtime_actions(),
            gl: GlOrchestrator::default(),
            language_dialog: LanguageDialogBridge::default(),
            language,
            workspace,
            skill_path,
            should_quit: false,
            busy_jobs: 0,
            worker: TuiWorker::start(),
        }
    }

    pub fn poll_worker(&mut self) {
        for event in self.worker.drain_events() {
            self.handle_worker_event(event);
        }
    }

    pub fn handle_input(&mut self, input: InputEvent, input_width: usize) {
        match input {
            InputEvent::Key(event) => self.handle_command(AppCommand::from_key(event), input_width),
            InputEvent::Paste(text) => self.input_filter.push_paste(&mut self.input, &text),
            InputEvent::Resized { .. } => self.handle_resize(),
            _ => {}
        }
    }

    pub fn handle_resize(&mut self) {
        self.trace.push(self.text().resized().to_owned());
    }

    fn handle_command(&mut self, command: AppCommand, input_width: usize) {
        match command {
            command if self.apply_session_command(command) => {}
            command if self.apply_queue_command(command) => {}
            command if self.apply_action_command(command) => {}
            command => self.apply_edit_command(command, input_width),
        }
    }

    fn apply_session_command(&mut self, command: AppCommand) -> bool {
        match command {
            AppCommand::Quit => self.should_quit = true,
            AppCommand::NextFocus => self.focus = self.focus.next(),
            AppCommand::ToggleLanguage => self.toggle_language(),
            _ => return false,
        }
        true
    }

    pub fn text(&self) -> UiText {
        UiText::new(self.language)
    }

    fn toggle_language(&mut self) {
        self.language = self.language.toggle();
        self.chat.push(self.text().language_switched());
    }

    fn apply_queue_command(&mut self, command: AppCommand) -> bool {
        match command {
            AppCommand::SubmitInput => self.submit_input(),
            AppCommand::QueueLlmLesson => self.enqueue_llm_lesson(),
            AppCommand::ImportAgentRequest => self.import_agent_request(),
            _ => return false,
        }
        true
    }

    fn apply_action_command(&mut self, command: AppCommand) -> bool {
        app_action(command).is_some_and(|action| {
            action(self);
            true
        })
    }

    fn apply_edit_command(&mut self, command: AppCommand, input_width: usize) {
        if self.apply_cursor_command(command, input_width) {
            return;
        }
        self.apply_text_command(command);
    }

    fn apply_cursor_command(&mut self, command: AppCommand, input_width: usize) -> bool {
        cursor_action(command).is_some_and(|action| {
            action(&mut self.input, input_width);
            true
        })
    }

    fn apply_text_command(&mut self, command: AppCommand) {
        match command {
            AppCommand::Backspace => self.input_filter.backspace(&mut self.input),
            AppCommand::Insert(c) => self.input_filter.push_key_char(&mut self.input, c),
            AppCommand::StartEscapeSequence => self.input_filter.start_escape_sequence(),
            _ => {}
        }
    }

    fn submit_input(&mut self) {
        let Some(text) = self.submitted_text() else {
            return;
        };
        self.input.clear();
        self.dispatch_submitted_text(text);
    }

    fn submitted_text(&mut self) -> Option<String> {
        self.input_filter.flush_pending_text(&mut self.input);
        let text = self.input.text().trim().to_owned();
        (!text.is_empty()).then_some(text)
    }

    fn dispatch_submitted_text(&mut self, text: String) {
        if apply_text_command_line(self, &text) {
            return;
        }
        match learn_command_goal(&text) {
            Some(goal) => self.queue_user_lesson_goal(goal),
            None => self.answer_chat_message(text),
        }
    }

    fn answer_chat_message(&mut self, question: String) {
        let understanding = self.language_dialog.understand(&question);
        let report = self.probe_question(&question);
        let answer = probe_answer(&report);
        self.chat.push(self.text().user_message(&question));
        self.chat.push(
            self.text()
                .ap_message(&grounded_chat_answer(&understanding, &answer)),
        );
        self.trace.push(understanding.trace_line());
        self.trace.push(format!(
            "language grounding rows={}",
            self.language_dialog.learned_rows()
        ));
        self.trace
            .push("teacher-off chat probe completed".to_owned());
        self.language_dialog.record_turn("user", &question);
        self.language_dialog.record_turn("ap", &answer);
        self.sync_learning_outputs(std::slice::from_ref(&report));
    }

    fn queue_user_lesson_goal(&mut self, goal: String) {
        let request =
            AgentLearningRequest::user_text(format!("tui-{}", self.queue.len()), goal.clone());
        self.queue_response(PlannedLesson.plan_lesson(request));
        self.chat.push(self.text().queued_lesson(&goal));
        self.trace
            .push(self.text().queued_feedback_lesson().to_owned());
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
        let response = PlannedLesson.generate_curriculum(AgentLearningRequest {
            request_id: format!("llm-{}", self.queue.len()),
            source: input.source,
            intent: crate::learning::LearningIntent::Learn,
            goal: input.goal,
            material: input.material,
            teacher_mode: input.teacher_mode,
            feedback_policy: input.feedback_policy,
            holdout: crate::learning::HoldoutSpec::default(),
            desired_outputs: vec![crate::learning::MediaOutput::Text],
            conversation: Vec::new(),
        });
        self.queue.push(response.lesson);
        self.trace.extend(response.notes);
        self.chat.push(self.text().llm_lesson_queued().to_owned());
        self.trace
            .push("LLM role: curriculum/feedback helper, not teacher-off answer path".to_owned());
    }

    fn import_agent_request(&mut self) {
        let request_path = self.workspace.agent_request("ap-learning-request.json");
        match read_learning_request(&request_path) {
            Ok(request) => self.queue_response(PlannedLesson.plan_lesson(request)),
            Err(error) => self.trace.push(format!(
                "agent import failed from {}: {error}",
                request_path.display()
            )),
        }
    }

    fn queue_response(&mut self, response: crate::learning::AgentLearningResponse) {
        self.trace.push(format!(
            "planned lesson from request {}",
            response.request_id
        ));
        self.artifacts.extend(response.artifacts);
        self.queue.push(response.lesson);
    }

    pub fn plan_gl_request(&self, kind: GlRequestKind, text: String) -> GlPlan {
        self.gl.plan(GlRequest {
            request_id: format!("gl-{}", self.trace.len()),
            kind,
            text,
            desired_outputs: vec![MediaOutput::Text],
            artifacts: Vec::new(),
        })
    }

    pub fn execute_gl_plan(&mut self, plan: GlPlan) -> GlExecutionResult {
        let result = self.gl.execute(&mut self.runtime, plan);
        self.trace.extend(
            result
                .outcomes
                .iter()
                .map(|outcome| format!("gl outcome: {outcome:?}")),
        );
        self.artifacts.extend(result.message.artifacts.clone());
        result
    }

    pub fn plan_reserved_media(&mut self) {
        let request = GlRequest {
            request_id: format!("gl-media-{}", self.artifacts.len()),
            kind: GlRequestKind::RenderMedia,
            text: "render reserved media artifacts".to_owned(),
            desired_outputs: vec![MediaOutput::Image, MediaOutput::Audio],
            artifacts: self.artifacts.clone(),
        };
        let plan = self.gl.plan(request);
        let result = self.execute_gl_plan(plan);
        self.trace.push(format!(
            "media render plan completed with {} outcome(s)",
            result.outcomes.len()
        ));
    }

    pub fn run_math_report_command(&mut self) {
        self.submit_worker_job(WorkerRequest::RunMathReport(MathReportJob {
            learning: self.learning.clone(),
        }));
    }

    pub fn push_learning_status(&mut self) {
        learning_commands::push_learning_status(self);
    }

    fn run_queued_lessons(&mut self) {
        if self.queue.is_empty() {
            self.trace.push("no queued lesson to run".to_owned());
            return;
        }
        self.submit_worker_job(WorkerRequest::RunQueuedLessons(QueuedLessonsJob {
            learning: self.learning.clone(),
            lessons: self.queue.clone(),
        }));
    }

    pub(super) fn finish_queued_lessons(&mut self, result: QueuedLessonsResult) {
        self.learning = result.learning;
        self.chat
            .push(format!("ran {} queued lesson(s)", result.reports.len()));
        self.sync_learning_outputs(&result.reports);
        self.save_learning_session(&result.reports);
    }

    pub(super) fn finish_math_report(&mut self, result: MathReportResult) {
        self.learning = result.learning;
        learning_commands::push_math_summary(self, &result.train_reports[0], &result.probe_report);
        self.trace
            .push(format!("math generalization answers: {:?}", result.answers));
        self.sync_learning_outputs(&result.train_reports);
        self.sync_learning_outputs(std::slice::from_ref(&result.probe_report));
        self.save_learning_session(&result.train_reports);
    }

    fn probe_input(&mut self) {
        self.input_filter.flush_pending_text(&mut self.input);
        let question = self.input.text().trim().to_owned();
        if question.is_empty() {
            return;
        }
        let report = self.probe_question(&question);
        let answer = probe_answer(&report);
        self.chat.push(self.text().user_message(&question));
        self.chat.push(self.text().ap_message(&answer));
        self.trace.push("teacher-off probe completed".to_owned());
        self.input.clear();
        self.sync_learning_outputs(std::slice::from_ref(&report));
    }

    fn probe_question(&mut self, question: &str) -> LessonRunReport {
        let response = PlannedLesson.plan_lesson(AgentLearningRequest::probe_text(
            format!("probe-{}", self.reports.len()),
            question.to_owned(),
        ));
        self.learning.probe_lesson(&response.lesson)
    }

    pub(crate) fn sync_learning_outputs(&mut self, reports: &[LessonRunReport]) {
        self.artifacts.extend(report_artifacts(reports));
        self.trace.extend(reports.iter().map(report_summary));
        self.reports.extend(reports.iter().cloned());
    }

    pub(crate) fn save_learning_session(&mut self, reports: &[LessonRunReport]) {
        let Some(lesson_id) = reports.last().map(|report| report.lesson_id.as_str()) else {
            return;
        };
        self.archive_current_skill();
        if let Err(error) = ensure_parent(&self.skill_path) {
            self.trace.push(format!("skill directory failed: {error}"));
            return;
        }
        match self
            .learning
            .save_skill_package(&self.skill_path, "ap-tui", lesson_id)
        {
            Ok(()) => self
                .trace
                .push(format!("saved skill package {}", self.skill_path.display())),
            Err(error) => self.trace.push(format!("skill save failed: {error}")),
        }
    }

    fn archive_current_skill(&mut self) {
        if !self.skill_path.exists() {
            return;
        }
        let archive_path = self
            .workspace
            .interactive_skill_history(&format!("skill-{}.apbin", self.reports.len()));
        if let Err(error) = copy_existing_skill(&self.skill_path, &archive_path) {
            self.trace.push(format!("skill archive failed: {error}"));
        }
    }

    fn export_last_report(&mut self) {
        match self.reports.last().cloned() {
            Some(report) => self.write_last_report(report),
            None => self
                .trace
                .push(self.text().no_report_to_export().to_owned()),
        }
    }

    fn write_last_report(&mut self, report: LessonRunReport) {
        let bundle_path = self.workspace.export_bundle("ap-tui-last-run.json");
        match write_lesson_bundle(&bundle_path, &report) {
            Ok(()) => self
                .trace
                .push(format!("exported {}", bundle_path.display())),
            Err(error) => self.trace.push(format!("export failed: {error}")),
        }
    }

    fn run_local_records(&mut self) {
        self.submit_worker_job(WorkerRequest::RunLocalRecords(ExperimentRunConfig {
            train_repeats: 8,
        }));
    }

    pub(super) fn finish_local_records(&mut self, records: ExperimentRecords) {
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

    fn submit_worker_job(&mut self, request: WorkerRequest) {
        match self.worker.submit(request) {
            Ok(()) => {
                self.busy_jobs += 1;
                self.trace
                    .push(format!("queued background job; pending={}", self.busy_jobs));
            }
            Err(error) => self.trace.push(format!("background job failed: {error}")),
        }
    }

    fn handle_worker_event(&mut self, event: WorkerEvent) {
        self.busy_jobs = self.busy_jobs.saturating_sub(1);
        event.apply_to(self);
    }
}

fn copy_existing_skill(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    ensure_parent(to)?;
    std::fs::copy(from, to).map(|_| ())
}

fn load_learning_session(path: &PathBuf) -> (LearningSession, String) {
    match LearningSession::load_or_new("interactive", path) {
        Ok(session) => {
            let message = if path.exists() {
                format!("loaded skill package {}", path.display())
            } else {
                format!("skill package will be saved to {}", path.display())
            };
            (session, message)
        }
        Err(error) => (
            LearningSession::new("interactive"),
            format!("skill load failed: {error}; starting empty session"),
        ),
    }
}

fn initial_trace(persistence_trace: String, text: UiText) -> Vec<String> {
    vec![
        text.teacher_off_audit().to_owned(),
        persistence_trace,
        text.runtime_commands().to_owned(),
    ]
}

fn learn_command_goal(text: &str) -> Option<String> {
    text.strip_prefix("/learn ")
        .map(str::trim)
        .filter(|goal| !goal.is_empty())
        .map(str::to_owned)
}

fn cursor_action(command: AppCommand) -> Option<CursorAction> {
    CURSOR_COMMANDS
        .iter()
        .find(|(candidate, _)| *candidate == command)
        .map(|(_, action)| *action)
}

fn app_action(command: AppCommand) -> Option<AppAction> {
    APP_ACTIONS
        .iter()
        .find(|(candidate, _)| *candidate == command)
        .map(|(_, action)| *action)
}

fn delete_input(input: &mut TextInput, _width: usize) {
    input.delete();
}

fn move_input_left(input: &mut TextInput, _width: usize) {
    input.move_left();
}

fn move_input_right(input: &mut TextInput, _width: usize) {
    input.move_right();
}

fn move_input_up(input: &mut TextInput, width: usize) {
    input.move_up(width);
}

fn move_input_down(input: &mut TextInput, width: usize) {
    input.move_down(width);
}

fn move_input_home(input: &mut TextInput, _width: usize) {
    input.move_home();
}

fn move_input_end(input: &mut TextInput, _width: usize) {
    input.move_end();
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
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

fn probe_answer(report: &LessonRunReport) -> String {
    report
        .holdout_attempts
        .first()
        .map(|attempt| attempt.response.clone())
        .unwrap_or_else(|| "NoAnswer".to_owned())
}

fn grounded_chat_answer(
    understanding: &crate::language_core::DialogUnderstanding,
    answer: &str,
) -> String {
    format!(
        "{} | frame={} | {}",
        answer, understanding.frame_label, understanding.response_hint
    )
}

fn report_artifacts(reports: &[LessonRunReport]) -> Vec<ArtifactRef> {
    reports
        .iter()
        .flat_map(|report| report.skill_report.artifacts.iter().cloned())
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusPane {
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

    pub(crate) fn index(self) -> usize {
        FOCUS_PANES
            .iter()
            .position(|pane| *pane == self)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_sends_chat_without_queueing_lesson() {
        let mut app = AppState::new();

        app.input.insert_str("red circle");
        app.submit_input();

        assert!(app.queue.is_empty());
        assert!(app.chat.iter().any(|line| line.contains("red circle")));
        assert_eq!(app.reports.len(), 1);
    }

    #[test]
    fn plain_chat_records_language_grounding_trace() {
        let mut app = AppState::new();

        app.input.insert_str("帮我检查一下");
        app.submit_input();

        assert!(app.queue.is_empty());
        assert!(
            app.trace
                .iter()
                .any(|line| line.contains("dialog:serve-request"))
        );
        assert!(
            app.chat
                .iter()
                .any(|line| line.contains("frame:request/service/help"))
        );
    }

    #[test]
    fn learn_command_queues_lesson() {
        let mut app = AppState::new();

        app.input.insert_str("/learn learn shape");
        app.submit_input();

        assert_eq!(app.queue.len(), 1);
        assert!(app.chat.iter().any(|line| line.contains("learn shape")));
    }

    #[test]
    fn math_report_command_runs_training_and_probe() {
        let mut app = AppState::new();

        app.run_math_report_command();
        wait_for_worker(&mut app);

        assert!(app.reports.len() >= 2);
        assert!(
            app.chat
                .iter()
                .any(|line| line.starts_with("math report: train=1.00"))
        );
        assert!(
            app.trace
                .iter()
                .any(|line| line.contains("math generalization answers"))
        );
    }

    #[test]
    fn learning_status_reports_current_session() {
        let mut app = AppState::new();

        app.push_learning_status();

        assert!(
            app.trace
                .iter()
                .any(|line| line.starts_with("learning status:"))
        );
    }

    #[test]
    fn default_skill_path_uses_workspace() {
        let app = AppState::new();

        assert_eq!(
            app.skill_path,
            std::path::PathBuf::from(".ap/skills/interactive/current.apbin")
        );
    }

    #[test]
    fn skill_archive_uses_internal_bincode_extension() {
        let app = AppState::new();

        assert_eq!(
            app.workspace.interactive_skill_history("skill-1.apbin"),
            std::path::PathBuf::from(".ap/skills/interactive/history/skill-1.apbin")
        );
    }

    fn wait_for_worker(app: &mut AppState) {
        for _ in 0..100 {
            app.poll_worker();
            if app.busy_jobs == 0 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("worker job timed out");
    }
}
