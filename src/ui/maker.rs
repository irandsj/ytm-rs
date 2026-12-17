//! Make playlist: pick a style (Explore's Moods & genres) or describe one in your own
//! words, see the songs it found, and save them to the account as a private playlist.
//! Saving goes through the New playlist dialog, so nothing reaches the account until its
//! Create is pressed.

use egui::{RichText, Sense, Ui, vec2};

use super::pages::{browse_label, page_title, section_label};
use super::widgets::{chip, icon_button, loader, pill};
use super::{Action, App, Dialog};
use crate::backend::Req;
use crate::model::Track;
use crate::playlist_maker::{SIZES, Source, new_seed};
use crate::theme::{self, icon};

pub struct Maker {
    /// The style picked: its browse params and title.
    style: Option<(String, String)>,
    words: String,
    size: usize,
    /// The newest request's number; older answers are dropped.
    round: u64,
    building: bool,
    failed: bool,
    tracks: Vec<Track>,
    name: String,
}

impl Default for Maker {
    fn default() -> Self {
        Self { style: None, words: String::new(), size: SIZES[1], round: 0, building: false, failed: false, tracks: Vec::new(), name: String::new() }
    }
}

impl Maker {
    fn source(&self) -> Option<Source> {
        let words = self.words.trim();
        if !words.is_empty() {
            return Some(Source::Words(words.to_owned()));
        }
        self.style.as_ref().map(|(params, _)| Source::Mood(params.clone()))
    }

    fn label(&self) -> String {
        let words = self.words.trim();
        if !words.is_empty() {
            return words.to_owned();
        }
        self.style.as_ref().map(|(_, title)| browse_label(title).to_owned()).unwrap_or_default()
    }

    /// The songs for the newest request, or that it found none.
    pub(super) fn on_made(&mut self, round: u64, tracks: Option<Vec<Track>>) {
        if round != self.round {
            return;
        }
        self.building = false;
        match tracks {
            Some(t) => {
                self.tracks = t;
                self.failed = false;
            }
            None => self.failed = true,
        }
    }
}

fn build(app: &mut App) {
    let m = &mut app.maker;
    let Some(source) = m.source() else { return };
    m.round += 1;
    m.building = true;
    m.failed = false;
    app.backend.request(Req::MakePlaylist { source, size: m.size, seed: new_seed(), round: m.round });
}

fn dim(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::regular(13.5)).color(theme::text_dim()));
}

fn text_box(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 38.0), Sense::hover());
    ui.painter().rect_filled(rect, theme::corner(10.0), theme::glass(0.08));
    let inner = rect.shrink2(vec2(12.0, 4.0));
    ui.put(
        inner,
        egui::TextEdit::singleline(text)
            .hint_text(RichText::new(hint).color(theme::text_faint()))
            .font(theme::regular(14.0))
            .char_limit(150)
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER)
            .desired_width(inner.width()),
    )
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let avail = ui.available_width();
    let w = avail.min(900.0);
    ui.horizontal(|ui| {
        ui.add_space(((avail - w) / 2.0).max(0.0));
        ui.vertical(|ui| {
            ui.set_width(w);
            page_title(ui, crate::tr!("nav-make-playlist"));
            dim(ui, crate::tr!("maker-intro"));
            choose(app, ui, w);
            preview(app, ui, w);
        });
    });
}

