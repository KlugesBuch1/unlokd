use eframe::egui::{self};

use egui_lucide::Lucide;

use super::UnlokdApp;
use super::theme::{self, ACCENT, ERROR, MUTED, TEXT};
use crate::xbox::achievements::ProgressStatus;
use crate::xbox::queue::{UnlockQueue, build_queue, load_queue, save_queue};
use crate::xbox::titles::parse_title_id;

const FORM_W: f32 = 312.0;
const QUEUE_ROW_H: f32 = 44.0;

struct ActiveWait {
    id: String,
    seconds: u64,
    started: std::time::Instant,
}

enum BuiltQueue {
    Ready(UnlockQueue),
    Partial(UnlockQueue),
}

enum AutoNote {
    Waiting {
        id: String,
        name: String,
        seconds: u64,
    },
    Rolled {
        id: String,
        seconds: u64,
    },
    Unlocked(String),
    Failed {
        id: String,
        message: String,
    },
    Finished,
}

pub(super) struct AutoUnlock {
    pub title_id: String,
    pub gamertag: String,
    pub delays_open: bool,
    delay_draft: Option<UnlockQueue>,
    skips_open: bool,
    skip_draft: Option<UnlockQueue>,
    partial_open: bool,
    pending_partial: Option<UnlockQueue>,
    pub queue: Option<UnlockQueue>,
    pub error: Option<String>,
    pub fetching: bool,
    fetch_rx: Option<tokio::sync::oneshot::Receiver<(u64, Result<BuiltQueue, String>)>>,
    pub running: bool,
    spoof_halted: bool,
    active_wait: Option<ActiveWait>,
    stop: Option<tokio::sync::watch::Sender<bool>>,
    task: Option<tokio::task::JoinHandle<()>>,
    notes: Option<tokio::sync::mpsc::UnboundedReceiver<AutoNote>>,
    pub status: Option<String>,
}

impl AutoUnlock {
    pub(super) fn new() -> Self {
        Self {
            title_id: String::new(),
            gamertag: String::new(),
            delays_open: false,
            delay_draft: None,
            skips_open: false,
            skip_draft: None,
            partial_open: false,
            pending_partial: None,
            queue: None,
            error: None,
            fetching: false,
            fetch_rx: None,
            running: false,
            spoof_halted: false,
            active_wait: None,
            stop: None,
            task: None,
            notes: None,
            status: None,
        }
    }
}

impl AutoUnlock {
    pub(super) fn dialog_open(&self) -> bool {
        self.delays_open || self.skips_open || self.partial_open
    }
}

