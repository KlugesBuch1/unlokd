use std::time::{Duration, Instant};

use eframe::egui::{self, Color32};
use egui_lucide::Lucide;

use super::UnlokdApp;
use super::home::AuthState;
use super::theme::{self, ERROR, MUTED, TEXT, WARN};
use crate::auth::XboxAuthorization;
use crate::xbox::presence::{HeartbeatControl, HeartbeatNote, HeartbeatSession, spawn_heartbeat};
use crate::xbox::titles::{Title, parse_title_id};

#[derive(Clone, PartialEq, Eq)]
enum PlayedSnapshot {
    Duration(Duration),
    Unknown,
}

struct SpoofArt {
    title_id: u64,
    name: Option<String>,
    cover_url: Option<String>,
    played: PlayedSnapshot,
}

pub(super) struct SpoofState {
    pub(super) title_id: String,
    pub(super) live: bool,
    pub(super) error: Option<String>,
    active_title: Option<u64>,
    pub(super) active_name: String,
    cover_url: Option<String>,
    pub(super) started_at: Option<Instant>,
    pub(super) code: Option<u16>,
    played: PlayedSnapshot,
    run: Option<HeartbeatRun>,
    retired: Vec<HeartbeatControl>,
    art_rx: Option<tokio::sync::oneshot::Receiver<SpoofArt>>,
    page_owned: bool,
    page_attempt: Option<u64>,
    needs_app_check: bool,
    app_open: Option<bool>,
    app_checked_at: Option<Instant>,
    app_generation: u64,
    app_rx: Option<(u64, tokio::sync::oneshot::Receiver<Result<bool, String>>)>,
}

struct HeartbeatRun {
    control: HeartbeatControl,
    authorization: String,
}

impl SpoofState {
    pub(super) fn new() -> Self {
        Self {
            title_id: String::new(),
            live: false,
            error: None,
            active_title: None,
            active_name: String::new(),
            cover_url: None,
            started_at: None,
            code: None,
            played: PlayedSnapshot::Unknown,
            run: None,
            retired: Vec::new(),
            art_rx: None,
            page_owned: false,
            page_attempt: None,
            needs_app_check: false,
            app_open: None,
            app_checked_at: None,
            app_generation: 0,
            app_rx: None,
        }
    }
}

impl UnlokdApp {
    pub(super) fn spoofing_page(&mut self, ui: &mut egui::Ui) {
        if self.spoof.live {
            ui.ctx().request_repaint_after(Duration::from_millis(200));
        }

        if let Some(reason) = self.spoof_block_reason() {
            ui.label(egui::RichText::new(reason).size(15.0).color(MUTED));
            ui.add_space(12.0);
        }

        let mut restart = false;
        let mut start = false;
        let mut stop = false;

        ui.horizontal(|ui| {
            let title_id = theme::search_field(ui, &mut self.spoof.title_id, "Title ID", 320.0);
            if title_id.lost_focus() {
                restart = true;
                if ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                    start = true;
                }
            }
            let label = if self.spoof.live {
                "Stop"
            } else {
                "Start spoofing"
            };
            let button = if self.spoof.live {
                theme::plain_button(ui, label, true, theme::SEARCH_OUTER_HEIGHT)
            } else {
                theme::primary_button(ui, label, true, theme::SEARCH_OUTER_HEIGHT)
            };
            if button.clicked() {
                if self.spoof.live {
                    stop = true;
                } else {
                    start = true;
                }
            }
        });

        if self.spoof.live {
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .show(ui, |ui| now_playing(ui, &self.spoof));
        } else if self.spoof.error.is_none() {
            theme::empty(
                ui,
                Lucide::ClockPlus,
                "Enter a Title ID to show up as playing that game and add to its time played.",
            );
        }

        if let Some(err) = &self.spoof.error {
            ui.add_space(12.0);
            ui.label(egui::RichText::new(err).size(13.0).color(ERROR));
        }

