//! The one-click video: a folder in, a finished video out, through the very steps of the normal way (the
//! same analysis, choices and export), so it can be gone on with there.

use std::path::{Path, PathBuf};

use eframe::egui::{self, CornerRadius, RichText};

use crate::app::{App, Finish, ProjectState, STEPS, TaskKind};
use crate::theme;

/// A one-click video.
#[derive(Debug, Default)]
pub struct Auto {
    /// The project was worked on before: made with its settings.
    own: bool,
    /// Test shots at the ends were looked at (and left out once).
    ends_seen: bool,
    /// What stands out was looked at once ([`lapsewerk_studio::auto::replaced`]).
    odd_seen: bool,
    /// An earlier video lay there: this one got another name.
    pub renamed: bool,
    /// The dust spots taken out as plain to see.
    pub dust: Option<usize>,
    /// The finished video.
    pub done: Option<PathBuf>,
}

impl App {
    /// Opens `folder` and makes its video without further questions (but which series, when it holds several).
    pub fn auto_folder(&mut self, folder: &Path) {
        self.project = None;
        self.open_folder(folder);
        self.auto_video();
    }

    /// Makes the open project's video.
    pub fn auto_video(&mut self) {
        let Some(p) = &self.project else { return };
        if p.seq.is_some() || self.task.is_some() {
            self.message = None;
        }
        self.auto = Some(Auto {
            own: p.reached > 1,
            ..Auto::default()
        });
    }

    /// Goes on with the one-click video as soon as the last step's work is done.
    pub fn drive_auto(&mut self) {
        let Some(auto) = &mut self.auto else { return };
        let Some(p) = &mut self.project else {
            self.auto = None;
            return;
        };
        if auto.done.is_some() || self.task.is_some() || p.series_to_choose() {
            return;
        }
        // The photos could not be opened: step 1 says why.
        if p.seq.is_none() {
            self.auto = None;
            return;
        }
        // Dust anyone would see is taken out, unless the options were changed already.
        if !auto.own && !auto.ends_seen && p.finish == Finish::default() {
            p.finish.dust_clear = lapsewerk_studio::auto::DUST == lapsewerk_studio::Dust::Clear;
            p.finish.lively = lapsewerk_studio::auto::LIVELY && p.base_look();
        }
        // Test shots at the ends, as the hint of step 1 offers to leave them out.
        if !auto.own && !std::mem::replace(&mut auto.ends_seen, true) {
            let ends = (p.stray.lead, p.stray.trail);
            if p.skip == (0, 0) && ends != (0, 0) {
                self.set_skip(ends);
                return;
            }
        }
        // Only what is a flash beyond doubt is replaced without asking; the rest is said in step 2.
        if !auto.own
            && !auto.odd_seen
            && let Some(a) = &p.analysis
        {
            auto.odd_seen = true;
            let sure = lapsewerk_studio::auto::replaced(a, p.edited_keyframes());
            // All that stands out: step 2's own switch says it. Else the sure ones by themselves.
            let all = p
                .quality
                .as_ref()
                .is_some_and(|q| !q.outliers.is_empty() && q.outliers.iter().all(|f| sure.contains(f)));
            p.finish.replace_outliers = all;
            for f in sure.into_iter().filter(|_| !all) {
                if !p.finish.replace_marked.contains(&f) {
                    p.finish.replace_marked.push(f);
                }
            }
        }
        if p.step < STEPS {
            let at = p.step;
            self.next();
            if self.project.as_ref().is_some_and(|p| p.step == at) {
                self.auto = None;
            }
            return;
        }
        // Never over an earlier video, nor over one waiting in the queue.
        let first = p.out.clone();
        let queue = &self.queue;
        let free = lapsewerk_studio::auto::free_name(&first, |out| {
            p.out = out.to_path_buf();
            p.target_exists() || queue.has_target(&p.target())
        });
        auto.renamed = free != first;
        p.out = free;
        self.save_project_settings();
        self.start_export(false);
        // Refused (no room on the disk, say): the last step says why.
        if self.task.is_none() {
            self.auto = None;
        }
    }
}

