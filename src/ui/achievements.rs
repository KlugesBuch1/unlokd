use std::collections::HashSet;

use eframe::egui::{self, Color32};
use egui_lucide::Lucide;

use super::UnlokdApp;
use super::games::title_name;
use super::theme::{self, ERROR, MUTED, TEXT, WARN};
use crate::xbox::achievements::{
    Achievement, ProgressState, ProgressStatus, TitleAchievements, UnlockStyle,
};
use crate::xbox::titles::{Title, TitleLookup, parse_title_id, single_title_id};

const PARTIAL_NOTE: &str = "This game is only partially supported. Unlock is disabled for achievements that are not supported yet.";
const ROW_H: f32 = 42.0;
const PANEL_W: f32 = 304.0;
const UNLOCK_ALL_GAP: std::time::Duration = std::time::Duration::from_secs(1);

struct GameLoad {
    title_id: u64,
    title: Option<Box<Title>>,
    achievements: Result<TitleAchievements, String>,
    style: Result<UnlockStyle, String>,
}

enum BodyAction {
    Retry,
    Unlock(String),
    UnlockAll,
    StopUnlockAll,
}

enum UnlockAllNote {
    Unlocked(String),
    Failed { id: String, message: String },
    Finished,
}

enum UnlockAllAction {
    Start,
    Stop,
}

struct UnlockAllJob {
    ids: Vec<String>,
    title_id: u64,
    authorization: String,
    events_token: String,
    xuid: String,
    service_config_id: Option<String>,
}

struct UnlockAllRun {
    done: usize,
    total: usize,
    stop: tokio::sync::watch::Sender<bool>,
    notes: tokio::sync::mpsc::UnboundedReceiver<UnlockAllNote>,
    task: tokio::task::JoinHandle<()>,
}

#[derive(Clone, Copy)]
struct UnlockAllUi {
    running: Option<(usize, usize)>,
    ready: bool,
    hint: Option<&'static str>,
}

struct BoardUi<'a> {
    unlocking: Option<&'a str>,
    unlock_error: Option<&'a str>,
    event_block: Option<&'a str>,
    supported_ids: Option<&'a HashSet<String>>,
    unlock_all: Option<UnlockAllUi>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AchievementFilter {
    All,
    Unlocked,
    Locked,
}

impl AchievementFilter {
    const ALL: [Self; 3] = [Self::All, Self::Unlocked, Self::Locked];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Unlocked => "Unlocked",
            Self::Locked => "Locked",
        }
    }

    fn matches(self, achievement: &Achievement) -> bool {
        match self {
            Self::All => true,
            Self::Unlocked => achievement.is_unlocked(),
            Self::Locked => !achievement.is_unlocked(),
        }
    }

    fn empty_message(self, total: usize) -> &'static str {
        if total == 0 {
            return "No achievements for this title.";
        }
        match self {
            Self::All => "No achievements for this title.",
            Self::Unlocked => "No unlocked achievements.",
            Self::Locked => "No locked achievements.",
        }
    }
}

pub(super) struct AchievementPage {
    query: String,
    seen: String,
    searched: String,
    search_error: Option<String>,
    pub(super) selected: Option<Title>,
    pub(super) board: Option<TitleAchievements>,
    board_error: Option<String>,
    filter: AchievementFilter,
    list_query: String,
    /// The achievement shown large next to the list.
    chosen: Option<String>,
    loading: bool,
    unlocking: Option<String>,
    unlock_error: Option<String>,
    event_block: Option<String>,
    supported_ids: Option<HashSet<String>>,
    unlock_rx: Option<tokio::sync::oneshot::Receiver<(String, ProgressStatus)>>,
    unlock_task: Option<tokio::task::JoinHandle<()>>,
    unlock_all: Option<UnlockAllRun>,
    rx: Option<tokio::sync::oneshot::Receiver<(u64, GameLoad)>>,
    task: Option<tokio::task::JoinHandle<()>>,
    epoch: u64,
}

impl AchievementPage {
    pub(super) fn new() -> Self {
        Self {
            query: String::new(),
            seen: String::new(),
            searched: String::new(),
            search_error: None,
            selected: None,
            board: None,
            board_error: None,
            filter: AchievementFilter::All,
            list_query: String::new(),
            chosen: None,
            loading: false,
            unlocking: None,
            unlock_error: None,
            event_block: None,
            supported_ids: None,
            unlock_rx: None,
            unlock_task: None,
            unlock_all: None,
            rx: None,
            task: None,
            epoch: 0,
        }
    }

    pub(super) fn clear(&mut self) {
        self.cancel();
        let epoch = self.epoch;
        *self = Self::new();
        self.epoch = epoch;
    }

    fn stop_unlock_all(&mut self) {
        if let Some(run) = self.unlock_all.take() {
            let _ = run.stop.send(true);
            run.task.abort();
        }
    }

    fn cancel(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.rx = None;
        self.loading = false;
        if let Some(task) = self.unlock_task.take() {
            task.abort();
        }
        self.unlock_rx = None;
        self.unlocking = None;
        self.stop_unlock_all();
        self.event_block = None;
        self.supported_ids = None;
        self.epoch = self.epoch.wrapping_add(1);
    }

    fn begin(&mut self) -> (u64, tokio::sync::oneshot::Sender<(u64, GameLoad)>) {
        self.cancel();
        self.epoch = self.epoch.wrapping_add(1);
        let epoch = self.epoch;
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.rx = Some(rx);
        self.loading = true;
        (epoch, tx)
    }
}

