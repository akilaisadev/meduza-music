//! Bottom player bar and the queue drawer.

use eframe::egui::{self, Align2, Color32, Layout, Pos2, Rect, Rounding, Sense, Stroke};
use eframe::egui::{pos2, vec2, RichText};

use meduza_core::innertube::TrackItem;
use meduza_playback::playback_manager::{PlaybackState, RepeatMode};

use super::icons::{self, Icon};
use super::widgets::{self, bar, icon_button, overlay_icon};
use super::{fit_chars, fmt_time, trunc, Action, Cx, UiState};
use crate::theme::*;

const PLAY_BUTTON: f32 = 42.0;

pub fn show(ui: &mut egui::Ui, cx: &mut Cx, st: &mut UiState, now: Option<&TrackItem>) {
    let vm = cx.vm;
    let pb = &vm.playback;
    let full = ui.max_rect();
    ui.painter()
        .line_segment([full.left_top(), full.right_top()], Stroke::new(1.0_f32, HAIRLINE));

    let pos = pb.progress_secs.try_lock().map(|g| *g).unwrap_or(0.0);
    let dur = pb.duration_secs.try_lock().map(|g| *g).unwrap_or(0.0);
    let volume = pb.volume.try_lock().map(|g| *g).unwrap_or(80.0);
    let shuffle = pb.is_shuffle.try_lock().map(|g| *g).unwrap_or(false);
    let repeat = pb.repeat_mode.try_lock().map(|g| *g).unwrap_or(RepeatMode::Off);
    let loading = pb
        .state
        .try_lock()
        .map(|s| matches!(*s, PlaybackState::Loading))
        .unwrap_or(false);

    // Both side columns have the same width, so the centre column's midpoint is
    // the window's midpoint and the transport is centred whatever the sides hold.
    let side = (full.width() * 0.25).clamp(230.0, 360.0);
    let left = Rect::from_min_size(full.min, vec2(side, full.height()));
    let right = Rect::from_min_size(pos2(full.right() - side, full.top()), vec2(side, full.height()));
    let mid_y = full.center().y;

    // ── Left: artwork, title, like ─────────────────────────────────────────
    let art_rect = Rect::from_min_size(pos2(left.left() + 18.0, mid_y - 28.0), vec2(56.0, 56.0));
    match now {
        Some(track) => {
            widgets::art(ui, cx, &track.media_id, &track.thumbnail_url, art_rect, RADIUS_SM);
            let art_resp = ui.interact(art_rect, egui::Id::new("player_art"), Sense::click());
            if art_resp.clicked() {
                cx.push(Action::ShowNowPlaying(true));
            }
            art_resp.on_hover_text("Open full-screen player");
        }
        None => {
            ui.painter().rect_filled(art_rect, Rounding::same(RADIUS_SM), SURFACE_PRESS);
            icons::paint(ui.painter(), art_rect.shrink(16.0), Icon::Lyrics, T_DIM);
        }
    }

    let text_x = art_rect.right() + 12.0;
    let text_w = left.right() - text_x - 50.0;
    let painter = ui.painter();
    match now {
        Some(track) => {
            let title_color = if cx.playing { cx.accent } else { T_PRI };
            painter.text(
                pos2(text_x, mid_y - 12.0),
                Align2::LEFT_CENTER,
                trunc(&track.title, fit_chars(text_w, TEXT_MD)),
                font(TEXT_MD),
                title_color,
            );
            painter.text(
                pos2(text_x, mid_y + 10.0),
                Align2::LEFT_CENTER,
                trunc(&track.artist, fit_chars(text_w, TEXT_SM)),
                font(TEXT_SM),
                T_SEC,
            );
            let liked = cx.is_liked(&track.media_id);
            let heart_rect = Rect::from_center_size(pos2(left.right() - 28.0, mid_y), vec2(32.0, 32.0));
            let icon = if liked { Icon::Heart } else { Icon::HeartOutline };
            let color = if liked { LIKE } else { T_SEC };
            let tip = if liked { "Remove from Liked" } else { "Save to Liked" };
            if overlay_icon(ui, heart_rect, egui::Id::new("player_like"), icon, color, tip).clicked() {
                cx.push(Action::ToggleLike(track.clone()));
            }
        }
        None => {
            painter.text(
                pos2(text_x, mid_y - 12.0),
                Align2::LEFT_CENTER,
                "Nothing playing",
                font(TEXT_MD),
                T_DIM,
            );
            painter.text(
                pos2(text_x, mid_y + 10.0),
                Align2::LEFT_CENTER,
                "Pick a song to start",
                font(TEXT_SM),
                T_DIM,
            );
        }
    }

    // ── Centre: transport row above the seek bar ───────────────────────────
    let cx_mid = full.center().x;
    let row1_y = full.top() + 34.0;
    let row2_y = full.top() + 70.0;

    let transport = |ui: &mut egui::Ui, dx: f32, icon: Icon, color: Color32, tip: &str, id: &str| {
        let r = Rect::from_center_size(pos2(cx_mid + dx, row1_y), vec2(40.0, 40.0));
        overlay_icon(ui, r, egui::Id::new(id), icon, color, tip).clicked()
    };
    let shuffle_color = if shuffle { cx.accent } else { T_DIM };
    if transport(ui, -136.0, Icon::Shuffle, shuffle_color, "Shuffle", "t_shuffle") {
        cx.push(Action::ToggleShuffle);
    }
    if transport(ui, -80.0, Icon::Prev, T_PRI, "Previous", "t_prev") {
        cx.push(Action::SkipPrev);
    }
    if play_at(ui, cx, pos2(cx_mid, row1_y), loading) {
        cx.push(Action::TogglePause);
    }
    if transport(ui, 80.0, Icon::Next, T_PRI, "Next", "t_next") {
        cx.push(Action::SkipNext);
    }
    let (rep_icon, rep_color, rep_tip) = match repeat {
        RepeatMode::Off => (Icon::Repeat, T_DIM, "Repeat off"),
        RepeatMode::All => (Icon::Repeat, cx.accent, "Repeat all"),
        RepeatMode::One => (Icon::RepeatOne, cx.accent, "Repeat one"),
    };
    if transport(ui, 136.0, rep_icon, rep_color, rep_tip, "t_repeat") {
        cx.push(Action::ToggleRepeat);
    }

    let bar_w = (full.width() - 2.0 * side - 140.0).clamp(200.0, 640.0);
    let bar_rect = Rect::from_center_size(pos2(cx_mid, row2_y), vec2(bar_w, 18.0));
    let painter = ui.painter();
    painter.text(
        pos2(bar_rect.left() - 10.0, row2_y),
        Align2::RIGHT_CENTER,
        fmt_time(pos),
        font(TEXT_XS),
        T_DIM,
    );
    painter.text(
        pos2(bar_rect.right() + 10.0, row2_y),
        Align2::LEFT_CENTER,
        fmt_time(dur),
        font(TEXT_XS),
        T_DIM,
    );
    let ratio = if dur > 0.0 { pos / dur } else { 0.0 };
    ui.allocate_ui_at_rect(bar_rect, |ui| {
        if let Some(frac) = bar(ui, bar_w, ratio, cx.accent) {
            if dur > 0.0 {
                cx.push(Action::Seek(frac * dur));
            }
        }
    });

    // ── Right: queue, full-screen, volume (anchored to the right edge) ─────
    let queue_color = if st.show_queue { cx.accent } else { T_SEC };
    let queue_x = right.right() - 28.0;
    if overlay_icon(ui, Rect::from_center_size(pos2(queue_x, mid_y), vec2(32.0, 32.0)), egui::Id::new("r_queue"), Icon::Queue, queue_color, "Queue").clicked() {
        st.show_queue = !st.show_queue;
    }
    let expand_x = queue_x - 40.0;
    if overlay_icon(ui, Rect::from_center_size(pos2(expand_x, mid_y), vec2(32.0, 32.0)), egui::Id::new("r_expand"), Icon::Expand, T_SEC, "Full-screen player").clicked() {
        cx.push(Action::ShowNowPlaying(true));
    }
    let muted = volume <= 0.5;
    let vol_icon = if muted { Icon::Mute } else { Icon::Volume };
    let vol_x = expand_x - 40.0;
    if overlay_icon(ui, Rect::from_center_size(pos2(vol_x, mid_y), vec2(32.0, 32.0)), egui::Id::new("r_mute"), vol_icon, T_SEC, if muted { "Unmute" } else { "Mute" }).clicked() {
        if muted {
            cx.push(Action::SetVolume(st.volume_before_mute.max(10.0)));
        } else {
            cx.push(Action::SetVolume(0.0));
        }
    }
    let vol_w = 110.0;
    let vol_rect = Rect::from_min_max(
        pos2(vol_x - 16.0 - vol_w, mid_y - 9.0),
        pos2(vol_x - 16.0, mid_y + 9.0),
    );
    ui.allocate_ui_at_rect(vol_rect, |ui| {
        if let Some(frac) = bar(ui, vol_w, volume / 100.0, cx.accent) {
            cx.push(Action::SetVolume(frac * 100.0));
        }
    });
}