impl UnlokdApp {
    /// What to unlock and how on the left, the way there on the right.
    pub(super) fn auto_unlock_page(&mut self, ui: &mut egui::Ui) {
        self.ensure_saved_queue();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let size = egui::vec2(FORM_W, ui.available_height());
            ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(FORM_W);
                ui.spacing_mut().item_spacing.x = 8.0;
                egui::ScrollArea::vertical()
                    .id_salt("auto_form")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.auto_form(ui));
            });
            ui.add_space(40.0);
            ui.vertical(|ui| {
                let width = ui.available_width();
                self.draw_queue_list(ui, width);
            });
        });
        self.delays_window(ui.ctx());
        self.skips_window(ui.ctx());
        self.partial_window(ui.ctx());
    }

    fn auto_form(&mut self, ui: &mut egui::Ui) {
        let mut build = false;
        let mut edit = false;
        let mut skips = false;
        let width = ui.available_width() - 12.0;
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Title ID").size(13.0).color(MUTED));
        theme::text_field(ui, &mut self.auto.title_id, "Title ID", width);
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("Gamertag to follow")
                .size(13.0)
                .color(MUTED),
        );
        theme::text_field(ui, &mut self.auto.gamertag, "Gamertag", width);
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            let ready = !self.auto.fetching && !self.auto.partial_open;
            build = theme::primary_button(ui, "Build queue", ready, 34.0).clicked();
            let idle = !self.auto.fetching;
            edit = theme::plain_button(ui, "Delays", idle, 34.0).clicked();
            skips = theme::plain_button(ui, "Skips", idle, 34.0).clicked();
        });
        ui.add_space(12.0);

        let mut changed = option(
            ui,
            "Stop when spoofing fails",
            &mut self.config.stop_on_spoof_fail,
        );
        ui.add_space(4.0);
        let randomized = option(ui, "Random delays", &mut self.config.use_randomized_delays);
        if randomized && !self.config.use_randomized_delays {
            self.clear_rolled_delays();
        }
        changed |= randomized;
        if changed {
            self.persist_config();
        }
        if build {
            self.fetch_reference(ui.ctx().clone());
        }
        if edit {
            self.open_delay_editor();
        }
        if skips {
            self.open_skip_editor();
        }
        self.draw_queue_total(ui);
        ui.add_space(12.0);
        self.draw_start_stop(ui);
        self.draw_auto_status(ui);
    }

    fn draw_queue_total(&mut self, ui: &mut egui::Ui) {
        if self.config.use_randomized_delays {
            self.fill_missing_rolls();
        }
        let Some(entries) = self.auto.queue.as_ref().map(|queue| &queue.entries) else {
            return;
        };
        if entries.is_empty() {
            return;
        }
        let total = scheduled_seconds(entries);
        let run = pending_seconds(entries, self.config.use_randomized_delays);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs(1));
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.set_min_height(30.0);
            ui.label(egui::RichText::new("Total").size(13.0).color(MUTED));
            let randomized = self.config.use_randomized_delays;
            let mut text = egui::RichText::new(format_hms(total)).font(theme::title(22.0));
            if randomized {
                text = text.strikethrough().color(MUTED);
            }
            ui.label(text);
            if randomized {
                ui.label(
                    egui::RichText::new(format_hms(randomized_seconds(entries)))
                        .font(theme::title(22.0))
                        .color(TEXT),
                );
            }
        });
        ui.label(
            egui::RichText::new(finish_stamp(run))
                .size(13.0)
                .color(MUTED),
        );
    }

    fn draw_start_stop(&mut self, ui: &mut egui::Ui) {
        if self.spoof.live {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        }
        let mut start = false;
        let mut stop = false;
        ui.horizontal(|ui| {
            let ready = !self.auto.running && !self.auto.fetching;
            start = theme::primary_button(ui, "Start", ready, 38.0).clicked();
            let busy = self.auto.running || self.spoof.live;
            stop = theme::plain_button(ui, "Stop", busy, 38.0).clicked();
        });
        ui.add_space(6.0);
        let color = match self.spoof.code {
            Some(code) if !(200..300).contains(&code) => ERROR,
            _ if self.spoof.live => TEXT,
            _ => MUTED,
        };
        ui.label(
            egui::RichText::new(self.spoof_status_line())
                .size(13.0)
                .color(color),
        );
        if start {
            self.start_auto_unlock(ui.ctx().clone());
        }
        if stop {
            self.stop_auto_unlock();
            self.stop_spoofing();
        }
    }

    fn spoof_status_line(&self) -> String {
        if !self.spoof.live {
            return "Spoofing not yet started.".into();
        }
        let clock = self
            .spoof
            .started_at
            .map(|started| format_hms(started.elapsed().as_secs()))
            .unwrap_or_else(|| "00:00:00".to_owned());
        match self.spoof.code {
            Some(code) => format!("Spoofing for: {clock} ({code})"),
            None => format!("Spoofing for: {clock}"),
        }
    }

    fn ensure_saved_queue(&mut self) {
        if self.auto.queue.is_some() {
            return;
        }
        if let Ok(Some(queue)) = load_queue() {
            self.auto.queue = Some(queue);
        }
    }

    fn draw_queue_list(&mut self, ui: &mut egui::Ui, width: f32) {
        if self.config.use_randomized_delays {
            self.fill_missing_rolls();
        }
        let Some(entries) = self.auto.queue.as_ref().map(|queue| queue.entries.clone()) else {
            theme::empty(
                ui,
                Lucide::ListTodo,
                "Enter a Title ID and a gamertag that has the achievements, then build the queue.",
            );
            return;
        };
        if entries.is_empty() {
            return;
        }
        let current = entries.iter().position(|entry| !entry.done && !entry.skip);
        let show_randomized = self.config.use_randomized_delays;
        let mut elapsed = 0_u64;
        let mut rolled_elapsed = 0_u64;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let row_w = ui.available_width();
                let row_w = if row_w.is_finite() { row_w } else { width };
                for (index, entry) in entries.iter().enumerate() {
                    let (time, randomized) = if entry.skip {
                        ("Skipped".to_owned(), None)
                    } else {
                        elapsed = elapsed.saturating_add(entry.delay_seconds);
                        let randomized = if show_randomized {
                            entry.rolled_delay.map(|delay| {
                                rolled_elapsed = rolled_elapsed.saturating_add(delay);
                                format_hms(rolled_elapsed)
                            })
                        } else {
                            None
                        };
                        (format_hms(elapsed), randomized)
                    };
                    let step = Step {
                        first: index == 0,
                        last: index + 1 == entries.len(),
                        done: entry.done,
                        skip: entry.skip,
                        next: current == Some(index),
                    };
                    queue_row(ui, row_w, &entry.name, &time, randomized.as_deref(), step);
                }
            });
    }

    fn fill_missing_rolls(&mut self) {
        let settings = self.config.randomize_delays.clone();
        let Some(queue) = &mut self.auto.queue else {
            return;
        };
        for entry in queue.entries.iter_mut().filter(|entry| !entry.skip) {
            if entry.rolled_delay.is_none() {
                entry.rolled_delay = Some(crate::config::randomize_delay(
                    entry.delay_seconds,
                    &settings,
                ));
            }
        }
    }

    fn clear_rolled_delays(&mut self) {
        let Some(queue) = &mut self.auto.queue else {
            return;
        };
        for entry in &mut queue.entries {
            entry.rolled_delay = None;
        }
    }

    pub(super) fn draw_auto_status(&mut self, ui: &mut egui::Ui) {
        if self.auto.running || self.auto.fetching {
            ui.ctx().request_repaint();
        }
        if self.auto.fetching {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    egui::RichText::new("Building queue…")
                        .size(13.0)
                        .color(MUTED),
                );
            });
        } else if !self.auto.running
            && let Some(status) = &self.auto.status
        {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(status).size(13.0).color(MUTED));
        }
        if self.auto.running {
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("Spoofing this game while auto unlock runs.")
                    .size(14.0)
                    .color(TEXT),
            );
            if let Some(status) = &self.auto.status {
                ui.label(egui::RichText::new(status).size(13.0).color(MUTED));
            }
            if let Some(err) = &self.spoof.error {
                ui.label(egui::RichText::new(err).size(13.0).color(ERROR));
            }
        }
        if let Some(err) = &self.auto.error {
            ui.add_space(6.0);
            ui.label(egui::RichText::new(err).size(13.0).color(ERROR));
        }
    }

    pub(super) fn poll_auto_unlock(&mut self) {
        self.poll_reference();
        let notes = {
            let Some(rx) = self.auto.notes.as_mut() else {
                return;
            };
            let mut notes = Vec::new();
            while let Ok(note) = rx.try_recv() {
                notes.push(note);
            }
            notes
        };
        for note in notes {
            self.apply_auto_note(note);
        }
    }

    pub(super) fn load_saved_queue(&mut self, title_id: u64) {
        if self.auto.running {
            return;
        }
        match load_queue() {
            Ok(Some(queue)) if queue.title_id == title_id => {
                self.auto.gamertag = queue.gamertag.clone();
                self.auto.queue = Some(queue);
                self.auto.error = None;
            }
            Ok(_) => {
                if self
                    .auto
                    .queue
                    .as_ref()
                    .is_some_and(|queue| queue.title_id != title_id)
                {
                    self.auto.queue = None;
                }
            }
            Err(err) => self.auto.error = Some(err.to_string()),
        }
    }

    pub(super) fn halt_unlock_for_spoof(&mut self) {
        if !self.config.stop_on_spoof_fail || !self.auto.running {
            return;
        }
        self.auto.spoof_halted = true;
        self.stop_auto_unlock();
        self.auto.error = Some("Unlocking stopped because spoofing failed.".into());
    }

    pub(super) fn stop_auto_unlock(&mut self) {
        self.remember_remaining_wait();
        if let Some(stop) = &self.auto.stop {
            let _ = stop.send(true);
        }
        self.auto.running = false;
        self.auto.status = None;
        if let Err(err) = self.persist_queue() {
            self.auto.error = Some(err);
        }
    }

    fn open_delay_editor(&mut self) {
        match load_queue() {
            Ok(Some(queue)) => {
                self.auto.delay_draft = Some(queue);
                self.auto.delays_open = true;
                self.auto.error = None;
            }
            Ok(None) => self.auto.error = Some("No saved queue yet.".into()),
            Err(err) => self.auto.error = Some(err.to_string()),
        }
    }

    fn delays_window(&mut self, ctx: &egui::Context) {
        if !self.auto.delays_open {
            return;
        }
        let mut open = true;
        let mut save = false;
        let mut cancel = false;
        egui::Window::new("Delays")
            .open(&mut open)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .default_width(520.0)
            .show(ctx, |ui| {
                let Some(queue) = self.auto.delay_draft.as_mut() else {
                    ui.label(egui::RichText::new("No queue yet.").size(14.0).color(MUTED));
                    return;
                };
                ui.label(
                    egui::RichText::new(format!("{} · Title {}", queue.gamertag, queue.title_id))
                        .size(13.0)
                        .color(MUTED),
                );
                ui.add_space(4.0);
                let edited = scheduled_seconds(&queue.entries);
                let run = pending_seconds(&queue.entries, false);
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs(1));
                ui.label(
                    egui::RichText::new(format!(
                        "Total {}    {}",
                        format_hms(edited),
                        finish_stamp(run)
                    ))
                    .font(egui::FontId::proportional(14.0))
                    .color(TEXT),
                );
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .max_height(420.0)
                    .show(ui, |ui| {
                        for (index, entry) in queue.entries.iter_mut().enumerate() {
                            ui.horizontal(|ui| {
                                ui.set_min_width(480.0);
                                let name = if entry.done {
                                    format!("{}. {} · done", index + 1, entry.name)
                                } else {
                                    format!("{}. {}", index + 1, entry.name)
                                };
                                ui.label(egui::RichText::new(name).size(14.0).color(TEXT).strong());
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            egui::RichText::new("sec").size(12.0).color(MUTED),
                                        );
                                        let mut seconds = entry.delay_seconds.to_string();
                                        let field = ui.add(
                                            egui::TextEdit::singleline(&mut seconds)
                                                .desired_width(72.0),
                                        );
                                        if field.changed()
                                            && let Ok(value) = seconds.trim().parse::<u64>()
                                        {
                                            if entry.delay_seconds != value {
                                                entry.remaining_seconds = None;
                                            }
                                            entry.delay_seconds = value;
                                        }
                                    },
                                );
                            });
                            ui.add_space(6.0);
                        }
                    });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if theme::primary_button(ui, "Save", true, 34.0).clicked() {
                        save = true;
                    }
                    if theme::plain_button(ui, "Cancel", true, 34.0).clicked() {
                        cancel = true;
                    }
                });
            });
        if save {
            let Some(queue) = self.auto.delay_draft.clone() else {
                self.auto.delays_open = false;
                return;
            };
            if let Err(err) = save_queue(&queue) {
                self.auto.error = Some(err.to_string());
                return;
            }
            self.auto.queue = Some(queue);
            self.auto.delay_draft = None;
            self.auto.delays_open = false;
            self.auto.error = None;
            if !self.auto.running {
                self.auto.status = Some("Saved delays.".into());
            }
        } else if cancel || !open {
            self.auto.delay_draft = None;
            self.auto.delays_open = false;
        }
    }

    fn open_skip_editor(&mut self) {
        match load_queue() {
            Ok(Some(queue)) => {
                self.auto.skip_draft = Some(queue);
                self.auto.skips_open = true;
                self.auto.error = None;
            }
            Ok(None) => self.auto.error = Some("No saved queue yet.".into()),
            Err(err) => self.auto.error = Some(err.to_string()),
        }
    }

    fn skips_window(&mut self, ctx: &egui::Context) {
        if !self.auto.skips_open {
            return;
        }
        let mut open = true;
        let mut save = false;
        let mut cancel = false;
        egui::Window::new("Add skips")
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .id(egui::Id::new("add-skips-edge"))
            .open(&mut open)
            .auto_sized()
            .resizable(false)
            .collapsible(false)
            .frame(
                egui::Frame::window(&ctx.global_style()).inner_margin(egui::Margin {
                    left: 12,
                    right: 0,
                    top: 8,
                    bottom: 8,
                }),
            )
            .show(ctx, |ui| {
                let Some(queue) = self.auto.skip_draft.as_mut() else {
                    ui.label(egui::RichText::new("No queue yet.").size(14.0).color(MUTED));
                    return;
                };
                {
                    let scroll = &mut ui.style_mut().spacing.scroll;
                    scroll.floating = false;
                    scroll.bar_width = 8.0;
                    scroll.bar_inner_margin = 0.0;
                    scroll.bar_outer_margin = 0.0;
                }
                let font = egui::FontId::proportional(14.0);
                let text_width =
                    queue
                        .entries
                        .iter()
                        .enumerate()
                        .fold(0.0_f32, |widest, (index, entry)| {
                            let label = format!("{}. {}", index + 1, entry.name);
                            let width = ui
                                .painter()
                                .layout_no_wrap(label, font.clone(), TEXT)
                                .size()
                                .x;
                            widest.max(width)
                        });
                let width = (text_width + 40.0).clamp(220.0, 560.0);
                ui.set_min_width(width);
                ui.set_max_width(width);
                ui.label(
                    egui::RichText::new(format!("{} · Title {}", queue.gamertag, queue.title_id))
                        .size(13.0)
                        .color(MUTED),
                );
                ui.add_space(8.0);
                let list_height = (queue.entries.len().max(1) as f32 * 30.0).min(420.0);
                egui::ScrollArea::vertical()
                    .max_height(list_height)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (index, entry) in queue.entries.iter_mut().enumerate() {
                            let label = format!("{}. {}", index + 1, entry.name);
                            option(ui, &label, &mut entry.skip);
                        }
                    });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if theme::primary_button(ui, "Save", true, 34.0).clicked() {
                        save = true;
                    }
                    if theme::plain_button(ui, "Cancel", true, 34.0).clicked() {
                        cancel = true;
                    }
                });
            });
        if save {
            let Some(queue) = self.auto.skip_draft.clone() else {
                self.auto.skips_open = false;
                return;
            };
            if let Err(err) = save_queue(&queue) {
                self.auto.error = Some(err.to_string());
                return;
            }
            self.auto.queue = Some(queue);
            self.auto.skip_draft = None;
            self.auto.skips_open = false;
            self.auto.error = None;
            if !self.auto.running {
                self.auto.status = Some("Saved skips.".into());
            }
        } else if cancel || !open {
            self.auto.skip_draft = None;
            self.auto.skips_open = false;
        }
    }

    fn fetch_reference(&mut self, ctx: egui::Context) {
        let gamertag = self.auto.gamertag.trim().to_owned();
        if self.auto.fetching || self.auto.partial_open {
            return;
        }
        if gamertag.is_empty() {
            self.auto.error = Some("Enter a gamertag.".into());
            return;
        }
        let Some(title_id) = parse_title_id(&self.auto.title_id) else {
            self.auto.error = Some("Enter a Title ID.".into());
            return;
        };
        let Some(xuid) = self.signed_in_xuid() else {
            self.auto.error = Some("Sign in first.".into());
            return;
        };
        let Some(authorization) = self.xbox.as_ref().map(|xbox| xbox.authorization.clone()) else {
            self.auto.error = Some("Xbox authorization is not ready.".into());
            return;
        };
        let language = crate::xbox::titles::accept_language(self.config.force_region);
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.auto.fetching = true;
        self.auto.error = None;
        self.auto.status = None;
        self.auto.fetch_rx = Some(rx);
        self.runtime.spawn(async move {
            let result = async {
                let style =
                    crate::xbox::achievements::fetch_unlock_style(&authorization, &xuid, title_id)
                        .await?;
                let partial = if style == crate::xbox::achievements::UnlockStyle::Event {
                    if let Some(message) = crate::xbox::events::missing_event_support(title_id)? {
                        return Err(crate::error::Error::Xbox(message.into()));
                    }
                    crate::xbox::events::partial_event_ids(title_id)?
                } else {
                    None
                };
                let reference_xuid =
                    crate::xbox::profile::xuid_for_gamertag(&authorization, &gamertag).await?;
                let reference = crate::xbox::achievements::fetch_title_achievements(
                    &authorization,
                    &reference_xuid,
                    title_id,
                    &language,
                )
                .await?;
                let local = crate::xbox::achievements::fetch_title_achievements(
                    &authorization,
                    &xuid,
                    title_id,
                    &language,
                )
                .await?;
                let queue = build_queue(title_id, &gamertag, &local, &reference, partial.as_ref());
                if queue.entries.is_empty() {
                    let message = if partial.is_some() {
                        "No supported achievements are left to copy. This game is only partially supported."
                    } else {
                        "No unlock times to copy for achievements you still have locked."
                    };
                    return Err(crate::error::Error::Xbox(message.into()));
                }
                if partial.is_some() {
                    return Ok(BuiltQueue::Partial(queue));
                }
                save_queue(&queue)?;
                Ok(BuiltQueue::Ready(queue))
            }
            .await
            .map_err(|err| err.to_string());
            let _ = tx.send((title_id, result));
            ctx.request_repaint();
        });
    }

    fn poll_reference(&mut self) {
        let ready = self
            .auto
            .fetch_rx
            .as_mut()
            .and_then(|rx| match rx.try_recv() {
                Ok(update) => Some(update),
                Err(tokio::sync::oneshot::error::TryRecvError::Empty) => None,
                Err(tokio::sync::oneshot::error::TryRecvError::Closed) => {
                    Some((0, Err("queue request was dropped".into())))
                }
            });
        let Some((title_id, result)) = ready else {
            return;
        };
        self.auto.fetch_rx = None;
        self.auto.fetching = false;
        if parse_title_id(&self.auto.title_id) != Some(title_id) {
            return;
        }
        match result {
            Ok(BuiltQueue::Ready(queue)) => {
                let count = queue.entries.len();
                self.auto.gamertag = queue.gamertag.clone();
                self.auto.queue = Some(queue);
                self.auto.error = None;
                if !self.auto.running {
                    self.auto.status = Some(format!("Saved {count} unlocks to queue.json"));
                }
            }
            Ok(BuiltQueue::Partial(queue)) => {
                self.auto.pending_partial = Some(queue);
                self.auto.partial_open = true;
                self.auto.error = None;
                self.auto.status = None;
            }
            Err(err) => self.auto.error = Some(err),
        }
    }

    fn partial_window(&mut self, ctx: &egui::Context) {
        if !self.auto.partial_open {
            return;
        }
        let pending_title = self
            .auto
            .pending_partial
            .as_ref()
            .map(|queue| queue.title_id);
        if pending_title != parse_title_id(&self.auto.title_id) {
            self.auto.pending_partial = None;
            self.auto.partial_open = false;
            return;
        }
        let modal = egui::Modal::new(egui::Id::new("partial_event_support")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(
                egui::RichText::new("This game is only partially supported")
                    .size(16.0)
                    .strong()
                    .color(TEXT),
            );
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(
                    "The queue will include supported achievements only. Achievements that are not supported yet are left out.",
                )
                .size(14.0)
                .color(TEXT),
            );
            ui.add_space(14.0);
            let mut proceed = false;
            let mut cancel = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if theme::plain_button(ui, "Continue", true, 34.0).clicked() {
                    proceed = true;
                }
                if theme::plain_button(ui, "Cancel", true, 34.0).clicked() {
                    cancel = true;
                }
            });
            if proceed {
                Some(true)
            } else if cancel {
                Some(false)
            } else {
                None
            }
        });
        match (modal.inner, modal.should_close()) {
            (Some(true), _) => self.accept_partial_queue(),
            (Some(false), _) | (None, true) => self.dismiss_partial_queue(),
            (None, false) => {}
        }
    }

    fn accept_partial_queue(&mut self) {
        let Some(queue) = self.auto.pending_partial.take() else {
            self.auto.partial_open = false;
            return;
        };
        self.auto.partial_open = false;
        let count = queue.entries.len();
        match save_queue(&queue) {
            Ok(()) => {
                self.auto.gamertag = queue.gamertag.clone();
                self.auto.queue = Some(queue);
                self.auto.error = None;
                if !self.auto.running {
                    self.auto.status =
                        Some(format!("Saved {count} supported unlocks to queue.json"));
                }
            }
            Err(err) => self.auto.error = Some(err.to_string()),
        }
    }

    fn dismiss_partial_queue(&mut self) {
        self.auto.pending_partial = None;
        self.auto.partial_open = false;
    }

    fn start_auto_unlock(&mut self, ctx: egui::Context) {
        if self.auto.running {
            return;
        }
        let Some(queue) = self.auto.queue.clone() else {
            self.auto.error = Some("Build a queue first.".into());
            return;
        };
        if !queue.pending() {
            self.auto.error = Some("Nothing left to unlock.".into());
            return;
        }
        let service_config_id = self
            .achievements_page
            .board
            .as_ref()
            .filter(|_| self.current_title_id() == Some(queue.title_id))
            .and_then(|board| board.service_config_id.clone())
            .filter(|id| !id.trim().is_empty());
        let Some(xuid) = self.signed_in_xuid() else {
            self.auto.error = Some("Sign in to unlock achievements.".into());
            return;
        };
        let Some(xbox) = self.xbox.as_ref() else {
            self.auto.error = Some("Xbox authorization is not ready.".into());
            return;
        };
        let authorization = xbox.authorization.clone();
        let events_token = xbox.events_token.clone();
        let language = crate::xbox::titles::accept_language(self.config.force_region);
        let delays = self.config.randomize_delays.clone();
        let use_randomized = self.config.use_randomized_delays;
        self.begin_spoof(ctx.clone(), queue.title_id);
        if let Some(task) = self.auto.task.take() {
            task.abort();
        }
        let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
        let (note_tx, note_rx) = tokio::sync::mpsc::unbounded_channel();
        self.auto.stop = Some(stop_tx);
        self.auto.notes = Some(note_rx);
        self.auto.running = true;
        self.auto.spoof_halted = false;
        self.auto.error = None;
        self.auto.status = Some("Spoofing this game.".into());
        self.auto.task = Some(self.runtime.spawn(async move {
            let service_config_id = match service_config_id {
                Some(id) => Some(id),
                None => {
                    match crate::xbox::achievements::fetch_title_achievements(
                        &authorization,
                        &xuid,
                        queue.title_id,
                        &language,
                    )
                    .await
                    {
                        Ok(board) => board.service_config_id.filter(|id| !id.trim().is_empty()),
                        Err(err) => match crate::xbox::events::title_has_events(queue.title_id) {
                            Ok(true) => None,
                            Ok(false) => {
                                let _ = note_tx.send(AutoNote::Failed {
                                    id: String::new(),
                                    message: err.to_string(),
                                });
                                ctx.request_repaint();
                                return;
                            }
                            Err(load_err) => {
                                let _ = note_tx.send(AutoNote::Failed {
                                    id: String::new(),
                                    message: load_err.to_string(),
                                });
                                ctx.request_repaint();
                                return;
                            }
                        },
                    }
                }
            };
            if service_config_id.is_none() {
                match crate::xbox::events::title_has_events(queue.title_id) {
                    Ok(true) => {}
                    Ok(false) => {
                        let _ = note_tx.send(AutoNote::Failed {
                            id: String::new(),
                            message: "This title has no service config id.".into(),
                        });
                        ctx.request_repaint();
                        return;
                    }
                    Err(err) => {
                        let _ = note_tx.send(AutoNote::Failed {
                            id: String::new(),
                            message: err.to_string(),
                        });
                        ctx.request_repaint();
                        return;
                    }
                }
            }
            run_queue(
                queue,
                delays,
                use_randomized,
                authorization,
                events_token,
                xuid,
                service_config_id,
                stop_rx,
                note_tx,
                ctx,
            )
            .await;
        }));
    }

    fn apply_auto_note(&mut self, note: AutoNote) {
        match note {
            AutoNote::Waiting { id, name, seconds } => {
                if let Some(entry) = self
                    .auto
                    .queue
                    .as_mut()
                    .and_then(|queue| queue.entries.iter_mut().find(|entry| entry.id == id))
                {
                    entry.remaining_seconds = None;
                }
                self.auto.active_wait = Some(ActiveWait {
                    id,
                    seconds,
                    started: std::time::Instant::now(),
                });
                self.auto.status = Some(format!("Next: {name} in {seconds}s"));
            }
            AutoNote::Rolled { id, seconds } => {
                if let Some(entry) = self
                    .auto
                    .queue
                    .as_mut()
                    .and_then(|queue| queue.entries.iter_mut().find(|entry| entry.id == id))
                {
                    entry.rolled_delay = Some(seconds);
                }
            }
            AutoNote::Unlocked(id) => {
                self.auto.active_wait = None;
                if let Some(queue) = &mut self.auto.queue {
                    if let Some(entry) = queue.entries.iter_mut().find(|entry| entry.id == id) {
                        entry.done = true;
                        entry.remaining_seconds = None;
                        self.auto.status = Some(format!("Unlocked {}", entry.name));
                    }
                }
                self.mark_unlocked(&id);
                if let Err(err) = self.persist_queue() {
                    self.auto.error = Some(err);
                }
            }
            AutoNote::Failed { id, message } => {
                self.auto.active_wait = None;
                self.auto.running = false;
                self.auto.status = None;
                if let Some(entry) = self
                    .auto
                    .queue
                    .as_mut()
                    .and_then(|queue| queue.entries.iter_mut().find(|entry| entry.id == id))
                {
                    entry.remaining_seconds = Some(0);
                }
                let name = self
                    .auto
                    .queue
                    .as_ref()
                    .and_then(|queue| queue.entries.iter().find(|entry| entry.id == id))
                    .map(|entry| entry.name.clone())
                    .unwrap_or(id);
                self.auto.error = Some(format!("{name}: {message}"));
                let _ = self.persist_queue();
            }
            AutoNote::Finished => {
                self.auto.active_wait = None;
                self.auto.running = false;
                self.auto.status = None;
                if !self.auto.spoof_halted {
                    self.auto.error = None;
                }
                self.auto.spoof_halted = false;
            }
        }
    }

    fn remember_remaining_wait(&mut self) {
        let Some(wait) = self.auto.active_wait.take() else {
            return;
        };
        let elapsed = wait.started.elapsed().as_secs();
        let left = wait.seconds.saturating_sub(elapsed);
        if let Some(entry) = self
            .auto
            .queue
            .as_mut()
            .and_then(|queue| queue.entries.iter_mut().find(|entry| entry.id == wait.id))
        {
            entry.remaining_seconds = Some(left);
        }
    }

    fn persist_config(&mut self) {
        self.save_error = self.config.save().err().map(|err| err.to_string());
        if let Some(err) = &self.save_error {
            tracing::error!(error = %err, "failed to save config");
        }
    }

    fn persist_queue(&self) -> Result<(), String> {
        let Some(queue) = &self.auto.queue else {
            return Ok(());
        };
        save_queue(queue).map_err(|err| err.to_string())
    }

    fn current_title_id(&self) -> Option<u64> {
        self.achievements_page
            .selected
            .as_ref()
            .and_then(|title| title.title_id.as_deref())
            .and_then(parse_title_id)
    }
}