impl UnlokdApp {
    pub(super) fn achievements_page(&mut self, ui: &mut egui::Ui) {
        if self.achievements_page.unlocking.is_some() {
            ui.ctx().request_repaint();
        }
        self.draw_achievement_menu(ui);
        if let Some(action) = self.draw_achievement_body(ui) {
            let ctx = ui.ctx().clone();
            match action {
                BodyAction::Retry => self.retry_achievements(ctx),
                BodyAction::Unlock(id) => self.spawn_unlock(ctx, id),
                BodyAction::UnlockAll => self.spawn_unlock_all(ctx),
                BodyAction::StopUnlockAll => self.stop_unlock_all(),
            }
        }
    }

    pub(super) fn poll_achievements(&mut self) {
        self.poll_unlock();
        self.poll_unlock_all();
        let loading = self.achievements_page.loading;
        let epoch = self.achievements_page.epoch;
        let ready = self
            .achievements_page
            .rx
            .as_mut()
            .and_then(|rx| match rx.try_recv() {
                Ok(update) => Some(Ok(update)),
                Err(tokio::sync::oneshot::error::TryRecvError::Empty) => None,
                Err(tokio::sync::oneshot::error::TryRecvError::Closed) => Some(Err(())),
            });
        let Some(ready) = ready else {
            return;
        };
        self.achievements_page.rx = None;
        self.achievements_page.task = None;
        self.achievements_page.loading = false;
        match ready {
            Ok((got, load)) => {
                if got != epoch {
                    return;
                }
                self.apply_game(load.title_id, load.title, load.achievements, load.style);
            }
            Err(()) => {
                if loading {
                    self.achievements_page.board_error =
                        Some("achievement request was dropped".into());
                }
            }
        }
    }

    fn draw_achievement_menu(&mut self, ui: &mut egui::Ui) {
        if self.achievements_page.loading {
            ui.ctx().request_repaint();
        }
        let mut submit = false;
        ui.horizontal(|ui| {
            let field =
                theme::search_field(ui, &mut self.achievements_page.query, "Title ID", 320.0);
            let enter = field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if enter
                || theme::primary_button(ui, "Search", true, theme::SEARCH_OUTER_HEIGHT).clicked()
            {
                submit = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::plain_button(ui, "Open in Auto Unlock", true, theme::SEARCH_OUTER_HEIGHT)
                    .clicked()
                {
                    let id = self
                        .achievements_page
                        .selected
                        .as_ref()
                        .and_then(|title| title.title_id.clone())
                        .filter(|id| !id.is_empty())
                        .unwrap_or_else(|| self.achievements_page.query.trim().to_owned());
                    if !id.is_empty() {
                        self.auto.title_id = id;
                    }
                    self.page = super::page::Page::AutoUnlock;
                }
            });
        });
        ui.add_space(8.0);

        if self.achievements_page.query != self.achievements_page.seen {
            self.note_query_edited();
        }
        if submit {
            let ctx = ui.ctx().clone();
            self.submit_achievement_search(ctx);
        }