/// Large accent play/pause button centred on `c`. Returns true when clicked.
fn play_at(ui: &mut egui::Ui, cx: &Cx, c: Pos2, loading: bool) -> bool {
    let rect = Rect::from_center_size(c, vec2(PLAY_BUTTON, PLAY_BUTTON));
    let resp = ui.interact(rect, egui::Id::new("t_play"), Sense::click());
    let hot = ui.ctx().animate_bool(resp.id.with("hot"), resp.hovered());
    let painter = ui.painter();
    painter.circle_filled(rect.center(), PLAY_BUTTON / 2.0, mix(cx.accent, Color32::WHITE, 0.12 * hot));
    let glyph = if cx.playing { Icon::Pause } else { Icon::Play };
    let glyph_color = if loading { mix(BG, T_DIM, 0.5) } else { BG };
    icons::paint(painter, rect.shrink(PLAY_BUTTON * 0.22), glyph, glyph_color);
    resp.on_hover_text(if cx.playing { "Pause" } else { "Play" }).clicked()
}

/// Queue drawer: the current track and everything coming up. Click to jump.
pub fn queue_panel(ui: &mut egui::Ui, cx: &mut Cx, st: &mut UiState) {
    ui.add_space(SPACE_LG);
    ui.horizontal(|ui| {
        ui.add_space(SPACE_LG);
        ui.label(RichText::new("Queue").color(T_PRI).font(font(TEXT_XL)).strong());
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            ui.add_space(SPACE_SM);
            if icon_button(ui, Icon::Close, 28.0, T_SEC, "Close queue").clicked() {
                st.show_queue = false;
            }
        });
    });
    ui.add_space(SPACE_MD);

    let snap = cx.snap;
    if snap.queue.is_empty() {
        widgets::empty_state(ui, Icon::Queue, "Queue is empty", "Start a song and the queue fills itself.");
        return;
    }
    let current = snap.queue_index.min(snap.queue.len() - 1);

    egui::ScrollArea::vertical()
        .id_source("queue_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            section_label(ui, "NOW PLAYING");
            queue_row(ui, cx, &snap.queue[current], current, true);

            if current + 1 < snap.queue.len() {
                ui.add_space(SPACE_LG);
                section_label(ui, &format!("UP NEXT · {}", snap.queue.len() - current - 1));
                for i in current + 1..snap.queue.len() {
                    queue_row(ui, cx, &snap.queue[i], i, false);
                }
            }
            ui.add_space(SPACE_LG);
        });
}

fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(SPACE_LG);
        ui.label(RichText::new(text).font(font(TEXT_XS)).color(T_DIM));
    });
    ui.add_space(SPACE_XS);
}

fn queue_row(ui: &mut egui::Ui, cx: &mut Cx, track: &TrackItem, index: usize, current: bool) {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click());
    let hot = ui.ctx().animate_bool(resp.id.with("hot"), resp.hovered());
    ui.painter().rect_filled(
        rect.shrink2(vec2(8.0, 2.0)),
        Rounding::same(RADIUS_MD),
        mix(if current { SURFACE } else { BG_SIDE }, SURFACE_HI, hot),
    );

    let art_rect = Rect::from_min_size(rect.min + vec2(18.0, 10.0), vec2(36.0, 36.0));
    widgets::art(ui, cx, &track.media_id, &track.thumbnail_url, art_rect, RADIUS_SM);

    let painter = ui.painter();
    let text_x = art_rect.right() + 12.0;
    let text_w = rect.width() - 36.0 - 60.0 - 30.0;
    let title_color = if current { cx.accent } else { T_PRI };
    painter.text(
        pos2(text_x, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        trunc(&track.title, fit_chars(text_w, TEXT_SM)),
        font(TEXT_SM),
        title_color,
    );
    painter.text(
        pos2(text_x, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        trunc(&track.artist, fit_chars(text_w, TEXT_XS)),
        font(TEXT_XS),
        T_SEC,
    );
    if current && cx.playing {
        let eq = Rect::from_center_size(pos2(rect.right() - 26.0, rect.center().y), vec2(14.0, 14.0));
        icons::equalizer(painter, eq, cx.time, cx.accent);
    }

    if resp.clicked() && !current {
        cx.push(Action::PlayQueueAt(index));
    }
    if resp.clicked() && current {
        cx.push(Action::TogglePause);
    }
}