        let ctx = ui.ctx().clone();
        if stop {
            self.stop_spoofing();
        } else if start
            || (restart && self.spoof.live && parse_title_id(&self.spoof.title_id).is_some())
        {
            self.start_heartbeat(ctx);
        }
    }

    pub(super) fn poll_heartbeat(&mut self) {
        self.poll_spoof_art();
        if self.spoof.live && self.signed_in_xuid().is_none() {
            self.halt_heartbeat();
            self.spoof.error = Some("Authentication lost. Heartbeat stopped.".into());
            self.halt_unlock_for_spoof();
        }

        let mut failed: Option<String> = None;
        let live_notes = self.spoof.run.as_mut().map(|run| {
            let mut notes = Vec::new();
            while let Some(note) = run.control.try_recv() {
                notes.push(note);
            }
            notes
        });
        for note in live_notes.unwrap_or_default() {
            self.ingest_heartbeat(note, true, &mut failed);
        }

        let retired = std::mem::take(&mut self.spoof.retired);
        let mut still_running = Vec::new();
        for mut control in retired {
            while let Some(note) = control.try_recv() {
                self.ingest_heartbeat(note, false, &mut failed);
            }
            if !control.is_finished() {
                still_running.push(control);
            }
        }
        self.spoof.retired = still_running;

        let finished = self
            .spoof
            .run
            .as_ref()
            .is_some_and(|run| run.control.is_finished());
        if finished && self.spoof.live && failed.is_none() {
            failed = Some("Heartbeat stopped unexpectedly.".into());
        }
        if let Some(message) = failed {
            self.halt_heartbeat();
            self.spoof.error = Some(message);
            self.halt_unlock_for_spoof();
        }
    }

    pub(super) fn stop_spoofing(&mut self) {
        self.halt_heartbeat();
        self.spoof.error = None;
        self.spoof.page_owned = false;
        self.clear_app_check();
    }

    pub(super) fn watch_xbox_app(&mut self, ctx: &egui::Context) {
        self.poll_app_check();
        let Some(title_id) = self.achievement_spoof_target() else {
            return;
        };
        let failed = self.spoof.needs_app_check
            && !self.spoof.live
            && self.spoof.error.is_some()
            && self.spoof.page_attempt == Some(title_id);
        if !failed || self.spoof.app_rx.is_some() {
            return;
        }
        let due = match (self.spoof.app_open, self.spoof.app_checked_at) {
            (None, None) => true,
            (Some(false), Some(checked)) => checked.elapsed() >= Duration::from_secs(2),
            _ => false,
        };
        if due {
            self.queue_xbox_app_check(ctx.clone());
        }
    }

    pub(super) fn achievement_spoof_awaits_app(&self) -> bool {
        self.spoof.app_open == Some(false) && !self.spoof.live
    }

    pub(super) fn achievement_spoof_status(&self) -> Option<(String, Color32)> {
        if !self.config.spoof_open_achievements {
            return None;
        }
        let title_id = self
            .achievements_page
            .selected
            .as_ref()
            .and_then(|title| title.title_id.as_deref())
            .and_then(parse_title_id)?;
        let relevant =
            self.spoof.active_title == Some(title_id) || self.spoof.page_attempt == Some(title_id);
        if !relevant {
            return None;
        }
        let prompt = self.spoof.app_open == Some(false) && !self.spoof.live;
        if let Some(code) = self.spoof.code {
            let ok = (200..300).contains(&code);
            let text = if prompt {
                format!("Spoof HTTP {code} · Open the Xbox app to spoof this game.")
            } else {
                format!("Spoof HTTP {code}")
            };
            let color = if prompt {
                WARN
            } else if ok {
                TEXT
            } else {
                ERROR
            };
            return Some((text, color));
        }
        if prompt {
            return Some(("Open the Xbox app to spoof this game.".into(), WARN));
        }
        if self.spoof.live {
            return Some(("Spoofing…".into(), MUTED));
        }
        self.spoof.error.as_ref().map(|err| (err.clone(), ERROR))
    }

    fn queue_xbox_app_check(&mut self, ctx: egui::Context) {
        let generation = self.spoof.app_generation;
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.spoof.app_rx = Some((generation, rx));
        self.runtime.spawn(async move {
            let open = tokio::task::spawn_blocking(crate::xbox::xbox_app_is_open)
                .await
                .map_err(|err| err.to_string())
                .and_then(|result| result.map_err(|err| err.to_string()));
            let _ = tx.send(open);
            ctx.request_repaint();
        });
    }

    fn poll_app_check(&mut self) {
        let ready = self.spoof.app_rx.as_mut().and_then(|(generation, rx)| {
            let generation = *generation;
            match rx.try_recv() {
                Ok(result) => Some((generation, Ok(result))),
                Err(tokio::sync::oneshot::error::TryRecvError::Empty) => None,
                Err(tokio::sync::oneshot::error::TryRecvError::Closed) => {
                    Some((generation, Err(())))
                }
            }
        });
        let Some((generation, result)) = ready else {
            return;
        };
        self.spoof.app_rx = None;
        if generation != self.spoof.app_generation || self.spoof.live {
            return;
        }
        self.spoof.app_checked_at = Some(Instant::now());
        let Ok(Ok(open)) = result else {
            return;
        };
        let resumed = self.spoof.app_open == Some(false) && open;
        self.spoof.app_open = Some(open);
        if resumed {
            self.spoof.needs_app_check = false;
            self.spoof.page_attempt = None;
            self.spoof.error = None;
            self.spoof.code = None;
        }
    }

    fn clear_app_check(&mut self) {
        self.spoof.needs_app_check = false;
        self.spoof.app_open = None;
        self.spoof.app_checked_at = None;
        self.spoof.app_generation = self.spoof.app_generation.wrapping_add(1);
        self.spoof.app_rx = None;
    }

    pub(super) fn sync_achievement_spoof(&mut self, ctx: &egui::Context) {
        let Some(title_id) = self.achievement_spoof_target() else {
            if self.spoof.page_owned {
                self.stop_spoofing();
            }
            self.spoof.page_attempt = None;
            return;
        };
        if self.auto.running {
            return;
        }
        if self.spoof.live && self.spoof.active_title == Some(title_id) {
            return;
        }
        if self.spoof.page_attempt == Some(title_id) {
            return;
        }
        if self.spoof_block_reason().is_some() {
            return;
        }
        if self.spoof.live {
            self.halt_heartbeat();
        }
        self.spoof.page_attempt = Some(title_id);
        self.spoof.title_id = title_id.to_string();
        self.start_heartbeat(ctx.clone());
        self.spoof.page_owned = self.spoof.live;
    }

    fn achievement_spoof_target(&self) -> Option<u64> {
        if !self.config.spoof_open_achievements || self.page != super::page::Page::Achievements {
            return None;
        }
        self.achievements_page
            .selected
            .as_ref()
            .and_then(|title| title.title_id.as_deref())
            .and_then(parse_title_id)
    }

    fn halt_heartbeat(&mut self) {
        self.spoof.live = false;
        self.spoof.active_title = None;
        self.spoof.active_name.clear();
        self.spoof.cover_url = None;
        self.spoof.started_at = None;
        self.spoof.played = PlayedSnapshot::Unknown;
        self.spoof.art_rx = None;
        if let Some(run) = self.spoof.run.take() {
            run.control.request_stop();
            self.spoof.retired.push(run.control);
        }
    }

    pub(super) fn begin_spoof(&mut self, ctx: egui::Context, title_id: u64) {
        self.spoof.page_owned = false;
        self.spoof.page_attempt = None;
        if self.spoof.live && self.spoof.active_title != Some(title_id) {
            self.halt_heartbeat();
        }
        self.spoof.title_id = title_id.to_string();
        self.start_heartbeat(ctx);
    }

    fn start_heartbeat(&mut self, ctx: egui::Context) {
        if self.spoof.live {
            return;
        }
        if let Some(reason) = self.spoof_block_reason() {
            self.halt_heartbeat();
            self.spoof.error = Some(reason.to_owned());
            return;
        }
        let Some(title_id) = parse_title_id(&self.spoof.title_id) else {
            self.spoof.error = Some("Enter a title ID to spoof.".into());
            return;
        };
        let Some(xuid) = self.signed_in_xuid() else {
            self.halt_heartbeat();
            self.spoof.error = Some("Sign in to spoof presence.".into());
            return;
        };
        let Some(authorization) = self.xbox.as_ref().map(|xbox| xbox.authorization.clone()) else {
            self.halt_heartbeat();
            self.spoof.error = Some("Xbox authorization is not ready.".into());
            return;
        };
        let known = self.known_title(title_id);
        let name = known
            .as_ref()
            .map(|known| known.name.clone())
            .unwrap_or_else(|| format!("Title {title_id}"));
        let runtime = self.runtime.clone();
        let same_auth = self
            .spoof
            .run
            .as_ref()
            .is_some_and(|run| run.authorization == authorization);
        if self.spoof.live && self.spoof.active_title == Some(title_id) && same_auth {
            return;
        }
        self.halt_heartbeat();
        self.clear_app_check();
        self.spoof.code = None;
        let wake_ctx = ctx.clone();
        let control = spawn_heartbeat(
            &runtime,
            HeartbeatSession {
                xuid: xuid.clone(),
                authorization: String::new(),
                title_id,
            },
            move || wake_ctx.request_repaint(),
        );
        let (art_tx, art_rx) = tokio::sync::oneshot::channel();
        let art_ctx = ctx.clone();
        let art_authorization = authorization.clone();
        let language = crate::xbox::titles::accept_language(self.config.force_region);
        runtime.spawn(async move {
            let art = load_spoof_art(art_authorization, xuid, title_id, language).await;
            let _ = art_tx.send(art);
            art_ctx.request_repaint();
        });
        self.spoof.run = Some(HeartbeatRun {
            control,
            authorization,
        });
        self.spoof.art_rx = Some(art_rx);
        self.spoof.live = true;
        self.spoof.error = None;
        self.spoof.active_title = Some(title_id);
        self.spoof.active_name = name;
        self.spoof.cover_url = known.as_ref().and_then(|known| known.cover_url.clone());
        self.spoof.started_at = Some(Instant::now());
        self.spoof.played = known
            .map(|known| known.played)
            .unwrap_or(PlayedSnapshot::Unknown);
        tracing::info!(title_id, "presence heartbeat started");
    }

    fn known_title(&self, title_id: u64) -> Option<KnownTitle> {
        let title =
            self.titles.as_ref()?.titles.iter().find(|title| {
                title.title_id.as_deref().and_then(parse_title_id) == Some(title_id)
            })?;
        Some(KnownTitle {
            name: title
                .name
                .clone()
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| format!("Title {title_id}")),
            cover_url: title.cover_url(),
            played: played_snapshot(title),
        })
    }

    fn poll_spoof_art(&mut self) {
        let ready = self
            .spoof
            .art_rx
            .as_mut()
            .and_then(|rx| match rx.try_recv() {
                Ok(art) => Some(art),
                Err(tokio::sync::oneshot::error::TryRecvError::Empty) => None,
                Err(tokio::sync::oneshot::error::TryRecvError::Closed) => None,
            });
        let Some(art) = ready else {
            return;
        };
        self.spoof.art_rx = None;
        if !self.spoof.live || self.spoof.active_title != Some(art.title_id) {
            return;
        }
        if let Some(name) = art.name.filter(|name| !name.trim().is_empty()) {
            self.spoof.active_name = name;
        }
        if art.cover_url.is_some() {
            self.spoof.cover_url = art.cover_url;
        }
        if let PlayedSnapshot::Duration(played) = art.played {
            self.spoof.played = PlayedSnapshot::Duration(played);
        }
    }

    fn ingest_heartbeat(
        &mut self,
        note: HeartbeatNote,
        from_live: bool,
        failed: &mut Option<String>,
    ) {
        match note {
            HeartbeatNote::Sent { code } => {
                if self.spoof.live && from_live {
                    self.spoof.error = None;
                    self.spoof.code = Some(code);
                }
            }
            HeartbeatNote::Stopped { code, message } => {
                if from_live && self.spoof.live {
                    if let Some(code) = code {
                        self.spoof.code = Some(code);
                    }
                    self.spoof.needs_app_check = true;
                    self.spoof.app_open = None;
                    self.spoof.app_checked_at = None;
                    *failed = Some(message);
                }
            }
        }
    }

    fn spoof_block_reason(&self) -> Option<&'static str> {
        if self.xbox.as_ref().is_some_and(|xbox| {
            xbox.authorization == XboxAuthorization::developer_mock().authorization
        }) {
            return Some("Developer preview does not send Xbox Live heartbeats.");
        }
        if !matches!(self.auth, AuthState::Authenticated { .. }) {
            return Some("Sign in to spoof presence.");
        }
        if self.signed_in_xuid().is_none() {
            return Some("Xbox profile has no XUID.");
        }
        if self.xbox.is_none() {
            return Some("Xbox authorization is not ready.");
        }
        None
    }
}