async fn run_queue(
    queue: UnlockQueue,
    delays: crate::config::DelayRandomize,
    use_randomized: bool,
    authorization: String,
    events_token: String,
    xuid: String,
    service_config_id: Option<String>,
    mut stop: tokio::sync::watch::Receiver<bool>,
    notes: tokio::sync::mpsc::UnboundedSender<AutoNote>,
    ctx: egui::Context,
) {
    for entry in queue
        .entries
        .into_iter()
        .filter(|entry| !entry.done && !entry.skip)
    {
        if *stop.borrow() {
            break;
        }
        let wait = if let Some(left) = entry.remaining_seconds {
            left
        } else if use_randomized {
            entry.rolled_delay.unwrap_or_else(|| {
                let seconds = crate::config::randomize_delay(entry.delay_seconds, &delays);
                let _ = notes.send(AutoNote::Rolled {
                    id: entry.id.clone(),
                    seconds,
                });
                ctx.request_repaint();
                seconds
            })
        } else {
            entry.delay_seconds
        };
        if wait > 0 {
            let _ = notes.send(AutoNote::Waiting {
                id: entry.id.clone(),
                name: entry.name.clone(),
                seconds: wait,
            });
            ctx.request_repaint();
            tokio::select! {
                _ = tokio::time::sleep(std::time::Duration::from_secs(wait)) => {}
                _ = stop.changed() => {}
            }
            if *stop.borrow() {
                break;
            }
        }
        let status = crate::xbox::achievements::unlock_achievement(
            &authorization,
            &events_token,
            &xuid,
            queue.title_id,
            service_config_id.as_deref(),
            &entry.id,
        )
        .await;
        match status {
            Ok(ProgressStatus::Updated) => {
                let _ = notes.send(AutoNote::Unlocked(entry.id));
            }
            Ok(ProgressStatus::Unauthorized) => {
                let _ = notes.send(AutoNote::Failed {
                    id: entry.id,
                    message: "Xbox authorization was rejected.".into(),
                });
                ctx.request_repaint();
                return;
            }
            Ok(ProgressStatus::Forbidden) => {
                let _ = notes.send(AutoNote::Failed {
                    id: entry.id,
                    message: "Xbox refused this achievement update.".into(),
                });
                ctx.request_repaint();
                return;
            }
            Ok(ProgressStatus::Rejected(message)) => {
                let _ = notes.send(AutoNote::Failed {
                    id: entry.id,
                    message,
                });
                ctx.request_repaint();
                return;
            }
            Err(err) => {
                let _ = notes.send(AutoNote::Failed {
                    id: entry.id,
                    message: err.to_string(),
                });
                ctx.request_repaint();
                return;
            }
        }
        ctx.request_repaint();
    }
    let _ = notes.send(AutoNote::Finished);
    ctx.request_repaint();
}