        let query = self.achievements_page.query.trim().to_owned();
        if query.is_empty() {
            let message = if self.signed_in_xuid().is_none() {
                "Sign in, then search by Title ID."
            } else {
                "Pick a game under Games, or enter its Title ID."
            };
            theme::empty(ui, Lucide::Trophy, message);
            return;
        }
        if self.achievements_page.searched != query {
            theme::empty(ui, Lucide::CornerDownLeft, "Press Enter to open this game.");
            return;
        }
        if let Some(err) = &self.achievements_page.search_error {
            ui.label(egui::RichText::new(err).size(14.0).color(ERROR));
        }
    }

    fn draw_achievement_body(&mut self, ui: &mut egui::Ui) -> Option<BodyAction> {
        let Some(title) = self.achievements_page.selected.clone() else {
            return None;
        };
        if let Some((text, color)) = self.achievement_spoof_status() {
            if self.achievement_spoof_awaits_app() {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs(2));
            }
            ui.label(egui::RichText::new(text).size(13.0).color(color));
        }
        ui.add_space(8.0);
        let loading = self.achievements_page.loading;
        let error = self.achievements_page.board_error.clone();
        let filter = self.achievements_page.filter;
        let mut list_query = self.achievements_page.list_query.clone();
        let mut chosen = self.achievements_page.chosen.clone();
        let unlocking = self.achievements_page.unlocking.clone();
        let unlock_error = self.achievements_page.unlock_error.clone();
        let event_block = self.achievements_page.event_block.clone();
        let supported_ids = self.achievements_page.supported_ids.clone();
        let unlock_all_enabled = self.config.enable_unlock_all;
        let unlock_all_running = self
            .achievements_page
            .unlock_all
            .as_ref()
            .map(|run| (run.done, run.total));
        let auto_running = self.auto.running;
        let mut retry = false;
        let mut action = None;
        let mut next_filter = filter;
        if let Some(board) = &self.achievements_page.board {
            let unlock_all = unlock_all_enabled.then(|| {
                let count = board.locked_ids(supported_ids.as_ref()).len();
                UnlockAllUi {
                    running: unlock_all_running,
                    ready: count > 0
                        && event_block.is_none()
                        && unlocking.is_none()
                        && !auto_running,
                    hint: if event_block.is_some() {
                        Some("This game's achievements cannot be unlocked yet.")
                    } else if count == 0 {
                        Some("Every achievement is already unlocked.")
                    } else if auto_running {
                        Some("Auto Unlock is running.")
                    } else if unlocking.is_some() {
                        Some("An unlock is already running.")
                    } else {
                        None
                    },
                }
            });
            let board_ui = BoardUi {
                unlocking: unlocking.as_deref(),
                unlock_error: unlock_error.as_deref(),
                event_block: event_block.as_deref(),
                supported_ids: supported_ids.as_ref(),
                unlock_all,
            };
            let (filter, clicked) = paint_board(
                ui,
                &title,
                board,
                filter,
                &mut list_query,
                &mut chosen,
                &board_ui,
            );
            next_filter = filter;
            action = clicked;
        } else {
            game_header(ui, &title, None, None);
            ui.add_space(12.0);
            if loading {
                theme::loading(ui, "Loading achievements…");
            } else if let Some(err) = error.as_deref() {
                ui.label(egui::RichText::new(err).size(14.0).color(ERROR));
                ui.add_space(8.0);
                if theme::plain_button(ui, "Retry", true, 34.0).clicked() {
                    retry = true;
                }
            }
        }
        self.achievements_page.filter = next_filter;
        self.achievements_page.list_query = list_query;
        self.achievements_page.chosen = chosen;
        if retry {
            Some(BodyAction::Retry)
        } else {
            action
        }
    }

    fn note_query_edited(&mut self) {
        self.stop_auto_unlock();
        let query = self.achievements_page.query.clone();
        self.achievements_page.clear();
        self.achievements_page.query = query.clone();
        self.achievements_page.seen = query;
    }

    fn submit_achievement_search(&mut self, ctx: egui::Context) {
        let query = self.achievements_page.query.trim().to_owned();
        if query.is_empty() {
            return;
        }
        self.achievements_page.searched = query.clone();
        self.achievements_page.search_error = None;
        self.achievements_page.board = None;
        self.achievements_page.board_error = None;
        self.achievements_page.filter = AchievementFilter::All;
        self.achievements_page.list_query.clear();
        self.achievements_page.chosen = None;
        if self.signed_in_xuid().is_none() {
            self.achievements_page.cancel();
            self.achievements_page.selected = None;
            self.achievements_page.search_error = Some("Sign in to load achievements.".into());
            return;
        }
        let Some(title_id) = single_title_id(&query) else {
            self.achievements_page.cancel();
            self.achievements_page.selected = None;
            self.achievements_page.search_error = Some("Enter a Title ID.".into());
            return;
        };
        self.achievements_page.selected = Some(Title {
            title_id: Some(title_id.to_string()),
            name: Some(format!("Title {title_id}")),
            ..Title::default()
        });
        self.spawn_game(ctx, title_id, true);
    }

    pub(super) fn open_game_achievements(&mut self, ctx: egui::Context, title: Title) {
        let Some(title_id) = title.title_id.as_deref().and_then(parse_title_id) else {
            self.page = super::page::Page::Achievements;
            self.achievements_page.cancel();
            self.achievements_page.selected = Some(title);
            self.achievements_page.board = None;
            self.achievements_page.board_error = Some("This title has no Title ID.".into());
            return;
        };
        let id = title_id.to_string();
        self.page = super::page::Page::Achievements;
        self.achievements_page.search_error = None;
        self.achievements_page.board = None;
        self.achievements_page.board_error = None;
        self.achievements_page.filter = AchievementFilter::All;
        self.achievements_page.list_query.clear();
        self.achievements_page.query = id.clone();
        self.achievements_page.seen = id.clone();
        self.achievements_page.searched = id;
        self.achievements_page.selected = Some(title);
        self.spawn_game(ctx, title_id, false);
    }

    fn retry_achievements(&mut self, ctx: egui::Context) {
        let Some(title_id) = self
            .achievements_page
            .selected
            .as_ref()
            .and_then(|title| title.title_id.as_deref())
            .and_then(parse_title_id)
        else {
            return;
        };
        let lookup = self
            .achievements_page
            .selected
            .as_ref()
            .is_some_and(is_placeholder_name);
        self.achievements_page.board = None;
        self.achievements_page.board_error = None;
        self.spawn_game(ctx, title_id, lookup);
    }

    fn spawn_unlock(&mut self, ctx: egui::Context, achievement_id: String) {
        if self.achievements_page.unlocking.is_some()
            || self.achievements_page.unlock_all.is_some()
            || self.achievements_page.event_block.is_some()
        {
            return;
        }
        if self
            .achievements_page
            .supported_ids
            .as_ref()
            .is_some_and(|ids| !ids.contains(&achievement_id))
        {
            return;
        }
        let service_config_id = self
            .achievements_page
            .board
            .as_ref()
            .and_then(|board| board.service_config_id.clone())
            .filter(|id| !id.trim().is_empty());
        let Some(title_id) = self
            .achievements_page
            .selected
            .as_ref()
            .and_then(|title| title.title_id.as_deref())
            .and_then(parse_title_id)
        else {
            self.achievements_page.unlock_error = Some("This title has no Title ID.".into());
            return;
        };
        let Some(xuid) = self.signed_in_xuid() else {
            self.achievements_page.unlock_error = Some("Sign in to unlock achievements.".into());
            return;
        };
        let Some(xbox) = self.xbox.as_ref() else {
            self.achievements_page.unlock_error = Some("Xbox authorization is not ready.".into());
            return;
        };
        let authorization = xbox.authorization.clone();
        let events_token = xbox.events_token.clone();
        if let Some(task) = self.achievements_page.unlock_task.take() {
            task.abort();
        }
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.achievements_page.unlocking = Some(achievement_id.clone());
        self.achievements_page.unlock_error = None;
        self.achievements_page.unlock_rx = Some(rx);
        self.achievements_page.unlock_task = Some(self.runtime.spawn(async move {
            let status = match crate::xbox::achievements::unlock_achievement(
                &authorization,
                &events_token,
                &xuid,
                title_id,
                service_config_id.as_deref(),
                &achievement_id,
            )
            .await
            {
                Ok(status) => status,
                Err(err) => ProgressStatus::Rejected(err.to_string()),
            };
            let _ = tx.send((achievement_id, status));
            ctx.request_repaint();
        }));
    }

    fn poll_unlock(&mut self) {
        let ready = self
            .achievements_page
            .unlock_rx
            .as_mut()
            .and_then(|rx| match rx.try_recv() {
                Ok(update) => Some(update),
                Err(tokio::sync::oneshot::error::TryRecvError::Empty) => None,
                Err(tokio::sync::oneshot::error::TryRecvError::Closed) => None,
            });
        let Some((id, status)) = ready else {
            return;
        };
        self.achievements_page.unlock_rx = None;
        self.achievements_page.unlock_task = None;
        if self.achievements_page.unlocking.as_deref() != Some(id.as_str()) {
            return;
        }
        self.achievements_page.unlocking = None;
        match status {
            ProgressStatus::Updated => {
                self.achievements_page.unlock_error = None;
                self.mark_unlocked(&id);
            }
            ProgressStatus::Unauthorized => {
                self.achievements_page.unlock_error =
                    Some("Xbox authorization was rejected.".into());
            }
            ProgressStatus::Forbidden => {
                self.achievements_page.unlock_error =
                    Some("Xbox refused this achievement update.".into());
            }
            ProgressStatus::Rejected(message) => {
                self.achievements_page.unlock_error = Some(message);
            }
        }
    }

    fn spawn_unlock_all(&mut self, ctx: egui::Context) {
        if self.achievements_page.unlock_all.is_some() || self.achievements_page.unlocking.is_some()
        {
            return;
        }
        let (ids, service_config_id) = {
            let Some(board) = self.achievements_page.board.as_ref() else {
                return;
            };
            let ids = board.locked_ids(self.achievements_page.supported_ids.as_ref());
            if ids.is_empty() {
                return;
            }
            (
                ids,
                board
                    .service_config_id
                    .clone()
                    .filter(|id| !id.trim().is_empty()),
            )
        };
        let Some(title_id) = self
            .achievements_page
            .selected
            .as_ref()
            .and_then(|title| title.title_id.as_deref())
            .and_then(parse_title_id)
        else {
            self.achievements_page.unlock_error = Some("This title has no Title ID.".into());
            return;
        };
        let Some(xuid) = self.signed_in_xuid() else {
            self.achievements_page.unlock_error = Some("Sign in to unlock achievements.".into());
            return;
        };
        let Some(xbox) = self.xbox.as_ref() else {
            self.achievements_page.unlock_error = Some("Xbox authorization is not ready.".into());
            return;
        };
        let total = ids.len();
        let job = UnlockAllJob {
            ids,
            title_id,
            authorization: xbox.authorization.clone(),
            events_token: xbox.events_token.clone(),
            xuid,
            service_config_id,
        };
        let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
        let (notes_tx, notes_rx) = tokio::sync::mpsc::unbounded_channel();
        let task = self
            .runtime
            .spawn(run_unlock_all(job, stop_rx, notes_tx, ctx));
        self.achievements_page.unlock_error = None;
        self.achievements_page.unlock_all = Some(UnlockAllRun {
            done: 0,
            total,
            stop: stop_tx,
            notes: notes_rx,
            task,
        });
    }

    fn poll_unlock_all(&mut self) {
        let mut notes = Vec::new();
        if let Some(run) = self.achievements_page.unlock_all.as_mut() {
            while let Ok(note) = run.notes.try_recv() {
                notes.push(note);
            }
        }
        for note in notes {
            match note {
                UnlockAllNote::Unlocked(id) => {
                    if let Some(run) = self.achievements_page.unlock_all.as_mut() {
                        run.done += 1;
                    }
                    self.mark_unlocked(&id);
                }
                UnlockAllNote::Failed { id, message } => {
                    let name = self
                        .achievements_page
                        .board
                        .as_ref()
                        .and_then(|board| {
                            board
                                .achievements
                                .iter()
                                .find(|achievement| achievement.id == id)
                        })
                        .map(|achievement| achievement.name.clone())
                        .unwrap_or(id);
                    let stopped = self
                        .achievements_page
                        .unlock_all
                        .as_ref()
                        .map(|run| format!(" Stopped after {} of {}.", run.done, run.total))
                        .unwrap_or_default();
                    self.achievements_page.unlock_error =
                        Some(format!("{name}: {message}{stopped}"));
                }
                UnlockAllNote::Finished => {
                    self.achievements_page.unlock_all = None;
                }
            }
        }
    }

    pub(super) fn stop_unlock_all(&mut self) {
        self.achievements_page.stop_unlock_all();
    }

    pub(super) fn mark_unlocked(&mut self, id: &str) {
        let Some(board) = &mut self.achievements_page.board else {
            return;
        };
        if let Some(achievement) = board
            .achievements
            .iter_mut()
            .find(|achievement| achievement.id == id)
        {
            achievement.progress_state = ProgressState::Unlocked;
            achievement.in_progress = false;
        }
    }

    fn spawn_game(&mut self, ctx: egui::Context, title_id: u64, lookup: bool) {
        let Some(xuid) = self.signed_in_xuid() else {
            self.achievements_page.cancel();
            self.achievements_page.board_error = Some("Sign in to load achievements.".into());
            return;
        };
        let Some(authorization) = self.xbox.as_ref().map(|xbox| xbox.authorization.clone()) else {
            self.achievements_page.cancel();
            self.achievements_page.board_error = Some("Xbox authorization is not ready.".into());
            return;
        };
        let language = crate::xbox::titles::accept_language(self.config.force_region);
        let (epoch, tx) = self.achievements_page.begin();
        self.achievements_page.task = Some(self.runtime.spawn(async move {
            let style =
                crate::xbox::achievements::fetch_unlock_style(&authorization, &xuid, title_id);
            let (title, achievements, style) = if lookup {
                let title_ids = [title_id];
                let (found, achievements, style) = tokio::join!(
                    crate::xbox::titles::lookup_titles(&authorization, &title_ids, &language),
                    crate::xbox::achievements::fetch_title_achievements(
                        &authorization,
                        &xuid,
                        title_id,
                        &language,
                    ),
                    style,
                );
                let achievements = achievements.map_err(|err| err.to_string());
                let title = title_from_lookup(title_id, found, achievements.as_ref().ok());
                (Some(Box::new(title)), achievements, style)
            } else {
                let (achievements, style) = tokio::join!(
                    crate::xbox::achievements::fetch_title_achievements(
                        &authorization,
                        &xuid,
                        title_id,
                        &language,
                    ),
                    style,
                );
                let achievements = achievements.map_err(|err| err.to_string());
                (None, achievements, style)
            };
            let _ = tx.send((
                epoch,
                GameLoad {
                    title_id,
                    title,
                    achievements,
                    style: style.map_err(|err| err.to_string()),
                },
            ));
            ctx.request_repaint();
        }));
    }

    fn apply_game(
        &mut self,
        title_id: u64,
        title: Option<Box<Title>>,
        achievements: Result<TitleAchievements, String>,
        style: Result<UnlockStyle, String>,
    ) {
        let current = self
            .achievements_page
            .selected
            .as_ref()
            .and_then(|title| title.title_id.as_deref())
            .and_then(parse_title_id);
        if current != Some(title_id) {
            return;
        }
        if let Some(title) = title {
            self.achievements_page.selected = Some(*title);
        }
        match achievements {
            Ok(board) => {
                if let Some(selected) = &mut self.achievements_page.selected
                    && is_placeholder_name(selected)
                    && let Some(name) = board.title_name.clone()
                {
                    selected.name = Some(name);
                }
                tracing::info!(
                    title_id,
                    count = board.achievements.len(),
                    "loaded achievements"
                );
                self.achievements_page.board = Some(board);
                self.achievements_page.board_error = None;
                let (block, supported) = event_limits(title_id, &style);
                self.achievements_page.event_block = block;
                self.achievements_page.supported_ids = supported;
                self.load_saved_queue(title_id);
            }
            Err(err) => {
                self.achievements_page.board = None;
                self.achievements_page.board_error = Some(err);
                self.achievements_page.event_block = None;
                self.achievements_page.supported_ids = None;
            }
        }
    }
}