struct KnownTitle {
    name: String,
    cover_url: Option<String>,
    played: PlayedSnapshot,
}

fn played_snapshot(title: &Title) -> PlayedSnapshot {
    title
        .minutes_played
        .or_else(|| {
            title
                .title_history
                .as_ref()
                .and_then(|history| history.minutes_played)
        })
        .map(minutes_played)
        .unwrap_or(PlayedSnapshot::Unknown)
}

fn minutes_played(minutes: u64) -> PlayedSnapshot {
    PlayedSnapshot::Duration(Duration::from_secs(minutes.saturating_mul(60)))
}

async fn load_spoof_art(
    authorization: String,
    xuid: String,
    title_id: u64,
    language: String,
) -> SpoofArt {
    let mut art = if let Ok(Some(title)) =
        crate::xbox::titles::fetch_user_title(&authorization, &xuid, title_id, &language).await
    {
        art_from(&title, title_id)
    } else if let Ok(lookup) =
        crate::xbox::titles::lookup_titles(&authorization, &[title_id], &language).await
        && let Some(title) = lookup.titles.into_iter().next()
    {
        art_from(&title, title_id)
    } else {
        SpoofArt {
            title_id,
            name: None,
            cover_url: None,
            played: PlayedSnapshot::Unknown,
        }
    };
    if let Ok(Some(minutes)) =
        crate::xbox::titles::fetch_minutes_played(&authorization, &xuid, title_id).await
    {
        art.played = minutes_played(minutes);
    }
    art
}