fn option(ui: &mut egui::Ui, label: &str, value: &mut bool) -> bool {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let changed = theme::switch(ui, label, value);
        ui.label(egui::RichText::new(label).size(13.0).color(TEXT));
        changed
    })
    .inner
}

#[derive(Clone, Copy)]
struct Step {
    first: bool,
    last: bool,
    done: bool,
    skip: bool,
    next: bool,
}

/// One stop on the way from the first unlock to the last.
fn queue_row(
    ui: &mut egui::Ui,
    width: f32,
    name: &str,
    time: &str,
    randomized: Option<&str>,
    step: Step,
) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, QUEUE_ROW_H), egui::Sense::hover());
    let middle = rect.center().y;
    let stop = egui::pos2(rect.left() + 16.0, middle);
    let painter = ui.painter();
    let walked = egui::Stroke::new(2.0, ACCENT);
    let ahead = egui::Stroke::new(1.0, MUTED);
    // The way is red as far as it has been walked.
    if !step.first {
        let line = if step.done || step.next {
            walked
        } else {
            ahead
        };
        painter.vline(stop.x, rect.top()..=middle, line);
    }
    if !step.last {
        let line = if step.done { walked } else { ahead };
        painter.vline(stop.x, middle..=rect.bottom(), line);
    }
    let (color, strike) = if step.next {
        (theme::ON_SLAB, false)
    } else if step.done || step.skip {
        (MUTED, true)
    } else {
        (TEXT, false)
    };
    let inner = rect
        .shrink2(egui::vec2(14.0, 0.0))
        .with_min_x(rect.left() + 46.0);
    if step.next {
        let slab = inner.expand2(egui::vec2(12.0, -5.0));
        theme::slab(ui, slab.with_max_x(rect.right() - 8.0), 4.0);
        painter.circle(stop, 8.0, theme::RAISED, walked);
        painter.circle_filled(stop, 4.0, ACCENT);
    } else if step.done {
        for side in [-1.0, 1.0] {
            let arm = egui::vec2(5.0, 5.0 * side);
            painter.line_segment([stop - arm, stop + arm], walked);
        }
    } else {
        painter.circle(stop, 4.0, theme::RAISED, ahead);
    }

    let mut right = inner.right() - 8.0;
    let mut times = vec![(randomized.unwrap_or(time), color, false)];
    if randomized.is_some() {
        let old = if step.next {
            theme::ON_SLAB_MUTED
        } else {
            MUTED
        };
        times.push((time, old, true));
    }
    for (text, color, strike) in times {
        let font = egui::FontId::proportional(13.5);
        let galley = painter.layout_no_wrap(text.to_owned(), font, color);
        let place = egui::Rect::from_min_size(
            egui::pos2(right - galley.size().x, middle - galley.size().y / 2.0),
            galley.size(),
        );
        painter.galley(place.min, galley, color);
        if strike {
            painter.hline(place.x_range(), middle + 1.0, egui::Stroke::new(1.0, color));
        }
        right = place.left() - 12.0;
    }

    let width = right - inner.left() - 4.0;
    let galley = theme::fit_line(ui, name, theme::title(17.0), color, width);
    let place = egui::Rect::from_min_size(
        egui::pos2(inner.left(), middle - galley.size().y / 2.0),
        galley.size(),
    );
    painter.galley(place.min, galley, color);
    if strike {
        painter.hline(place.x_range(), middle + 2.0, egui::Stroke::new(1.5, color));
    }
}