pub fn show(app: &mut App, ui: &mut egui::Ui) {
    egui::CentralPanel::default()
        .frame(
            egui::Frame::new()
                .fill(theme::BG)
                .inner_margin(egui::Margin::symmetric(40, 28)),
        )
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(860.0);
                    if let Some(p) = &app.project {
                        ui.label(theme::muted(format!("{} · {}", app.lang.t().auto_title, p.name)));
                    }
                    if app.auto.as_ref().is_some_and(|a| a.done.is_some()) {
                        finished(app, ui);
                    } else if app.task.is_none()
                        && app.project.as_ref().is_some_and(ProjectState::series_to_choose)
                    {
                        which_series(app, ui);
                    } else {
                        working(app, ui);
                    }
                });
        });
}

fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(26.0).strong());
}

fn which_series(app: &mut App, ui: &mut egui::Ui) {
    let t = app.lang.t();
    heading(ui, t.auto_choose);
    ui.add_space(14.0);
    theme::card().show(ui, |ui| {
        ui.vertical(|ui| crate::pages::choose_series(app, ui));
    });
    ui.add_space(12.0);
    if ui.add(theme::secondary(t.cancel)).clicked() {
        app.auto = None;
    }
}

fn working(app: &App, ui: &mut egui::Ui) {
    let t = app.lang.t();
    heading(ui, t.auto_working);
    ui.label(theme::muted(t.auto_working_hint));
    ui.add_space(18.0);
    let now = match &app.task {
        Some((TaskKind::Open, _)) | None => 0,
        Some((TaskKind::Analyse, _)) => 1,
        Some((TaskKind::Correct, _)) => 2,
        Some(_) => 3,
    };
    let stages = [
        t.auto_stage_open,
        t.auto_stage_measure,
        t.auto_stage_correct,
        t.auto_stage_write,
    ];
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width().min(620.0));
        ui.vertical(|ui| {
            for (i, stage) in stages.into_iter().enumerate() {
                let (mark, colour) = match i.cmp(&now) {
                    std::cmp::Ordering::Less => ("✓", theme::GOOD),
                    std::cmp::Ordering::Equal => ("▶", theme::ACCENT),
                    std::cmp::Ordering::Greater => ("·", theme::FAINT),
                };
                ui.horizontal(|ui| {
                    ui.add_sized([22.0, 24.0], egui::Label::new(RichText::new(mark).color(colour)));
                    let text = RichText::new(stage).size(15.0);
                    ui.label(if i == now {
                        text.strong()
                    } else if i > now {
                        text.color(theme::FAINT)
                    } else {
                        text
                    });
                });
            }
            ui.add_space(12.0);
            let Some((_, task)) = &app.task else { return };
            let s = task.status();
            ui.add(
                egui::ProgressBar::new(s.fraction().unwrap_or(0.0))
                    .desired_width(ui.available_width())
                    .fill(theme::ACCENT)
                    .corner_radius(CornerRadius::same(6))
                    .animate(s.fraction().is_none()),
            );
            let mut said = Vec::new();
            if s.total > 0 {
                said.push(format!("{} / {}", s.done, s.total));
            }
            if let Some(l) = s.left {
                said.push(
                    format!("{} {}", t.time_left, crate::text::clock(l))
                        .trim()
                        .to_owned(),
                );
            }
            ui.label(theme::muted(said.join(" · ")));
            ui.add_space(10.0);
            if ui.add(theme::secondary(t.auto_stop)).clicked() {
                task.cancel();
            }
        });
    });
}