fn choose(app: &mut App, ui: &mut Ui, w: f32) {
    section_label(ui, crate::tr!("maker-style"), None);
    ui.add_space(6.0);
    match &app.explore {
        None => loader(ui),
        Some(e) if e.moods.is_empty() => dim(ui, crate::tr!("maker-no-styles")),
        Some(e) => {
            let mut picked = None;
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                for m in e.moods.iter().flat_map(|g| &g.moods) {
                    let on = app.maker.style.as_ref().is_some_and(|(p, _)| *p == m.params) && app.maker.words.trim().is_empty();
                    if chip(ui, browse_label(&m.title), on).clicked() {
                        picked = Some((m.params.clone(), m.title.clone()));
                    }
                }
            });
            if let Some(p) = picked {
                app.maker.style = Some(p);
                app.maker.words.clear();
            }
        }
    }

    section_label(ui, crate::tr!("maker-words"), None);
    ui.add_space(6.0);
    let typed = text_box(ui, &mut app.maker.words, crate::tr!("maker-words-hint"), w);
    let enter = typed.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

    section_label(ui, crate::tr!("maker-size"), None);
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for n in SIZES {
            if chip(ui, &crate::tr!("maker-songs", count = n), app.maker.size == n).clicked() {
                app.maker.size = n;
            }
        }
    });

    ui.add_space(22.0);
    let ready = app.maker.source().is_some() && !app.maker.building;
    ui.horizontal(|ui| {
        let clicked = ui.add_enabled_ui(ready, |ui| pill(ui, crate::tr!("maker-build"), Some(icon::SPARKLES), true)).inner.clicked();
        if (clicked || (enter && ready)) && ready {
            app.maker.name = crate::tr!("maker-default-name", style = app.maker.label());
            build(app);
        }
        if app.maker.building {
            ui.add_space(8.0);
            loader(ui);
        }
    });
    if app.maker.failed {
        ui.add_space(8.0);
        dim(ui, crate::tr!("maker-failed"));
    }
}

fn preview(app: &mut App, ui: &mut Ui, w: f32) {
    if app.maker.tracks.is_empty() {
        return;
    }
    let count = crate::tr!("maker-songs", count = app.maker.tracks.len());
    section_label(ui, crate::tr!("maker-preview"), Some(count.as_str()));
    ui.add_space(6.0);
    dim(ui, crate::tr!("maker-name"));
    ui.add_space(4.0);
    text_box(ui, &mut app.maker.name, crate::tr!("dialog-my-playlist"), w);
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        // The New playlist dialog asks before anything reaches the account.
        if app.logged_in && pill(ui, crate::tr!("maker-save"), Some(icon::LIST_PLUS), true).clicked() {
            let title = app.maker.name.trim();
            let title = if title.is_empty() { crate::tr!("dialog-my-playlist") } else { title };
            app.dialog = Some(Dialog::NewPlaylist { title: title.to_owned(), tracks: app.maker.tracks.clone() });
        }
        if pill(ui, crate::tr!("maker-play"), Some(icon::PLAY), false).clicked() {
            app.actions.push(Action::Play(app.maker.tracks.clone(), 0));
        }
        if ui.add_enabled_ui(!app.maker.building, |ui| pill(ui, crate::tr!("maker-again"), Some(icon::SHUFFLE), false)).inner.clicked() {
            build(app);
        }
    });
    if !app.logged_in {
        ui.add_space(8.0);
        dim(ui, crate::tr!("maker-sign-in"));
    }
    ui.add_space(14.0);
    let mut remove = None;
    let mut play = None;
    for (i, t) in app.maker.tracks.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.set_min_height(34.0);
            ui.label(RichText::new(format!("{:>3}", i + 1)).font(theme::regular(13.0)).color(theme::text_faint()));
            ui.add_space(6.0);
            let row = ui.add(
                egui::Label::new(RichText::new(super::widgets::song_name(&t.title, t.explicit)).font(theme::semibold(14.0)).color(theme::text()))
                    .truncate()
                    .sense(Sense::click()),
            );
            if row.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                play = Some(i);
            }
            ui.label(RichText::new(t.artist_line()).font(theme::regular(13.0)).color(theme::text_dim()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, icon::X, 16.0, crate::tr!("maker-remove"), false).clicked() {
                    remove = Some(i);
                }
            });
        });
    }
    if let Some(i) = play {
        app.actions.push(Action::Play(app.maker.tracks.clone(), i));
    }
    if let Some(i) = remove {
        app.maker.tracks.remove(i);
    }
}