fn scheduled_seconds(entries: &[crate::xbox::queue::QueueEntry]) -> u64 {
    entries
        .iter()
        .filter(|entry| !entry.skip)
        .fold(0, |sum, entry| sum.saturating_add(entry.delay_seconds))
}

fn pending_seconds(entries: &[crate::xbox::queue::QueueEntry], randomized: bool) -> u64 {
    entries
        .iter()
        .filter(|entry| !entry.skip && !entry.done)
        .fold(0, |sum, entry| {
            let wait = if let Some(left) = entry.remaining_seconds {
                left
            } else if randomized {
                entry.rolled_delay.unwrap_or(entry.delay_seconds)
            } else {
                entry.delay_seconds
            };
            sum.saturating_add(wait)
        })
}

fn randomized_seconds(entries: &[crate::xbox::queue::QueueEntry]) -> u64 {
    entries
        .iter()
        .filter(|entry| !entry.skip)
        .fold(0, |sum, entry| {
            sum.saturating_add(entry.rolled_delay.unwrap_or(entry.delay_seconds))
        })
}

fn finish_stamp(after_seconds: u64) -> String {
    let Some((month, day, hour, minute, _)) = local_after(after_seconds) else {
        return String::new();
    };
    let clock = format!("{hour:02}:{minute:02}");
    if after_seconds > 24 * 3600 {
        format!("Done @ {day}. {} {clock}", month_name(month))
    } else {
        format!("Done @ {clock}")
    }
}