async fn run_unlock_all(
    job: UnlockAllJob,
    mut stop: tokio::sync::watch::Receiver<bool>,
    notes: tokio::sync::mpsc::UnboundedSender<UnlockAllNote>,
    ctx: egui::Context,
) {
    for (index, id) in job.ids.iter().enumerate() {
        if index > 0 {
            tokio::select! {
                _ = tokio::time::sleep(UNLOCK_ALL_GAP) => {}
                _ = stop.changed() => {}
            }
        }
        if *stop.borrow() {
            break;
        }
        let status = crate::xbox::achievements::unlock_achievement(
            &job.authorization,
            &job.events_token,
            &job.xuid,
            job.title_id,
            job.service_config_id.as_deref(),
            id,
        )
        .await;
        let (note, failed) = match status {
            Ok(ProgressStatus::Updated) => (UnlockAllNote::Unlocked(id.clone()), false),
            Ok(ProgressStatus::Unauthorized) => (
                UnlockAllNote::Failed {
                    id: id.clone(),
                    message: "Xbox authorization was rejected.".into(),
                },
                true,
            ),
            Ok(ProgressStatus::Forbidden) => (
                UnlockAllNote::Failed {
                    id: id.clone(),
                    message: "Xbox refused this achievement update.".into(),
                },
                true,
            ),
            Ok(ProgressStatus::Rejected(message)) => (
                UnlockAllNote::Failed {
                    id: id.clone(),
                    message,
                },
                true,
            ),
            Err(err) => (
                UnlockAllNote::Failed {
                    id: id.clone(),
                    message: err.to_string(),
                },
                true,
            ),
        };
        let _ = notes.send(note);
        ctx.request_repaint();
        if failed {
            break;
        }
    }
    let _ = notes.send(UnlockAllNote::Finished);
    ctx.request_repaint();
}