fn art_from(title: &Title, title_id: u64) -> SpoofArt {
    SpoofArt {
        title_id,
        name: title.name.clone().filter(|name| !name.trim().is_empty()),
        cover_url: title.cover_url(),
        played: played_snapshot(title),
    }
}

fn now_playing(ui: &mut egui::Ui, spoof: &SpoofState) {
    let played = match &spoof.played {
        PlayedSnapshot::Duration(played) => format_played(*played),
        PlayedSnapshot::Unknown => "—".to_owned(),
    };
    let spoofed = spoof
        .started_at
        .map(|started| format_clock(started.elapsed()))
        .unwrap_or_else(|| "00:00:00".to_owned());

    ui.add_space((ui.clip_rect().height() * 0.5 - 200.0).max(8.0));
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(168.0, 168.0), egui::Sense::hover());
        theme::slab(ui, rect, 6.0);
        theme::cover(ui, rect.shrink(4.0), spoof.cover_url.clone());
        ui.add_space(22.0);
        ui.vertical(|ui| {
            ui.add_space(34.0);
            ui.label(
                egui::RichText::new("Xbox sees you playing")
                    .size(14.0)
                    .color(MUTED),
            );
            ui.add_space(6.0);
            theme::heading(ui, &spoof.active_name, 46.0);
            if let Some(title_id) = spoof.active_title {
                ui.label(
                    egui::RichText::new(format!("Title ID {title_id}"))
                        .size(13.0)
                        .color(MUTED),
                );
            }
        });
    });
    ui.add_space(20.0);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 110.0),
        egui::Sense::hover(),
    );
    let steady = spoof.code.is_none_or(|code| (200..300).contains(&code));
    heartbeat(ui, rect, steady, 4);
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 56.0;
        for (label, value) in [("Spoofed", &spoofed), ("Time played", &played)] {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(label).size(13.0).color(MUTED));
                ui.label(
                    egui::RichText::new(value)
                        .font(theme::title(28.0))
                        .color(TEXT),
                );
            });
        }
    });
}