fn month_name(month: u16) -> &'static str {
    match month {
        1 => "Jan.",
        2 => "Feb.",
        3 => "Mar.",
        4 => "Apr.",
        5 => "May",
        6 => "Jun.",
        7 => "Jul.",
        8 => "Aug.",
        9 => "Sep.",
        10 => "Oct.",
        11 => "Nov.",
        _ => "Dec.",
    }
}

fn local_after(seconds: u64) -> Option<(u16, u16, u16, u16, u16)> {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::SystemInformation::GetLocalTime;
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToFileTime};
    unsafe {
        let local = GetLocalTime();
        let mut file = FILETIME::default();
        SystemTimeToFileTime(&local, &mut file).ok()?;
        let ticks = u64::from(file.dwLowDateTime) | (u64::from(file.dwHighDateTime) << 32);
        let ticks = ticks.saturating_add(seconds.saturating_mul(10_000_000));
        file.dwLowDateTime = ticks as u32;
        file.dwHighDateTime = (ticks >> 32) as u32;
        let mut done = SYSTEMTIME::default();
        FileTimeToSystemTime(&file, &mut done).ok()?;
        Some((
            done.wMonth,
            done.wDay,
            done.wHour,
            done.wMinute,
            done.wSecond,
        ))
    }
}

fn format_hms(total_seconds: u64) -> String {
    let hours = total_seconds / 3600;
    let minutes = (total_seconds % 3600) / 60;
    let seconds = total_seconds % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02}")
}