fn title_from_lookup(
    title_id: u64,
    lookup: Result<TitleLookup, crate::error::Error>,
    achievements: Option<&TitleAchievements>,
) -> Title {
    let mut title = lookup
        .ok()
        .and_then(|lookup| lookup.titles.into_iter().next())
        .unwrap_or_else(|| Title {
            title_id: Some(title_id.to_string()),
            ..Title::default()
        });
    if title
        .title_id
        .as_deref()
        .is_none_or(|id| id.trim().is_empty())
    {
        title.title_id = Some(title_id.to_string());
    }
    if is_placeholder_name(&title) {
        title.name = achievements
            .and_then(|board| board.title_name.clone())
            .or_else(|| Some(format!("Title {title_id}")));
    }
    title
}

fn is_placeholder_name(title: &Title) -> bool {
    let Some(name) = title
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
    else {
        return true;
    };
    match title.title_id.as_deref() {
        Some(id) => name == format!("Title {id}"),
        None => false,
    }
}

fn event_limits(
    title_id: u64,
    style: &Result<UnlockStyle, String>,
) -> (Option<String>, Option<HashSet<String>>) {
    if !matches!(style, Ok(UnlockStyle::Event)) {
        return (None, None);
    }
    match crate::xbox::events::missing_event_support(title_id) {
        Ok(Some(message)) => (Some(message.to_owned()), None),
        Ok(None) => match crate::xbox::events::partial_event_ids(title_id) {
            Ok(ids) => (None, ids),
            Err(err) => (Some(err.to_string()), None),
        },
        Err(err) => (Some(err.to_string()), None),
    }
}

