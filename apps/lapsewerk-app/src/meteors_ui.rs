//! Shooting stars in step 4: the search, the list to choose from, and the picture of the chosen ones.

use eframe::egui::{self, RichText};

use crate::app::{App, TaskKind};
use crate::text::Texts;
use crate::theme;
use crate::work::{Outcome, Task, lock};
use lapsewerk_core::meteor::Chance;
use lapsewerk_studio::meteors::{self, Composite, Found, Placed};
use std::path::PathBuf;
use std::sync::Arc;

/// What was found, and what is chosen of it.
pub struct MeteorList {
    pub found: Arc<Found>,
    pub on: Vec<bool>,
    /// The photo they go on.
    pub base: usize,
    /// Each at its place among the stars.
    pub follow: bool,
    pub open: bool,
    /// The last picture made.
    pub placed: Option<Placed>,
    textures: Vec<egui::TextureHandle>,
}

impl MeteorList {
    pub fn new(ctx: &egui::Context, found: Found) -> Self {
        let on: Vec<bool> = found.list.iter().map(|m| m.rating() == Chance::Likely).collect();
        // The photo of the middle one chosen: the least turning of the sky to all of them.
        let frames: Vec<usize> = found
            .list
            .iter()
            .zip(&on)
            .filter(|(_, on)| **on)
            .map(|(m, _)| m.frame)
            .collect();
        let base = frames
            .get(frames.len() / 2)
            .copied()
            .or_else(|| found.list.first().map(|m| m.frame))
            .unwrap_or(0);
        let textures = found
            .list
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let c = &m.crop;
                let image = if c.rgb.len() == c.width * c.height * 3 && c.width > 0 {
                    egui::ColorImage::from_rgb([c.width, c.height], &c.rgb)
                } else {
                    egui::ColorImage::filled([1, 1], egui::Color32::BLACK)
                };
                ctx.load_texture(format!("meteor-{i}"), image, egui::TextureOptions::LINEAR)
            })
            .collect();
        Self {
            open: !found.list.is_empty(),
            found: Arc::new(found),
            on,
            base,
            follow: true,
            placed: None,
            textures,
        }
    }

    pub fn chosen(&self) -> usize {
        self.on.iter().filter(|o| **o).count()
    }
}

fn rating(t: &Texts, c: Chance) -> (&'static str, egui::Color32) {
    match c {
        Chance::Likely => (t.meteor_likely, theme::GOOD),
        Chance::Possible => (t.meteor_possible, theme::WARN),
        Chance::Unsure => (t.meteor_unsure, theme::MUTED),
    }
}

/// What was found, in a sentence.
pub fn words(t: &Texts, m: &MeteorList) -> String {
    let f = &m.found;
    if f.no_sky {
        return t.meteors_no_sky.to_owned();
    }
    if f.looked == 0 {
        return t.meteors_not_dark.to_owned();
    }
    if f.list.is_empty() {
        return t.meteors_none.to_owned();
    }
    let likely = f.list.iter().filter(|m| m.rating() == Chance::Likely).count();
    t.meteors_found
        .replace("{n}", &f.list.len().to_string())
        .replace("{k}", &likely.to_string())
}

/// A click in the card.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Click {
    Search,
    List,
}

/// The card in step 4.
pub fn card(t: &Texts, list: Option<&MeteorList>, ready: bool, ui: &mut egui::Ui) -> Option<Click> {
    let mut click = None;
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(t.meteors).strong());
        ui.label(theme::small(t.meteors_detail));
        if let Some(m) = list {
            ui.label(words(t, m));
        }
        ui.horizontal(|ui| {
            if list.is_some_and(|m| !m.found.list.is_empty())
                && ui.add(theme::secondary(t.meteors_list)).clicked()
            {
                click = Some(Click::List);
            }
            let name = if list.is_some() {
                t.meteors_again
            } else {
                t.meteors_search
            };
            if ui
                .add_enabled(ready, theme::secondary(name))
                .on_disabled_hover_text(t.meteors_wait)
                .clicked()
            {
                click = Some(Click::Search);
            }
        });
    });
    ui.add_space(4.0);
    click
}