/// A pulse running from left to right while Xbox is told about the game. Flat when it stopped answering.
pub(super) fn heartbeat(ui: &egui::Ui, rect: egui::Rect, steady: bool, beats: usize) {
    const POINTS: usize = 240;
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(33));
    let head = (ui.input(|input| input.time) / (beats as f64 * 1.2)).fract() as f32;
    let at = |step: usize| {
        let along = step as f32 / POINTS as f32;
        let height = if steady {
            pulse((along * beats as f32).fract())
        } else {
            0.0
        };
        egui::pos2(
            egui::lerp(rect.x_range(), along),
            rect.center().y - height * rect.height() / 2.0,
        )
    };
    let now = (head * POINTS as f32) as usize;
    let gap = now + POINTS / 14;
    let width = if beats > 1 { 2.0 } else { 1.5 };
    let fresh: Vec<_> = (0..=now).map(at).collect();
    let old: Vec<_> = (gap.min(POINTS)..=POINTS).map(at).collect();
    let painter = ui.painter();
    painter.line(old, egui::Stroke::new(width, theme::BORDER));
    for (glow, strength) in [(5.0, 0.10), (3.0, 0.16)] {
        let color = theme::TEXT.gamma_multiply(strength);
        painter.line(fresh.clone(), egui::Stroke::new(width * glow, color));
    }
    painter.line(fresh, egui::Stroke::new(width, theme::TEXT));
    painter.circle_filled(at(now), width * 1.8, theme::LAMP);
}