fn paint_board(
    ui: &mut egui::Ui,
    title: &Title,
    board: &TitleAchievements,
    filter: AchievementFilter,
    list_query: &mut String,
    chosen: &mut Option<String>,
    state: &BoardUi<'_>,
) -> (AchievementFilter, Option<BodyAction>) {
    let header_action = game_header(ui, title, Some(board), state.unlock_all.as_ref());
    ui.add_space(10.0);
    let filter = filter_row(ui, filter, list_query);
    if state.supported_ids.is_some() {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(PARTIAL_NOTE).size(13.0).color(WARN));
    }
    if let Some(err) = state.event_block.or(state.unlock_error) {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(err).size(13.0).color(ERROR));
    }
    ui.add_space(8.0);
    let bulk_running = state
        .unlock_all
        .is_some_and(|state| state.running.is_some());
    let unlock = achievement_list(
        ui,
        board,
        filter,
        list_query,
        chosen,
        state.unlocking,
        state.event_block.is_none() && !bulk_running,
        state.supported_ids,
    );
    let action = match (header_action, unlock) {
        (Some(UnlockAllAction::Start), _) => Some(BodyAction::UnlockAll),
        (Some(UnlockAllAction::Stop), _) => Some(BodyAction::StopUnlockAll),
        (None, Some(id)) => Some(BodyAction::Unlock(id)),
        (None, None) => None,
    };
    (filter, action)
}

fn game_header(
    ui: &mut egui::Ui,
    title: &Title,
    board: Option<&TitleAchievements>,
    unlock_all: Option<&UnlockAllUi>,
) -> Option<UnlockAllAction> {
    let mut action = None;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(76.0, 80.0), egui::Sense::hover());
        let cover = rect.with_min_y(rect.top() + 4.0);
        theme::slab(ui, cover, 4.0);
        theme::cover(ui, cover.shrink(3.0), title.cover_url());
        ui.add_space(14.0);
        let reserve = if unlock_all.is_some() { 210.0 } else { 0.0 };
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - reserve).max(120.0));
            ui.spacing_mut().item_spacing.y = 3.0;
            theme::heading(ui, title_name(title), 28.0);
            let id = title.title_id.as_deref().filter(|id| !id.is_empty());
            let mut facts = Vec::new();
            if let Some(board) = board {
                facts.push(board.unlocked_label());
                facts.push(format!("{} G", board.gamerscore_label()));
            }
            facts.extend(id.map(|id| format!("Title ID {id}")));
            ui.add(
                egui::Label::new(
                    egui::RichText::new(facts.join("  ·  "))
                        .size(13.0)
                        .color(MUTED),
                )
                .truncate(),
            );
            if let Some(board) = board {
                ui.add_space(5.0);
                let (bar, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 5.0),
                    egui::Sense::hover(),
                );
                theme::progress_bar(ui, bar, board.progress_fraction());
            }
        });
        if let Some(unlock_all) = unlock_all {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(8.0);
                action = unlock_all_row(ui, unlock_all);
            });
        }
    });
    action
}

fn unlock_all_row(ui: &mut egui::Ui, state: &UnlockAllUi) -> Option<UnlockAllAction> {
    if let Some((done, total)) = state.running {
        let stop = theme::plain_button(ui, "Stop", true, 34.0).clicked();
        ui.label(
            egui::RichText::new(format!("Unlocking {done} of {total}…"))
                .size(13.0)
                .color(MUTED),
        );
        return stop.then_some(UnlockAllAction::Stop);
    }
    theme::primary_button(ui, "Unlock all", state.ready, 34.0)
        .on_hover_text(
            state
                .hint
                .unwrap_or("Unlocks every locked achievement for this game."),
        )
        .clicked()
        .then_some(UnlockAllAction::Start)
}