/// The list to choose from, over the page.
pub fn dialog(app: &mut App, ctx: &egui::Context) {
    let t = app.lang.t();
    let busy = app.task.is_some();
    let Some(p) = &mut app.project else { return };
    let frames = p.frames();
    let Some(m) = p.meteors.as_mut().filter(|m| m.open) else {
        return;
    };
    let (mut close, mut make, mut go_to, mut reveal) = (false, false, None, None);
    egui::Modal::new(egui::Id::unique("meteors")).show(ctx, |ui| {
        egui::Frame::new().inner_margin(12.0).show(ui, |ui| {
            ui.set_width(760.0f32.min(ctx.content_rect().width() - 80.0));
            ui.label(theme::title(t.meteors));
            ui.label(words(t, m));
            ui.label(theme::small(t.meteors_note));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add(theme::secondary(t.meteors_all)).clicked() {
                    m.on.fill(true);
                }
                if ui.add(theme::secondary(t.meteors_none_chosen)).clicked() {
                    m.on.fill(false);
                }
                ui.label(theme::small(
                    t.meteors_chosen.replace("{n}", &m.chosen().to_string()),
                ));
            });
            ui.add_space(4.0);
            let room = (ctx.content_rect().height() - 440.0).max(150.0);
            ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
            egui::ScrollArea::vertical()
                .id_salt("meteor-list")
                .max_height(room)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for ((one, on), tex) in m.found.list.iter().zip(&mut m.on).zip(&m.textures) {
                        ui.horizontal(|ui| {
                            let picture = egui::Image::new(tex)
                                .fit_to_exact_size(egui::vec2(180.0, 120.0))
                                .sense(egui::Sense::click());
                            if ui.add(picture).on_hover_text(t.meteor_toggle).clicked() {
                                *on = !*on;
                            }
                            ui.vertical(|ui| {
                                ui.add_space(6.0);
                                let name = format!(
                                    "{} {}{}",
                                    t.frame_word,
                                    one.frame + 1,
                                    one.clock().map(|c| format!("  ·  {c}")).unwrap_or_default()
                                );
                                ui.checkbox(on, RichText::new(name).strong());
                                let (word, color) = rating(t, one.rating());
                                ui.label(RichText::new(word).color(color));
                                if ui.link(t.meteor_show).clicked() {
                                    go_to = Some(one.frame);
                                }
                            });
                        });
                        ui.add_space(4.0);
                    }
                });
            ui.separator();
            ui.label(RichText::new(t.meteor_picture).strong());
            ui.label(theme::small(t.meteor_picture_detail));
            ui.horizontal(|ui| {
                ui.label(t.meteor_base);
                let mut n = m.base + 1;
                ui.add(egui::DragValue::new(&mut n).range(1..=frames.max(1)));
                m.base = n - 1;
                ui.checkbox(&mut m.follow, t.meteor_follow)
                    .on_hover_text(t.meteor_follow_tip);
            });
            if let Some(d) = &m.placed {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(placed_words(t, d)).color(theme::GOOD));
                    if ui.link(t.meteor_reveal).clicked() {
                        reveal = Some(d.tiff.clone());
                    }
                });
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(m.chosen() > 0 && !busy, theme::primary(t.meteor_make))
                    .clicked()
                {
                    make = true;
                }
                if ui.add(theme::secondary(t.close)).clicked() {
                    close = true;
                }
            });
        });
    });
    if close || make || go_to.is_some() {
        m.open = false;
    }
    if let Some(f) = go_to {
        p.cursor = f;
        app.go(2);
    }
    if let Some(path) = reveal {
        App::reveal(&path);
    }
    if make {
        app.start_composite();
    }
}

/// What the picture holds, in a sentence.
fn placed_words(t: &Texts, d: &Placed) -> String {
    let mut s = t.meteor_done.replace("{n}", &d.shown.to_string()).replace(
        "{file}",
        &d.tiff
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
    );
    if d.outside > 0 {
        s.push(' ');
        s.push_str(&t.meteor_outside.replace("{n}", &d.outside.to_string()));
    }
    if d.lost > 0 {
        s.push(' ');
        s.push_str(&t.meteor_lost.replace("{n}", &d.lost.to_string()));
    }
    s
}

impl App {
    /// Looks through the photos for shooting stars.
    pub fn start_meteors(&mut self) {
        let Some(p) = &mut self.project else { return };
        let (Some(seq), Some(plan)) = (p.seq.clone(), p.plan.clone()) else {
            return;
        };
        let offsets = p.analysis.as_ref().map(|a| a.offsets()).unwrap_or_default();
        let jobs = p.measure_settings().jobs;
        p.meteors = None;
        let task = Task::spawn(&self.ctx, move |rep| {
            match meteors::find(&mut lock(&seq), &plan, &offsets, jobs, rep) {
                Ok(f) => Outcome::Meteors(Box::new(f)),
                Err(e) => Outcome::Failed(e),
            }
        });
        self.task = Some((TaskKind::Meteors, task));
    }

    /// Makes the picture of the chosen shooting stars, beside the export, under a name not taken yet.
    pub fn start_composite(&mut self) {
        let t = self.lang.t();
        let Some(p) = &mut self.project else { return };
        let (Some(seq), Some(plan), Some(m)) = (p.seq.clone(), p.plan.clone(), p.meteors.as_ref()) else {
            return;
        };
        let offsets = p.analysis.as_ref().map(|a| a.offsets()).unwrap_or_default();
        let target = p.target();
        let dir = target
            .parent()
            .map_or_else(|| p.folder.clone(), std::path::Path::to_path_buf);
        let stem = p
            .folder
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let out: PathBuf = (1..)
            .map(|k| {
                let number = if k == 1 { String::new() } else { format!("-{k}") };
                dir.join(format!("{stem}_{}{number}.tif", t.meteor_file))
            })
            .find(|f| !f.exists() && !meteors::jpeg_beside(f).exists())
            .unwrap_or_default();
        let found = Arc::clone(&m.found);
        let want = Composite {
            chosen: m
                .on
                .iter()
                .enumerate()
                .filter(|(_, on)| **on)
                .map(|(i, _)| i)
                .collect(),
            base: m.base,
            follow: m.follow,
            out,
            overwrite: false,
        };
        let task = Task::spawn(&self.ctx, move |rep| {
            match meteors::composite(&mut lock(&seq), &plan, &offsets, &found, &want, rep) {
                Ok(d) => Outcome::Composite(d),
                Err(e) => Outcome::Failed(e),
            }
        });
        self.task = Some((TaskKind::Meteors, task));
    }
}