/// What was chosen, line by line: what it is about and what it is.
pub(crate) fn summary(app: &App) -> Vec<(&'static str, String)> {
    let (t, lang) = (app.lang.t(), app.lang);
    let (Some(p), Some(auto)) = (&app.project, &app.auto) else {
        return Vec::new();
    };
    let mut kind = if p.night_through {
        t.auto_night
    } else if p.night {
        t.auto_changing
    } else {
        t.auto_day
    }
    .to_owned();
    if auto.own {
        kind = format!("{kind}, {}", t.auto_own);
    }
    let left_out = p.skip.0 + p.skip.1;
    let photos = if left_out > 0 {
        t.auto_left_out
            .replace("{n}", &(p.frames() + left_out).to_string())
            .replace("{k}", &left_out.to_string())
    } else {
        p.frames().to_string()
    };
    let ((w, h), codec, ..) = p.format();
    let format = if p.sequence {
        format!("{w} × {h}")
    } else {
        format!(
            "{w} × {h}, {}, {} {}, {}",
            match crate::app::codec_name(codec) {
                "hevc" => "HEVC",
                "h264" => "H.264",
                _ => "ProRes",
            },
            p.fps,
            t.fps_short,
            p.video_seconds_text(lang)
        )
    };
    let f = &p.finish;
    let mut all = vec![
        (t.auto_series, kind),
        (t.auto_photos, photos),
        (t.auto_format, format),
    ];
    if f.deflicker {
        let light = if f.keep_light.is_some() {
            t.auto_light_keep
        } else {
            t.auto_light_even
        };
        all.push((t.auto_light, light.to_owned()));
    }
    let amount = || crate::text::num(lang, f.sharpen_amount, 1);
    // (A project's own choice needs no reason given, only how much.)
    let sharp = match (f.sharpen, f.sharpen_fade) {
        (true, true) if auto.own => t.auto_sharp_own_fade.replace("{a}", &amount()),
        (true, false) if auto.own => t.auto_sharp_own.replace("{a}", &amount()),
        (false, _) if auto.own => t.auto_sharp_none.to_owned(),
        (true, true) => t.auto_sharp_fade.to_owned(),
        (true, false) => t.auto_sharp_on.to_owned(),
        (false, _) => t.auto_sharp_off.to_owned(),
    };
    all.push((t.auto_sharp, sharp));
    let in_use = f.in_use();
    let more: Vec<&str> = [
        (in_use.stabilize, t.auto_more_steady),
        (in_use.hold_disc, t.auto_more_disc),
        (in_use.dust, t.auto_more_dust),
        (in_use.denoise, t.auto_more_noise),
    ]
    .into_iter()
    .filter_map(|(on, words)| on.then_some(words))
    .collect();
    if !more.is_empty() {
        all.push((t.auto_more, more.join(", ")));
    }
    let replaced = p.repair().replace;
    if !replaced.is_empty() {
        all.push((
            t.auto_replaced,
            t.auto_replaced_which.replace("{n}", &frame_list(&replaced)),
        ));
    }
    if let Some(n) = auto.dust {
        all.push((t.auto_dust, crate::text::counted(t.auto_dust_gone, n)));
    }
    if p.edited_keyframes() > 0 {
        all.push((t.auto_look, t.auto_look_yours.to_owned()));
    } else if p.lively() {
        all.push((t.auto_look, t.auto_look_lively.to_owned()));
    } else if p.base_look() {
        all.push((t.auto_look, t.auto_look_base.to_owned()));
    }
    let name = auto
        .done
        .as_ref()
        .and_then(|d| d.file_name())
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    all.push((
        t.auto_file,
        if auto.renamed {
            t.auto_file_new.replace("{name}", &name)
        } else {
            name
        },
    ));
    all
}

/// Photos by their numbers from 1, the first dozen of many.
fn frame_list(frames: &[usize]) -> String {
    const MOST: usize = 12;
    let mut out: Vec<String> = frames.iter().take(MOST).map(|f| (f + 1).to_string()).collect();
    if frames.len() > MOST {
        out.push("…".to_owned());
    }
    out.join(", ")
}