fn filter_row(
    ui: &mut egui::Ui,
    mut filter: AchievementFilter,
    list_query: &mut String,
) -> AchievementFilter {
    ui.horizontal(|ui| {
        let choices = AchievementFilter::ALL.map(|choice| (choice, choice.label()));
        theme::segments(ui, &mut filter, &choices, theme::SEARCH_OUTER_HEIGHT);
        theme::search_field(ui, list_query, "Search achievements", 260.0);
    });
    filter
}

fn achievement_list(
    ui: &mut egui::Ui,
    board: &TitleAchievements,
    filter: AchievementFilter,
    list_query: &str,
    chosen: &mut Option<String>,
    unlocking: Option<&str>,
    unlocks_enabled: bool,
    supported_ids: Option<&HashSet<String>>,
) -> Option<String> {
    let needle = list_query.trim().to_lowercase();
    let matched: Vec<&Achievement> = board
        .achievements
        .iter()
        .filter(|achievement| filter.matches(achievement) && matches_text(achievement, &needle))
        .collect();
    if matched.is_empty() {
        let message = if needle.is_empty() {
            filter.empty_message(board.achievements.len())
        } else {
            "No achievements match."
        };
        theme::empty(ui, Lucide::Trophy, message);
        return None;
    }

    let mut index = chosen
        .as_deref()
        .and_then(|id| matched.iter().position(|achievement| achievement.id == id))
        .or_else(|| {
            matched
                .iter()
                .position(|achievement| !achievement.is_unlocked())
        })
        .unwrap_or(0);
    let step = if theme::pressed(ui, egui::Key::ArrowDown) {
        (index + 1 < matched.len()).then_some(index + 1)
    } else if theme::pressed(ui, egui::Key::ArrowUp) {
        index.checked_sub(1)
    } else {
        None
    };
    index = step.unwrap_or(index);

    let supported = |achievement: &Achievement| {
        supported_ids.is_none_or(|ids| ids.contains(achievement.id.as_str()))
    };
    let state = |achievement: &Achievement| UnlockState {
        pending: unlocking == Some(achievement.id.as_str()),
        supported: supported(achievement),
        enabled: unlocks_enabled && supported(achievement),
    };
    let mut unlock = None;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        let list_w = ui.available_width() - PANEL_W - 28.0;
        let size = egui::vec2(list_w, ui.available_height());
        ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
            let list = egui::ScrollArea::vertical()
                .id_salt("achievement_rows")
                .auto_shrink([false, false])
                .show_rows(ui, ROW_H, matched.len(), |ui, range| {
                    for row in range {
                        let achievement = matched[row];
                        let (clicked, wanted) =
                            achievement_row(ui, achievement, row == index, state(achievement));
                        if clicked {
                            index = row;
                        }
                        if wanted {
                            unlock = Some(achievement.id.clone());
                        }
                    }
                });
            if step.is_some() {
                let top = index as f32 * ROW_H;
                theme::keep_in_view(ui.ctx(), list, top, top + ROW_H);
            }
        });
        ui.add_space(14.0);
        let achievement = matched[index];
        if achievement_panel(ui, achievement, state(achievement)) {
            unlock = Some(achievement.id.clone());
        }
    });
    *chosen = Some(matched[index].id.clone());
    unlock
}

#[derive(Clone, Copy)]
struct UnlockState {
    pending: bool,
    supported: bool,
    enabled: bool,
}

fn matches_text(achievement: &Achievement, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    achievement.name.to_lowercase().contains(needle)
        || achievement.description.to_lowercase().contains(needle)
        || achievement
            .locked_description
            .to_lowercase()
            .contains(needle)
}