/// How high the line is at a point of one beat, from -1 to 1.
fn pulse(along: f32) -> f32 {
    const SHAPE: [(f32, f32); 11] = [
        (0.0, 0.0),
        (0.30, 0.0),
        (0.35, 0.14),
        (0.40, 0.0),
        (0.44, -0.16),
        (0.49, 1.0),
        (0.54, -0.72),
        (0.58, 0.0),
        (0.66, 0.0),
        (0.72, 0.22),
        (0.79, 0.0),
    ];
    let next = SHAPE.iter().position(|(at, _)| *at > along);
    let Some(next) = next else {
        return 0.0;
    };
    let ((from, low), (to, high)) = (SHAPE[next - 1], SHAPE[next]);
    egui::lerp(low..=high, (along - from) / (to - from))
}

fn format_clock(elapsed: Duration) -> String {
    let total = elapsed.as_secs();
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let seconds = total % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02}")
}

fn format_played(played: Duration) -> String {
    let minutes = played.as_secs() / 60;
    let hours = minutes / 60;
    let remainder = minutes % 60;
    if hours > 0 {
        format!("{hours}h {remainder}m")
    } else {
        format!("{remainder}m")
    }
}

#[cfg(test)]
mod tests {
    use super::pulse;

    #[test]
    fn a_beat_starts_and_ends_flat() {
        assert_eq!(pulse(0.0), 0.0);
        assert_eq!(pulse(0.999), 0.0);
        assert_eq!(pulse(0.49), 1.0);
    }
}