/// Shorter than this a video is over before one has seen it (seconds).
const SHORT: f64 = 3.0;

fn finished(app: &mut App, ui: &mut egui::Ui) {
    let t = app.lang.t();
    let Some(done) = app.auto.as_ref().and_then(|a| a.done.clone()) else {
        return;
    };
    heading(ui, t.auto_done);
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        if !done.is_dir() && ui.add(theme::primary(t.auto_play)).clicked() {
            App::play(&done);
        }
        let show = if done.is_dir() {
            theme::primary(t.show_in_folder)
        } else {
            theme::secondary(t.show_in_folder)
        };
        if ui.add(show).clicked() {
            App::reveal(&done);
        }
        if ui
            .add(theme::secondary(t.auto_edit))
            .on_hover_text(t.auto_edit_tip)
            .clicked()
        {
            app.auto = None;
            app.go(4);
        }
        if ui.add(theme::secondary(t.auto_home)).clicked() {
            app.close_project();
        }
    });
    ui.add_space(16.0);
    let lines = summary(app);
    let (mut hints, mut keep, mut keep_dust, mut other_look) = (false, false, false, false);
    let dust_gone = app.auto.as_ref().is_some_and(|a| a.dust.is_some());
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width().min(760.0));
        ui.vertical(|ui| {
            ui.label(theme::title(t.auto_chosen));
            ui.add_space(8.0);
            for (what, is) in lines {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(120.0, 20.0),
                        egui::Layout::left_to_right(egui::Align::Min),
                        |ui| {
                            ui.set_min_width(120.0);
                            ui.label(theme::muted(what));
                        },
                    );
                    ui.add(egui::Label::new(is).wrap());
                });
                ui.add_space(4.0);
            }
            let Some(p) = &app.project else { return };
            let replaced = !p.repair().replace.is_empty();
            // (Photos edited by hand say themselves how the video looks.)
            let look = p.base_look() && !p.hdr;
            if replaced || dust_gone || look {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    if look {
                        let (words, tip) = if p.lively() {
                            (t.auto_natural, t.auto_natural_tip)
                        } else {
                            (t.lively, t.auto_lively_tip)
                        };
                        other_look = ui.add(theme::secondary(words)).on_hover_text(tip).clicked();
                    }
                    if replaced {
                        keep = ui
                            .add(theme::secondary(t.auto_keep_photos))
                            .on_hover_text(t.auto_keep_photos_tip)
                            .clicked();
                    }
                    if dust_gone {
                        keep_dust = ui
                            .add(theme::secondary(t.auto_keep_dust))
                            .on_hover_text(t.auto_keep_dust_tip)
                            .clicked();
                    }
                });
            }
            if p.video_seconds() < SHORT {
                ui.add_space(8.0);
                let text = t
                    .auto_short
                    .replace("{s}", &crate::text::num(app.lang, p.video_seconds(), 1));
                ui.add(egui::Label::new(RichText::new(text).color(theme::WARN)).wrap());
            }
            let odd_left = p
                .quality
                .as_ref()
                .is_some_and(|q| q.outliers.iter().any(|f| !p.repair().replace.contains(f)));
            if !p.flaws.is_empty() || odd_left || p.dust_left().is_some() {
                ui.add_space(8.0);
                ui.add(egui::Label::new(RichText::new(t.auto_hints).color(theme::WARN)).wrap());
                ui.add_space(4.0);
                hints = ui.add(theme::secondary(t.auto_hints_show)).clicked();
            }
        });
    });
    if hints {
        app.auto = None;
        app.go(2);
    }
    if keep || keep_dust || other_look {
        if let Some(p) = &mut app.project {
            if keep {
                p.finish.replace_outliers = false;
                p.finish.replace_marked.clear();
            } else if keep_dust {
                p.finish.dust_clear = false;
            } else {
                p.finish.lively = !p.finish.lively;
            }
        }
        app.auto_video();
    }
}