/// Whether the row was clicked, and whether its Unlock was.
fn achievement_row(
    ui: &mut egui::Ui,
    achievement: &Achievement,
    chosen: bool,
    state: UnlockState,
) -> (bool, bool) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), ROW_H),
        egui::Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            true,
            chosen,
            &achievement.name,
        )
    });
    let unlocked = achievement.is_unlocked();
    // Room for the ghost, and for the scroll bar.
    let rect = rect.with_max_x(rect.right() - 14.0);
    let pointed = ui.rect_contains_pointer(rect);
    let (color, detail) = if chosen {
        theme::slab(ui, rect.shrink2(egui::vec2(0.0, 3.0)), 4.0);
        (theme::ON_SLAB, theme::ON_SLAB_MUTED)
    } else {
        if pointed || response.has_focus() {
            ui.painter()
                .rect_filled(rect, egui::CornerRadius::ZERO, theme::CARD_HOVER);
        }
        theme::rule(ui, rect);
        (if unlocked { MUTED } else { TEXT }, MUTED)
    };

    let middle = rect.center().y;
    let icon = egui::Rect::from_center_size(
        egui::pos2(rect.left() + 24.0, middle),
        egui::vec2(28.0, 28.0),
    );
    paint_icon(ui, icon, achievement.icon_url.as_deref(), chosen);
    let mut right = rect.right() - 12.0;
    let mut column = |text: String, width: f32, font: egui::FontId, color: Color32| {
        ui.painter().text(
            egui::pos2(right, middle),
            egui::Align2::RIGHT_CENTER,
            text,
            font,
            color,
        );
        right -= width;
    };
    let score = format!("{} G", achievement.gamerscore);
    column(score, 58.0, theme::bold(13.0), color);
    let rarity = achievement
        .rarity
        .as_ref()
        .and_then(|rarity| rarity.percentage);
    let small = egui::FontId::proportional(12.5);
    let rarity = rarity.map_or(String::new(), |percentage| format!("{percentage:.1}%"));
    column(rarity, 60.0, small, detail);

    let mut unlock = false;
    if pointed && !chosen && !unlocked && state.enabled && !state.pending {
        let button = egui::Rect::from_min_max(
            egui::pos2(right - 66.0, middle - 13.0),
            egui::pos2(right, middle + 13.0),
        );
        let id = ui.id().with(("unlock", &achievement.id));
        let click = ui
            .interact(button, id, egui::Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        click.widget_info(|| {
            let label = format!("Unlock {}", achievement.name);
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
        });
        theme::slab(ui, button, if click.hovered() { 3.0 } else { 2.0 });
        ui.painter().text(
            button.center(),
            egui::Align2::CENTER_CENTER,
            "Unlock",
            theme::bold(12.0),
            theme::ON_SLAB,
        );
        right -= 78.0;
        unlock = click.clicked();
    }

    let left = icon.right() + 12.0;
    let width = right - left - 8.0;
    let name = theme::fit_line(ui, &achievement.name, theme::title(16.5), color, width);
    let place =
        egui::Rect::from_min_size(egui::pos2(left, middle - name.size().y / 2.0), name.size());
    ui.painter().galley(place.min, name, color);
    if unlocked {
        ui.painter()
            .hline(place.x_range(), middle + 2.0, egui::Stroke::new(1.5, color));
    }
    let clicked = response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked();
    (clicked, unlock)
}

/// The chosen achievement up close. True when it should be unlocked.
fn achievement_panel(ui: &mut egui::Ui, achievement: &Achievement, state: UnlockState) -> bool {
    let height = (ui.available_height() - 10.0).min(420.0);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(PANEL_W, ui.available_height()),
        egui::Sense::hover(),
    );
    let panel =
        egui::Rect::from_min_size(rect.min + egui::vec2(0.0, 6.0), egui::vec2(PANEL_W, height));
    theme::panel(ui, panel, 7.0);
    let inner = panel.shrink(22.0);
    let bottom = inner.with_min_y(inner.bottom() - 36.0);
    let text = inner.with_max_y(bottom.top() - 10.0);
    let mut unlock = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(text), |ui| {
        egui::ScrollArea::vertical()
            .id_salt(&achievement.id)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(inner.width());
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.vertical(|ui| {
                    if height > 260.0 {
                        let size = egui::vec2(84.0, 84.0);
                        let (icon, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                        paint_icon(ui, icon, achievement.icon_url.as_deref(), true);
                        ui.add_space(8.0);
                    }
                    ui.label(egui::RichText::new(&achievement.name).font(theme::title(25.0)));
                    let description = achievement.shown_description();
                    if !description.trim().is_empty() {
                        ui.label(egui::RichText::new(description).size(14.0));
                    }
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(meta_line(achievement))
                            .size(12.5)
                            .color(MUTED),
                    );
                });
            });
    });
    ui.scope_builder(egui::UiBuilder::new().max_rect(bottom), |ui| {
        ui.horizontal_centered(|ui| {
            if !achievement.is_unlocked() {
                let label = if state.pending {
                    "Unlocking…"
                } else {
                    "Unlock"
                };
                let ready = state.enabled && !state.pending;
                let button = theme::primary_button(ui, label, ready, 36.0);
                unlock = button.clicked();
                if !state.supported {
                    button.on_hover_text("Not supported yet");
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{} G", achievement.gamerscore))
                        .font(theme::title(25.0))
                        .color(TEXT),
                );
            });
        });
    });
    unlock
}

fn paint_icon(ui: &egui::Ui, rect: egui::Rect, url: Option<&str>, chosen: bool) {
    if let Some(url) = url {
        egui::Image::from_uri(url)
            .fit_to_exact_size(rect.size())
            .paint_at(ui, rect);
        return;
    }
    let color = if chosen { TEXT } else { MUTED };
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::ZERO,
        egui::Stroke::new(1.0, color),
        egui::StrokeKind::Inside,
    );
    let size = rect.size() * 0.5;
    Lucide::Trophy
        .size(size.x)
        .color(color)
        .stroke_width(1.75)
        .image()
        .paint_at(ui, egui::Rect::from_center_size(rect.center(), size));
}

fn meta_line(achievement: &Achievement) -> String {
    let mut parts = vec![achievement.status_label().to_owned()];
    if achievement.is_unlocked()
        && let Some(time) = achievement.unlocked_at.as_deref()
    {
        parts.push(format_unlocked(time));
    }
    if let Some(rarity) = achievement
        .rarity
        .as_ref()
        .and_then(|rarity| rarity.label())
    {
        parts.push(rarity);
    }
    if achievement.is_secret {
        parts.push("Secret".to_owned());
    }
    parts.join(" · ")
}

fn format_unlocked(raw: &str) -> String {
    let bytes = raw.as_bytes();
    if raw.len() >= 16 && bytes.get(10) == Some(&b'T') && bytes.get(13) == Some(&b':') {
        format!("{} {}", &raw[..10], &raw[11..16])
    } else {
        raw.to_owned()
    }
}
