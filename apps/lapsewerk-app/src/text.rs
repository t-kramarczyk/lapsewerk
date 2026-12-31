//! Every text of the app in German and English. A struct, not a lookup table: the compiler checks
//! that both languages have every text.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    De,
    En,
}

impl Lang {
    /// German when the system speaks German, else English.
    #[must_use]
    pub fn from_system() -> Self {
        let wanted = ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"]
            .iter()
            .filter_map(|k| std::env::var(k).ok())
            .find(|v| !v.is_empty())
            .or_else(apple_locale)
            .unwrap_or_default();
        // Nothing set at all: German, the app's own language.
        if wanted.is_empty() || wanted.to_ascii_lowercase().starts_with("de") {
            Self::De
        } else {
            Self::En
        }
    }

    #[must_use]
    pub fn t(self) -> &'static Texts {
        match self {
            Self::De => &DE,
            Self::En => &EN,
        }
    }

    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::De => "de",
            Self::En => "en",
        }
    }

    #[must_use]
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "de" => Some(Self::De),
            "en" => Some(Self::En),
            _ => None,
        }
    }
}

/// The macOS user language (apps started from the Finder have no `LANG`).
fn apple_locale() -> Option<String> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let out = std::process::Command::new("defaults")
        .args(["read", "-g", "AppleLanguages"])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.split('"').nth(1).map(str::to_owned)
}

pub struct Texts {
    pub tagline: &'static str,
    pub new_project: &'static str,
    pub new_project_hint: &'static str,
    pub drop_here: &'static str,
    pub recent: &'static str,
    pub no_recent: &'static str,
    pub remove_from_list: &'static str,
    pub folder_missing: &'static str,
    pub frames: &'static str,
    pub step_word: &'static str,
    pub opened_ago: [&'static str; 5],
    pub projects: &'static str,
    pub steps: [&'static str; 6],
    pub step_hints: [&'static str; 6],
    pub next: &'static str,
    pub back: &'static str,
    pub cancel: &'static str,
    pub this_step: &'static str,
    pub time_left: &'static str,
    pub estimating: &'static str,
    pub measure_again: &'static str,
    pub measure_again_all: &'static str,
    pub measure_again_exposure: &'static str,
    pub measure_again_photos: &'static str,
    pub measure_again_photos_some: &'static str,
    pub measure_again_setup: &'static str,
    pub measure_again_none: &'static str,
    /// After [`Self::measure_again`]: which keyframe(s) were edited (`{list}`: "300" or "1, 300").
    pub measure_again_which: &'static str,
    pub working: [&'static str; 10],
    /// The check pass's round (`{k}` of 2).
    pub pass_of: &'static str,
    /// In the middle while measuring or correcting: why it runs, and that it runs once.
    pub only_once_why: &'static str,
    pub calibrate: &'static str,
    pub calibrate_tip: &'static str,
    pub calibrate_hint: &'static str,
    pub about: &'static str,
    pub calibrate_done: &'static str,
    pub calibrate_none: &'static str,
    pub intro: [(&'static str, &'static str); 4],
    pub intro_next: &'static str,
    pub intro_back: &'static str,
    pub intro_go: &'static str,
    pub intro_skip: &'static str,
    pub intro_again: &'static str,
    pub help: &'static str,
    pub help_tip: &'static str,
    pub help_steps: [&'static str; 6],
    pub help_shooting_title: &'static str,
    pub help_shooting: &'static str,
    pub tween: &'static str,
    pub tween_detail: &'static str,
    pub tween_count: &'static str,
    pub tween_longer: &'static str,
    pub jump_to_frame: &'static str,
    pub clipped_share: &'static str,
    pub length_word: &'static str,
    pub with_gap_frames: &'static str,
    /// As `with_gap_frames`, for one frame.
    pub with_gap_frame: &'static str,
    /// Damaged photos at the series' ends, left out: [one, {n}].
    pub without_edge_frames: [&'static str; 2],
    /// Test shots left out (step 1): [one, {n}].
    pub without_test_shots: [&'static str; 2],
    pub without_foreign: [&'static str; 2],
    /// Test shots still in the video: [one, {n}].
    pub with_test_shots: [&'static str; 2],
    pub short_video_tip: &'static str,
    pub size_word: &'static str,
    pub as_preset: &'static str,
    pub ntsc: &'static str,
    pub transfer_word: &'static str,
    pub rec709: &'static str,
    pub rec709_tip: &'static str,
    pub auto: &'static str,
    pub auto_tip: &'static str,
    pub wb_auto: &'static str,
    pub wb_pick: &'static str,
    pub wb_pick_tip: &'static str,
    pub frames_there_question: &'static str,
    pub frames_there_count: &'static str,
    pub frames_other_question: &'static str,
    pub replaces_other: &'static str,
    pub resume: &'static str,
    pub replace_frames: &'static str,
    pub export_frames: &'static str,
    pub queue_add: &'static str,
    pub queue_add_replace: &'static str,
    pub queue_add_resume: &'static str,
    pub target_stopped_anew: &'static str,
    pub target_queued: &'static str,
    pub target_foreign: &'static str,
    pub sidecar_unreadable: &'static str,
    /// A keyframe (`{frame}`) whose sidecar names an impossible temperature or tint (`{values}`).
    pub sidecar_white_balance: &'static str,
    /// A project of an earlier version with keyframes from another raw editor: its colours changed a little.
    pub colours_changed: &'static str,
    /// A sky mask while the camera moves: look at it.
    pub sky_mask_moving: &'static str,
    pub sky_mask_parts: &'static str,
    pub sidecar_kept: &'static str,
    /// A keyframe (`{frame}`) holding settings (`{names}`) a newer LightCraft wrote.
    pub sidecar_unknown: &'static str,
    /// A keyframe's sidecar saved damaged while the project is open (`{frames}`).
    pub sidecar_broken_live: &'static str,
    pub sidecar_other_editor: &'static str,
    pub project_damaged: &'static str,
    pub project_newer: &'static str,
    pub frames_done_question: &'static str,
    pub target_stopped_unknown: &'static str,
    pub target_done_unknown: &'static str,
    pub target_other: &'static str,
    /// Below [`Self::target_other`]: what differs (`{why}`).
    pub target_why: &'static str,
    pub target_stopped: &'static str,
    pub footer_resume: &'static str,
    /// Beside "Go on" after "Check delivery" found `{n}` frames changed or missing.
    pub footer_damaged: &'static str,
    pub damaged_changed: [&'static str; 2],
    pub damaged_missing: [&'static str; 2],
    /// The same for a stopped export: going on makes them, then the rest.
    pub footer_damaged_stopped: &'static str,
    pub target_done: &'static str,
    pub target_kept: [&'static str; 2],
    /// Finished there, but "Check delivery" found `{bad}` frames (`{names}`) changed or missing.
    pub target_damaged: &'static str,
    /// A stopped export with frames changed or missing among those there.
    pub target_damaged_stopped: &'static str,
    /// The finished card's title once "Check delivery" found frames changed or missing.
    pub export_done_damaged: &'static str,
    /// Made with other settings, said with what differs below it (no list of guesses).
    /// Begun by another Lapsewerk version: finish it there, or in a new folder here.
    pub target_other_version: &'static str,
    pub target_other_short: &'static str,
    pub target_name_clash: &'static str,
    pub name_clash_tip: &'static str,
    pub name_clash_footer: &'static str,
    pub space_free: &'static str,
    /// Lapsewerk's frames there under another name (`{other}`): the folder renamed.
    pub target_renamed: &'static str,
    /// Beside a finished sequence: what is seen without reading the frames, and the check.
    pub target_done_check: &'static str,
    pub queue_add_frames: &'static str,
    pub queue_resume: &'static str,
    pub queue_replace: &'static str,
    pub queue_title: &'static str,
    pub queue_hint: &'static str,
    pub queue_no_cli: &'static str,
    pub queue_waiting: &'static str,
    pub queue_paused: &'static str,
    pub queue_damaged: &'static str,
    pub queue_start: &'static str,
    pub queue_held: &'static str,
    pub queue_remove: &'static str,
    pub queue_clear: &'static str,
    pub queue_finished: &'static str,
    pub queue_stopped: &'static str,
    pub queue_error: &'static str,
    pub queue_done: &'static str,
    pub queue_failed: &'static str,
    pub queue_added: &'static str,
    pub queue_twice: &'static str,
    pub queue_step_start: &'static str,
    pub queue_step_measure: &'static str,
    pub queue_step_check: &'static str,
    pub queue_step_verify: &'static str,
    pub queue_step_dust: &'static str,
    pub queue_step_render: &'static str,
    pub ntsc_only: &'static str,
    pub timecode_tip: &'static str,
    pub timecode_bad: &'static str,
    pub timecode_drop: &'static str,
    pub upright_photos: &'static str,
    pub timecode_drop_skipped: &'static str,
    pub timecode_frame: &'static str,
    pub timecode_empty: &'static str,
    pub sequence_note: &'static str,
    pub play_again: &'static str,
    pub lower_part: &'static str,
    pub flicker_estimate: &'static str,
    pub flicker_estimate_tip: &'static str,
    pub subpixel: &'static str,
    pub sharpen: &'static str,
    pub sharpen_tip: &'static str,
    pub sharpen_hint: &'static str,
    pub quality_word: &'static str,
    pub quality_high: &'static str,
    pub quality_high_short: &'static str,
    pub quality_high_hint: &'static str,
    pub quality_high_tip: &'static str,
    pub keyframes_colours: &'static str,
    /// As `keyframes_colours`, with a colour profile chosen in step 4.
    pub keyframes_colours_profile: &'static str,
    /// The pictures of step 3 are without the brightness evening.
    pub keyframes_unevened: &'static str,
    pub to_step3: &'static str,
    pub sharpen_amount_tip: &'static str,
    pub sharpen_soft: &'static str,
    pub sharpen_night: &'static str,
    pub sharpen_day_night: &'static str,
    pub sharpen_fade: &'static str,
    pub sharpen_night_off: &'static str,
    pub sharpen_strong: &'static str,
    pub own_size: &'static str,
    pub subpixel_tip: &'static str,
    pub sequence_word: &'static str,
    pub upscale_warning: &'static str,
    pub upscale_disc_hint: &'static str,
    pub upscale_hint: &'static str,
    pub upscale_zoom_hint: &'static str,
    pub upscale_hint_smallest: &'static str,
    pub cli_line: &'static str,
    pub copy_line: &'static str,
    pub sequence_out: &'static str,
    pub sequence_detail: &'static str,
    pub frame_format: &'static str,
    pub tiff_detail: &'static str,
    pub dpx_detail: &'static str,
    pub exr_detail: &'static str,
    pub exr_detail_sdr: &'static str,
    pub fps_short: &'static str,
    pub light_even: &'static str,
    pub light_real: &'static str,
    pub cancelled: &'static str,
    pub error: &'static str,
    // Step 1
    pub hints: &'static str,
    pub no_hints: &'static str,
    pub outliers_found: &'static str,
    pub replace_outliers: &'static str,
    pub clipped_found: &'static str,
    pub clipped_tip: &'static str,
    pub queue_disk_full: &'static str,
    pub gaps_found: &'static str,
    pub fill_gaps: &'static str,
    pub camera: &'static str,
    pub gentle: &'static str,
    pub undo: &'static str,
    pub redo: &'static str,
    pub undo_keys: &'static str,
    pub redo_keys: &'static str,
    pub strong: &'static str,
    pub strength_tip: &'static str,
    pub proof: &'static str,
    pub proof_detail: &'static str,
    pub proof_name: &'static str,
    pub proof_done: &'static str,
    pub camera_detail: &'static str,
    pub camera_moves: [&'static str; 5],
    pub camera_amount: &'static str,
    pub camera_across: &'static str,
    pub camera_down: &'static str,
    pub camera_start: &'static str,
    pub camera_end: &'static str,
    pub replace_this: &'static str,
    pub replaced: &'static str,
    pub sequence: &'static str,
    pub interval: &'static str,
    pub unknown: &'static str,
    pub video_length: &'static str,
    pub gaps: &'static str,
    pub gap_places: [&'static str; 2],
    /// Beside the gaps in step 1: jumps in time at photos kept that do not belong to the series.
    pub gap_jumps_apart: [&'static str; 2],
    pub none: &'static str,
    pub raw_jpeg_note: &'static str,
    /// Test shots at the start: {n} photos, {pause} before the rest.
    pub stray_lead: [&'static str; 2],
    /// Photos after the series: {n} photos, {pause} after the rest.
    pub stray_trail: [&'static str; 2],
    pub stray_leave_out: &'static str,
    /// Photos left out: "Left out: {what}".
    pub skipped_ends: &'static str,
    pub skipped_first: [&'static str; 2],
    pub skipped_last: [&'static str; 2],
    pub and: &'static str,
    pub skipped_take_back: &'static str,
    /// Photos that do not belong to the series: by time ({n}, {days}, {names}), by camera
    /// ({camera}), by lens ({lens}).
    pub foreign_time: [&'static str; 2],
    pub foreign_camera: [&'static str; 2],
    pub foreign_lens: [&'static str; 2],
    pub foreign_advice: &'static str,
    pub foreign_leave_out: &'static str,
    pub foreign_keep: &'static str,
    pub foreign_kept: &'static str,
    /// Left out: {n} photos, {names}.
    pub foreign_left_out: [&'static str; 2],
    pub foreign_take_back: &'static str,
    pub foreign_auto: &'static str,
    pub foreign_old: &'static str,
    pub mixed_ask: &'static str,
    pub export_foreign_out: [&'static str; 2],
    pub export_foreign_kept: [&'static str; 2],
    pub measure_again_develop: &'static str,
    pub measure_again_develop_all: &'static str,
    /// Months for a date ("12 Sep 2024"); empty: numbers ("12.09.2024").
    pub months: [&'static str; 12],
    pub camera_data: &'static str,
    pub start_analysis: &'static str,
    pub choose_other: &'static str,
    // Step 2
    pub flicker: &'static str,
    pub flicker_evened: &'static str,
    pub flicker_levels: [&'static str; 3],
    pub exposure_steps: &'static str,
    pub exposure_steps_detail: &'static str,
    pub exposure_steps_seen: &'static str,
    pub exposure_steps_none: &'static str,
    pub recommended: &'static str,
    pub light_change: &'static str,
    pub light_change_detail: &'static str,
    pub curve_as_shot: &'static str,
    pub shape_light: &'static str,
    pub curve_after: &'static str,
    pub curve_after_unlifted: &'static str,
    pub curve_scene: &'static str,
    pub stops: &'static str,
    pub curve_axis: &'static str,
    pub frame_word: &'static str,
    // Step 3
    pub keyframes: &'static str,
    pub keyframes_hint: &'static str,
    pub suggested: &'static str,
    pub saved: &'static str,
    pub auto_keyframe: &'static str,
    pub auto_locked: &'static str,
    pub xmp_unreadable: &'static str,
    pub make_auto: &'static str,
    pub make_auto_tip: &'static str,
    pub no_exif_hint: &'static str,
    pub create_suggested: &'static str,
    pub add_keyframe_here: &'static str,
    pub masks: &'static str,
    pub masks_hint: &'static str,
    pub mask_linear: &'static str,
    pub mask_radial: &'static str,
    pub mask_sky: &'static str,
    pub mask_luminance: &'static str,
    pub mask_brush: &'static str,
    pub mask_brush_tip: &'static str,
    pub mask_paint_hint: &'static str,
    pub brush_paint: &'static str,
    pub brush_erase: &'static str,
    pub brush_clear: &'static str,
    pub brush_size: &'static str,
    pub mask_linear_tip: &'static str,
    pub mask_radial_tip: &'static str,
    pub mask_sky_tip: &'static str,
    pub mask_luminance_tip: &'static str,
    pub mask_invert: &'static str,
    pub mask_remove: &'static str,
    pub mask_delete: &'static str,
    pub mask_from_lightcraft: &'static str,
    pub mask_drag_linear: &'static str,
    pub mask_drag_radial: &'static str,
    pub mask_width: &'static str,
    pub mask_height: &'static str,
    pub mask_feather: &'static str,
    pub mask_lum_from: &'static str,
    pub mask_lum_to: &'static str,
    pub copy_button: &'static str,
    pub open_lightcraft: &'static str,
    pub open_lightcraft_tip: &'static str,
    pub lightcraft_opened: &'static str,
    pub lightcraft_missing: &'static str,
    pub lightcraft_reloaded: &'static str,
    pub copy_tip: &'static str,
    pub copy_title: &'static str,
    pub copy_what: &'static str,
    pub copy_to: &'static str,
    pub copy_go: &'static str,
    pub copied: &'static str,
    pub no_other_keyframes: &'static str,
    pub reset_hint: &'static str,
    pub save_keyframe: &'static str,
    pub base_look_note: &'static str,
    pub reset: &'static str,
    pub unsaved: &'static str,
    pub no_keyframes: &'static str,
    // Step 4
    pub finish_hint: &'static str,
    pub deflicker: &'static str,
    pub deflicker_detail: &'static str,
    pub thorough: &'static str,
    pub making: &'static str,
    pub day_night: &'static str,
    pub day_night_detail: &'static str,
    pub hold_blacks: &'static str,
    pub auto_bright: &'static str,
    pub lens_vignette: &'static str,
    pub lens_vignette_tip: &'static str,
    pub lens_vignette_hint: &'static str,
    pub wb_smooth: &'static str,
    pub wb_smooth_tip: &'static str,
    pub wb_smooth_acts: &'static str,
    pub wb_smooth_steady: &'static str,
    pub wb_smooth_off: &'static str,
    pub camera_profile: &'static str,
    pub camera_profile_default: &'static str,
    pub camera_profile_hint: &'static str,
    /// Where the colours are seen as in the video.
    pub camera_profile_see: &'static str,
    /// The fold with the rest of the explanation, and its text.
    pub camera_profile_more: &'static str,
    pub camera_profile_more_text: &'static str,
    /// The chosen profile's brightness is not matched for this camera.
    pub camera_profile_unmatched: &'static str,
    /// A colour look of the raw software (a profile written as XMP) develops without its tone curve.
    pub camera_profile_look_curve: &'static str,
    /// The details of [`Self::camera_profile_look_curve`], on hover.
    pub camera_profile_look_curve_tip: &'static str,
    /// The camera look in the list when the keyframes' profile is recommended instead.
    pub camera_profile_camera_look: &'static str,
    /// A night throughout (a starry sky) with a profile chosen: the camera look is recommended.
    pub camera_profile_night: &'static str,
    /// The chosen profile's file is gone; {name}.
    pub camera_profile_missing: &'static str,
    /// The keyframes' sidecars name a profile; {name}.
    pub camera_profile_keyframes: &'static str,
    /// … and it is installed: the button that takes it.
    pub camera_profile_keyframes_take: &'static str,
    /// … and it is the one chosen.
    pub camera_profile_keyframes_chosen: &'static str,
    /// … but no file of it is installed here.
    pub camera_profile_keyframes_absent: &'static str,
    pub day_night_keyed: &'static str,
    pub auto_bright_tip: &'static str,
    pub shape_title: &'static str,
    pub shape_hint: &'static str,
    pub shape_reset: &'static str,
    pub shape_add: &'static str,
    pub shape_new_at: &'static str,
    pub shape_has_point: &'static str,
    pub shape_remove: &'static str,
    pub shape_with: &'static str,
    pub shape_without: &'static str,
    pub stops_short: &'static str,
    pub suggested_ring: &'static str,
    pub delivery_details: &'static str,
    /// The same for a movie (no INFO.txt beside it).
    pub delivery_movie: &'static str,
    /// The photos' shape in step 1.
    pub shape_upright: &'static str,
    pub shape_wide: &'static str,
    pub suggested_legend: &'static str,
    pub keyframe_legend: &'static str,
    pub whole_photo: &'static str,
    pub lens_word: &'static str,
    /// The lens corrected by its file / by a profile / not.
    pub lens_states: [&'static str; 3],
    pub lens_db_title: &'static str,
    /// What the lens database is ({mb}: its size).
    pub lens_db_offer: &'static str,
    pub lens_db_download: &'static str,
    pub lens_db_not_now: &'static str,
    pub lens_db_later: &'static str,
    pub lens_db_loading: &'static str,
    pub lens_db_done: &'static str,
    pub lens_db_failed: &'static str,
    pub keyframes_taken: [&'static str; 2],
    pub keyframes_taken_suggested: [&'static str; 2],
    pub hold_blacks_tip: &'static str,
    pub keep_light: &'static str,
    pub stabilize: &'static str,
    pub stabilize_detail: &'static str,
    pub dust: &'static str,
    pub dust_detail: &'static str,
    pub dust_seen: [&'static str; 2],
    pub dust_turn_on: &'static str,
    pub dust_clear: &'static str,
    pub dust_clear_tip: &'static str,
    pub smooth_motion: &'static str,
    pub smooth_motion_detail: &'static str,
    pub denoise: &'static str,
    pub denoise_detail: &'static str,
    pub auto_folder: &'static str,
    pub auto_title: &'static str,
    pub auto_card: &'static str,
    pub auto_card_hint: &'static str,
    pub auto_button: &'static str,
    pub auto_button_tip: &'static str,
    pub auto_working: &'static str,
    pub auto_working_hint: &'static str,
    pub auto_choose: &'static str,
    pub auto_stage_open: &'static str,
    pub auto_stage_measure: &'static str,
    pub auto_stage_correct: &'static str,
    pub auto_stage_write: &'static str,
    pub auto_stop: &'static str,
    pub auto_done: &'static str,
    pub auto_chosen: &'static str,
    pub auto_series: &'static str,
    pub auto_day: &'static str,
    pub auto_night: &'static str,
    pub auto_changing: &'static str,
    pub auto_own: &'static str,
    pub auto_photos: &'static str,
    pub auto_left_out: &'static str,
    pub auto_format: &'static str,
    pub auto_light: &'static str,
    pub auto_light_even: &'static str,
    pub auto_light_keep: &'static str,
    pub auto_sharp: &'static str,
    pub auto_sharp_on: &'static str,
    pub auto_sharp_fade: &'static str,
    pub auto_sharp_off: &'static str,
    pub auto_look: &'static str,
    pub auto_look_base: &'static str,
    pub auto_look_lively: &'static str,
    pub auto_natural: &'static str,
    pub auto_natural_tip: &'static str,
    pub auto_lively_tip: &'static str,
    pub lively: &'static str,
    pub lively_detail: &'static str,
    pub auto_look_yours: &'static str,
    pub auto_file: &'static str,
    pub auto_file_new: &'static str,
    pub auto_hints: &'static str,
    pub auto_hints_show: &'static str,
    pub auto_sharp_own: &'static str,
    pub auto_sharp_own_fade: &'static str,
    pub auto_sharp_none: &'static str,
    pub auto_more: &'static str,
    pub auto_more_steady: &'static str,
    pub auto_more_disc: &'static str,
    pub auto_more_dust: &'static str,
    pub auto_more_noise: &'static str,
    pub auto_replaced: &'static str,
    pub auto_replaced_which: &'static str,
    pub auto_keep_photos: &'static str,
    pub auto_keep_photos_tip: &'static str,
    pub auto_dust: &'static str,
    pub auto_dust_gone: [&'static str; 2],
    pub auto_keep_dust: &'static str,
    pub auto_keep_dust_tip: &'static str,
    pub auto_short: &'static str,
    pub auto_play: &'static str,
    pub auto_edit: &'static str,
    pub auto_edit_tip: &'static str,
    pub auto_home: &'static str,
    pub also_title: &'static str,
    pub also_detail: &'static str,
    pub also_add: &'static str,
    pub also_shapes: [&'static str; 4],
    pub also_remove: &'static str,
    pub also_drag: &'static str,
    pub also_across: &'static str,
    pub also_down: &'static str,
    pub also_moves: &'static str,
    pub flaw_fogged: &'static str,
    pub flaw_focus: &'static str,
    pub flaw_knocked: &'static str,
    pub flaw_blurred: &'static str,
    pub flaw_tip: &'static str,
    pub close: &'static str,
    pub meteors: &'static str,
    pub meteors_detail: &'static str,
    pub meteors_search: &'static str,
    pub meteors_again: &'static str,
    pub meteors_list: &'static str,
    pub meteors_wait: &'static str,
    pub meteors_found: &'static str,
    pub meteors_none: &'static str,
    pub meteors_no_sky: &'static str,
    pub meteors_not_dark: &'static str,
    pub meteors_note: &'static str,
    pub meteors_all: &'static str,
    pub meteors_none_chosen: &'static str,
    pub meteors_chosen: &'static str,
    pub meteor_likely: &'static str,
    pub meteor_possible: &'static str,
    pub meteor_unsure: &'static str,
    pub meteor_toggle: &'static str,
    pub meteor_show: &'static str,
    pub meteor_picture: &'static str,
    pub meteor_picture_detail: &'static str,
    pub meteor_base: &'static str,
    pub meteor_follow: &'static str,
    pub meteor_follow_tip: &'static str,
    pub meteor_make: &'static str,
    pub meteor_made: &'static str,
    pub meteor_done: &'static str,
    pub meteor_outside: &'static str,
    pub meteor_lost: &'static str,
    pub meteor_reveal: &'static str,
    pub meteor_file: &'static str,
    pub group_steady: &'static str,
    pub group_motion: &'static str,
    pub group_night: &'static str,
    pub denoise_stars: &'static str,
    pub denoise_stars_tip: &'static str,
    pub denoise_stars_on: &'static str,
    pub denoise_stars_off: &'static str,
    pub light_trails: &'static str,
    pub light_trails_detail: &'static str,
    pub single_trails: &'static str,
    pub single_trails_tip: &'static str,
    pub single_trails_go: &'static str,
    pub single_trails_stay: &'static str,
    pub birds: &'static str,
    pub birds_detail: &'static str,
    pub birds_only_sky: &'static str,
    pub fade: &'static str,
    pub fade_detail: &'static str,
    pub fade_in: &'static str,
    pub fade_out: &'static str,
    pub film_title: &'static str,
    pub film_hint: &'static str,
    pub film_series: &'static str,
    pub film_earlier: &'static str,
    pub film_later: &'static str,
    pub film_between: &'static str,
    pub film_cut: &'static str,
    pub film_soft: &'static str,
    pub film_name: &'static str,
    pub film_length: &'static str,
    pub film_first_rules: &'static str,
    pub film_make: &'static str,
    pub film_two: &'static str,
    pub film_clear: &'static str,
    pub film_add: &'static str,
    pub film_add_tip: &'static str,
    pub film_added: &'static str,
    pub film_there: &'static str,
    pub series_title: &'static str,
    pub series_one: &'static str,
    pub series_many: &'static str,
    pub series_photos: &'static str,
    pub series_take: &'static str,
    pub series_taken: &'static str,
    pub series_all: &'static str,
    pub series_single: &'static str,
    pub series_singles: &'static str,
    pub series_gone: &'static str,
    pub series_anyway: &'static str,
    pub series_first: &'static str,
    pub series_none_yet: &'static str,
    pub series_folder: &'static str,
    pub series_count: &'static str,
    /// The first photos left out, the last, and both ({a}, {b}).
    pub disc_leave_out: [&'static str; 3],
    pub disc_cut: &'static str,
    pub hold_disc: &'static str,
    pub hold_disc_detail: &'static str,
    pub hold_disc_how: &'static str,
    pub hold_disc_without: &'static str,
    pub night_sky: &'static str,
    pub night_sky_detail: &'static str,
    pub light_pollution: &'static str,
    pub reduce_stars: &'static str,
    pub star_trails: &'static str,
    pub trails_endless: &'static str,
    pub advanced: &'static str,
    pub sky_area: &'static str,
    pub sky_found: &'static str,
    /// As `sky_found` when the camera pans (trails keep to the upper part, said below it).
    pub sky_found_moving: &'static str,
    pub sky_found_later: &'static str,
    /// The sky moves in the frame (a panning camera): the share above limits the trails.
    pub sky_moving: &'static str,
    /// A timecode with the sRGB curve.
    pub timecode_srgb: &'static str,
    /// After `sky_found` for a sky that stays: the share above does nothing.
    pub sky_slider_off: &'static str,
    pub sky_not_found: &'static str,
    pub reference_area: &'static str,
    pub whole_frame: &'static str,
    pub upper_part: &'static str,
    pub regional: &'static str,
    pub measure_size: &'static str,
    // Step 5
    pub preview_modes: [&'static str; 3],
    pub play: &'static str,
    pub pause: &'static str,
    pub before: &'static str,
    pub after: &'static str,
    pub preview_note: &'static str,
    pub compute_preview: &'static str,
    // Step 6
    pub format: &'static str,
    pub presets: [(&'static str, &'static str); 4],
    /// The upright preset for upright photos: the other shape (name, what for).
    pub preset_landscape: (&'static str, &'static str),
    /// The same formats for a frame sequence (no codec: only size and look count).
    pub presets_frames: [(&'static str, &'static str); 4],
    pub fps: &'static str,
    pub hdr: &'static str,
    pub hdr_detail: &'static str,
    pub hdr_pq: &'static str,
    pub frame_name: &'static str,
    pub frame_name_tip: &'static str,
    pub frame_name_bad: &'static str,
    pub frame_name_refused: &'static str,
    pub hdr_hlg: &'static str,
    pub hdr_pq_detail: &'static str,
    pub hdr_hlg_detail: &'static str,
    pub save_as: &'static str,
    pub change: &'static str,
    pub export: &'static str,
    pub export_done: &'static str,
    /// The same, made in several formats.
    pub export_done_all: &'static str,
    /// Another file took the name meanwhile and was kept.
    pub export_beside: &'static str,
    pub export_again: &'static str,
    pub frames_with_gaps: &'static str,
    /// The number of frames' label in step 1 (a heading word, where `frames` goes inside a sentence).
    pub frames_label: &'static str,
    pub gap_filled: [&'static str; 2],
    pub space_short: &'static str,
    pub space_tip_4k: &'static str,
    pub space_anyway: &'static str,
    pub queue_making: &'static str,
    pub target_busy: &'static str,
    pub target_busy_short: &'static str,
    pub verify_button: &'static str,
    /// Step 5: the finished look measured once ("Measure result"), its tip, and what it found.
    pub measure_result: &'static str,
    pub measure_result_tip: &'static str,
    pub measured_line: &'static str,
    pub measured_worst: &'static str,
    pub measured_jump: &'static str,
    pub measured_step_head: &'static str,
    pub go_to_photo: &'static str,
    pub to_step4: &'static str,
    pub measured_spike_head: &'static str,
    pub measured_jump_size: &'static str,
    pub measured_jump_nodefl: &'static str,
    pub measured_worst_nodefl: &'static str,
    pub measured_wave: &'static str,
    pub measured_wave_visible: &'static str,
    pub measured_wave_drawn: &'static str,
    pub measured_wave_nodefl: &'static str,
    pub measured_wave_look: &'static str,
    pub measured_worst_calm: &'static str,
    /// The verdict before the figure, and the photos left out of it.
    pub measured_calm: &'static str,
    pub measured_slight: &'static str,
    pub measured_visible: &'static str,
    pub measured_left_out: &'static str,
    pub verify_tip: &'static str,
    pub verify_ok: &'static str,
    pub verify_bad: &'static str,
    pub verify_bad_other: &'static str,
    /// A frame of the delivery checked: `{name}` changed, missing or an extra picture beside.
    pub verify_changed: &'static str,
    pub verify_cut: &'static str,
    pub and_more: &'static str,
    pub verify_missing: &'static str,
    pub verify_extra: &'static str,
    pub target_busy_measuring: &'static str,
    pub queue_after: &'static str,
    pub queue_after_replace: &'static str,
    pub target_beyond: &'static str,
    pub target_strangers: &'static str,
    /// Who holds a folder: "Prozess {pid} {on}, seit {since}"; {on} is lock_here or lock_on.
    pub lock_who: &'static str,
    pub lock_seen: &'static str,
    pub lock_here: &'static str,
    pub lock_on: &'static str,
    pub space_line: &'static str,
    pub space_tight: &'static str,
    pub space_none: &'static str,
    pub target_missing: &'static str,
    pub close_queue_title: &'static str,
    pub close_queue_text: &'static str,
    pub close_queue_keep: &'static str,
    pub close_queue_quit: &'static str,
    pub no_photos: &'static str,
    pub one_photo: &'static str,
    /// Damaged photos left out (`{names}`), then what becomes of them: `skipped_mid` for those
    /// inside the series, `skipped_edge_one` / `skipped_edge_many` (`{n}`) for those at its ends.
    pub skipped_files: &'static str,
    pub skipped_mid: &'static str,
    pub skipped_edge_one: &'static str,
    pub skipped_edge_many: &'static str,
    /// The damaged photos, in the hints (`{names}`).
    pub skipped_hint: &'static str,
    /// Below "done": the export is without the damaged photos (`{names}`).
    pub export_left_out: &'static str,
    pub coffee_line: &'static str,
    pub coffee_link: &'static str,
    pub export_done_frames: &'static str,
    pub export_colour_clip: &'static str,
    pub clip_in_frames: &'static str,
    pub clip_throughout: &'static str,
    pub colour_red: &'static str,
    pub colour_green: &'static str,
    pub colour_blue: &'static str,
    pub colour_at_zero: &'static str,
    pub colour_share: &'static str,
    pub frames_to_video: &'static str,
    pub proof_done_frames: &'static str,
    pub working_frames: &'static str,
    pub show_in_folder: &'static str,
    pub overwrite_question: &'static str,
    pub needs_mac: &'static str,
    /// On a Mac without the video helper beside the app (a damaged installation).
    pub helper_missing: &'static str,
}

pub static DE: Texts = Texts {
    tagline: "Zeitraffer aus deinen Fotos – in sechs Schritten.",
    new_project: "Neues Projekt",
    new_project_hint: "Ordner mit den Fotos deiner Serie wählen",
    drop_here: "oder einen Ordner hierher ziehen",
    recent: "Zuletzt bearbeitet",
    no_recent: "Noch keine Projekte. Wähle oben einen Ordner mit deiner Fotoserie.",
    remove_from_list: "Aus der Liste entfernen (die Fotos bleiben)",
    folder_missing: "Ordner nicht gefunden",
    frames: "Bilder",
    step_word: "Schritt",
    opened_ago: [
        "gerade eben",
        "vor {n} Min.",
        "vor {n} Std.",
        "gestern",
        "vor {n} Tagen",
    ],
    projects: "Projekte",
    steps: [
        "Bilder",
        "Analyse",
        "Keyframes",
        "Feinschliff",
        "Vorschau",
        "Export",
    ],
    step_hints: [
        "Prüfe, ob die Serie vollständig ist.",
        "Lapsewerk misst Helligkeit, Flackern und die Belichtungssprünge der Kamera.",
        "Lege an wichtigen Stellen (Keyframes) den Look fest, dazwischen wird weich überblendet. Nichts zu ändern? Dann einfach „Weiter“.",
        "Wähle aus, was Lapsewerk zusätzlich verbessern soll.",
        "Sieh dir das Ergebnis an, bevor du exportierst.",
        "Wähle das Format und erstelle das Video (oder die Bilder dafür).",
    ],
    next: "Weiter",
    back: "Zurück",
    cancel: "Abbrechen",
    this_step: "(für diesen Schritt)",
    time_left: "noch",
    estimating: "Restzeit wird berechnet …",
    measure_again: "Keyframes wurden geändert: {count} von {n} Bildern werden nachgemessen (Bild {range}), die übrigen bleiben.",
    measure_again_all: "Keyframes wurden geändert: alle Bilder werden nachgemessen (ein hellerer oder dunklerer Look ändert die Messung jedes Bildes).",
    measure_again_photos_some: "{count} Foto(s) haben sich geändert (Bild {range}): {again} von {n} Bildern werden neu gemessen, die übrigen bleiben.",
    measure_again_photos: "{count} Foto(s) haben sich geändert (Bild {range}): alle Bilder werden neu gemessen.",
    measure_again_setup: "Messeinstellungen oder Lapsewerk-Version geändert: alle Bilder werden neu gemessen.",
    measure_again_exposure: "Keyframes geändert, nur in der Belichtung: die Messungen wandern mit, nichts wird nachgemessen.",
    measure_again_none: "Keyframes wurden geändert, nur Gradationskurve, Kontrast, Tiefen oder Lichter: nichts muss nachgemessen werden.",
    measure_again_which: "Bearbeitet: Keyframe {list}.",
    pass_of: "Durchgang {k} von 2",
    only_once_why: "Nur einmal nötig: das Ergebnis wird neben den Fotos gespeichert. Vorschau und Export brauchen es; danach geht es mit „Weiter“ weiter.",
    working: [
        "Bilder werden geöffnet",
        "Helligkeit wird gemessen",
        "Ergebnis wird nachgemessen",
        "Ausgleich wird berechnet",
        "Sensorstaub wird gesucht",
        "Video wird erstellt",
        "Vorschau wird erstellt",
        "Fotos werden für das Kameraprofil gelesen",
        "Sternschnuppen: Fotos werden gelesen",
        "Fotos werden auf Unschärfe und Verrutschen geprüft",
    ],
    calibrate: "Kamera einmessen",
    calibrate_tip: "Ordner mit vielen deiner RAW-Fotos wählen (mit eingebettetem Kamera-JPEG, möglichst verschiedene Motive und Farben). Lapsewerk misst daraus die Farben deiner Kamera ein; Lapsewerk nutzt das Profil dann für jedes Foto dieser Kamera (und LightCraft, wenn du es auch nutzt).",
    calibrate_hint: "Einmal je Kamera, für die meisten nicht nötig: Farben wie aus der Kamera, auch bei Modellen ohne eingebautes Profil.",
    about: "Lapsewerk {version} · © 2026 Tim Kramarczyk · Freie Software unter der GPL 3.0 oder neuer, ohne jede Gewähr; du darfst sie unter deren Bedingungen weitergeben. Enthält LightCraft und weitere Bausteine; ihre Lizenzen (auch der Schriften): THIRD-PARTY-LICENSES.txt.",
    calibrate_done: "Kameraprofil gespeichert: {models}. Es gilt nach einem Neustart von Lapsewerk (und LightCraft).",
    calibrate_none: "Kein Profil: es braucht mindestens {n} RAW-Fotos einer Kamera mit eingebettetem Kamera-JPEG.",
    intro: [
        (
            "Willkommen bei Lapsewerk",
            "Lapsewerk macht aus einer Fotoserie einen ruhigen, flackerfreien Zeitraffer – aus RAW- oder JPEG-Fotos, ohne Zwischenexport. Deine Originale bleiben dabei immer unverändert.",
        ),
        (
            "Sechs Schritte, der Reihe nach",
            "1 Bilder: Ordner wählen.  2 Analyse: Lapsewerk misst Helligkeit und Flackern und warnt vor Blitzen oder Lücken.  3 Keyframes: an wichtigen Stellen den Look einstellen.  4 Feinschliff: Flackern, Tag ↔ Nacht, Kamerafahrt.  5 Vorschau: ansehen.  6 Export: Video erstellen.",
        ),
        (
            "Keyframes – das Herzstück",
            "Ein Keyframe legt fest, wie das Bild an einer Stelle aussieht. Dazwischen blendet Lapsewerk alles weich über: Regler, Masken, sogar die Lage eines Verlaufs. Lapsewerk schlägt Keyframes vor, wo sich das Licht stark ändert – meist reichen sie.",
        ),
        (
            "Hilfe ist immer da",
            "Das Fragezeichen oben (oder F1) erklärt den Schritt, in dem du gerade bist. Fahre mit der Maus über einen Regler, dann siehst du, was er tut. Unten steht immer, was gerade passiert und wie lange es noch dauert.",
        ),
    ],
    intro_next: "Weiter",
    intro_back: "Zurück",
    intro_go: "Los geht's",
    intro_skip: "Überspringen",
    intro_again: "Einführung ansehen",
    help: "?",
    help_tip: "Hilfe zu diesem Schritt (F1)",
    help_steps: [
        "Wähle den Ordner mit den Fotos deiner Serie (oder zieh ihn ins Fenster). Lapsewerk nimmt bei RAW+JPEG automatisch die RAWs. Hier siehst du, wie viele Bilder es sind, das Intervall und ob die Kamera Bilder ausgelassen hat.\n\nLiegen mehrere Serien im Ordner, zeigt Lapsewerk sie mit Bild und Uhrzeit: Nimm eine davon. Jede behält ihre eigenen Einstellungen, und du kannst später hier zu einer anderen wechseln.\n\nWeiter geht es mit „Analyse starten“. Oder du klickst unten auf „Automatisch“: Dann macht Lapsewerk alle Schritte selbst und zeigt dir am Ende den fertigen Film und was gewählt wurde. Ändern kannst du danach alles.",
        "Lapsewerk misst jedes Bild: Wie stark flackert es? Hat die Kamera die Belichtung in Sprüngen nachgeregelt? Wie stark ändert sich das Licht (z. B. Sonnenuntergang)?\n\nDie Kurve zeigt die Helligkeit: grau wie aufgenommen, orange wie im Video, blau das Licht der Szene (wie hell es draußen wirklich war, ohne die Belichtung der Kamera: bei gleich hellen Bildern sinkt es, wenn die Kamera länger belichtet). Klick in die Kurve, um ein Bild anzusehen.\n\nUnter „Hinweise“ stehen Blitze, Scheinwerfer, ausgebrannte Lichter und Lücken. Blitze werden durch Nachbarbilder ersetzt, Lücken gefüllt – du kannst beides abschalten.\n\nDort steht auch, wenn beim Fotografieren etwas schiefging: Linse beschlagen, Schärfe verrutscht, Stativ angestoßen oder einzelne Fotos unscharf. Das ist nur ein Hinweis, geändert wird nichts.",
        "Lege an den vorgeschlagenen Stellen Keyframes an („Vorschläge als Keyframes anlegen“) und stelle sie ein. Zuerst die Grundeinstellungen: Belichtung, Weißabgleich, Kontrast. Die Belichtungssprünge der Kamera gleicht Lapsewerk selbst aus – stelle nur ein, wie es aussehen soll.\n\nMasken wirken auf einen Teil des Bildes: Verlauf für den Himmel, Radial um die Sonne, Pinsel für Gebäude. Mit „Auf andere übertragen …“ kopierst du z. B. Schärfe und Farben auf alle Keyframes.\n\nGespeichert wird mit „Keyframe speichern“ und, was noch offen ist, beim Weitergehen von selbst.",
        "Die Voreinstellungen passen meistens.\n\n• Tag ↔ Nacht: wie viel vom echten Lichtwechsel bleibt (10 % wirkt natürlich).\n• Schwarz bleibt schwarz: aufgehellte Nachtbilder werden nicht flau.\n• Helligkeit von Hand formen: Punkte auf der Kurve machen das Video dort heller oder dunkler.\n• Verwacklung, Staub, Rauschen: einschalten, wenn nötig.\n• Randabdunklung ausgleichen (nur mit Objektivprofil): hellt die Ecken auf; nachts lieber aus.\n• Video nachschärfen: Kanten klarer, Regler von leicht bis kräftig; von Tag bis Nacht zur Nacht hin auf ein Drittel abgeschwächt, bei Nachtserien von selbst aus.\n• Farbprofil: im Zweifel der Kamera-Look. Das Profil einer Raw-Software nur, wenn deine Keyframes damit bearbeitet wurden (die App sagt es dir dann). Ein Profil kann Helligkeit und Farben etwas anders wirken lassen; bei manchen Kameras ist es noch nicht abgeglichen und wirkt dunkler. Ein Sternenhimmel wird damit rötlicher und rauschiger. Den Namen aus der Profildatei zeigt der Tooltip.\n• Rauschen entfernen mit „den Sternen folgen“: macht den Sternenhimmel ruhig, ohne schwache Sterne zu verlieren. Der Export dauert deutlich länger.\n• Sternschnuppen suchen: zeigt mögliche Sternschnuppen als Liste und setzt sie auf Wunsch zu einem Bild zusammen. Der Film ändert sich dadurch nicht.\n• Flugzeuge und Satelliten entfernen: nimmt Lichtspuren aus dem Nachthimmel. Sternschnuppen bleiben fast immer stehen.\n• Vögel und Insekten entfernen (in Erprobung): nimmt kleine dunkle Punkte aus dem hellen Himmel.\n• Sonne oder Mond ruhig halten (in Erprobung): Die Scheibe bleibt im Video an einem Platz, auch bei einer Finsternis. Das Video zeigt dafür einen kleineren Teil des Fotos.\n• Ein- und Ausblenden: Der Film kommt aus dem Schwarz oder endet darin.\n\nUnter „Bildausschnitt und Kamerafahrt“ lässt du die Kamera langsam heranzoomen oder schwenken.",
        "Spiel das Video ab, vergleiche vorher/nachher mit dem Schieber oder geh Bild für Bild durch (Pfeiltasten). Ein auffälliges Bild kannst du hier von Hand ersetzen lassen.\n\n„Probevideo“ rechnet schnell ein kleines Video mit allen Effekten – gut, um vor dem langen Export alles zu prüfen.",
        "Wähle das Format: 4K für den Schnitt, 4K oder Full HD zum Ansehen und Teilen, Hochkant für das Handy (als Videodatei am Mac: ProRes für den Schnitt, sonst HEVC). Die Bildrate bestimmt die Länge (25 Bilder = 1 Sekunde). Mit „+ Format“ entstehen weitere Formate im selben Durchgang, zum Beispiel quer und hochkant, jedes mit eigenem Ausschnitt.\n\n„Video erstellen“ (bzw. „Bilder erstellen“ bei einer Bildfolge) rendert jedes Bild in voller Qualität. Abbrechen geht jederzeit: ein halbes Video wird gelöscht, schon fertige Bilder einer Bildfolge bleiben, und „Fortsetzen“ macht dort weiter. „Lieferung prüfen“ liest jedes Bild einer Bildfolge und vergleicht es mit seiner Prüfsumme (nach einer Kopie auf ein NAS oder einen Stick); geänderte oder fehlende Bilder macht „Fortsetzen“ neu.\n\n„In die Warteschlange“ rechnet im Hintergrund, während du an diesem oder einem anderen Projekt weiterarbeitest; unten siehst du Fortschritt und Restzeit. Vor dem Start prüft Lapsewerk, ob der Platz reicht.\n\n„Zum gemeinsamen Film hinzufügen“ sammelt mehrere Serien für einen Film: Öffne sie nacheinander und füge jede hier hinzu. Unten legst du die Reihenfolge fest, harten Schnitt oder weichen Übergang, Ein- und Ausblenden, und startest den Film.",
    ],
    help_shooting_title: "Tipps für die Aufnahme",
    help_shooting: "An der Kamera: manuell oder Zeitautomatik mit fester ISO, Weißabgleich fest (nicht Auto), RAW. Intervall: 2–5 s für Wolken, 10–30 s für Sonnenuntergang und Sterne. Mindestens 250 Bilder für 10 Sekunden Video. Stativ fest, Bildstabilisator aus, Autofokus aus.",
    tween: "Zwischenbilder",
    tween_detail: "Berechnet zusätzliche Bilder zwischen den Aufnahmen, die der Bewegung folgen: Wolken und Verkehr laufen flüssiger, oder das Video wird langsamer.",
    tween_count: "Zwischen je zwei Bildern:",
    tween_longer: "Das Video wird {n}-mal so lang (oder bei höherer Bildrate gleich lang und flüssiger).",
    jump_to_frame: "Zu diesem Bild springen",
    clipped_share: "bis {p} % der Bildfläche",
    with_gap_frames: "mit {n} eingefügten Bildern für Lücken",
    with_gap_frame: "mit 1 eingefügten Bild für eine Lücke",
    without_test_shots: ["ohne 1 Probeaufnahme", "ohne {n} Probeaufnahmen"],
    without_foreign: ["ohne 1 fremdes Foto", "ohne {n} fremde Fotos"],
    with_test_shots: ["mit 1 Probeaufnahme am Rand", "mit {n} Probeaufnahmen am Rand"],
    without_edge_frames: [
        "1 beschädigtes Bild am Serienrand fehlt",
        "{n} beschädigte Bilder am Serienrand fehlen",
    ],
    length_word: "Videolänge",
    short_video_tip: "Sehr kurz: für 10 Sekunden Video braucht es bei {fps} Bildern/s etwa {n} Fotos (oder Zwischenbilder im Feinschliff).",
    size_word: "Größe",
    as_preset: "wie oben gewählt",
    ntsc: "NTSC-Variante (23,976 / 29,97 / 59,94)",
    transfer_word: "Kennlinie",
    rec709: "Rec. 709 (Sendemaster, BT.1886)",
    rec709_tip: "Für Schnitt und Sendung: Rec. 709 mit Gamma 2,4, wie es Studiomonitore und NLEs erwarten. Aus: sRGB, wie Browser und Apple-Geräte Fotos zeigen. Bei ProRes und Bildfolgen von selbst an.",
    auto: "Auto",
    auto_tip: "Belichtung, Kontrast, Lichter, Tiefen, Weiß, Schwarz, Dynamik und Sättigung automatisch (wie die Auto-Taste gängiger Raw-Programme).",
    wb_auto: "Weißabgleich: Auto",
    wb_pick: "Weißabgleich: ins Bild klicken",
    wb_pick_tip: "Dann ins Bild klicken, auf etwas, das grau oder weiß sein soll.",
    frames_there_question: "In diesem Ordner liegen schon Bilder (z. B. von einem abgebrochenen Export). Fortsetzen oder neu erstellen?",
    frames_there_count: "In diesem Ordner liegen schon {n} Bilder (z. B. von einem abgebrochenen Export). Fortsetzen oder neu erstellen?",
    replaces_other: "Ersetzt die {n} {old}-Bilder, die dort liegen.",
    frames_other_question: "Dort liegen {n} {old}-Bilder. Durch {new} ersetzen? (Fortsetzen geht nur im selben Format.)",
    resume: "Fortsetzen",
    replace_frames: "Neu erstellen",
    export_frames: "Bilder erstellen",
    queue_add: "In die Warteschlange",
    queue_add_replace: "In die Warteschlange (ersetzt das Video dort)",
    queue_add_resume: "In die Warteschlange (macht mit den Bildern dort weiter)",
    target_stopped_anew: "Dort liegt ein abgebrochener Export: {n} Bilder. Mit Zwischenbildern, Entrauschen, Bewegungsunschärfe oder Sternbearbeitung geht kein Fortsetzen (sie brauchen die Nachbarbilder): er wird neu erstellt.",
    target_queued: "Wird gerade in der Warteschlange erstellt (Fortschritt unten in der Fußleiste). Bis dahin lässt sich hierhin nichts weiter exportieren.",
    target_foreign: "Dort liegen {n} Dateien, die wie Bilder heißen, aber nicht von Lapsewerk dort erstellt wurden: sie bleiben, wie sie sind, der Export geht dort nicht. Einen leeren Ordner wählen.",
    sidecar_other_editor: "Bild {frames} wurde auch in einem anderen Raw-Programm gespeichert. Lapsewerk entwickelt es aber mit seinen eigenen Einstellungen in der XMP-Datei, die Änderung dort wirkt also nicht. Den Keyframe hier oder in LightCraft einstellen – er gilt als bearbeitet und wird nie überschrieben.",
    sidecar_broken_live: "Die XMP-Datei von Bild {frames} ist nicht mehr lesbar (beim Speichern beschädigt?): Das Bild ist vorerst kein Keyframe und wird aus den Nachbar-Keyframes übergeblendet. Die Datei bleibt, wie sie ist. Erneut speichern behebt es.",
    sidecar_unknown: "Bild {frame} enthält Einstellungen, die diese Lapsewerk-Version nicht kennt ({names}, wohl aus einer neueren LightCraft-Version): sie fehlen im Video, und Speichern dieses Keyframes in Lapsewerk entfernt sie aus der XMP. Ein Update von Lapsewerk nimmt sie auf.",
    sidecar_kept: "Keyframe(s) {frames}: die XMP-Datei ist schreibgeschützt oder verknüpft. Sie behalten ihren Look und folgen den bearbeiteten nicht (Datei beschreibbar machen, damit sie folgen).",
    sidecar_unreadable: "Die XMP-Datei von Bild {frames} enthält keine Einstellungen, die Lapsewerk lesen kann (beschädigt oder ohne Bearbeitung). Das Bild zählt nicht als Keyframe und wird aus den Nachbar-Keyframes übergeblendet. Die Datei bleibt, wie sie ist.",
    sidecar_white_balance: "Bild {frame}: Der Weißabgleich in der XMP-Datei ist unbrauchbar ({values}). Lapsewerk nimmt den der Kamera; „Farbflackern glätten“ (Schritt 4) gleicht ihn an die Nachbarbilder an.",
    colours_changed: "Dieses Projekt stammt aus einer älteren Lapsewerk-Version. Seit Version 0.4.4 sehen Keyframes aus einem anderen Raw-Programm etwas anders aus: Farben und Tiefen liegen näher an dessen Bild. Bitte die Vorschau ansehen. Eine laufende Lieferung am besten mit 0.4.3 fertigstellen.",
    sky_mask_moving: "Himmelmaske bei bewegter Kamera: In den Fotos {photos} sucht Lapsewerk den Himmel in jedem Bild einzeln. Geh sie bitte alle Bild für Bild durch, nicht nur das erste. Hat die Maske Flecken oder springt sie, in Schritt 3 stattdessen einen Verlauf nehmen.",
    sky_mask_parts: "Abschnitte",
    project_damaged: "Die Projektdatei (lapsewerk.json) war beschädigt: sie liegt als lapsewerk.json.damaged daneben, die Einstellungen beginnen neu. Keyframes und Fotos sind unverändert.",
    project_newer: "Die Projektdatei (lapsewerk.json) stammt von einer neueren Lapsewerk-Version oder ist nicht lesbar: sie bleibt, wie sie ist, und Einstellungen werden nicht hineingeschrieben.",
    frames_done_question: "Diese Bildfolge ist dort schon fertig, mit denselben Einstellungen. Trotzdem neu erstellen?",
    target_stopped_unknown: "Dort liegt ein abgebrochener Export mit {n} Bildern.",
    target_done_unknown: "Dort liegt eine fertige Bildfolge mit {n} Bildern.",
    target_why: "Anders: {why}.",
    target_other: "Dort liegen {n} Bilder mit anderen Einstellungen (Größe, Bildrate, Kurve, Look, Ausgleich oder Schärfung): sie werden ersetzt.",
    footer_resume: "Abgebrochener Export mit {n} fertigen Bildern: „Fortsetzen“ rechnet nur den Rest.",
    footer_damaged_stopped: "Abgebrochener Export, davon {bad}: „Fortsetzen“ macht sie neu und rechnet dann den Rest.",
    damaged_changed: [
        "1 Bild passt nicht mehr zu seiner Prüfsumme (verändert oder gekürzt; ein verändertes legt das Fortsetzen als .kept beiseite)",
        "{n} Bilder passen nicht mehr zu ihrer Prüfsumme (verändert oder gekürzt; veränderte legt das Fortsetzen als .kept beiseite)",
    ],
    damaged_missing: ["1 Bild fehlt", "{n} Bilder fehlen"],
    footer_damaged: "{bad}: „Fortsetzen“ macht nur sie neu.",
    target_stopped: "Dort liegt ein abgebrochener Export: {n} Bilder, mit denselben Einstellungen. „Fortsetzen“ rechnet nur den Rest.",
    target_done: "Dort liegt diese Bildfolge schon fertig: {n} Bilder, mit denselben Einstellungen.",
    target_kept: [
        "Im Ordner liegt außerdem 1 beiseitegelegtes, verändertes Bild (.kept): nicht Teil der Lieferung, vor dem Weitergeben herausnehmen.",
        "Im Ordner liegen außerdem {n} beiseitegelegte, veränderte Bilder (.kept): nicht Teil der Lieferung, vor dem Weitergeben herausnehmen.",
    ],
    target_renamed: "Hier liegen Lapsewerk-Bilder namens {other}_… (Ordner umbenannt?): als Bildname „{other}“ eintragen (oder den Ordner wieder so nennen), um fortzusetzen; zum Ersetzen diese Bilder erst hinausschieben; oder einen anderen Ordner wählen.",
    export_done_damaged: "Gespeichert, aber nicht mehr ganz wie geschrieben",
    target_damaged_stopped: "Dort liegt ein abgebrochener Export dieser Bildfolge; davon {bad} ({names}): „Fortsetzen“ macht sie neu und rechnet dann den Rest.",
    target_other_version: "Eine andere Lapsewerk-Version hat diese Bildfolge angefangen. Am besten stellst du sie mit jener Version fertig oder nimmst hier einen neuen Ordner. „Bilder erstellen“ ersetzt die Bilder dort.",
    target_other_short: "Dort liegen {n} Bilder mit anderen Einstellungen: sie werden ersetzt.",
    name_clash_tip: "Im Ordner liegen Bilder mit einem anderen Namen (siehe oben).",
    name_clash_footer: "Im Ordner liegen Bilder namens „{there}“, nicht „{here}“: unter „Erweitert“ den Namen angleichen oder einen anderen Ordner wählen.",
    space_free: "Frei: {free}",
    target_name_clash: "Dort liegen schon Bilder namens „{there}“: Bilder namens „{here}“ kommen nicht dazu, und nichts wird ersetzt. Feld „Name der Bilder“ leeren oder „{there}“ eintragen, oder für „{here}“ einen anderen Ordner wählen.",
    target_damaged: "Dort liegt diese Bildfolge, aber {bad} ({names}): „Fortsetzen“ macht nur sie neu.",
    target_done_check: "Gesehen wird ohne Lesen nur, ob alle Bilder da und vollständig sind. Ob jedes Bild noch genau so ist (nach einer Kopie, auf einem alten Laufwerk), liest „Lieferung prüfen“.",
    queue_add_frames: "In die Warteschlange (ersetzt die {n} {fmt}-Bilder dort)",
    queue_resume: "Fortsetzen",
    queue_replace: "Neu rendern (ersetzt)",
    queue_title: "Warteschlange",
    queue_hint: "Exporte laufen im Hintergrund nacheinander, mit den Einstellungen von jetzt; du kannst weiterarbeiten, auch an anderen Projekten. Beim Schließen der App fragt Lapsewerk nach, solange noch gerechnet wird.",
    queue_no_cli: "Die Warteschlange braucht das Programm „lapsewerk“ (Kommandozeile) neben der App.",
    queue_waiting: "wartet",
    queue_paused: "vom letzten Mal, noch nicht gestartet",
    queue_damaged: "Die Warteschlange vom letzten Mal war beschädigt; was sich nicht lesen ließ, fehlt. Die Datei liegt unter {file}.",
    queue_start: "Starten",
    queue_held: "wartet auf einen anderen Export in diesem Ordner (prüft jede Minute, setzt danach dessen Bilder fort)",
    queue_remove: "Entfernen",
    queue_clear: "Fertige und abgebrochene entfernen",
    queue_finished: "fertig",
    queue_stopped: "unterbrochen",
    queue_error: "fehlgeschlagen",
    queue_done: "Export fertig: {name}",
    queue_failed: "Export fehlgeschlagen: {name}",
    queue_added: "In der Warteschlange: {name}",
    queue_twice: "Dieser Export wartet schon in der Warteschlange.",
    queue_step_start: "Start",
    queue_step_measure: "Messen",
    queue_step_check: "Prüfen",
    queue_step_verify: "Nachmessen",
    queue_step_dust: "Staub suchen",
    queue_step_render: "Bilder werden erstellt",
    ntsc_only: "Nur bei 24, 30 und 60 Bildern/s (die NTSC-Raten 23,976, 29,97 und 59,94).",
    timecode_tip: "Timecode des ersten Bilds (HH:MM:SS:FF; bei 29,97/59,94 auch Drop-Frame HH:MM:SS;FF), z. B. 01:00:00:00 für ein Sendeband. Leer: keiner. Steht im Film bzw. im Kopf jeder DPX-/EXR-Datei.",
    timecode_bad: "Kein Timecode bei dieser Bildrate (HH:MM:SS:FF)",
    timecode_frame: "Die letzte Zahl (das Bild) muss kleiner als {n} sein: bei {n} Bildern/s zählt sie 0 bis {n}−1",
    timecode_drop_skipped: "Diesen Drop-Frame-Timecode gibt es nicht: ;00 und ;01 (bei 59,94 ;00 bis ;03) fehlen am Anfang jeder Minute, außer jeder zehnten",
    timecode_drop: "Drop-Frame („;“) gibt es nur bei 29,97 und 59,94 Bildern/s",
    upright_photos: "Deine Fotos sind hochkant, das Video wird es auch (die Maße oben sind schon gedreht).",
    timecode_empty: "leer = ohne Timecode",
    sequence_note: "Ausgabe als Bildfolge – ein Ordner mit Bildern (unter „Erweitert“ umstellbar): Größe und Bildrate des gewählten Formats gelten; als Videodatei nur am Mac.",
    play_again: "Abspielen",
    lower_part: "unterem Teil",
    flicker_estimate: "Flackern: {a} in der Aufnahme → {b} im Video (geschätzt)",
    flicker_estimate_tip: "Blenden von Bild zu Bild, aus der Analyse geschätzt (unter 0,01 sieht man nichts). „Gründlich“ misst am fertigen Bild nach und regelt den Rest nach.",
    subpixel: "Feiner (Bruchteile eines Pixels)",
    sharpen: "Video nachschärfen",
    quality_word: "Qualität",
    quality_high: "Hoch (größere Datei)",
    quality_high_short: "Qualität hoch",
    quality_high_hint: "Meist nicht nötig: für ein Master oder eine vorgegebene Datenrate (rund 50 % größere Datei).",
    quality_high_tip: "HEVC mit anderthalbfacher Datenrate: etwas mehr Feinzeichnung in detailreichen Tagbildern, rund 50 % größere Datei. Für ein Master oder eine vorgegebene Rate.",
    sharpen_soft: "leicht",
    sharpen_day_night: "Am Tag wie eingestellt, zur Nacht hin auf ein Drittel abgeschwächt: der Tag bleibt klar, an Nachtlichtern höchstens kaum sichtbare Säume.",
    sharpen_fade: "Zur Nacht hin abschwächen",
    sharpen_night_off: "Bei Nachtserien von selbst aus: Sterne und Lichter bleiben ohne feine dunkle Säume.",
    sharpen_night: "In der Nacht: Neben sehr hellen Stadtlichtern oder Sternen kann die Schärfung feine dunkle Ränder zeichnen. Siehst du das im Film, hier ausschalten.",
    sharpen_strong: "kräftig",
    keyframes_colours: "Farben wie deine Kamera (wie ihr JPEG), oft kräftiger als im anderen Programm. Blasser: im Keyframe die Sättigung senken.",
    keyframes_colours_profile: "Farben nach dem Farbprofil aus Schritt 4.",
    keyframes_unevened: "Hier ohne Helligkeitsausgleich gezeigt. Wie es im Film aussieht, zeigt Schritt 5.",
    to_step3: "Zu den Keyframes",
    sharpen_amount_tip: "Stärke der Schärfung (0,3 ist die Vorgabe; mehr für weiche Landschaften, weniger oder aus für Sternenhimmel).",
    own_size: "Eigene Größe: {size} (unter „Erweitert“). Ein Klick auf eine Karte nimmt wieder deren Größe.",
    sharpen_hint: "Kanten im fertigen Video klarer; Rauschen, Himmel und Sterne bleiben ruhig.",
    sharpen_tip: "Schärft das fertige Video in seiner Größe nach (Kanten klarer, wie man es von anderen Zeitraffer-Programmen kennt). Rauschen und glatte Flächen wie der Nachthimmel bleiben unberührt.",
    subpixel_tip: "Noch ruhiger, das Bild wird dabei minimal weicher. Für sehr ruhige Motive in 4K; kleinere Videos verschiebt Lapsewerk von selbst so fein.",
    sequence_word: "Ordner mit {fmt}-Bildern",
    upscale_warning: "Deine Fotos ({size}) sind kleiner als dieses Video: sie werden {f}-fach vergrößert und wirken weicher. {hint}",
    upscale_disc_hint: " Vom Foto ist nur der Teil zu sehen, in dem Sonne oder Mond ruhig stehen (Schritt 4).",
    upscale_hint: "Eine kleinere Größe wählen.",
    upscale_zoom_hint: " Weniger Zoom in der Kamerafahrt (Schritt 4) hilft auch.",
    upscale_hint_smallest: "Full HD ist schon die kleinste Größe – das Video wird trotzdem gut, nur nicht ganz so scharf.",
    cli_line: "Genau so von der Kommandozeile rendern (z. B. über Nacht):",
    copy_line: "Kopieren",
    sequence_out: "Als Bildfolge (TIFF, DPX oder EXR)",
    sequence_detail: "Ein Ordner mit einem Bild je Videobild statt einer Videodatei: für DaVinci Resolve, Premiere, After Effects, und auf jedem System.",
    frame_format: "Dateiformat",
    tiff_detail: "16 Bit, mit Farbprofil: passt überall.",
    dpx_detail: "10 Bit, mit der Kennlinie von oben (Rec. 709 oder sRGB, bei HDR PQ bzw. HLG): Standard in Kino und Fernsehen.",
    exr_detail: "Lineares Licht als Gleitkomma, mit HDR auch die Lichter über Weiß: für Programme, die EXR erwarten (Resolve, Nuke). Große Dateien.",
    exr_detail_sdr: "Lineares Display-Licht als Gleitkomma, 0 bis 1, abgeschnitten wie im 16-Bit-TIFF (also nicht mehr Reserve fürs Grading; über Weiß nur mit HDR-Video): für Programme, die EXR erwarten (Resolve, Nuke). Große Dateien.",
    fps_short: "Bilder/s",
    light_even: "gleich hell",
    light_real: "so dunkel wie echt",
    cancelled: "Abgebrochen.",
    error: "Das hat nicht geklappt",
    hints: "Hinweise",
    no_hints: "Keine Blitze, Lücken oder ausgebrannten Lichter gefunden.",
    outliers_found: "Auffällige Einzelbilder (Blitz, Scheinwerfer …): {n}",
    replace_outliers: "durch Nachbarbilder ersetzen",
    clipped_found: "Bilder mit ausgebrannten Lichtern: {n}",
    clipped_tip: "Tipp: In den Keyframes „Lichter“ oder „Weiß“ senken.",
    queue_disk_full: "Datenträger voll: Platz schaffen, dann „Fortsetzen“.",
    gaps_found: "Lücken in der Aufnahme (fehlende oder beschädigte Fotos): {n}",
    fill_gaps: "mit Zwischenbildern füllen",
    camera: "Bildausschnitt und Kamerafahrt",
    gentle: "sanft",
    undo: "Rückgängig",
    redo: "Wiederholen",
    undo_keys: "Cmd+Z / Strg+Z",
    redo_keys: "Umschalt+Cmd+Z / Strg+Y",
    strong: "kräftig",
    strength_tip: "Kräftig glättet auch langsameres Flackern, folgt aber schnellen echten Lichtwechseln (Wolkenschatten) weniger.",
    proof: "Probevideo",
    proof_detail: "Ein kleines Video (960 × 540) mit allen Einstellungen, schnell gerechnet und gleich abgespielt.",
    proof_name: "Probe",
    proof_done: "Probevideo fertig.",
    camera_detail: "Welcher Teil des Bildes ins Video kommt, und ob die Kamera langsam heranfährt oder schwenkt.",
    camera_moves: [
        "Fest",
        "Heranzoomen",
        "Wegzoomen",
        "Schwenk nach rechts",
        "Schwenk nach links",
    ],
    camera_amount: "Zoom",
    camera_across: "links ↔ rechts",
    camera_down: "oben ↔ unten",
    camera_start: "Anfang",
    camera_end: "Ende",
    replace_this: "Dieses Bild ersetzen",
    replaced: "wird ersetzt",
    sequence: "Deine Serie",
    interval: "Intervall",
    unknown: "unbekannt",
    video_length: "Videolänge",
    gaps: "Lücken",
    gap_places: ["Stelle", "Stellen"],
    gap_jumps_apart: [
        "1 Zeitsprung an fremden Fotos (keine Lücke)",
        "{n} Zeitsprünge an fremden Fotos (keine Lücken)",
    ],
    none: "keine",
    raw_jpeg_note: "{n} JPEGs neben ihren Raw-Dateien werden nicht verwendet – das Video entsteht aus den Raws.",
    stray_lead: [
        "Das erste Foto entstand {pause} vor dem Rest – wohl eine Probeaufnahme.",
        "Die ersten {n} Fotos entstanden {pause} vor dem Rest – wohl Probeaufnahmen.",
    ],
    stray_trail: [
        "Das letzte Foto entstand {pause} nach dem Rest.",
        "Die letzten {n} Fotos entstanden {pause} nach dem Rest.",
    ],
    stray_leave_out: "Weglassen",
    skipped_ends: "Weggelassen: {what}.",
    skipped_first: ["das erste Foto", "die ersten {n} Fotos"],
    skipped_last: ["das letzte Foto", "die letzten {n} Fotos"],
    and: "und",
    skipped_take_back: "Doch verwenden",
    foreign_time: [
        "1 Foto passt zeitlich nicht in die Serie (aufgenommen am {days}): {names}",
        "{n} Fotos passen zeitlich nicht in die Serie (aufgenommen am {days}): {names}",
    ],
    foreign_camera: [
        "1 Foto stammt von einer anderen Kamera ({camera}): {names}",
        "{n} Fotos stammen von einer anderen Kamera ({camera}): {names}",
    ],
    foreign_lens: [
        "1 Foto wurde mit einem anderen Objektiv aufgenommen ({lens}): {names}",
        "{n} Fotos wurden mit einem anderen Objektiv aufgenommen ({lens}): {names}",
    ],
    foreign_advice: "Im Film blitzen sie als fremde Bilder auf. Auslassen empfohlen – die Originale bleiben, wie sie sind.",
    foreign_leave_out: "Auslassen",
    foreign_keep: "Behalten",
    foreign_kept: "Du behältst sie im Film.",
    foreign_left_out: [
        "1 fremdes Foto ausgelassen: {names}.",
        "{n} fremde Fotos ausgelassen: {names}.",
    ],
    foreign_take_back: "Wieder aufnehmen",
    foreign_auto: "Im Film würden sie als fremde Bilder aufblitzen: deshalb ausgelassen, wie empfohlen. Die Originale bleiben, wie sie sind.",
    foreign_old: "Das Projekt stammt aus einer älteren Lapsewerk-Version und hatte sie im Film: deshalb bleiben sie drin. Auslassen empfohlen – Helligkeitspunkte und zu ersetzende Bilder wandern dabei mit ihrem Foto.",
    mixed_ask: "Das sind zu viele für Ausreißer (mehr als jedes 20. Foto): sie bleiben in der Serie. Gewollt? Sonst aus dem Ordner nehmen.",
    export_foreign_out: [
        "1 fremdes Foto ausgelassen (Schritt 1).",
        "{n} fremde Fotos ausgelassen (Schritt 1).",
    ],
    export_foreign_kept: [
        "1 fremdes Foto behalten – es blitzt im Film auf (Schritt 1).",
        "{n} fremde Fotos behalten – sie blitzen im Film auf (Schritt 1).",
    ],
    measure_again_develop: "Die Entwicklung hat sich geändert (Farbflackern glätten oder Objektiv-Vignette), nicht die Keyframes: {again} von {n} Bildern werden nachgemessen.",
    measure_again_develop_all: "Die Entwicklung hat sich geändert (Farbflackern glätten oder Objektiv-Vignette), nicht die Keyframes: alle Bilder werden nachgemessen.",
    months: ["", "", "", "", "", "", "", "", "", "", "", ""],
    camera_data: "Mit Belichtungsangaben (EXIF)",
    start_analysis: "Analyse starten",
    choose_other: "Anderen Ordner wählen",
    flicker: "Flackern",
    flicker_levels: ["kaum", "deutlich", "stark"],
    flicker_evened: "{n} Blenden · wird in Schritt 4 ausgeglichen (ein Teil davon können ziehende Wolken sein)",
    exposure_steps: "Belichtungssprünge der Kamera",
    exposure_steps_detail: "{n} gefunden, alle werden ausgeglichen",
    exposure_steps_seen: "ohne Kameradaten in den Bildern erkannt (bei Bild {frames}) und ausgeglichen",
    exposure_steps_none: "keine gefunden",
    recommended: "empfohlen",
    light_change: "Lichtwechsel",
    light_change_detail: "{n} Blenden zwischen hellstem und dunkelstem Moment",
    curve_as_shot: "wie aufgenommen",
    shape_light: "Licht (ungeglättet)",
    curve_after: "im Video",
    curve_after_unlifted: "im Video (noch ohne automatische Aufhellung)",
    curve_scene: "Licht der Szene",
    stops: "Blenden",
    curve_axis: "Helligkeit (Blenden)",
    frame_word: "Bild",
    keyframes: "Keyframes",
    keyframes_hint: "Wähle ein Bild, stelle es ein und speichere. Lapsewerk schlägt Stellen vor, an denen sich das Licht stark ändert. Nicht bearbeitete Vorschläge zwischen bearbeiteten passen sich ihnen an; die übrigen behalten ihren Look.",
    suggested: "Vorschlag",
    saved: "gespeichert",
    auto_keyframe: "automatisch",
    auto_locked: "schreibgeschützt",
    xmp_unreadable: "XMP nicht lesbar",
    make_auto: "Wieder automatisch",
    make_auto_tip: "Dieser Keyframe folgt wieder den bearbeiteten (Auto-Übergang): seine Einstellungen werden aus den Nachbarn überblendet und gespeichert. Bearbeitest du ihn danach (hier, in LightCraft oder einem anderen Raw-Programm), gilt er wieder als bearbeitet.",
    no_exif_hint: "Die Fotos haben keine Belichtungsangaben (EXIF). Der Helligkeitsverlauf kann dadurch flacher ausfallen, als er war: in Schritt 4 lässt er sich von Hand formen.",
    create_suggested: "Vorschläge als Keyframes anlegen",
    add_keyframe_here: "Keyframe bei Bild",
    masks: "Masken",
    masks_hint: "Wirken nur auf einen Teil des Bildes und blenden zwischen den Keyframes über. Masken werden nach ihrer Reihenfolge zugeordnet.",
    mask_linear: "Verlauf",
    mask_radial: "Radial",
    mask_sky: "Himmel",
    mask_luminance: "Helligkeit",
    mask_brush: "Pinsel",
    mask_brush_tip: "Von Hand malen: genau dort, wo du willst, zum Beispiel über einem Gebäude oder Baum.",
    mask_paint_hint: "Im Bild malen. Jeder Strich lässt sich rückgängig machen.",
    brush_paint: "Malen",
    brush_erase: "Radieren",
    brush_clear: "Alles löschen",
    brush_size: "Größe",
    mask_linear_tip: "Ein Verlauf, zum Beispiel von oben bis zum Horizont: volle Wirkung am Anfang, keine am Ende.",
    mask_radial_tip: "Eine Ellipse, zum Beispiel um Sonne, Mond oder ein Gebäude.",
    mask_sky_tip: "Der Himmel, von Lapsewerk erkannt; die Maske folgt Bäumen und Horizont. Steht die Kamera still, gleicht Lapsewerk sie über etwa zwei Sekunden Film aus. Bewegt sich die Kamera, gilt in jedem Bild eine eigene Maske: Dann den Himmel in der Vorschau prüfen und bei Flecken lieber einen Verlauf nehmen.",
    mask_luminance_tip: "Nur die hellen (oder dunklen) Teile, zum Beispiel ein heller Himmel ohne den Vordergrund.",
    mask_invert: "Umkehren",
    mask_remove: "Maske löschen",
    mask_delete: "Löschen",
    mask_from_lightcraft: "aus LightCraft",
    mask_drag_linear: "Anfang und Ende im Bild ziehen.",
    mask_drag_radial: "Mitte und Ränder im Bild ziehen.",
    mask_width: "Breite",
    mask_height: "Höhe",
    mask_feather: "Weiche Kante",
    mask_lum_from: "Helligkeit von",
    mask_lum_to: "Helligkeit bis",
    copy_button: "Auf andere übertragen …",
    open_lightcraft: "In LightCraft öffnen",
    open_lightcraft_tip: "Für alles, was hier fehlt (z. B. Kurvenpunkte): der Keyframe öffnet sich in LightCraft. Dort mit „Metadaten in Datei speichern“ sichern (oder automatisches XMP-Schreiben einschalten), dann übernimmt Lapsewerk die Änderungen von selbst.",
    lightcraft_opened: "In LightCraft geöffnet. Speichere dort die Metadaten in die Datei, dann übernimmt Lapsewerk die Änderungen.",
    lightcraft_missing: "LightCraft ließ sich nicht starten (LightCraft installieren oder LAPSEWERK_LIGHTCRAFT setzen)",
    lightcraft_reloaded: "Änderungen von außen (LightCraft) an Bild(ern) {n} übernommen.",
    copy_tip: "Einstellungen dieses Keyframes auf andere übertragen, zum Beispiel Schärfe und Farben.",
    copy_title: "Übertragen von Bild",
    copy_what: "Was",
    copy_to: "Auf",
    copy_go: "Übertragen und speichern",
    copied: "Auf {n} Keyframes übertragen.",
    no_other_keyframes: "Noch keine anderen Keyframes gespeichert.",
    reset_hint: "Doppelklick: zurück auf den Standardwert",
    save_keyframe: "Keyframe speichern",
    base_look_note: "Lichter und Tiefen sind schon etwas angepasst (Grund-Look, wie der Kamera-Look); ändern ist erlaubt.",
    reset: "Zurücksetzen",
    unsaved: "Nicht gespeicherte Änderungen",
    no_keyframes: "Noch keine Keyframes. Lege die Vorschläge an oder wähle ein Bild in der Kurve.",
    finish_hint: "Die Voreinstellungen passen für die meisten Serien. Schalte nur ein, was du brauchst.",
    deflicker: "Flackern entfernen",
    deflicker_detail: "Gleicht Helligkeitsschwankungen von Bild zu Bild aus.",
    thorough: "Gründlich: das fertige Bild nachmessen und den Rest ausgleichen (genauer, dauert länger)",
    day_night: "Tag ↔ Nacht",
    day_night_detail: "Wie viel vom echten Lichtwechsel im Video bleiben soll. Aus: so hell, wie die Kamera belichtet hat (nur geglättet).",
    hold_blacks: "Schwarz bleibt schwarz",
    auto_bright: "Zu dunkle Serie automatisch aufhellen",
    lens_vignette: "Randabdunklung des Objektivs ausgleichen",
    lens_vignette_hint: "Hellt die dunkleren Bildecken auf (mit dem Objektivprofil); nachts lieber aus, weil es auch das Rauschen in den Ecken aufhellt. Umschalten misst die Serie neu (zurück zu Schritt 2); die Bildmitte kann danach etwas dunkler wirken, weil die automatische Aufhellung weniger anhebt.",
    wb_smooth: "Farbflackern glätten",
    wb_smooth_tip: "Stellt die Kamera den Weißabgleich selbst ein (automatischer Weißabgleich), wird jedes Foto ein wenig wärmer oder kühler: Im Film flackern dann die Farben. Lapsewerk gleicht Farbtemperatur und Tönung über etwa zwei Sekunden Film aus. Ein langsamer Wechsel, etwa ein Sonnenuntergang, der wärmer wird, bleibt. Einen Weißabgleich, den du in einem Schlüsselbild selbst eingestellt hast, behält Lapsewerk genau bei.",
    wb_smooth_acts: "Der Weißabgleich der Kamera springt in dieser Serie von Bild zu Bild: Er wird geglättet. Umschalten misst die Serie neu (zurück zu Schritt 2).",
    wb_smooth_steady: "In dieser Serie bleibt der Weißabgleich gleichmäßig: Es gibt nichts zu glätten.",
    wb_smooth_off: "Aus: Jedes Bild behält seinen eigenen Weißabgleich, auch wenn er springt. Umschalten misst die Serie neu (zurück zu Schritt 2).",
    lens_vignette_tip: "Mit dem Objektivprofil auch die dunkleren Bildecken aufhellen (wie in vielen Raw-Programmen). In Nachtserien hellt das auch das Rauschen in den Ecken auf; deshalb standardmäßig aus. Die Analyse wird danach neu gemessen.",
    camera_profile: "Farbprofil",
    camera_profile_default: "Kamera-Look (empfohlen)",
    camera_profile_hint: "Im Zweifel beim Kamera-Look bleiben. Er trifft die Farben der Kamera-JPEGs.",
    camera_profile_see: "Wie die Farben im Film wirken, zeigt Schritt 5.",
    camera_profile_more: "Mehr zum Farbprofil",
    camera_profile_more_text: "Der Kamera-Look trifft die Farben der Kamera-JPEGs. Hast du deine Keyframes in einer Raw-Software bearbeitet, passt deren Profil besser; ist es installiert, empfiehlt Lapsewerk es hier. Die anderen Profile kommen von einer installierten Raw-Software („Kamera: …“ sind die Bildstile der Kamera). Mit einem Profil gilt der Weißabgleich „wie aufgenommen“ so, wie das Profil ihn liest. Ein Profil kann Helligkeit und Farben etwas anders wirken lassen und macht schwache Farben kräftiger – ein Sternenhimmel wird dadurch rötlicher und rauschiger und flackert leichter. Die Farb-Looks der Raw-Software rechnet Lapsewerk ohne ihre eigene Tonkurve – Kontrast wie das Standard-Profil, deshalb sieht etwa der Farb-Look „Farbe“ dem Standard-Profil sehr ähnlich. Umschalten öffnet die Serie neu; der Flackerausgleich misst immer mit dem Kamera-Look, neu gemessen werden nur Bilder mit Weißabgleich „wie aufgenommen“.",
    camera_profile_unmatched: "Für deine Kamera ist dieses Profil noch nicht abgeglichen – es kann dunkler wirken.",
    camera_profile_look_curve: "Wirkt im Kontrast wie das Standard-Profil.",
    camera_profile_look_curve_tip: "Lapsewerk rechnet diesen Farb-Look ohne seine eigene Tonkurve – Kontrast wie das Standard-Profil.",
    camera_profile_camera_look: "Kamera-Look",
    camera_profile_night: "Nachtserie: Hier ist der Kamera-Look empfohlen – mit einem Farbprofil flackert und rauscht der Nachthimmel mehr.",
    camera_profile_missing: "Profil „{name}“ nicht mehr gefunden – es wird der Kamera-Look verwendet.",
    camera_profile_keyframes: "Deine Keyframes wurden mit dem Profil „{name}“ bearbeitet.",
    camera_profile_keyframes_take: "Dieses Profil nehmen",
    camera_profile_keyframes_chosen: "Es ist gewählt.",
    camera_profile_keyframes_absent: "Auf diesem Mac ist es nicht als Profildatei installiert; es bleibt bei der Auswahl oben.",
    day_night_keyed: "Deine bearbeiteten Keyframes legen die Helligkeit fest – „Tag ↔ Nacht“ ist deshalb aus. Einschalten, wenn der Regler bestimmen soll, wie viel vom echten Lichtwechsel im Video bleibt (der Anteil gilt dann statt der Kamerabelichtung).",
    auto_bright_tip: "Eine Serie, die zu dunkel wirkt (eine Nacht, wie fotografiert), wird einmal für alle Bilder auf eine gut sichtbare Helligkeit gehoben – nie dunkler. Aus, wenn die Nacht so dunkel bleiben soll, wie sie aufgenommen ist. Gilt nur, solange kein Keyframe bearbeitet und keine Helligkeit gezeichnet ist.",
    shape_title: "Helligkeit von Hand formen",
    shape_hint: "Orange: so hell wird das Video. In die Kurve klicken setzt einen Punkt, Ziehen macht dort heller oder dunkler, Doppelklick entfernt ihn. Dazwischen geht es weich über – z. B. die Nacht etwas heller oder die blaue Stunde länger. Die Zahl am Punkt ist die Änderung dort in Blenden; sie kommt zu Tag ↔ Nacht hinzu.",
    shape_reset: "Zurücksetzen",
    shape_add: "+ Punkt",
    shape_new_at: "Neuer Punkt bei Bild",
    shape_has_point: "hat schon einen Punkt",
    shape_remove: "Punkt entfernen",
    shape_with: "mit deinen Punkten",
    shape_without: "ohne",
    stops_short: "Blenden",
    suggested_ring: "Kreis oben: hier einen Keyframe setzen (Vorschlag)",
    delivery_details: "Technische Angaben für den Videoschnitt (INFO.txt)",
    delivery_movie: "Lieferangaben für den Videoschnitt",
    shape_upright: "hochkant",
    shape_wide: "quer",
    suggested_legend: "Vorschlag für Keyframe",
    keyframe_legend: "Keyframe",
    whole_photo: "Ganzes Foto",
    lens_word: "Objektiv",
    lens_states: [
        "Korrektur aus der Kamera",
        "korrigiert (Objektivprofil)",
        "keine Korrektur bekannt",
    ],
    lens_db_title: "Objektivprofile laden?",
    lens_db_offer: "Gerade Linien bleiben gerade – auch bei Objektiven, deren Fotos selbst keine Korrektur mitbringen. Empfohlen, kostenlos, etwa {mb} MB; wird nur auf deinen Klick geladen. (Freie Objektiv-Datenbank lensfun, Lizenz CC BY-SA 3.0, auch von LightCraft genutzt.)",
    lens_db_download: "Herunterladen",
    lens_db_not_now: "Nicht jetzt",
    lens_db_later: "Objektivprofile laden …",
    lens_db_loading: "Objektivprofile werden geladen …",
    lens_db_done: "Objektivprofile geladen: Projekte, die du jetzt öffnest, werden mit Objektivkorrektur entwickelt.",
    lens_db_failed: "Objektivprofile konnten nicht geladen werden",
    keyframes_taken: [
        "Einen bearbeiteten Keyframe aus deiner XMP-Datei übernommen (LightCraft oder ein anderes Raw-Programm).",
        "{n} bearbeitete Keyframes aus deinen XMP-Dateien übernommen (LightCraft oder ein anderes Raw-Programm).",
    ],
    keyframes_taken_suggested: [
        "Einen bearbeiteten Keyframe aus deiner XMP-Datei übernommen (LightCraft oder ein anderes Raw-Programm). Die Vorschläge sind freiwillig: das Video geht auch ohne sie.",
        "{n} bearbeitete Keyframes aus deinen XMP-Dateien übernommen (LightCraft oder ein anderes Raw-Programm). Die Vorschläge sind freiwillig: das Video geht auch ohne sie.",
    ],
    hold_blacks_tip: "Ein aufgehelltes Nachtbild hebt sonst auch das Schwarz an und wirkt flau. So bleiben die dunkelsten Stellen dunkel, Mitten und Lichter werden trotzdem heller.",
    keep_light: "Lichtwechsel behalten",
    stabilize: "Verwacklung ausgleichen",
    stabilize_detail: "Für Aufnahmen bei Wind oder auf weichem Boden.",
    dust: "Sensorstaub entfernen",
    dust_detail: "Findet dunkle Flecken, die in jedem Bild an derselben Stelle sind.",
    dust_seen: [
        "In den Bildern ist ein Fleck an immer derselben Stelle zu sehen, vermutlich Staub auf dem Sensor: „Sensorstaub entfernen“ einschalten.",
        "In den Bildern sind {n} Flecken an immer derselben Stelle zu sehen, vermutlich Staub auf dem Sensor: „Sensorstaub entfernen“ einschalten.",
    ],
    dust_turn_on: "Einschalten",
    dust_clear: "Nur deutlich sichtbare Flecken",
    dust_clear_tip: "Lässt Flecken stehen, die im Film kaum auffallen oder zum Motiv gehören könnten.",
    smooth_motion: "Bewegung glätten",
    smooth_motion_detail: "Mischt Nachbarbilder – Wolken und Autos wirken weicher.",
    denoise: "Rauschen entfernen",
    denoise_detail: "Mittelt ruhige Bildteile über mehrere Bilder. Gut für Nacht.",
    auto_folder: "Ordner wählen …",
    auto_title: "Automatisch",
    auto_card: "Film automatisch machen",
    auto_card_hint: "Ordner wählen, den Rest macht Lapsewerk. Am Ende liegt ein fertiger Film neben deinen Fotos.",
    auto_button: "Automatisch",
    auto_button_tip: "Lapsewerk misst, gleicht aus und schreibt den Film ohne weitere Fragen. Du kannst danach alles ändern.",
    auto_working: "Dein Film entsteht",
    auto_working_hint: "Du musst nichts tun. Deine Fotos werden nicht verändert.",
    auto_choose: "Welche Serie soll der Film zeigen?",
    auto_stage_open: "Fotos lesen",
    auto_stage_measure: "Helligkeit messen",
    auto_stage_correct: "Flackern ausgleichen und prüfen",
    auto_stage_write: "Film schreiben",
    auto_stop: "Anhalten",
    auto_done: "Dein Film ist fertig",
    auto_chosen: "Das wurde gewählt",
    auto_series: "Serie",
    auto_day: "Aufnahme bei Tag",
    auto_night: "Nacht oder Dämmerung",
    auto_changing: "Wechsel zwischen Tag und Nacht",
    auto_own: "mit den Einstellungen deines Projekts",
    auto_photos: "Fotos",
    auto_left_out: "{n}, davon {k} am Rand weggelassen (Probefotos)",
    auto_format: "Format",
    auto_light: "Helligkeit",
    auto_light_even: "Flackern ausgeglichen",
    auto_light_keep: "Flackern ausgeglichen, die Nacht bleibt etwas dunkler als der Tag",
    auto_sharp: "Schärfe",
    auto_sharp_on: "leicht geschärft",
    auto_sharp_fade: "bei Tag leicht geschärft, bei Nacht weniger",
    auto_sharp_off: "nicht geschärft, damit Sterne und Lichter sauber bleiben",
    auto_look: "Aussehen",
    auto_look_base: "natürlich (Grundlook von Lapsewerk)",
    auto_look_lively: "lebendig: mehr Tiefe und Farbe, passend zum Licht der Aufnahme",
    auto_natural: "Natürlicher Look",
    auto_natural_tip: "Macht den Film noch einmal, ohne den lebendigen Look. Der fertige Film bleibt liegen.",
    auto_lively_tip: "Macht den Film noch einmal, mit mehr Tiefe und Farbe. Der fertige Film bleibt liegen.",
    lively: "Lebendiger Look",
    lively_detail: "Mehr Tiefe und Farbe, passend zum Licht der Aufnahme. Himmel und Landschaft werden getrennt angepasst. Gilt, solange kein Foto von Hand bearbeitet ist; zu sehen ist er in der Vorschau (Schritt 5) und im Film.",
    auto_look_yours: "nach deinen bearbeiteten Fotos",
    auto_file: "Datei",
    auto_file_new: "{name} (der frühere Film bleibt erhalten)",
    auto_hints: "Zu dieser Serie gibt es Hinweise. Du findest sie in Schritt 2.",
    auto_hints_show: "Hinweise ansehen",
    auto_sharp_own: "geschärft, Stärke {a}",
    auto_sharp_own_fade: "geschärft, Stärke {a}, bei Nacht weniger",
    auto_sharp_none: "nicht geschärft",
    auto_more: "Außerdem",
    auto_more_steady: "Verwacklung ausgeglichen",
    auto_more_disc: "Sonne oder Mond ruhig gehalten",
    auto_more_dust: "Staubflecken entfernt",
    auto_more_noise: "Rauschen entfernt",
    auto_replaced: "Ersetzt",
    auto_replaced_which: "Bild {n}: aus den Nachbarbildern neu gemacht, weil es viel heller war (ein Blitz oder Scheinwerfer)",
    auto_keep_photos: "Meine Fotos behalten",
    auto_keep_photos_tip: "Macht den Film noch einmal, ohne Fotos zu ersetzen. Der fertige Film bleibt liegen.",
    auto_dust: "Sensorstaub",
    auto_dust_gone: ["1 Staubfleck entfernt", "{n} Staubflecken entfernt"],
    auto_keep_dust: "Staub nicht entfernen",
    auto_keep_dust_tip: "Macht den Film noch einmal, ohne Flecken zu entfernen. Der fertige Film bleibt liegen.",
    auto_short: "Der Film ist nur {s} Sekunden lang. Länger wird er mit mehr Fotos oder mit weniger Bildern pro Sekunde (Schritt 6).",
    auto_play: "Film ansehen",
    auto_edit: "Etwas ändern",
    auto_edit_tip: "Öffnet die Serie in den normalen Schritten. Der fertige Film bleibt liegen.",
    auto_home: "Zur Übersicht",
    also_title: "Weitere Formate im selben Durchgang",
    also_detail: "Zum Beispiel quer für YouTube und hochkant fürs Handy. Die Fotos werden nur einmal gelesen, das spart Zeit. Alles andere (Look, Helligkeit, Glätten) gilt für alle Formate.",
    also_add: "+ Format",
    also_shapes: ["Quer 16:9", "Hochkant 9:16", "Quadrat 1:1", "Hochkant 4:5"],
    also_remove: "Entfernen",
    also_drag: "Ausschnitt mit der Maus verschieben",
    also_across: "Ausschnitt links – rechts",
    also_down: "Ausschnitt oben – unten",
    also_moves: "Die Kamerafahrt aus Schritt 4 gilt auch hier.",
    flaw_fogged: "Linse beschlagen? Die Fotos werden langsam weicher und flauer (in Erprobung).",
    flaw_focus: "Schärfe verrutscht? Ab hier bleiben die Fotos weicher.",
    flaw_knocked: "Stativ angestoßen? Ab hier liegt das Bild an einer anderen Stelle.",
    flaw_blurred: "Unscharfe Einzelbilder (Wind, Berührung): {n}",
    flaw_tip: "Nur ein Hinweis, geändert wird nichts. Schau dir das Foto in voller Größe an. Ein einzelnes unscharfes Foto kannst du in Schritt 5 mit „Dieses Bild ersetzen“ ersetzen; ein verrutschtes Bild gleicht „Verwacklung ausgleichen“ in Schritt 4 oft aus.",
    close: "Schließen",
    meteors: "Sternschnuppen",
    meteors_detail: "Sucht in den Nachtfotos nach kurzen Lichtspuren, die nur auf einem Foto zu sehen sind. Am Video ändert das nichts.",
    meteors_search: "Sternschnuppen suchen",
    meteors_again: "Neu suchen",
    meteors_list: "Liste ansehen",
    meteors_wait: "Geht, sobald die Helligkeit gemessen ist und nichts anderes läuft.",
    meteors_found: "{n} mögliche Sternschnuppen gefunden, davon {k} wahrscheinlich.",
    meteors_none: "Keine Sternschnuppen gefunden.",
    meteors_no_sky: "Kein Himmel gefunden: Es wurde nichts gesucht.",
    meteors_not_dark: "Der Himmel ist auf keinem Foto dunkel genug: Es wurde nichts gesucht.",
    meteors_note: "Sicher sagen kann das niemand: Auch ein Satellit, der kurz aufblitzt, sieht so aus. Flugzeuge und Satelliten auf mehreren Fotos sind schon aussortiert.",
    meteors_all: "Alle wählen",
    meteors_none_chosen: "Keine wählen",
    meteors_chosen: "{n} gewählt",
    meteor_likely: "wahrscheinlich",
    meteor_possible: "möglich",
    meteor_unsure: "unsicher",
    meteor_toggle: "Klick wählt sie aus oder ab. Der Ausschnitt ist aufgehellt.",
    meteor_show: "Foto ansehen",
    meteor_picture: "Sammelbild (zusammengesetztes Bild)",
    meteor_picture_detail: "Setzt die gewählten Sternschnuppen auf ein Foto der Reihe. So waren sie nie gleichzeitig am Himmel: Bitte beim Zeigen dazusagen. Es steht auch in der Bilddatei.",
    meteor_base: "Auf Bild",
    meteor_follow: "Dem Sternenhimmel nachführen",
    meteor_follow_tip: "An: Jede Sternschnuppe steht zwischen denselben Sternen wie auf ihrem Foto. Bei einem Sternschnuppen-Strom zeigen sie dann alle vom selben Punkt weg. Aus: Jede bleibt an ihrer Stelle im Bild.",
    meteor_make: "Sammelbild erstellen",
    meteor_made: "Sammelbild fertig (zusammengesetztes Bild).",
    meteor_done: "Zusammengesetztes Bild mit {n} möglichen Sternschnuppen: {file}, daneben als JPEG.",
    meteor_outside: "{n} liegen außerhalb oder hinter der Landschaft.",
    meteor_lost: "{n} fehlen: Dazwischen waren zu wenige Sterne zu sehen.",
    meteor_reveal: "Im Ordner zeigen",
    meteor_file: "Sternschnuppen_Sammelbild",
    group_steady: "Ruhiges, sauberes Bild",
    group_motion: "Bewegung und Übergänge",
    group_night: "Himmel und Nacht",
    denoise_stars: "Sternenhimmel: den Sternen folgen",
    denoise_stars_tip: "Der Himmel dreht sich von Bild zu Bild ein Stück weiter. Damit werden die Bilder Stern auf Stern gelegt, bevor sie gemittelt werden.",
    denoise_stars_on: "Der Himmel wird Stern auf Stern gemittelt: weniger Rauschen, auch schwache Sterne bleiben. Der Export dauert länger. Wo zu wenige Sterne zu sehen sind (Wolken, Dämmerung), bleibt der Himmel, wie er ist; welche Bilder das sind, steht nach dem Export in Schritt 6.",
    denoise_stars_off: "Für Sternenhimmel besser mit „den Sternen folgen“: sonst werden schwache Sterne blasser.",
    light_trails: "Flugzeuge und Satelliten entfernen",
    light_trails_detail: "Nimmt Lichtspuren aus dem Nachthimmel. Nur die Spur selbst wird ersetzt, aus den Bildern davor und danach.",
    single_trails: "Auch Spuren, die nur in einem Bild zu sehen sind",
    single_trails_tip: "Flugzeuge und Satelliten ziehen meist durch mehrere Bilder. Eine Spur in nur einem Bild kann eine Sternschnuppe sein.",
    single_trails_go: "Achtung: So verschwinden auch Sternschnuppen.",
    single_trails_stay: "Sternschnuppen bleiben fast immer stehen: Eine Spur in nur einem Bild wird nicht angefasst. Welche Bilder geändert wurden, steht nach dem Export in Schritt 6, bei der Warteschlange unter dem fertigen Auftrag.",
    birds: "Vögel und Insekten entfernen",
    birds_detail: "Nimmt kleine dunkle Punkte aus dem hellen Himmel, die nur in einem Bild an dieser Stelle sind. In Erprobung.",
    birds_only_sky: "Nur am freien Himmel. Vor Wolkenkanten, Bäumen und Häusern bleibt alles, wie es ist. Welche Bilder geändert wurden, steht nach dem Export in Schritt 6, bei der Warteschlange unter dem fertigen Auftrag.",
    fade: "Ein- und Ausblenden",
    fade_detail: "Der Film kommt aus dem Schwarz oder endet im Schwarz.",
    fade_in: "Einblenden",
    fade_out: "Ausblenden",
    film_title: "Gemeinsamer Film",
    film_hint: "Diese Serien laufen in einem Film hintereinander. Jede behält ihre eigenen Einstellungen, so wie sie beim Hinzufügen waren.",
    film_series: "Serie",
    film_earlier: "Früher",
    film_later: "Später",
    film_between: "Zwischen den Serien:",
    film_cut: "harter Schnitt",
    film_soft: "weicher Übergang",
    film_name: "Name:",
    film_length: "Länge etwa {s} s → {out}",
    film_first_rules: "Größe, Bildrate, Format und HDR gelten für den ganzen Film und kommen von der ersten Serie. Einen gemeinsamen Film kann man nicht fortsetzen: Er entsteht in einem Durchgang.",
    film_make: "Film in die Warteschlange",
    film_two: "Für einen gemeinsamen Film braucht es mindestens zwei Serien. Öffne die nächste und füge sie hier in Schritt 6 hinzu.",
    film_clear: "Liste leeren",
    film_add: "Zum gemeinsamen Film hinzufügen",
    film_add_tip: "Mehrere Serien hintereinander in einem Film: jede hier hinzufügen, dann unten den Film starten.",
    film_added: "Zum gemeinsamen Film hinzugefügt.",
    film_there: "Dort liegt schon ein Film mit diesem Namen. Gib dem Film einen anderen Namen.",
    series_anyway: "Trotzdem alle {n} Fotos nehmen",
    series_first: "Wähle zuerst rechts eine Serie. Dann geht es weiter.",
    series_none_yet: "noch keine gewählt",
    series_folder: "Fotos im Ordner",
    series_count: "Serien",
    disc_leave_out: [
        "Die ersten {a} Fotos weglassen",
        "Die letzten {b} Fotos weglassen",
        "Die ersten {a} und die letzten {b} Fotos weglassen",
    ],
    disc_cut: "Die Scheibe ist nicht ganz im Foto (vom Rand angeschnitten oder außerhalb): Bild {n}. Dort steht sie nicht ruhig.",
    series_title: "Mehrere Serien im Ordner",
    series_one: "Im Ordner liegen eine Serie und einzelne Fotos. Wähle die Serie, wenn nur sie ins Video soll. Die anderen Fotos bleiben, wo sie sind: Nichts wird verschoben oder kopiert.",
    series_many: "Im Ordner liegen anscheinend {n} Serien. Wähle eine aus; jede behält ihre eigenen Einstellungen. Die anderen Fotos bleiben, wo sie sind: Nichts wird verschoben oder kopiert.",
    series_photos: "{n} Fotos, alle {every}",
    series_take: "Diese Serie nehmen",
    series_taken: "Gewählt",
    series_all: "Alle Fotos des Ordners nehmen",
    series_single: "1 Foto gehört zu keiner Serie: {names}",
    series_singles: "{n} Fotos gehören zu keiner Serie: {names}",
    series_gone: "Die Fotos der gewählten Serie sind nicht mehr im Ordner. Jetzt sind alle Fotos geladen.",
    hold_disc: "Sonne oder Mond ruhig halten",
    hold_disc_detail: "Für Sonnen- und Mondfinsternis, Mond und Sonne mit Teleobjektiv: Die Scheibe bleibt im Video an ihrem Platz. In Erprobung.",
    hold_disc_how: "Lapsewerk sucht die Scheibe in jedem Foto, auch als Sichel. Verdecken Wolken sie, geht ihr Weg gleichmäßig weiter. Auch die Helligkeit wird nach der Scheibe geglättet, nicht nach dem ganzen Bild. Das Video zeigt nur den Teil des Fotos, den ihr Weg übrig lässt. Zu sehen ist das im Probevideo (Schritt 5) und im fertigen Video. Noch in Erprobung: mit echten Mondfotos geprüft, Finsternisse bisher nur mit künstlichen Bildern.",
    hold_disc_without: "Solange das an ist, ruhen: Verwacklung ausgleichen, Kamerafahrt, Nachthimmel, Flugzeuge und Vögel entfernen.",
    night_sky: "Nachthimmel",
    night_sky_detail: "Für Sterne und Milchstraße.",
    light_pollution: "Lichtverschmutzung entfernen",
    reduce_stars: "Sterne abdunkeln",
    star_trails: "Sternspuren",
    trails_endless: "endlos",
    advanced: "Erweitert",
    sky_area: "Himmel (Anteil oben)",
    sky_found_later: "(Gefunden in Bild {n}, im ersten Bild nicht: bei einer Kamerafahrt prüfen.)",
    sky_found: "Himmel erkannt ({p} % des Bildes): Sternspuren, Sterne und Lichtverschmutzung wirken bis zum Horizont.",
    sky_found_moving: "Himmel erkannt ({p} % des Bildes): Sterne und Lichtverschmutzung wirken bis zum Horizont.",
    sky_slider_off: "Der Regler „Himmel (Anteil oben)“ gilt dann nicht.",
    timecode_srgb: "Mit Timecode geht ein Video meist in Schnitt oder Sendung: dort wird Rec. 709 erwartet. Oben „Rec. 709“ anhaken.",
    sky_moving: "Die Aufnahme schwenkt: der Himmel liegt in späteren Bildern woanders. Sternspuren entstehen deshalb nur im oberen Anteil (Regler unten), damit Lichter im Vordergrund keine Spuren ziehen – den Anteil über den höchsten Punkt des Vordergrunds legen.",
    sky_not_found: "Kein Himmel erkannt, auch nicht in späteren Bildern (etwa weil das Land so hell und glatt ist wie der Himmel): es gilt der Anteil oben, der hier eingestellt ist.",
    reference_area: "Flackern messen in",
    whole_frame: "ganzem Bild",
    upper_part: "oberem Teil",
    regional: "Regionaler Deflicker (experimentell)",
    measure_size: "Messgröße",
    preview_modes: ["Abspielen", "Vorher / Nachher", "Bild für Bild"],
    play: "Abspielen",
    pause: "Pause",
    before: "Vorher",
    after: "Nachher",
    preview_note: "Die Vorschau zeigt Belichtung, Flackern und Tag ↔ Nacht. Was in Schritt 4 für Staub, Rauschen und Sterne eingeschaltet ist, wirkt erst beim Export.",
    compute_preview: "Vorschau berechnen",
    format: "Format",
    presets: [
        ("4K ProRes", "Für den Videoschnitt (große Datei)"),
        ("4K HEVC", "Beste Wahl zum Ansehen und Teilen"),
        ("Full HD HEVC", "Für Web und Mail"),
        ("Hochkant 4K", "Instagram, TikTok, Handy"),
    ],
    preset_landscape: ("Quer 4K", "Querformat: oben und unten wird abgeschnitten"),
    presets_frames: [
        ("4K für den Schnitt", "Kennlinie für Videoschnitt (Rec. 709)"),
        ("4K", "Für Bildschirm und Web"),
        ("Full HD", "Kleinere Bilder, schneller fertig"),
        ("Hochkant 4K", "Instagram, TikTok, Handy"),
    ],
    fps: "Bilder pro Sekunde",
    hdr: "HDR-Video",
    hdr_detail: "Hellere Lichter auf HDR-Bildschirmen. Nur sinnvoll mit HDR-Bildschirm und HDR-fähigem Schnittprogramm; für Handy, Instagram und normale Bildschirme aus lassen (dort wirken HDR-Bilder blass).",
    hdr_pq: "PQ (HDR10)",
    frame_name: "Name der Bilder",
    frame_name_tip: "Wie die Bilder heißen (z. B. SHOT010_v001 → SHOT010_v001_000001.tif). Leer: wie die Bilder im Ordner schon heißen, sonst wie der Ordner.",
    frame_name_bad: "nur A–Z, Ziffern, - _ . (nicht am Anfang)",
    frame_name_refused: "Der Name der Bilder geht so nicht (nur A–Z, Ziffern, - _ ., nicht mit - oder . am Anfang): unter „Erweitert“ ändern oder leeren.",
    hdr_hlg: "HLG",
    hdr_pq_detail: "Für YouTube, Apple TV und Streaming: Lichter bis 8-mal heller als normales Weiß.",
    hdr_hlg_detail: "Für Fernsehen und Rundfunk; sieht auch auf SDR-Bildschirmen richtig aus (bis 1000 cd/m²).",
    save_as: "Speichern als",
    change: "Ändern …",
    export: "Video erstellen",
    export_done: "Fertig! Dein Video ist gespeichert.",
    export_done_all: "Fertig! Alle Formate sind gespeichert.",
    export_beside: "Fertig! Während des Rechnens kam eine andere Datei namens {there} dazu. Sie bleibt, dein Video heißt {name}.",
    export_again: "Erneut erstellen",
    frames_with_gaps: "{n} Fotos + {gaps} = {all}",
    frames_label: "Bilder",
    gap_filled: ["Ersatzbild", "Ersatzbilder"],
    space_short: "Vielleicht zu wenig Platz: bis {need} nötig, {free} frei{tip}.",
    space_tip_4k: " (Full HD statt 4K spart drei Viertel)",
    space_anyway: "Trotzdem starten",
    queue_making: "Wird in der Warteschlange erstellt …",
    making: "Wird erstellt …",
    target_busy_short: "Ein anderer Export schreibt gerade hierhin …",
    verify_button: "Lieferung prüfen",
    measure_result: "Ergebnis nachmessen",
    measure_result_tip: "Rechnet den Ausgleich einmal mit und misst das Ergebnis mit dem fertigen Look (Kurven, Kontrast, Tiefen): wie viel Flackern bleibt und wo. Entrauschen, Überblenden und die Arbeit am Himmel sind dabei nicht mitgemessen. Dauert etwa doppelt so lange wie der Ausgleich.",
    measured_line: "Nachgemessen: {v} Blenden Restflackern von Bild zu Bild (sichtbar ab etwa 0,01).",
    measured_calm: "Kein sichtbares Flackern.",
    measured_slight: "Kaum sichtbares Flackern.",
    measured_visible: "Sichtbares Flackern.",
    measured_left_out: "({n} ersetzte oder eingefügte Bilder nicht mitgezählt.)",
    measured_worst_calm: "Unruhigster Abschnitt: Bild {a}–{b} mit {v} Blenden (nicht sichtbar).",
    measured_wave: "Langsame Welle oder Knick um Bild {a}–{b}: bis {v} Blenden (sichtbar ab etwa 0,05).",
    measured_wave_visible: "Sichtbare langsame Welle.",
    measured_wave_drawn: "Dort biegt deine Handkurve, so wie gezeichnet.",
    measured_wave_nodefl: "„Flackern entfernen“ ist aus: in Schritt 4 einschalten?",
    measured_wave_look: "Dort ansehen: liegt da ein Keyframe oder das Ende einer Rampe?",
    measured_jump_nodefl: "„Flackern entfernen“ ist aus: in Schritt 4 einschalten?",
    measured_worst_nodefl: "Unruhigster Abschnitt: Bild {a}–{b} mit {v} Blenden („Flackern entfernen“ ist aus: in Schritt 4 einschalten?).",
    measured_step_head: "Sprung zwischen Foto {a} und {b}: dort ansehen.",
    go_to_photo: "Zu Foto {n}",
    to_step4: "Zu Schritt 4",
    measured_spike_head: "Foto {a} springt heraus: dort ansehen.",
    measured_jump_size: "Sprung: {v} Blenden.",
    measured_jump: "Liegt dort ein Keyframe, eine Stufe der Kamera oder etwas Helles wie der Mond? Dann in Schritt 4 einen Messbereich ohne das Helle wählen.",
    measured_worst: "Unruhigster Abschnitt: Bild {a}–{b} mit {v} Blenden (dort Bild für Bild ansehen: liegt es an einem Keyframe, einer Stufe der Kamera oder etwas Hellem im Bild? Ein Messbereich oder stärkeres Glätten in Schritt 4 kann helfen).",
    verify_tip: "Liest jedes Bild und vergleicht es mit SHA256SUMS.txt (wie „lapsewerk verify“): nach einer Kopie auf einen Stick oder ein NAS.",
    verify_ok: "Geprüft: alle {n} Bilder sind vollständig und unbeschädigt.",
    verify_bad: "{n} Datei(en) weichen ab: {names}. Geänderte oder fehlende Bilder macht „Fortsetzen“ neu; Bilder, die nicht in der Liste stehen, gehören nicht zur Lieferung.",
    verify_bad_other: "{n} Datei(en) weichen ab: {names}. Die Bilder dort sind mit anderen Einstellungen gemacht als jetzt eingestellt: „Bilder erstellen“ macht die ganze Folge neu.",
    verify_changed: "{name}: geändert (passt nicht mehr zu seiner Prüfsumme)",
    verify_cut: "{name}: gekürzt (viel kleiner als die übrigen Bilder)",
    and_more: "… und {n} weitere",
    verify_missing: "{name}: fehlt",
    verify_extra: "{name}: zusätzliches Bild, nicht in der Liste (gehört nicht zur Lieferung)",
    target_busy_measuring: "Ein anderer Export ({who}) hat diesen Ordner belegt und misst noch (noch kein Bild): warten, bis er fertig ist. Liegt er nach einem Absturz oder Neustart nur noch da, die Datei .lapsewerk-lock in diesem Ordner löschen.",
    queue_after: "Danach in die Warteschlange (wartet und setzt dann fort)",
    queue_after_replace: "Danach in die Warteschlange (wartet und ersetzt dann die Bilder)",
    target_beyond: "Hinter dem Ende liegen Bilder, die nicht zu diesem Export gehören: {names}. Ein neuer Export entfernt sie.",
    target_strangers: "Fremde Bilder im Ordner (bleiben liegen, gehören nicht zu dieser Lieferung): {names}",
    lock_who: "Prozess {pid} {on}, gestartet {since}",
    lock_seen: ", zuletzt aktiv {seen}",
    lock_here: "auf diesem Rechner",
    lock_on: "auf {name}",
    target_busy: "Ein anderer Export ({who}) schreibt gerade hierhin ({n} Bilder bisher): warten, bis er fertig ist. Liegt er nach einem Absturz oder Neustart nur noch da, die Datei .lapsewerk-lock in diesem Ordner löschen.",
    space_line: "Platzbedarf höchstens etwa {need} · frei {free}",
    space_tight: "Platz vielleicht knapp: bis zu {need}, frei {free} (eine Schätzung nach oben: gepackte Bilder brauchen oft viel weniger, der Export kann trotzdem starten)",
    space_none: "Kein zusätzlicher Platz nötig (die Bilder dort werden ersetzt oder fortgesetzt) · frei {free}",
    target_missing: "Der Zielordner ist nicht da: {folder}. Ist die Platte angeschlossen? Sonst unter „Ändern …“ einen anderen wählen.",
    close_queue_title: "Die Warteschlange rechnet noch",
    close_queue_text: "Schließt du Lapsewerk jetzt, wird der laufende Export abgebrochen. Beim nächsten Start stehen er und die wartenden wieder in der Warteschlange und starten, wenn du es sagst. Eine Bildfolge lässt sich fortsetzen; ein Video beginnt von vorn.",
    close_queue_keep: "Weiterrechnen lassen",
    close_queue_quit: "Trotzdem schließen",
    no_photos: "In diesem Ordner sind keine Fotos (JPEG, RAW, TIFF oder PNG): „{folder}“. Wähle den Ordner, in dem die Bilder direkt liegen.",
    one_photo: "In diesem Ordner ist nur ein Foto. Für einen Zeitraffer braucht es eine Serie: viele Fotos derselben Szene im Abstand von ein paar Sekunden (für 10 s Video etwa 250).",
    skipped_files: "Beschädigt und weggelassen: {names}.",
    skipped_mid: "In der Serie entstehen an ihrer Stelle Überblendungen aus den Nachbarbildern (Feinschliff → Lücken füllen).",
    skipped_edge_one: "Eines davon lag am Anfang oder Ende der Serie: dort gibt es nichts zu überblenden, das Video wird 1 Bild kürzer.",
    skipped_edge_many: "{n} davon lagen am Anfang oder Ende der Serie: dort gibt es nichts zu überblenden, das Video wird {n} Bilder kürzer.",
    skipped_hint: "Beschädigte Fotos weggelassen: {names}",
    export_left_out: "Ohne die beschädigten Fotos: {names}",
    coffee_line: "Lapsewerk ist kostenlos. Wenn es dir einen Film wert war:",
    coffee_link: "Spendier mir einen Kaffee",
    export_done_frames: "Fertig! Die Bilder deines Videos sind gespeichert.",
    colour_red: "Rot",
    clip_in_frames: "In Bild {frames}",
    clip_throughout: "Im ganzen Video",
    colour_green: "Grün",
    colour_blue: "Blau",
    colour_at_zero: "{c} auf 0",
    colour_share: "{c}, bis {p} % des Bildes",
    export_colour_clip: "Hinweis: {where} ist eine Farbe stellenweise (meist im Himmel) so kräftig, dass feine Abstufungen verloren gehen. Meist fällt das nicht auf. Wenn doch: in Schritt 3 bei den Keyframes in der Nähe die Sättigung etwas senken und neu exportieren.",
    frames_to_video: "Das ist ein Ordner mit einem Bild je Videobild. Ein Video daraus machen: in DaVinci Resolve (kostenlos), Premiere oder Final Cut den Ordner als Bildfolge importieren und als Video ausgeben. Videodateien direkt erstellt Lapsewerk am Mac.",
    proof_done_frames: "Probe fertig (Ordner mit Bildern) – zum Durchblättern; ein abspielbares Probevideo entsteht am Mac.",
    working_frames: "Bilder werden erstellt",
    show_in_folder: "Im Ordner zeigen",
    overwrite_question: "Die Datei gibt es schon. Ersetzen?",
    needs_mac: "Videodateien kann Lapsewerk nur am Mac schreiben. Unter „Erweitert“: „Als Bildfolge“ geht überall.",
    helper_missing: "Das Hilfsprogramm zum Video-Schreiben (lapsewerk-encode) fehlt neben Lapsewerk – das Programm ist wohl unvollständig oder beschädigt. Bitte Lapsewerk neu installieren. Unter „Erweitert“ geht „Als Bildfolge“ auch ohne.",
};

pub static EN: Texts = Texts {
    tagline: "Time-lapse from your photos – in six steps.",
    new_project: "New project",
    new_project_hint: "Choose the folder with your photo series",
    drop_here: "or drop a folder here",
    recent: "Recent",
    no_recent: "No projects yet. Choose a folder with your photo series above.",
    remove_from_list: "Remove from the list (the photos stay)",
    folder_missing: "Folder not found",
    frames: "frames",
    step_word: "Step",
    opened_ago: [
        "just now",
        "{n} min ago",
        "{n} h ago",
        "yesterday",
        "{n} days ago",
    ],
    projects: "Projects",
    steps: [
        "Photos",
        "Analysis",
        "Keyframes",
        "Finishing",
        "Preview",
        "Export",
    ],
    step_hints: [
        "Check that the series is complete.",
        "Lapsewerk measures brightness, flicker and the camera's exposure steps.",
        "Set the look at key moments (keyframes); Lapsewerk blends smoothly in between. Nothing to change? Just go on.",
        "Choose what else Lapsewerk should improve.",
        "Look at the result before you export.",
        "Choose the format and make the video (or its frames).",
    ],
    next: "Next",
    back: "Back",
    cancel: "Cancel",
    this_step: "(this step)",
    time_left: "",
    estimating: "Working out the time left …",
    measure_again: "Keyframes changed: {count} of {n} frames are measured again (frames {range}), the others kept.",
    measure_again_all: "Keyframes changed: every frame is measured again (a brighter or darker look changes how every frame is measured).",
    measure_again_photos_some: "{count} photo(s) changed (frames {range}): {again} of {n} frames are measured again, the others kept.",
    measure_again_photos: "{count} photo(s) changed (frames {range}): every frame is measured again.",
    measure_again_setup: "Measuring settings or Lapsewerk's version changed: every frame is measured again.",
    measure_again_exposure: "Keyframes changed in exposure only: the measurements move along, nothing is measured again.",
    measure_again_none: "Keyframes changed, only the tone curve, contrast, shadows or highlights: nothing to measure again.",
    measure_again_which: "Edited: keyframe {list}.",
    pass_of: "pass {k} of 2",
    only_once_why: "Needed once: the result is kept beside the photos. The preview and the export need it; then \"Next\" goes on.",
    working: [
        "Opening the photos",
        "Measuring brightness",
        "Measuring the result",
        "Working out the corrections",
        "Looking for sensor dust",
        "Making the video",
        "Making the preview",
        "Reading photos for the camera profile",
        "Shooting stars: reading the photos",
        "Checking the photos for blur and movement",
    ],
    calibrate: "Calibrate camera",
    calibrate_tip: "Choose folders with many of your raw photos (with the embedded camera JPEG, varied scenes and colours). Lapsewerk measures your camera’s colours from them; Lapsewerk then uses the profile for every photo of that camera (and LightCraft, if you use it too).",
    calibrate_hint: "Once per camera, not needed by most: colours as out of the camera, also for models without a built-in profile.",
    about: "Lapsewerk {version} · © 2026 Tim Kramarczyk · Free software under the GPL 3.0 or later, with no warranty; you may pass it on under its terms. Includes LightCraft and other components; their licences (fonts included): THIRD-PARTY-LICENSES.txt.",
    calibrate_done: "Camera profile saved: {models}. It applies once Lapsewerk (and LightCraft) restart.",
    calibrate_none: "No profile: at least {n} raw photos of one camera with an embedded camera JPEG are needed.",
    intro: [
        (
            "Welcome to Lapsewerk",
            "Lapsewerk turns a series of photos into a calm, flicker-free time-lapse – from raw or JPEG photos, with no export in between. Your originals are never changed.",
        ),
        (
            "Six steps, one after the other",
            "1 Photos: choose the folder.  2 Analysis: Lapsewerk measures brightness and flicker and warns about flashes or gaps.  3 Keyframes: set the look at important points.  4 Finishing: flicker, day ↔ night, camera move.  5 Preview: watch it.  6 Export: make the video.",
        ),
        (
            "Keyframes – the heart of it",
            "A keyframe sets how the picture looks at one point. In between, Lapsewerk blends everything smoothly: sliders, masks, even where a gradient sits. Lapsewerk suggests keyframes where the light changes a lot – usually they are enough.",
        ),
        (
            "Help is always there",
            "The question mark at the top (or F1) explains the step you are in. Hover over a slider to see what it does. The bottom line always says what is happening and how long it will take.",
        ),
    ],
    intro_next: "Next",
    intro_back: "Back",
    intro_go: "Let's go",
    intro_skip: "Skip",
    intro_again: "Show the introduction",
    help: "?",
    help_tip: "Help for this step (F1)",
    help_steps: [
        "Choose the folder with the photos of your series (or drag it into the window). With RAW+JPEG, Lapsewerk takes the raws. Here you see how many photos there are, the interval and whether the camera skipped any.\n\nIf the folder holds several series, Lapsewerk shows them with a picture and the time: take one. Each keeps its own settings, and you can change to another here later.\n\nGo on with “Start analysis”. Or click “Automatic” at the bottom: Lapsewerk then goes through all the steps itself and shows you the finished video and what was chosen. You can change everything afterwards.",
        "Lapsewerk measures every frame: how much does it flicker? Did the camera change exposure in steps? How much does the light change (a sunset, say)?\n\nThe curve shows brightness: grey as shot, orange as in the video, blue the scene’s light (how bright it really was outside, without the camera’s exposure: with frames equally bright it falls when the camera exposes longer). Click into it to see a frame.\n\n“Hints” lists flashes, headlights, burnt-out highlights and gaps. Flashes are replaced by neighbouring frames, gaps filled – you can turn both off.\n\nIt also says when something went wrong while shooting: a fogged lens, focus that slipped, a tripod that was knocked, single blurred photos. That is only a hint, nothing is changed.",
        "Create keyframes at the suggested points (“Create the suggested keyframes”) and adjust them. Start with the basics: exposure, white balance, contrast. Lapsewerk evens out the camera’s exposure steps itself – just set how it should look.\n\nMasks act on part of the picture: a gradient for the sky, a radial around the sun, a brush for buildings. “Copy to others …” copies, say, sharpening and colours to every keyframe.\n\n“Save keyframe” saves; what is still open is saved when you move on.",
        "The defaults fit most series.\n\n• Day ↔ night: how much of the real change of light stays (10 % looks natural).\n• Black stays black: brightened night frames do not go flat.\n• Shape the brightness by hand: points on the curve make the video brighter or darker there.\n• Shake, dust, noise: turn on when needed.\n• Even the lens's vignetting (only with a lens profile): brightens the corners; better off at night.\n• Sharpen the video: crisper edges, slider from light to strong; weakened to a third towards the night in a series from day into night, off by itself for night series.\n• Colour profile: when in doubt, the camera look. Take a raw software's profile only when your keyframes were edited with it (the app tells you then). A profile can make brightness and colours look a little different; for some cameras it is not matched yet and looks darker. A starry sky turns more reddish and noisier with it. The tooltip shows the name from the profile file.\n• Remove noise with “follow the stars”: makes the starry sky calm without losing faint stars. The export takes clearly longer.\n• Look for shooting stars: lists possible ones and, if you like, puts them together into one picture. The video does not change.\n• Remove aircraft and satellites: takes light trails out of the night sky. Meteors nearly always stay.\n• Remove birds and insects (still on trial): takes small dark things out of the bright sky.\n• Hold the sun or the moon still (still on trial): the disc keeps its place in the video, in an eclipse too. The video shows a smaller part of the photo for it.\n• Fade in and out: the video comes out of black or ends in it.\n\nUnder “Framing and camera move” the camera can slowly zoom in or pan.",
        "Play the video, compare before/after with the slider, or step through frame by frame (arrow keys). An odd frame can be replaced by hand here.\n\n“Test video” quickly makes a small video with every effect – good for checking before the long export.",
        "Choose the format: 4K for editing, 4K or Full HD for watching and sharing, upright for phones (as a movie file on a Mac: ProRes for editing, HEVC otherwise). The frame rate sets the length (25 frames = 1 second). “+ Format” makes further formats in the same go, wide and upright for example, each with its own crop.\n\n“Make the video” (“Make the frames” for a frame sequence) renders every frame at full quality. You can cancel at any time: a half-written movie is deleted, the frames of a sequence stay and “Resume” goes on from there. “Check delivery” reads every frame of a sequence and compares it with its checksum (after a copy to a NAS or a stick); “Resume” makes changed or missing frames again.\n\n“Add to queue” renders in the background while you go on with this or another project; progress and time left show at the bottom. Before it starts, Lapsewerk checks there is room.\n\n“Add to a film of several series” collects series for one film: open them one after the other and add each here. Below you set their order, a hard cut or a soft transition and the fades, and start the film.",
    ],
    help_shooting_title: "Tips for shooting",
    help_shooting: "On the camera: manual or aperture priority with fixed ISO, fixed white balance (not auto), raw. Interval: 2–5 s for clouds, 10–30 s for sunsets and stars. At least 250 photos for 10 seconds of video. A steady tripod, stabilisation off, autofocus off.",
    tween: "In-between frames",
    tween_detail: "Computes frames between the shots along the motion (optical flow): clouds and traffic flow more smoothly, or the video gets slower.",
    tween_count: "Between every two frames:",
    tween_longer: "The video gets {n} times longer (or as long and smoother at a higher frame rate).",
    jump_to_frame: "Jump to this frame",
    clipped_share: "up to {p} % of the picture",
    with_gap_frames: "with {n} frames put in for gaps",
    with_gap_frame: "with 1 frame put in for a gap",
    without_test_shots: ["without 1 test shot", "without {n} test shots"],
    without_foreign: ["without 1 foreign photo", "without {n} foreign photos"],
    with_test_shots: ["with 1 test shot at an end", "with {n} test shots at the ends"],
    without_edge_frames: [
        "1 damaged frame at the series' end missing",
        "{n} damaged frames at the series' ends missing",
    ],
    length_word: "Video length",
    short_video_tip: "Very short: 10 seconds of video at {fps} fps take about {n} photos (or in-between frames in Finishing).",
    size_word: "Size",
    as_preset: "as chosen above",
    ntsc: "NTSC variant (23.976 / 29.97 / 59.94)",
    transfer_word: "Transfer",
    rec709: "Rec. 709 (broadcast master, BT.1886)",
    rec709_tip: "For editing and broadcast: Rec. 709 with gamma 2.4, as studio monitors and NLEs expect. Off: sRGB, as browsers and Apple devices show photos. On by itself for ProRes and frame sequences.",
    auto: "Auto",
    auto_tip: "Exposure, contrast, highlights, shadows, whites, blacks, vibrance and saturation automatically (like the Auto button of common raw editors).",
    wb_auto: "White balance: auto",
    wb_pick: "White balance: click in picture",
    wb_pick_tip: "Then click in the picture, on something that should be grey or white.",
    frames_there_question: "This folder already holds frames (a stopped export, say). Go on or make them anew?",
    frames_there_count: "This folder already holds {n} frames (a stopped export, say). Go on or make them anew?",
    replaces_other: "Replaces the {n} {old} frames there.",
    frames_other_question: "{n} {old} frames are there. Replace them with {new}? (Going on works in the same format only.)",
    resume: "Go on",
    replace_frames: "Make anew",
    export_frames: "Make the frames",
    queue_add: "Add to queue",
    queue_add_replace: "Add to queue (replaces the video there)",
    queue_add_resume: "Add to queue (goes on with the frames there)",
    target_stopped_anew: "A stopped export is there: {n} frames. With in-between frames, denoise, motion blur or star work it can't go on (they need the neighbouring frames): it is made anew.",
    target_queued: "Being made in the queue now (progress in the status bar). Nothing else can be exported here until then.",
    target_foreign: "{n} files named like frames that Lapsewerk did not make are there: they stay as they are and the export can't go there. Choose an empty folder.",
    sidecar_other_editor: "Frame {frames} was saved by another raw editor too. Lapsewerk develops it with its own settings in the XMP file, so that edit does not show. Adjust the keyframe here or in LightCraft – it counts as edited and is never written over.",
    sidecar_broken_live: "The XMP file of frame {frames} can no longer be read (damaged while saving?): for now the frame is no keyframe and is blended from the keyframes beside it. The file stays as it is. Saving it again fixes it.",
    sidecar_unknown: "Frame {frame} holds settings this Lapsewerk does not know ({names}, likely from a newer LightCraft): they are missing in the video, and saving this keyframe in Lapsewerk removes them from the XMP. An update of Lapsewerk takes them in.",
    sidecar_kept: "Keyframe(s) {frames}: the XMP file is read-only or linked. They keep their look and don't follow the edited ones (make the file writable to let them).",
    sidecar_unreadable: "The XMP file of frame {frames} holds no settings Lapsewerk can read (damaged, or without edits). The frame does not count as a keyframe and is blended from the keyframes beside it. The file stays as it is.",
    sidecar_white_balance: "Frame {frame}: the white balance in the XMP file is unusable ({values}). Lapsewerk takes the camera's; the colour flicker smoothing (step 4) evens it with the neighbouring frames.",
    colours_changed: "This project comes from an earlier Lapsewerk. Since version 0.4.4, keyframes from another raw editor look a little different: colours and shadows are closer to that editor's picture. Please check the preview. A delivery under way is best finished with 0.4.3.",
    sky_mask_moving: "A sky mask with a moving camera: in photos {photos}, Lapsewerk finds the sky in each photo alone. Please go through all of them frame by frame, not just the first. If the mask has patches or jumps, use a gradient in step 3 instead.",
    sky_mask_parts: "parts",
    project_damaged: "The project file (lapsewerk.json) was damaged: it is kept beside as lapsewerk.json.damaged and the settings start anew. Keyframes and photos are unchanged.",
    project_newer: "The project file (lapsewerk.json) is from a newer Lapsewerk or can't be read: it is left as it is and settings are not written into it.",
    frames_done_question: "This sequence is finished there already, with the same settings. Make it anew all the same?",
    target_stopped_unknown: "A stopped export of {n} frames is there.",
    target_done_unknown: "A finished sequence of {n} frames is there.",
    target_why: "What differs: {why}.",
    target_other: "{n} frames made with other settings (size, rate, curve, look, corrections or sharpening) are there: they are replaced.",
    footer_resume: "A stopped export with {n} frames done: \"Go on\" renders only the rest.",
    footer_damaged_stopped: "A stopped export; of its frames, {bad}: \"Go on\" makes them again, then renders the rest.",
    damaged_changed: [
        "1 frame no longer matches its checksum (changed or cut short; resuming sets a changed one aside as .kept)",
        "{n} frames no longer match their checksum (changed or cut short; resuming sets changed ones aside as .kept)",
    ],
    damaged_missing: ["1 frame is missing", "{n} frames are missing"],
    footer_damaged: "{bad}: \"Go on\" makes just them again.",
    target_stopped: "A stopped export is there: {n} frames, with the same settings. \"Go on\" renders only the rest.",
    target_done: "This sequence is there already, finished: {n} frames, with the same settings.",
    target_kept: [
        "The folder also holds 1 edited frame set aside (.kept): not part of the delivery, take it out before passing it on.",
        "The folder also holds {n} edited frames set aside (.kept): not part of the delivery, take them out before passing it on.",
    ],
    target_renamed: "Lapsewerk frames named {other}_… are here (the folder renamed?): enter \"{other}\" as the frames' name (or name the folder so again) to go on; to replace them, move them out first; or choose another folder.",
    export_done_damaged: "Saved, but no longer quite as written",
    target_damaged_stopped: "A stopped export of this sequence is there; of its frames, {bad} ({names}): \"Go on\" makes them again, then renders the rest.",
    target_other_version: "Another Lapsewerk version began this sequence. Best finish it with that version, or choose a new folder here. \"Make the frames\" replaces the frames there.",
    target_other_short: "{n} frames made with other settings are there: they are replaced.",
    name_clash_tip: "The folder holds frames of another name (see above).",
    name_clash_footer: "The folder holds frames named \"{there}\", not \"{here}\": match the name under \"Advanced\" or choose another folder.",
    space_free: "Free: {free}",
    target_name_clash: "Frames named \"{there}\" are there already: frames named \"{here}\" are not added beside them, and nothing is replaced. Clear \"Frames' name\" or enter \"{there}\", or choose another folder for \"{here}\".",
    target_damaged: "This sequence is there, but {bad} ({names}): \"Go on\" makes just them again.",
    target_done_check: "Without reading the frames, only whether all are there and whole is seen. Whether each is still exactly as written (after a copy, on an old drive) is read by \"Check delivery\".",
    queue_add_frames: "Add to queue (replaces the {n} {fmt} frames there)",
    queue_resume: "Resume",
    queue_replace: "Render anew (replaces)",
    queue_title: "Queue",
    queue_hint: "Exports run in the background one after another, with the settings as they are now; you can keep working, on other projects too. Closing the app asks first while it is still rendering.",
    queue_no_cli: "The queue needs the command-line program “lapsewerk” beside the app.",
    queue_waiting: "waiting",
    queue_paused: "from last time, not started yet",
    queue_damaged: "The queue from last time was damaged; what could not be read is left out. The file was put aside as {file}.",
    queue_start: "Start",
    queue_held: "waiting for another export in this folder (checks every minute, then goes on with its frames)",
    queue_remove: "Remove",
    queue_clear: "Remove finished and stopped",
    queue_finished: "done",
    queue_stopped: "stopped",
    queue_error: "failed",
    queue_done: "Export done: {name}",
    queue_failed: "Export failed: {name}",
    queue_added: "Queued: {name}",
    queue_twice: "This export is already waiting in the queue.",
    queue_step_start: "Starting",
    queue_step_measure: "Measuring",
    queue_step_check: "Checking",
    queue_step_verify: "Verifying",
    queue_step_dust: "Finding dust",
    queue_step_render: "Making the frames",
    ntsc_only: "Only at 24, 30 and 60 fps (the NTSC rates 23.976, 29.97 and 59.94).",
    timecode_tip: "Timecode of the first frame (HH:MM:SS:FF; at 29.97/59.94 also drop-frame HH:MM:SS;FF), e.g. 01:00:00:00 for a broadcast master. Empty: none. Written into the movie or each DPX / EXR frame's header.",
    timecode_bad: "Not a timecode at this frame rate (HH:MM:SS:FF)",
    timecode_frame: "The last number (the frame) must be under {n}: at {n} fps it counts 0 to {n}−1",
    timecode_drop_skipped: "No such drop-frame timecode: ;00 and ;01 (at 59.94 ;00 to ;03) are skipped at each minute's start, but every tenth",
    timecode_drop: "Drop-frame (“;”) exists at 29.97 and 59.94 fps only",
    upright_photos: "Your photos are upright, so the video is too (the sizes above are turned already).",
    timecode_empty: "empty = no timecode",
    sequence_note: "Output as a frame sequence – a folder of pictures (change it under “Advanced”): the size chosen above and rate apply; as a movie file on a Mac only.",
    play_again: "Play",
    lower_part: "the lower part",
    flicker_estimate: "Flicker: {a} as shot → {b} in the video (estimated)",
    flicker_estimate_tip: "Stops frame to frame, estimated from the analysis (below 0.01 nothing shows). “Thorough” measures the finished picture and corrects what is left.",
    subpixel: "Finer (fractions of a pixel)",
    sharpen: "Sharpen the video",
    quality_word: "Quality",
    quality_high: "High (larger file)",
    quality_high_short: "high quality",
    quality_high_hint: "Mostly not needed: for a master or a given rate (a file about 50 % larger).",
    quality_high_tip: "HEVC at one and a half times the rate: a little more fine detail in busy day frames, a file about 50 % larger. For a master or a given rate.",
    sharpen_soft: "light",
    sharpen_day_night: "As set by day, weakened to a third into the night: the day stays crisp, night lights get at most barely visible seams.",
    sharpen_fade: "Weaken into the night",
    sharpen_night_off: "Off by itself for night series: stars and lights keep no faint dark seams.",
    sharpen_night: "At night: beside very bright city lights or stars the sharpening can draw faint dark edges. If your movie shows them, turn it off here.",
    sharpen_strong: "strong",
    keyframes_colours: "Colours as your camera's (as its JPEG), often richer than in the other editor. Paler: lower the keyframe's saturation.",
    keyframes_colours_profile: "Colours by the colour profile chosen in step 4.",
    keyframes_unevened: "Shown here without the brightness evening. Step 5 shows how it looks in the video.",
    to_step3: "To the keyframes",
    sharpen_amount_tip: "How strongly to sharpen (0.3 is the default; more for soft landscapes, less or off for starry skies).",
    own_size: "Size of its own: {size} (under “Advanced”). A click on a card takes its size again.",
    sharpen_hint: "Crisper edges in the finished video; noise, sky and stars stay calm.",
    sharpen_tip: "Sharpens the finished video at its size (crisper edges, as other time-lapse programs give). Noise and smooth areas such as a night sky stay as they are.",
    subpixel_tip: "Steadier still, the picture gets a touch softer. For very calm scenes in 4K; smaller videos are shifted this finely by themselves.",
    sequence_word: "folder of {fmt} frames",
    upscale_warning: "Your photos ({size}) are smaller than this video: they are scaled up {f}× and look softer. {hint}",
    upscale_disc_hint: " Only the part of the photo is shown in which the sun or the moon stays still (step 4).",
    upscale_hint: "Choose a smaller size.",
    upscale_zoom_hint: " Less zoom in the camera move (step 4) helps too.",
    upscale_hint_smallest: "Full HD is already the smallest size – the video still works, just a little softer.",
    cli_line: "Render exactly this from the command line (overnight, say):",
    copy_line: "Copy",
    sequence_out: "As a frame sequence (TIFF, DPX or EXR)",
    sequence_detail: "A folder with one picture per video frame instead of a movie file: for DaVinci Resolve, Premiere, After Effects, and on any system.",
    frame_format: "File format",
    tiff_detail: "16-bit, with a colour profile: works everywhere.",
    dpx_detail: "10-bit, with the curve above (Rec. 709 or sRGB, PQ or HLG for HDR): the film and broadcast standard.",
    exr_detail: "Linear light as floating point, with HDR the highlights above white too: for programs that want EXR (Resolve, Nuke). Large files.",
    exr_detail_sdr: "Linear display light as floating point, 0 to 1, clipped like the 16-bit TIFF (no more room for grading; above white only with HDR video): for programs that want EXR (Resolve, Nuke). Large files.",
    fps_short: "fps",
    light_even: "even",
    light_real: "as dark as it was",
    cancelled: "Cancelled.",
    error: "That did not work",
    hints: "Notes",
    no_hints: "No flashes, gaps or burnt-out highlights found.",
    outliers_found: "Odd frames (a flash, headlights …): {n}",
    replace_outliers: "replace by their neighbours",
    clipped_found: "Frames with burnt-out highlights: {n}",
    clipped_tip: "Tip: lower Highlights or Whites in the keyframes.",
    queue_disk_full: "Disk full: make room, then “Resume”.",
    gaps_found: "Gaps in the capture (missing or damaged photos): {n}",
    fill_gaps: "fill with blended frames",
    camera: "Framing and camera move",
    gentle: "gentle",
    undo: "Undo",
    redo: "Redo",
    undo_keys: "Cmd+Z / Ctrl+Z",
    redo_keys: "Shift+Cmd+Z / Ctrl+Y",
    strong: "strong",
    strength_tip: "Strong also smooths slower flicker but follows quick real changes of light (cloud shadows) less.",
    proof: "Test video",
    proof_detail: "A small video (960 × 540) with all settings, made quickly and played right away.",
    proof_name: "test",
    proof_done: "Test video done.",
    camera_detail: "Which part of the frame the video shows, and whether the camera slowly moves in or pans.",
    camera_moves: ["Still", "Zoom in", "Zoom out", "Pan right", "Pan left"],
    camera_amount: "Zoom",
    camera_across: "left ↔ right",
    camera_down: "top ↔ bottom",
    camera_start: "Start",
    camera_end: "End",
    replace_this: "Replace this frame",
    replaced: "is replaced",
    sequence: "Your series",
    interval: "Interval",
    unknown: "unknown",
    video_length: "Video length",
    gaps: "Gaps",
    gap_places: ["place", "places"],
    gap_jumps_apart: [
        "1 jump in time at foreign photos (no gap)",
        "{n} jumps in time at foreign photos (no gaps)",
    ],
    none: "none",
    raw_jpeg_note: "{n} JPEGs beside their raw files are not used – the video is made from the raws.",
    stray_lead: [
        "The first photo was taken {pause} before the rest – a test shot, most likely.",
        "The first {n} photos were taken {pause} before the rest – test shots, most likely.",
    ],
    stray_trail: [
        "The last photo was taken {pause} after the rest.",
        "The last {n} photos were taken {pause} after the rest.",
    ],
    stray_leave_out: "Leave out",
    skipped_ends: "Left out: {what}.",
    skipped_first: ["the first photo", "the first {n} photos"],
    skipped_last: ["the last photo", "the last {n} photos"],
    and: "and",
    skipped_take_back: "Use them after all",
    foreign_time: [
        "1 photo does not fit the series in time (taken on {days}): {names}",
        "{n} photos do not fit the series in time (taken on {days}): {names}",
    ],
    foreign_camera: [
        "1 photo comes from another camera ({camera}): {names}",
        "{n} photos come from another camera ({camera}): {names}",
    ],
    foreign_lens: [
        "1 photo was taken with another lens ({lens}): {names}",
        "{n} photos were taken with another lens ({lens}): {names}",
    ],
    foreign_advice: "They flash up in the video as pictures that don't belong. Leaving them out is recommended – the originals stay as they are.",
    foreign_leave_out: "Leave out",
    foreign_keep: "Keep",
    foreign_kept: "You keep them in the video.",
    foreign_left_out: [
        "1 foreign photo left out: {names}.",
        "{n} foreign photos left out: {names}.",
    ],
    foreign_take_back: "Take them back",
    foreign_auto: "They would flash up in the video as pictures that don't belong, so they are left out, as recommended. The originals stay as they are.",
    foreign_old: "This project comes from an older Lapsewerk and had them in its video, so they stay in. Leaving them out is recommended – brightness points and frames to replace move along with their photos.",
    mixed_ask: "Too many to be stray photos (more than one in 20): they stay in the series. On purpose? If not, move them out of the folder.",
    export_foreign_out: [
        "1 foreign photo left out (step 1).",
        "{n} foreign photos left out (step 1).",
    ],
    export_foreign_kept: [
        "1 foreign photo kept – it flashes up in the video (step 1).",
        "{n} foreign photos kept – they flash up in the video (step 1).",
    ],
    measure_again_develop: "The development changed (colour flicker smoothing or lens vignetting), not the keyframes: {again} of {n} frames are measured again.",
    measure_again_develop_all: "The development changed (colour flicker smoothing or lens vignetting), not the keyframes: every frame is measured again.",
    months: [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ],
    camera_data: "With exposure data (EXIF)",
    start_analysis: "Start analysis",
    choose_other: "Choose another folder",
    flicker: "Flicker",
    flicker_levels: ["hardly any", "noticeable", "strong"],
    flicker_evened: "{n} stops · evened out in step 4 (part of it may be passing clouds)",
    exposure_steps: "Camera exposure steps",
    exposure_steps_detail: "{n} found, all evened out",
    exposure_steps_seen: "seen in the pictures, no camera data (at frame {frames}), evened out",
    exposure_steps_none: "none found",
    recommended: "recommended",
    light_change: "Change of light",
    light_change_detail: "{n} stops between the brightest and the darkest moment",
    curve_as_shot: "as shot",
    shape_light: "light (unsmoothed)",
    curve_after: "in the video",
    curve_after_unlifted: "in the video (before the automatic lift)",
    curve_scene: "scene light",
    stops: "stops",
    curve_axis: "Brightness (stops)",
    frame_word: "Frame",
    keyframes: "Keyframes",
    keyframes_hint: "Pick a frame, adjust it and save. Lapsewerk suggests frames where the light changes a lot. Suggestions you do not edit follow the edited ones they lie between; the others keep their look.",
    suggested: "suggested",
    saved: "saved",
    auto_locked: "read-only",
    xmp_unreadable: "XMP unreadable",
    auto_keyframe: "automatic",
    make_auto: "Automatic again",
    make_auto_tip: "This keyframe follows the edited ones again (auto transition): its settings are blended from its neighbours and saved. Edit it afterwards (here, in LightCraft or another raw editor) and it counts as edited again.",
    no_exif_hint: "The photos carry no exposure data (EXIF). The change of brightness may come out flatter than it was: step 4 lets you shape it by hand.",
    create_suggested: "Create the suggested keyframes",
    add_keyframe_here: "Keyframe at frame",
    masks: "Masks",
    masks_hint: "Act on part of the frame only and blend between keyframes. Masks are matched by their order.",
    mask_linear: "Gradient",
    mask_radial: "Radial",
    mask_sky: "Sky",
    mask_luminance: "Brightness",
    mask_brush: "Brush",
    mask_brush_tip: "Paint by hand: exactly where you want, for example over a building or a tree.",
    mask_paint_hint: "Paint in the picture. Every stroke can be undone.",
    brush_paint: "Paint",
    brush_erase: "Erase",
    brush_clear: "Clear all",
    brush_size: "Size",
    mask_linear_tip: "A gradient, for example from the top to the horizon: full effect at the start, none at the end.",
    mask_radial_tip: "An ellipse, for example around the sun, the moon or a building.",
    mask_sky_tip: "The sky, found by Lapsewerk; the mask follows trees and the horizon. With a still camera it is averaged over about two seconds of video. With a moving camera every frame has a mask of its own: then check the sky in the preview, and with patches use a gradient instead.",
    mask_luminance_tip: "Only the bright (or dark) parts, for example a bright sky without the foreground.",
    mask_invert: "Invert",
    mask_remove: "Delete mask",
    mask_delete: "Delete",
    mask_from_lightcraft: "from LightCraft",
    mask_drag_linear: "Drag the start and the end in the picture.",
    mask_drag_radial: "Drag the centre and the edges in the picture.",
    mask_width: "Width",
    mask_height: "Height",
    mask_feather: "Feather",
    mask_lum_from: "Brightness from",
    mask_lum_to: "Brightness to",
    copy_button: "Copy to others …",
    open_lightcraft: "Open in LightCraft",
    open_lightcraft_tip: "For whatever is missing here (curve points, for example): the keyframe opens in LightCraft. Save its metadata to the file there (or turn on automatic XMP writing) and Lapsewerk picks the changes up by itself.",
    lightcraft_opened: "Opened in LightCraft. Save the metadata to the file there and Lapsewerk picks the changes up.",
    lightcraft_missing: "LightCraft could not be started (install LightCraft or set LAPSEWERK_LIGHTCRAFT)",
    lightcraft_reloaded: "Changes made outside (LightCraft) taken over for frame(s) {n}.",
    copy_tip: "Copy settings of this keyframe to others, such as sharpening and colours.",
    copy_title: "Copy from frame",
    copy_what: "What",
    copy_to: "To",
    copy_go: "Copy and save",
    copied: "Copied to {n} keyframes.",
    no_other_keyframes: "No other keyframes saved yet.",
    reset_hint: "Double-click: back to the default",
    save_keyframe: "Save keyframe",
    base_look_note: "Highlights and shadows are already adjusted a little (the base look, like the camera's look); change them freely.",
    reset: "Reset",
    unsaved: "Unsaved changes",
    no_keyframes: "No keyframes yet. Create the suggested ones or pick a frame in the curve.",
    finish_hint: "The defaults suit most series. Turn on only what you need.",
    deflicker: "Remove flicker",
    deflicker_detail: "Evens out brightness changes from frame to frame.",
    thorough: "Thorough: measure the finished picture again and even out what is left (more exact, takes longer)",
    day_night: "Day ↔ night",
    day_night_detail: "How much of the real change of light stays in the video. Off: as bright as the camera exposed (only smoothed).",
    hold_blacks: "Black stays black",
    auto_bright: "Lift a sequence that is too dark",
    lens_vignette: "Even the lens's vignetting",
    lens_vignette_hint: "Brightens the darker corners (with the lens profile); better off at night, as it brightens the corners' noise too. Switching measures the series again (back to step 2); the centre may look a little darker afterwards, as the automatic lift lifts less.",
    wb_smooth: "Smooth colour flicker",
    wb_smooth_tip: "When the camera sets the white balance itself (auto white balance), each photo comes out a little warmer or cooler, and the video's colours flicker. Lapsewerk evens colour temperature and tint over about two seconds of video. A slow change, such as a sunset growing warmer, stays. A white balance you set yourself on a keyframe is kept exactly.",
    wb_smooth_acts: "The camera's white balance jumps from photo to photo in this series: it is smoothed. Switching measures the series again (back to step 2).",
    wb_smooth_steady: "The white balance stays even in this series: there is nothing to smooth.",
    wb_smooth_off: "Off: every photo keeps its own white balance, even where it jumps. Switching measures the series again (back to step 2).",
    lens_vignette_tip: "With the lens profile, brighten the darker corners too (as many raw editors do). In night series that brightens the corners' noise too, so it is off by default. The analysis is measured again afterwards.",
    camera_profile: "Colour profile",
    camera_profile_default: "Camera look (recommended)",
    camera_profile_hint: "When in doubt, stay with the camera look. It matches the camera's JPEGs.",
    camera_profile_see: "Step 5 shows how the colours look in the video.",
    camera_profile_more: "More about the colour profile",
    camera_profile_more_text: "The camera look matches the camera's JPEGs. If you edited your keyframes in raw software, its profile fits better; where it is installed, Lapsewerk recommends it here. The other profiles come from installed raw software (“Camera: …” are the camera's picture styles). With a profile, white balance “as shot” is what the profile reads. A profile can make brightness and colours look a little different and strengthens faint colours – a starry sky turns more reddish, noisier and flickers more easily. Lapsewerk develops the raw software's colour looks without their own tone curve – contrast as with the standard profile, so the colour look “Colour” looks much like the standard profile. Switching opens the series again; deflicker always measures with the camera look, and only frames with white balance “as shot” are measured again.",
    camera_profile_unmatched: "This profile is not matched for your camera yet – it can look darker.",
    camera_profile_look_curve: "Looks like the standard profile in contrast.",
    camera_profile_look_curve_tip: "Lapsewerk develops this colour look without its own tone curve – contrast as with the standard profile.",
    camera_profile_camera_look: "Camera look",
    camera_profile_night: "A night series: the camera look is recommended here – with a colour profile, the night sky flickers more and is noisier.",
    camera_profile_missing: "Profile “{name}” no longer found – the camera look is used.",
    camera_profile_keyframes: "Your keyframes were edited with the profile “{name}”.",
    camera_profile_keyframes_take: "Use this profile",
    camera_profile_keyframes_chosen: "It is chosen.",
    camera_profile_keyframes_absent: "It is not installed as a profile file on this Mac; the choice above stays.",
    day_night_keyed: "Your edited keyframes set the brightness – so “Day ↔ night” is off. Turn it on to set with the slider how much of the real change of light stays in the video (the share then counts instead of the camera's exposure).",
    auto_bright_tip: "A sequence that shows too dark (a night as shot) is brought to a readable brightness, once for all frames – never darker. Off when the night should stay as dark as it was shot. Applies only while no keyframe is edited and no brightness is drawn.",
    shape_title: "Shape the brightness by hand",
    shape_hint: "Orange: how bright the video gets. Click on the curve to set a point, drag it to make the video brighter or darker there, double-click to take it away. In between it changes smoothly – a brighter night, say, or a longer blue hour. The figure at a point is the change there, in stops; it comes on top of day ↔ night.",
    shape_reset: "Reset",
    shape_add: "+ Point",
    shape_new_at: "New point at frame",
    shape_has_point: "has a point already",
    shape_remove: "Remove the point",
    shape_with: "with your points",
    shape_without: "without",
    stops_short: "stops",
    suggested_ring: "ring on top: a keyframe would help here (suggestion)",
    delivery_details: "Technical details for editing (INFO.txt)",
    delivery_movie: "Delivery details for editing",
    shape_upright: "upright",
    shape_wide: "landscape",
    suggested_legend: "keyframe suggestion",
    keyframe_legend: "keyframe",
    whole_photo: "Whole photo",
    lens_word: "Lens",
    lens_states: [
        "corrected by the camera",
        "corrected (lens profile)",
        "no correction known",
    ],
    lens_db_title: "Download lens profiles?",
    lens_db_offer: "Straight lines stay straight – also with lenses whose photos bring no correction of their own. Recommended, free, about {mb} MB; downloaded only when you click. (Free lens database lensfun, licence CC BY-SA 3.0, used by LightCraft too.)",
    lens_db_download: "Download",
    lens_db_not_now: "Not now",
    lens_db_later: "Download lens profiles …",
    lens_db_loading: "Downloading lens profiles …",
    lens_db_done: "Lens profiles downloaded: projects you open now are developed with lens correction.",
    lens_db_failed: "The lens profiles could not be downloaded",
    keyframes_taken: [
        "One edited keyframe taken from your XMP file (LightCraft or another raw editor).",
        "{n} edited keyframes taken from your XMP files (LightCraft or another raw editor).",
    ],
    keyframes_taken_suggested: [
        "One edited keyframe taken from your XMP file (LightCraft or another raw editor). The suggestions are optional: the video works without them.",
        "{n} edited keyframes taken from your XMP files (LightCraft or another raw editor). The suggestions are optional: the video works without them.",
    ],
    hold_blacks_tip: "A brightened night frame lifts its blacks too and looks flat. This keeps the darkest parts dark while mid-tones and highlights still get brighter.",
    keep_light: "Keep the change of light",
    stabilize: "Remove camera shake",
    stabilize_detail: "For shots in wind or on soft ground.",
    dust: "Remove sensor dust",
    dust_detail: "Finds dark spots in the same place in every frame.",
    dust_seen: [
        "The photos show one spot always in the same place, most likely dust on the sensor: turn on “Remove sensor dust”.",
        "The photos show {n} spots always in the same place, most likely dust on the sensor: turn on “Remove sensor dust”.",
    ],
    dust_turn_on: "Turn on",
    dust_clear: "Only spots that are plain to see",
    dust_clear_tip: "Leaves spots that hardly show in the video or could belong to the scene.",
    smooth_motion: "Smooth motion",
    smooth_motion_detail: "Blends neighbouring frames – clouds and cars look softer.",
    denoise: "Remove noise",
    denoise_detail: "Averages still parts over several frames. Good for night.",
    auto_folder: "Choose a folder …",
    auto_title: "Automatic",
    auto_card: "Make the video automatically",
    auto_card_hint: "Choose a folder, Lapsewerk does the rest. At the end a finished video lies beside your photos.",
    auto_button: "Automatic",
    auto_button_tip: "Lapsewerk measures, evens out and writes the video without further questions. You can change everything afterwards.",
    auto_working: "Your video is being made",
    auto_working_hint: "There is nothing to do. Your photos are not changed.",
    auto_choose: "Which series should the video show?",
    auto_stage_open: "Reading the photos",
    auto_stage_measure: "Measuring the brightness",
    auto_stage_correct: "Evening out flicker and checking",
    auto_stage_write: "Writing the video",
    auto_stop: "Stop",
    auto_done: "Your video is ready",
    auto_chosen: "What was chosen",
    auto_series: "Series",
    auto_day: "Taken by day",
    auto_night: "Night or dusk",
    auto_changing: "Change between day and night",
    auto_own: "with the settings of your project",
    auto_photos: "Photos",
    auto_left_out: "{n}, of them {k} at the ends left out (test shots)",
    auto_format: "Format",
    auto_light: "Brightness",
    auto_light_even: "Flicker evened out",
    auto_light_keep: "Flicker evened out, the night stays a little darker than the day",
    auto_sharp: "Sharpness",
    auto_sharp_on: "lightly sharpened",
    auto_sharp_fade: "lightly sharpened by day, less by night",
    auto_sharp_off: "not sharpened, so stars and lights stay clean",
    auto_look: "Look",
    auto_look_base: "natural (the basic look of Lapsewerk)",
    auto_look_lively: "lively: more depth and colour, to suit the light of the scene",
    auto_natural: "Natural look",
    auto_natural_tip: "Makes the video once more without the lively look. The finished video stays where it is.",
    auto_lively_tip: "Makes the video once more with more depth and colour. The finished video stays where it is.",
    lively: "Lively look",
    lively_detail: "More depth and colour, to suit the light of the scene. Sky and land are adjusted separately. Applies while no photo is edited by hand; you see it in the preview (step 5) and in the video.",
    auto_look_yours: "from the photos you edited",
    auto_file: "File",
    auto_file_new: "{name} (the earlier video is kept)",
    auto_hints: "There are hints about this series. You find them in step 2.",
    auto_hints_show: "See the hints",
    auto_sharp_own: "sharpened, strength {a}",
    auto_sharp_own_fade: "sharpened, strength {a}, less by night",
    auto_sharp_none: "not sharpened",
    auto_more: "Also",
    auto_more_steady: "camera shake removed",
    auto_more_disc: "sun or moon held still",
    auto_more_dust: "dust spots removed",
    auto_more_noise: "noise removed",
    auto_replaced: "Replaced",
    auto_replaced_which: "photo {n}: made anew from the photos beside it, because it was much brighter (a flash or headlights)",
    auto_keep_photos: "Keep my photos",
    auto_keep_photos_tip: "Makes the video once more without replacing photos. The finished video stays where it is.",
    auto_dust: "Sensor dust",
    auto_dust_gone: ["1 dust spot removed", "{n} dust spots removed"],
    auto_keep_dust: "Leave the dust in",
    auto_keep_dust_tip: "Makes the video once more without removing spots. The finished video stays where it is.",
    auto_short: "The video is only {s} seconds long. It gets longer with more photos or with fewer frames per second (step 6).",
    auto_play: "Watch the video",
    auto_edit: "Change something",
    auto_edit_tip: "Opens the series in the normal steps. The finished video stays where it is.",
    auto_home: "To the overview",
    also_title: "Further formats in the same go",
    also_detail: "Wide for YouTube and upright for phones, for example. The photos are read only once, which saves time. Everything else (look, brightness, smoothing) goes for all formats.",
    also_add: "+ Format",
    also_shapes: ["Wide 16:9", "Upright 9:16", "Square 1:1", "Upright 4:5"],
    also_remove: "Remove",
    also_drag: "Drag to move the crop",
    also_across: "Crop left – right",
    also_down: "Crop top – bottom",
    also_moves: "The camera move from step 4 applies here too.",
    flaw_fogged: "Lens fogged up? The photos slowly get softer and flatter (still on trial).",
    flaw_focus: "Focus slipped? From here on the photos stay softer.",
    flaw_knocked: "Tripod knocked? From here on the picture lies in another place.",
    flaw_blurred: "Blurred single photos (wind, a touch): {n}",
    flaw_tip: "Only a hint, nothing is changed. Look at the photo at full size. A single blurred photo can be replaced in step 5 with “Replace this frame”; a picture that moved is often set right by “Remove camera shake” in step 4.",
    close: "Close",
    meteors: "Shooting stars",
    meteors_detail: "Looks through the night photos for short trails of light seen in one photo only. The video does not change.",
    meteors_search: "Look for shooting stars",
    meteors_again: "Look again",
    meteors_list: "Show the list",
    meteors_wait: "Works once the brightness is measured and nothing else runs.",
    meteors_found: "{n} possible shooting stars found, {k} of them likely.",
    meteors_none: "No shooting stars found.",
    meteors_no_sky: "No sky found: nothing was looked for.",
    meteors_not_dark: "The sky is not dark enough in any photo: nothing was looked for.",
    meteors_note: "Nobody can tell for sure: a satellite that flashes for a moment looks the same. Aircraft and satellites seen in several photos are already sorted out.",
    meteors_all: "Choose all",
    meteors_none_chosen: "Choose none",
    meteors_chosen: "{n} chosen",
    meteor_likely: "likely",
    meteor_possible: "possible",
    meteor_unsure: "unsure",
    meteor_toggle: "A click chooses it or not. The picture is brightened.",
    meteor_show: "Show the photo",
    meteor_picture: "Composite picture (put together of several photos)",
    meteor_picture_detail: "Puts the chosen shooting stars on one photo of the series. They were never in the sky at the same time: please say so when you show it. The file says it too.",
    meteor_base: "On frame",
    meteor_follow: "Follow the turning sky",
    meteor_follow_tip: "On: each shooting star is among the same stars as in its photo. In a meteor shower they then all point away from the same place. Off: each stays where it was in the picture.",
    meteor_make: "Make the composite",
    meteor_made: "Composite picture done.",
    meteor_done: "Composite of {n} possible shooting stars: {file}, with a JPEG beside it.",
    meteor_outside: "{n} are outside or behind the land.",
    meteor_lost: "{n} are missing: too few stars were seen in between.",
    meteor_reveal: "Show in folder",
    meteor_file: "shooting_stars_composite",
    group_steady: "A steady, clean picture",
    group_motion: "Motion and fades",
    group_night: "Sky and night",
    denoise_stars: "Starry sky: follow the stars",
    denoise_stars_tip: "The sky turns a little from frame to frame. With this the frames are laid star on star before they are averaged.",
    denoise_stars_on: "The sky is averaged star on star: less noise, and faint stars stay. The export takes longer. Where too few stars are seen (clouds, twilight) the sky is left as it is; which frames that is, step 6 says after the export.",
    denoise_stars_off: "For a starry sky better with \"follow the stars\": faint stars get paler without it.",
    light_trails: "Remove aircraft and satellites",
    light_trails_detail: "Takes light trails out of the night sky. Only the trail itself is replaced, from the frames before and after.",
    single_trails: "Trails seen in one frame only, too",
    single_trails_tip: "Aircraft and satellites mostly cross several frames. A trail in one frame only may be a meteor.",
    single_trails_go: "Mind: meteors go too.",
    single_trails_stay: "Meteors nearly always stay: a trail in one frame only is not touched. After the export, step 6 names the frames changed; for the queue they are under the finished job.",
    birds: "Remove birds and insects",
    birds_detail: "Takes small dark things out of the bright sky that are in that place in one frame only. Still on trial.",
    birds_only_sky: "Only in the open sky. In front of cloud edges, trees and houses everything stays as it is. After the export, step 6 names the frames changed; for the queue they are under the finished job.",
    fade: "Fade in and out",
    fade_detail: "The video comes out of black or ends in black.",
    fade_in: "Fade in",
    fade_out: "Fade out",
    film_title: "One film of several series",
    film_hint: "These series play one after the other in one film. Each keeps its own settings, as they were when you added it.",
    film_series: "Series",
    film_earlier: "Earlier",
    film_later: "Later",
    film_between: "Between the series:",
    film_cut: "hard cut",
    film_soft: "soft transition",
    film_name: "Name:",
    film_length: "About {s} s long → {out}",
    film_first_rules: "Size, frame rate, format and HDR count for the whole film and come from the first series. A film like this cannot be resumed: it is made in one go.",
    film_make: "Add film to queue",
    film_two: "A film needs at least two series. Open the next one and add it here in step 6.",
    film_clear: "Clear list",
    film_add: "Add to a film of several series",
    film_add_tip: "Several series one after the other in one film: add each of them here, then start the film below.",
    film_added: "Added to the film.",
    film_there: "There is a film of this name already. Give the film another name.",
    series_anyway: "Take all {n} photos anyway",
    series_first: "First take a series on the right. Then you can go on.",
    series_none_yet: "none taken yet",
    series_folder: "Photos in the folder",
    series_count: "Series",
    disc_leave_out: [
        "Leave out the first {a} photos",
        "Leave out the last {b} photos",
        "Leave out the first {a} and the last {b} photos",
    ],
    disc_cut: "The disc is not whole in the photo (cut by its edge, or outside): frame {n}. It is not still there.",
    series_title: "Several series in this folder",
    series_one: "The folder holds a series and single photos. Take the series if only that is to be in the video. The other photos stay where they are: nothing is moved or copied.",
    series_many: "The folder seems to hold {n} series. Take one; each keeps its own settings. The other photos stay where they are: nothing is moved or copied.",
    series_photos: "{n} photos, one every {every}",
    series_take: "Take this series",
    series_taken: "Taken",
    series_all: "Take all of the folder’s photos",
    series_single: "1 photo belongs to no series: {names}",
    series_singles: "{n} photos belong to no series: {names}",
    series_gone: "The photos of the series taken are no longer in the folder. All photos are loaded now.",
    hold_disc: "Hold the sun or the moon still",
    hold_disc_detail: "For eclipses, and for the moon or the sun through a long lens: the disc keeps its place in the video. Still on trial.",
    hold_disc_how: "Lapsewerk looks for the disc in every photo, as a crescent too. Where clouds hide it, its way goes on evenly. The brightness is evened by the disc too, not by the whole picture. The video shows only the part of the photo that its way leaves free. The test video (step 5) and the finished video show it. Still on trial: checked with real photos of the moon, eclipses with made-up pictures only so far.",
    hold_disc_without: "While this is on, these rest: camera shake, camera move, night sky, removing aircraft and birds.",
    night_sky: "Night sky",
    night_sky_detail: "For stars and the Milky Way.",
    light_pollution: "Remove light pollution",
    reduce_stars: "Dim the stars",
    star_trails: "Star trails",
    trails_endless: "endless",
    advanced: "Advanced",
    sky_area: "Sky (upper part)",
    sky_found_later: "(Found in frame {n}, not in the first: check it with a camera move.)",
    sky_found: "Sky found ({p} % of the frame): star trails, stars and light pollution work down to the horizon.",
    sky_found_moving: "Sky found ({p} % of the frame): stars and light pollution work down to the horizon.",
    sky_slider_off: "The \"Sky (upper part)\" slider does not apply then.",
    timecode_srgb: "With a timecode a video mostly goes to an edit or a broadcast, which expect Rec. 709: tick \"Rec. 709\" above.",
    sky_moving: "The camera pans: the sky lies elsewhere in later frames. Star trails therefore form only in the upper part (slider below), so foreground lights leave none – set it above the foreground's highest point.",
    sky_not_found: "No sky found, in later frames either (the land as bright and smooth as the sky?): the upper part set here is used.",
    reference_area: "Measure flicker in",
    whole_frame: "the whole frame",
    upper_part: "the upper part",
    regional: "Regional deflicker (experimental)",
    measure_size: "Measuring size",
    preview_modes: ["Play", "Before / after", "Frame by frame"],
    play: "Play",
    pause: "Pause",
    before: "Before",
    after: "After",
    preview_note: "The preview shows exposure, flicker and day ↔ night. What step 4 turns on for dust, noise and stars acts on export only.",
    compute_preview: "Make the preview",
    format: "Format",
    presets: [
        ("4K ProRes", "Best quality for editing"),
        ("4K HEVC", "Small file to share"),
        ("Full HD HEVC", "For web and mail"),
        ("Upright 4K", "For phones and social media"),
    ],
    preset_landscape: ("Landscape 4K", "Wide: the top and bottom are cut off"),
    presets_frames: [
        ("4K for editing", "Video editing look (Rec. 709)"),
        ("4K", "For screens and the web"),
        ("Full HD", "Smaller frames, done sooner"),
        ("Upright 4K", "For phones and social media"),
    ],
    fps: "Frames per second",
    hdr: "HDR video",
    hdr_detail: "Brighter highlights on HDR screens. Only with an HDR screen and an HDR-capable editor; leave it off for phones, Instagram and ordinary screens (HDR pictures look pale there).",
    hdr_pq: "PQ (HDR10)",
    frame_name: "Frames' name",
    frame_name_tip: "What the frames are called (e.g. SHOT010_v001 → SHOT010_v001_000001.tif). Empty: as the frames in the folder are named already, else after the folder.",
    frame_name_bad: "only A–Z, digits, - _ . (not first)",
    frame_name_refused: "The frames' name can't be used (only A–Z, digits, - _ ., not starting with - or .): change or clear it under \"Advanced\".",
    hdr_hlg: "HLG",
    hdr_pq_detail: "For YouTube, Apple TV and streaming: highlights up to 8 times brighter than ordinary white.",
    hdr_hlg_detail: "For television and broadcast; looks right on SDR screens too (up to 1000 cd/m²).",
    save_as: "Save as",
    change: "Change …",
    export: "Make the video",
    export_done: "Done! Your video is saved.",
    export_done_all: "Done! All formats are saved.",
    export_beside: "Done! Another file named {there} appeared while your video was made. It is kept, your video is {name}.",
    export_again: "Make it again",
    frames_with_gaps: "{n} photos + {gaps} = {all}",
    frames_label: "Frames",
    gap_filled: ["stand-in", "stand-ins"],
    space_short: "Maybe not enough room: up to {need} needed, {free} free{tip}.",
    space_tip_4k: " (Full HD instead of 4K saves three quarters)",
    space_anyway: "Start anyway",
    queue_making: "Being made in the queue …",
    making: "Being made …",
    target_busy_short: "Another export is writing here …",
    measure_result: "Measure result",
    measure_result_tip: "Works the corrections out once more and measures the result with the finished look (curves, contrast, shadows): how much flicker is left, and where. Noise reduction, blending and the work on the sky are not measured with it. Takes about twice as long as the correction.",
    measured_line: "Measured: {v} stops of flicker left frame to frame (visible from about 0.01).",
    measured_calm: "No visible flicker.",
    measured_slight: "Hardly visible flicker.",
    measured_visible: "Visible flicker.",
    measured_left_out: "({n} replaced or inserted frames not counted.)",
    measured_worst_calm: "Roughest stretch: frames {a}–{b} with {v} stops (does not show).",
    measured_wave: "A slow swell or kink around photos {a}–{b}: up to {v} stops (shows from about 0.05).",
    measured_wave_visible: "A visible slow swell.",
    measured_wave_drawn: "Your hand-drawn brightness bends there, as drawn.",
    measured_wave_nodefl: "\"Remove flicker\" is off: switch it on in step 4?",
    measured_wave_look: "Look there: is there a keyframe or a ramp's end?",
    measured_jump_nodefl: "\"Remove flicker\" is off: switch it on in step 4?",
    measured_worst_nodefl: "Roughest stretch: frames {a}–{b} with {v} stops (\"Remove flicker\" is off: switch it on in step 4?).",
    measured_step_head: "Jump between photo {a} and {b}: look there.",
    go_to_photo: "Go to photo {n}",
    to_step4: "Go to step 4",
    measured_spike_head: "Photo {a} stands out: look there.",
    measured_jump_size: "Jump: {v} stops.",
    measured_jump: "A keyframe there, a camera step or something bright such as the moon? Then choose an area to measure without it in step 4.",
    measured_worst: "Roughest stretch: frames {a}–{b} with {v} stops (look at it frame by frame: a keyframe, a camera step or something bright in the picture? An area to measure or stronger smoothing in step 4 may help).",
    verify_button: "Check delivery",
    verify_tip: "Reads every frame and compares it with SHA256SUMS.txt (as \"lapsewerk verify\"): after a copy to a stick or a NAS.",
    verify_ok: "Checked: all {n} frames are complete and undamaged.",
    verify_bad: "{n} file(s) differ: {names}. \"Go on\" makes changed or missing frames again; pictures not in the list are not part of the delivery.",
    verify_bad_other: "{n} file(s) differ: {names}. The frames there were made with other settings than those set now: \"Make the frames\" makes the whole sequence again.",
    verify_changed: "{name}: changed (no longer matches its checksum)",
    verify_cut: "{name}: cut short (much smaller than the other frames)",
    and_more: "… and {n} more",
    verify_missing: "{name}: missing",
    verify_extra: "{name}: extra picture, not in the list (not part of this delivery)",
    target_busy_measuring: "Another export ({who}) holds this folder and is still measuring (no frame yet): wait for it to end. Left over after a crash or restart? Delete the file .lapsewerk-lock in this folder.",
    queue_after: "Queue it to come after (waits, then goes on)",
    queue_after_replace: "Queue it to come after (waits, then replaces the frames)",
    target_beyond: "Frames past the end that are not part of this export: {names}. A new export removes them.",
    target_strangers: "Other pictures in the folder (kept, not part of this delivery): {names}",
    lock_who: "process {pid} {on}, started {since}",
    lock_seen: ", last active {seen}",
    lock_here: "on this computer",
    lock_on: "on {name}",
    target_busy: "Another export ({who}) is writing here now ({n} frames so far): wait for it to end. Left over after a crash or restart? Delete the file .lapsewerk-lock in this folder.",
    space_line: "Takes at most about {need} · {free} free",
    space_tight: "Room may be short: up to {need}, {free} free (an upper estimate: packed frames often need much less, the export can start all the same)",
    space_none: "No extra room needed (the frames there are replaced or continued) · {free} free",
    target_missing: "The destination folder is not there: {folder}. Is the drive plugged in? Otherwise choose another under “Change …”.",
    close_queue_title: "The queue is still rendering",
    close_queue_text: "If you close Lapsewerk now, the running export stops. Next time, it and the waiting ones are back in the queue and start when you say so. A frame sequence can be resumed; a movie starts again.",
    close_queue_keep: "Keep rendering",
    close_queue_quit: "Close anyway",
    no_photos: "There are no photos (JPEG, raw, TIFF or PNG) in this folder: “{folder}”. Choose the folder the pictures are in.",
    one_photo: "There is only one photo in this folder. A time-lapse needs a series: many photos of one scene a few seconds apart (about 250 for 10 s of video).",
    skipped_files: "Damaged and left out: {names}.",
    skipped_mid: "Inside the series their places get blends of the neighbouring frames (Finishing → fill gaps).",
    skipped_edge_one: "One of them was at the start or end of the series: nothing to blend there, the video is 1 frame shorter.",
    skipped_edge_many: "{n} of them were at the start or end of the series: nothing to blend there, the video is {n} frames shorter.",
    skipped_hint: "Damaged photos left out: {names}",
    export_left_out: "Without the damaged photos: {names}",
    coffee_line: "Lapsewerk is free. If it was worth a film to you:",
    coffee_link: "Buy me a coffee",
    export_done_frames: "Done! The frames of your video are saved.",
    colour_red: "red",
    clip_in_frames: "in frames {frames}",
    clip_throughout: "throughout the video",
    colour_green: "green",
    colour_blue: "blue",
    colour_at_zero: "{c} at zero",
    colour_share: "{c}, up to {p} % of the picture",
    export_colour_clip: "Note: {where} a colour is in places (mostly in the sky) so strong that fine shades get lost. Mostly it does not show. If it does: in step 3, lower the saturation of the keyframes nearby a little and export again.",
    frames_to_video: "This is a folder with one picture per video frame. To make a video of it: import the folder as an image sequence in DaVinci Resolve (free), Premiere or Final Cut and export a video. Lapsewerk makes movie files directly on a Mac.",
    proof_done_frames: "Test done (a folder of frames) – to look through; a playable test video is made on a Mac.",
    working_frames: "Making the frames",
    show_in_folder: "Show in folder",
    overwrite_question: "The file exists. Replace it?",
    needs_mac: "Lapsewerk writes movie files on a Mac only. Under “Advanced”, “As a frame sequence” works everywhere.",
    helper_missing: "The video writing helper (lapsewerk-encode) is missing beside Lapsewerk – the program seems incomplete or damaged. Please install Lapsewerk again. Under “Advanced”, “As a frame sequence” works without it.",
};

/// A camera profile's name in words for the app: the short names raw software gives a camera's
/// picture styles (`Camera ST`, `Camera VV2`) spelled out, its own standard profile named without
/// its maker. Names not known stay as they are (the command line always shows them as they are).
#[must_use]
pub fn camera_profile_name(lang: Lang, name: &str) -> String {
    let de = lang == Lang::De;
    let style = |s: &str| -> Option<&'static str> {
        Some(match (s.to_ascii_lowercase().as_str(), de) {
            ("st" | "standard", _) => "Standard",
            ("vv" | "vivid", true) => "Lebhaft",
            ("vv" | "vivid", false) => "Vivid",
            ("vv2" | "vivid 2", true) => "Lebhaft 2",
            ("vv2" | "vivid 2", false) => "Vivid 2",
            ("nt" | "neutral", _) => "Neutral",
            ("pt" | "portrait", true) => "Porträt",
            ("pt" | "portrait", false) => "Portrait",
            ("fl" | "film", _) => "Film",
            ("in", _) => "Instant (IN)",
            ("sh", true) => "Weich-hell (SH)",
            ("sh", false) => "Soft high-key (SH)",
            ("bw" | "b&w" | "black & white" | "black and white" | "monochrome" | "mono", true) => {
                "Schwarzweiß"
            }
            ("bw" | "b&w" | "black & white" | "black and white" | "monochrome" | "mono", false) => {
                "Black & white"
            }
            ("clear", true) => "Klar",
            ("clear", false) => "Clear",
            ("deep", true) => "Tief",
            ("deep", false) => "Deep",
            ("light", true) => "Hell",
            ("light", false) => "Light",
            ("landscape", true) => "Landschaft",
            ("landscape", false) => "Landscape",
            ("sunset", true) => "Sonnenuntergang",
            ("sunset", false) => "Sunset",
            ("night scene" | "night", true) => "Nachtszene",
            ("night scene" | "night", false) => "Night scene",
            ("autumn leaves" | "autumn", true) => "Herbstlaub",
            ("autumn leaves" | "autumn", false) => "Autumn leaves",
            ("sepia", _) => "Sepia",
            ("faithful", true) => "Natürlich",
            ("faithful", false) => "Faithful",
            ("flat", true) => "Flach",
            ("flat", false) => "Flat",
            ("color" | "colour", true) => "Farbe",
            ("color" | "colour", false) => "Colour",
            _ => return None,
        })
    };
    let n = name.trim();
    if let Some(rest) = n.strip_prefix("Camera ") {
        let rest = rest.trim();
        let words = style(rest).map_or_else(|| rest.to_owned(), str::to_owned);
        return format!("{}: {words}", if de { "Kamera" } else { "Camera" });
    }
    // The raw software's own profiles: named for what they are, not for their maker.
    let maker = ["Adobe ", "ADOBE "];
    if let Some(rest) = maker.iter().find_map(|m| n.strip_prefix(m)) {
        let rest = rest.trim();
        if rest.eq_ignore_ascii_case("standard") {
            return if de {
                "Standard-Profil der Raw-Software".to_owned()
            } else {
                "Raw software's standard profile".to_owned()
            };
        }
        // its colour looks (profiles written as XMP on the standard profile): one name for all of them
        let words = style(rest).map_or_else(|| rest.to_owned(), str::to_owned);
        return format!(
            "{}: {words}",
            if de {
                "Farb-Look der Raw-Software"
            } else {
                "Raw software's colour look"
            }
        );
    }
    n.to_owned()
}

/// The profile's own name in a profile file's name ("<make> <model> <profile>.dcp", as raw software
/// names them): from its maker's or "Camera" on, for [`camera_profile_name`]; else the name as it is.
#[must_use]
pub fn profile_name_in_file(stem: &str) -> &str {
    [" Adobe ", " ADOBE ", " Camera "]
        .iter()
        .filter_map(|m| stem.find(m))
        .min()
        .map_or(stem, |i| stem[i..].trim_start())
}

/// The singular (`n` = 1) or plural of a pair, with `{n}` replaced by `n`.
#[must_use]
pub fn counted(pair: [&str; 2], n: usize) -> String {
    let [one, many] = pair;
    with_n(if n == 1 { one } else { many }, n)
}

/// `text` with `{n}` replaced by `n`.
#[must_use]
pub fn with_n(text: &str, n: impl std::fmt::Display) -> String {
    text.replace("{n}", &n.to_string())
}

/// A day as people write it: "12.09.2024", "12 Sep 2024".
#[must_use]
pub fn day(lang: Lang, (y, m, d): (i64, u32, u32)) -> String {
    match lang
        .t()
        .months
        .get((m as usize).wrapping_sub(1))
        .filter(|s| !s.is_empty())
    {
        Some(month) => format!("{d} {month} {y}"),
        None => format!("{d:02}.{m:02}.{y}"),
    }
}

/// When a series was taken (ms, camera clock): "12.09.2024, 20:15 – 04:10".
#[must_use]
pub fn span(lang: Lang, from: i64, to: i64) -> String {
    let time = |ms: i64| {
        let m = ms.div_euclid(60_000).rem_euclid(24 * 60);
        format!("{:02}:{:02}", m / 60, m % 60)
    };
    let date = |ms: i64| day(lang, lapsewerk_core::sequence::day_of(ms));
    // Over one midnight the times say it.
    if to - from < 24 * 3_600_000 {
        format!("{}, {} – {}", date(from), time(from), time(to))
    } else {
        format!("{}, {} – {}, {}", date(from), time(from), date(to), time(to))
    }
}

/// A pause as people say it: "90 Sekunden", "12 Minuten", "3 Stunden 20 Minuten".
#[must_use]
pub fn pause(lang: Lang, ms: i64) -> String {
    let s = ms.max(0) / 1000;
    let de = lang == Lang::De;
    match s {
        ..120 => format!("{s} {}", if de { "Sekunden" } else { "seconds" }),
        120..7200 => format!("{} {}", (s + 30) / 60, if de { "Minuten" } else { "minutes" }),
        _ => {
            let (h, m) = (s / 3600, (s % 3600) / 60);
            let unit = |one: &str, many: &str, n: i64| if n == 1 { one.to_owned() } else { many.to_owned() };
            if de {
                format!("{h} Stunden {m} {}", unit("Minute", "Minuten", m))
            } else {
                format!("{h} hours {m} {}", unit("minute", "minutes", m))
            }
        }
    }
}

/// A number with `decimals` places, with the decimal comma in German.
#[must_use]
pub fn num(lang: Lang, v: f64, decimals: usize) -> String {
    let s = format!("{v:.decimals$}");
    if lang == Lang::De { s.replace('.', ",") } else { s }
}

/// A duration as `m:ss` or `h:mm:ss`.
#[must_use]
pub fn clock(d: std::time::Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// A size in bytes for people, with the language's decimal mark ("12,3 GB").
#[must_use]
pub fn bytes(lang: Lang, n: u64) -> String {
    let s = lapsewerk_video::space::gigabytes(n);
    if lang == Lang::De { s.replace('.', ",") } else { s }
}

/// What differs between a render there and this one ("timecode: there A, here B; keyframe 12
/// edited since …"), in the app's language.
#[must_use]
pub fn differs_words(lang: Lang, why: &str) -> String {
    if lang != Lang::De {
        return why.to_owned();
    }
    const NAMES: [(&str, &str); 19] = [
        ("program", "Lapsewerk-Version"),
        ("frame name", "Name der Bilder"),
        ("size", "Größe"),
        ("frame rate", "Bildrate"),
        ("timecode", "Timecode"),
        ("curve", "Kennlinie"),
        ("frames", "Bilder"),
        ("deflicker", "Deflicker"),
        ("keep light", "Lichtanteil Tag↔Nacht"),
        ("hand-drawn brightness", "Handkurve"),
        ("in-between frames", "Zwischenbilder"),
        ("repairs", "Reparaturen"),
        ("passes", "Durchgänge"),
        ("position", "Ausschnitt"),
        ("hold blacks", "Schwarz halten"),
        ("stabilize", "Stabilisieren"),
        ("camera move", "Kamerafahrt"),
        ("dust", "Sensorstaub"),
        ("regional", "regionaler Deflicker"),
    ];
    why.split("; ")
        .map(|part| {
            if let Some(rest) = part.strip_prefix("keyframe ") {
                let n: String = rest.chars().take_while(char::is_ascii_digit).collect();
                return if rest.contains("edited since") {
                    format!("Keyframe {n} seitdem bearbeitet (App, LightCraft oder von Hand)")
                } else if rest.contains("added since") {
                    format!("Keyframe {n} seitdem hinzugekommen")
                } else if rest.contains("taken away") {
                    format!("Keyframe {n} seitdem entfernt")
                } else {
                    part.to_owned()
                };
            }
            let Some((key, value)) = part.split_once(": ") else {
                return part.to_owned();
            };
            let name = NAMES.iter().find(|(e, _)| *e == key).map_or(key, |(_, d)| d);
            let value = value
                .replacen("there ", "dort ", 1)
                .replacen(", here ", ", hier ", 1)
                .replace("none", "keine")
                .replace("zoom ", "Zoom ")
                .replace(" to ", " auf ")
                .replace(", from ", ", von ")
                .replace(" on", " an")
                .replace(" off", " aus")
                .replace("pan from ", "Schwenk von ")
                .replace("pan ", "Schwenk ")
                .replace(" at Zoom ", " bei Zoom ");
            // A frame rate as "30 Bilder/s" (30000/1001 as 29,97), not "30/1".
            let value = if key == "frame rate" {
                value
                    .split(", ")
                    .map(|side| {
                        let (word, rate) = side.rsplit_once(' ').unwrap_or(("", side));
                        let shown = rate.split_once('/').and_then(|(n, d)| {
                            let (n, d) = (n.parse::<f64>().ok()?, d.parse::<f64>().ok()?);
                            (d > 0.0).then(|| {
                                let r = n / d;
                                if (r - r.round()).abs() < 1e-9 {
                                    format!("{r:.0}")
                                } else {
                                    format!("{r:.3}").trim_end_matches('0').to_owned()
                                }
                            })
                        });
                        match shown {
                            Some(r) => format!("{word} {r} Bilder/s").trim_start().to_owned(),
                            None => side.to_owned(),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            } else if key == "size" {
                // As the format cards write a size: "1080 × 1920".
                value.replace('x', " × ")
            } else {
                value
            };
            // A version keeps its points ("0.4.4").
            if key == "program" {
                return format!("{name}: {value}");
            }
            // Decimal commas: "1.30" is "1,30" here (a digit on both sides of the point).
            let chars: Vec<char> = value.chars().collect();
            let value: String = chars
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    let digits = i > 0
                        && chars.get(i - 1).is_some_and(char::is_ascii_digit)
                        && chars.get(i + 1).is_some_and(char::is_ascii_digit);
                    if *c == '.' && digits { ',' } else { *c }
                })
                .collect();
            format!("{name}: {value}")
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// A reason the command line gave (English) in the app's language: the common ones said plainly,
/// what follows the first colon kept as the detail; anything else as it came.
#[must_use]
pub fn reason(lang: Lang, e: &str) -> String {
    if e.contains("No space left") || e.contains("os error 28") {
        return lang.t().queue_disk_full.to_owned();
    }
    if lang != Lang::De {
        return e.to_owned();
    }
    // Another name than the frames there carry: both named, and the ways out.
    if let Some(rest) = e.split("its frames are named ").nth(1)
        && let Some((there, after)) = rest.split_once("_…, not ")
        && let Some((here, _)) = after.split_once("_…")
    {
        return format!(
            "Die Bilder im Zielordner heißen {there}_…, hier ist „{here}“ angegeben: das Feld „Name der Bilder“ leeren oder „{there}“ eintragen, um sie fortzusetzen oder zu ersetzen; für eine Lieferung „{here}“ einen anderen Ordner wählen"
        );
    }
    // Not enough room: with the figures.
    if let Some((need, free)) = e
        .split_once("needs about ")
        .and_then(|(_, r)| r.split_once(" and "))
        .and_then(|(need, r)| Some((need, r.split_once(" is free")?.0)))
    {
        return format!(
            "Zu wenig Platz am Ziel: der Export braucht etwa {need}, frei sind {free}. Platz schaffen und erneut starten (fertige Bilder bleiben) oder ein anderes Ziel wählen"
        );
    }
    if e.contains("rendered with other settings (") {
        let why = [
            ("another size or curve", "andere Größe oder Kennlinie"),
            (
                "another frame rate, timecode, look, keyframes, repairs or program",
                "andere Bildrate, Timecode, Look, Keyframes, Reparaturen oder Programm",
            ),
            (
                "another frame rate, timecode, look, keyframes or repairs",
                "andere Bildrate, Timecode, Look, Keyframes oder Reparaturen",
            ),
            (
                "other corrections",
                "anderer Ausgleich (Flackern, Tag ↔ Nacht oder Helligkeit)",
            ),
            (
                "settings file is missing",
                "die Einstellungsdatei dort fehlt oder ist unlesbar",
            ),
        ]
        .iter()
        .find(|(k, _)| e.contains(k))
        .map_or("andere Einstellungen", |(_, de)| de);
        // The values, when the message names them ("there 1920x1080 Srgb, here 1280x720 Srgb").
        let values = e
            .split_once("there ")
            .or_else(|| e.split_once("there: "))
            .and_then(|(_, r)| r.split_once("): ").map(|(v, _)| v))
            .map(|v| {
                format!(
                    "; dort {}",
                    v.trim_start_matches(": ")
                        .replace(", here ", ", hier ")
                        .replace("timecode", "Timecode")
                )
            })
            .unwrap_or_default();
        return format!(
            "Die Bilder dort wurden mit anderen Einstellungen erstellt ({why}{values}): „Neu rendern (ersetzt)“ statt fortsetzen"
        );
    }
    if let Some((_, frames)) = e.split_once("frames of another shape than ")
        && let Some((_, list)) = frames.split_once("): ")
    {
        let list = list
            .split(';')
            .next()
            .unwrap_or_default()
            .replace("frame ", "Bild ");
        return format!(
            "Fotos in einem anderen Format (hochkant und quer gemischt oder anders zugeschnitten): {list}. In LightCraft gleich zuschneiden oder diese Fotos aus dem Ordner nehmen"
        );
    }
    // Another render holds the folder: who, since when.
    if let Some((_, rest)) = e.split_once("another render (process ")
        && let Some((who, _)) = rest.split_once(") is writing")
    {
        let who = who
            .replace(" on this computer", " auf diesem Rechner")
            .replace(", since ", ", gestartet ")
            .replacen(" on ", " auf ", 1);
        return format!(
            "Ein anderer Export (Prozess {who}) schreibt gerade in diesen Ordner: warten, bis er fertig ist, oder ihn beenden. Liegt er nach einem Absturz oder Neustart nur noch da: die versteckte Datei .lapsewerk-lock dort löschen"
        );
    }
    let known: [(&str, &str); 29] = [
        (
            "holds Lapsewerk's frames named",
            "Im Zielordner liegen Lapsewerk-Bilder unter einem anderen Namen (Ordner umbenannt oder mit --name erstellt?): mit diesem Namen fortsetzen; zum Ersetzen diese Bilder erst aus dem Ordner verschieben; oder einen anderen Ordner wählen",
        ),
        (
            "its frames are named",
            "Die Bilder im Zielordner tragen einen anderen Namen als hier angegeben: mit ihrem Namen fortsetzen oder ersetzen; für eine Lieferung unter dem neuen Namen einen anderen Ordner wählen",
        ),
        (
            "holds a folder named",
            "Im Zielordner liegt ein Ordner mit dem Namen einer Lieferdatei (INFO.txt, HDR10.txt oder SHA256SUMS.txt): umbenennen oder verschieben",
        ),
        (
            "could not be taken",
            "Der Zielordner ließ sich nicht für diesen Export reservieren (.lapsewerk-lock): Schreibrechte prüfen oder einen anderen Ordner wählen",
        ),
        (
            "Operation not supported",
            "Der Datenträger am Ziel kann das nicht (z. B. eine Netzfreigabe oder ein Stick mit altem Dateisystem): einen anderen Ordner wählen",
        ),
        (
            "File exists",
            "Am Ziel liegt schon etwas, das kein Ordner für Bilder ist: ein anderes Ziel wählen",
        ),
        (
            "another render is starting",
            "Ein anderer Export beginnt gerade, in diesen Ordner zu schreiben: warten, bis er fertig ist",
        ),
        (
            "is a file, not a folder",
            "Am Ziel liegt eine Datei, kein Ordner: einen Ordner für die Bilder wählen",
        ),
        (
            "is not beside the app",
            "Die Warteschlange braucht das Programm „lapsewerk“ im selben Ordner wie die App: es dorthin legen (es gehört zur Installation)",
        ),
        (
            "system or home folder",
            "Das Ziel ist ein Systemordner oder dein Benutzerordner selbst: für die Bilder einen eigenen Ordner wählen",
        ),
        (
            "No such file or directory",
            "Ordner oder Datei nicht gefunden (Karte oder Platte nicht angeschlossen, verschoben oder umbenannt?)",
        ),
        (
            "another render (process",
            "Ein anderer Export schreibt gerade in diesen Ordner (aus der Warteschlange oder einem Terminal): warten, bis er fertig ist, oder ihn beenden. Nach einem Neustart ist das ein Überbleibsel: die versteckte Datei .lapsewerk-lock dort löschen",
        ),
        (
            "resuming works without",
            "Fortsetzen geht nicht mit Zwischenbildern, Entrauschen, Bewegungsunschärfe oder Sternbearbeitung (sie brauchen die Nachbarbilder): „Neu rendern (ersetzt)“",
        ),
        (
            "drive that is not mounted",
            "Das Ziel sieht aus wie eine nicht angeschlossene Platte (ein leerer Ordner auf der Systemplatte): Platte anschließen oder ein anderes Ziel wählen",
        ),
        (
            "series' photos or pictures not made by Lapsewerk",
            "Im Zielordner liegen die Fotos einer Serie oder Bilder, die Lapsewerk nicht gemacht hat: für die Bilder einen eigenen Ordner wählen",
        ),
        (
            "Operation not permitted",
            "Keine Schreibrechte im Zielordner: einen anderen Ordner wählen",
        ),
        (
            "is the photo folder itself",
            "Das Ziel ist der Fotoordner selbst: für die Bilder einen eigenen Ordner wählen (darin oder woanders)",
        ),
        (
            "is one of the photos",
            "Das Ziel ist eines der Fotos: ein anderes Ziel wählen",
        ),
        (
            "did not make there",
            "Im Zielordner liegen Dateien, die wie Bilder heißen, aber nicht von Lapsewerk dort erstellt wurden: sie bleiben, wie sie sind; einen leeren Ordner wählen",
        ),
        ("output path is empty", "Kein Ziel angegeben"),
        (
            "Permission denied",
            "Keine Schreibrechte im Zielordner: einen anderen Ordner wählen",
        ),
        (
            "Read-only file system",
            "Der Zielordner liegt auf einem schreibgeschützten Datenträger: einen anderen wählen",
        ),
        (
            "not a photo LightCraft can read",
            "Kein Foto, das Lapsewerk lesen kann",
        ),
        (
            "another file format",
            "Die Bilder dort haben ein anderes Dateiformat: mit „Neu rendern (ersetzt)“ ersetzen",
        ),
        (
            "is free there",
            "Zu wenig Platz am Ziel für den Export: Platz schaffen oder ein anderes Ziel wählen",
        ),
        (
            "rendered with other settings",
            "Die Bilder dort wurden mit anderen Einstellungen erstellt: „Neu rendern (ersetzt)“ statt fortsetzen",
        ),
        (
            "no light measurement",
            "HDR-Lichtwerte der vorhandenen Bilder fehlen: „Neu rendern (ersetzt)“ statt fortsetzen",
        ),
        (
            "is not there",
            "Der Zielordner ist nicht da (Platte nicht angeschlossen?)",
        ),
        (
            "frames already",
            "Im Zielordner liegen schon Bilder: fortsetzen oder neu erstellen",
        ),
    ];
    known
        .iter()
        .find(|(k, _)| e.contains(k))
        .map_or_else(|| e.to_owned(), |(_, de)| (*de).to_owned())
}

/// Where a thank-you goes (PayPal.me): shown after a finished export and in the help.
pub const COFFEE_URL: &str = "https://paypal.me/TimKramarczyk";

/// A line of the export's log about what was taken out of the sky, in the app's words; none for
/// every other line.
pub fn export_note(lang: Lang, line: &str) -> Option<String> {
    let de = lang == Lang::De;
    let first = |s: &str| s.split_whitespace().next().unwrap_or("0").to_owned();
    let frames = |s: &str| -> String {
        s.split_once("video frame(s): ")
            .and_then(|(_, l)| l.split_once(" (from 1)"))
            .map_or(String::new(), |(l, _)| l.to_owned())
    };
    if let Some(rest) = line.strip_prefix("light trails:") {
        let (n, list) = (first(rest), frames(rest));
        return Some(
            match (rest.trim_start().starts_with("none"), rest.contains("left in")) {
                (true, _) if de => "Flugzeuge und Satelliten: keine Lichtspuren gefunden.".to_owned(),
                (true, _) => "Aircraft and satellites: no light trails found.".to_owned(),
                (_, true) if de => {
                    format!(
                        "Stehen gelassen, weil nur in einem Bild zu sehen (vielleicht Sternschnuppen): {n}, in Bild {list}."
                    )
                }
                (_, true) => {
                    format!("Left in, as seen in one frame only (possibly meteors): {n}, in frame {list}.")
                }
                _ if de => format!("Lichtspuren entfernt: {n}, in Bild {list}."),
                _ => format!("Light trails removed: {n}, in frame {list}."),
            },
        );
    }
    if let Some(rest) = line.strip_prefix("night sky:") {
        // "noise averaged along the stars in 40 frame(s), …; too few stars (…) in video frame(s) 3-9 (from 1); …"
        let left = rest
            .split_once("in video frame(s) ")
            .and_then(|(_, l)| l.split_once(" (from 1)"))
            .map(|(l, _)| l);
        let n = rest.split_once("along the stars in ").map(|(_, r)| first(r));
        return match (n, left, rest.contains("no sky found")) {
            (_, _, true) if de => Some(
                "Kein Himmel gefunden: Den Sternen wurde nicht gefolgt, nur Stehendes ist entrauscht.".to_owned(),
            ),
            (_, _, true) => {
                Some("No sky found: the stars were not followed, only what stands still lost its noise.".to_owned())
            }
            (Some(n), None, _) if de => Some(format!("Himmel entrauscht, Stern auf Stern: {n} Bilder.")),
            (Some(n), None, _) => Some(format!("Noise taken out of the sky, star on star: {n} frames.")),
            (Some(n), Some(l), _) if de => Some(format!(
                "Himmel entrauscht, Stern auf Stern: {n} Bilder. Zu wenige Sterne (Wolken, Dämmerung), dort blieb der Himmel, wie er ist: Bild {l}."
            )),
            (Some(n), Some(l), _) => Some(format!(
                "Noise taken out of the sky, star on star: {n} frames. Too few stars (clouds, twilight), the sky left as it is there: frame {l}."
            )),
            (None, ..) if rest.contains("too few stars") => Some(
                if de {
                    "Zu wenige Sterne zu sehen (Wolken, Dämmerung oder Tag): Der Himmel wurde nicht entrauscht."
                } else {
                    "Too few stars to be seen (clouds, twilight or day): no noise was taken out of the sky."
                }
                .to_owned(),
            ),
            _ => None,
        };
    }
    if let Some(rest) = line.strip_prefix("birds:") {
        let (n, list) = (first(rest), frames(rest));
        return Some(match rest.trim_start().starts_with("none") {
            true if de => "Vögel und Insekten: keine gefunden.".to_owned(),
            true => "Birds and insects: none found.".to_owned(),
            false if de => format!("Vögel und Insekten entfernt: {n}, in Bild {list}."),
            false => format!("Birds and insects removed: {n}, in frame {list}."),
        });
    }
    if let Some(rest) = line.strip_prefix("hold disc:     found in ") {
        // "57 of 60 frames, 212 px across in the video; 71 % of the photo's width shown"
        let words: Vec<&str> = rest.split_whitespace().collect();
        let at = |k: usize| words.get(k).copied().unwrap_or("?");
        let shown = rest
            .split_once("; ")
            .map_or("?", |(_, s)| s.split_whitespace().next().unwrap_or("?"));
        return Some(if de {
            format!(
                "Sonne oder Mond ruhig gehalten: Scheibe in {} von {} Bildern gefunden. Das Video zeigt {shown} % der Fotobreite.",
                at(0),
                at(2)
            )
        } else {
            format!(
                "Sun or moon held still: the disc found in {} of {} frames. The video shows {shown} % of the photo’s width.",
                at(0),
                at(2)
            )
        });
    }
    if let Some(rest) = line.strip_prefix("hold disc:     the sun is covered whole in ") {
        let known = rest.contains("less its way");
        return Some(
            match (known, de) {
                (true, true) => {
                    "Sonne ganz verdeckt: In diesen Bildern hält Lapsewerk sie über den Rand des Mondes fest."
                }
                (true, false) => "Sun covered whole: in these frames Lapsewerk holds it by the moon’s rim.",
                (false, true) => {
                    "Sonne ganz verdeckt: In diesen Bildern steht der Mond still, nicht die Sonne."
                }
                (false, false) => "Sun covered whole: in these frames the moon stays still, not the sun.",
            }
            .to_owned(),
        );
    }
    if let Some(rest) = line.strip_prefix("hold disc:     stands at ") {
        // "23 % from the left and 50 % from the top of the video (not at … as --position asks: …)"
        let mut shares = rest
            .split_whitespace()
            .filter(|w| w.chars().all(|c| c.is_ascii_digit()));
        let (x, y) = (shares.next().unwrap_or("?"), shares.next().unwrap_or("?"));
        let moved = rest.contains("--position");
        return Some(match (moved, de) {
            (true, true) => format!(
                "Die Scheibe steht bei {x} % von links und {y} % von oben, nicht an der gewünschten Stelle: Ihr Weg kommt dem Fotorand zu nah."
            ),
            (true, false) => format!(
                "The disc stands {x} % from the left and {y} % from the top, not where asked for: its way comes too near the photo’s edge."
            ),
            (false, true) => format!("Die Scheibe steht bei {x} % von links und {y} % von oben."),
            (false, false) => format!("The disc stands {x} % from the left and {y} % from the top."),
        });
    }
    let list = |rest: &str| -> String {
        rest.split_once('[')
            .and_then(|(_, l)| l.split_once(']'))
            .map_or_else(String::new, |(l, _)| l.to_owned())
    };
    if let Some(rest) = line.strip_prefix("hold disc:     not found for sure in ") {
        return Some(if de {
            format!(
                "Scheibe nicht sicher gefunden (Wolken davor oder überstrahlt), ihr Weg wurde überbrückt: {} Bilder ({}).",
                first(rest),
                list(rest)
            )
        } else {
            format!(
                "Disc not found for sure (clouds before it, or burnt out), its way bridged: {} frames ({}).",
                first(rest),
                list(rest)
            )
        });
    }
    if let Some(rest) = line.strip_prefix("warning:       the disc is not whole in the photo in ") {
        let ends = rest.contains("--skip-");
        return Some(match (de, ends) {
            (true, _) => format!(
                "Die Scheibe ist nicht ganz im Foto, vom Rand angeschnitten oder außerhalb: Bild {}.{}",
                list(rest),
                if ends {
                    " Besser weglassen: Der Knopf dafür steht in Schritt 4 unter „Sonne oder Mond ruhig halten“."
                } else {
                    ""
                }
            ),
            (false, _) => format!(
                "The disc is not whole in the photo, cut by its edge or outside: frame {}.{}",
                list(rest),
                if ends {
                    " Better left out: the button for it is in step 4, under “Hold the sun or the moon still”."
                } else {
                    ""
                }
            ),
        });
    }
    if line.starts_with("hold disc:     its own brightness is evened") {
        let burnt = line.contains("burnt out in");
        return burnt.then(|| {
            if de {
                format!(
                    "Die Scheibe ist in Bild {} überstrahlt: Dort kann sie weiter heller aussehen.",
                    list(line)
                )
            } else {
                format!(
                    "The disc is burnt out in frame {}: it can still look brighter there.",
                    list(line)
                )
            }
        });
    }
    if line.starts_with("warning:       the disc is burnt out in ") {
        return Some(if de {
            "Die Scheibe ist in den meisten Bildern überstrahlt: Geglättet wird die Helligkeit des ganzen Bildes, die Scheibe selbst kann flackern."
                .to_owned()
        } else {
            "The disc is burnt out in most frames: the whole picture’s brightness is evened, the disc itself can flicker."
                .to_owned()
        });
    }
    if let Some(rest) = line.strip_prefix("note:          the part of the photo shown has ") {
        // "812 pixels across for the video's 1920: a smaller video would be as sharp"
        let n = first(rest);
        return Some(if de {
            format!(
                "Der gezeigte Teil des Fotos ist nur {n} Pixel breit, weniger als das Video: Eine kleinere Größe wäre genauso scharf."
            )
        } else {
            format!(
                "The part of the photo shown is only {n} pixels across, fewer than the video: a smaller size would be as sharp."
            )
        });
    }
    if line.starts_with("warning:       no sun or moon found to hold still") {
        return Some(if de {
            "Keine Sonne und kein Mond gefunden: Das Video ist wie ohne „ruhig halten“.".to_owned()
        } else {
            "No sun or moon found: the video is as without holding it still.".to_owned()
        });
    }
    if line.starts_with("warning:       the disc crosses too much of the photo") {
        return Some(if de {
            format!(
                "Die Scheibe wandert zu weit durchs Foto: In Bild {} bleibt sie nicht ganz ruhig.",
                list(line)
            )
        } else {
            format!(
                "The disc crosses too much of the photo: in frame {} it is not held quite still.",
                list(line)
            )
        });
    }
    if line.starts_with("sky clean-up:  no sky") {
        return Some(if de {
            "Kein Himmel gefunden: Flugzeuge, Satelliten und Vögel sind noch im Film.".to_owned()
        } else {
            "No sky found: aircraft, satellites and birds are still in the video.".to_owned()
        });
    }
    None
}

/// Frames (from 0) counted from 1, neighbours in runs: "3, 7-9, 12"; at most eight, then "…".
#[must_use]
pub fn frames_list(frames: &[usize]) -> String {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for f in frames.iter().map(|f| f + 1) {
        match runs.last_mut() {
            Some((_, to)) if *to + 1 == f => *to = f,
            _ => runs.push((f, f)),
        }
    }
    let mut words: Vec<String> = runs
        .iter()
        .take(8)
        .map(|(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") })
        .collect();
    if runs.len() > 8 {
        words.push("…".into());
    }
    words.join(", ")
}

/// Up to five names, then how many more: "a, b, c, d, e und 2 weitere".
#[must_use]
pub fn names_list(lang: Lang, names: &[String]) -> String {
    let mut s = names.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
    if names.len() > 5 {
        let more = names.len() - 5;
        s.push_str(&match lang {
            Lang::De => format!(" und {more} weitere"),
            _ => format!(" and {more} more"),
        });
    }
    s
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_resume_reason_with_program_is_said_in_german() {
        let r = reason(
            Lang::De,
            "out: its frames were rendered with other settings (another frame rate, timecode, look, keyframes, repairs or program (see `program` in its INFO.txt); there: 25.000 fps): resuming would mix two renders; finish them with that one, or overwrite instead",
        );
        assert!(r.contains("Programm"), "{r}");
    }

    use super::*;

    #[test]
    fn frames_are_listed_in_runs() {
        assert_eq!(frames_list(&[]), "");
        assert_eq!(frames_list(&[2, 6, 7, 8, 11]), "3, 7-9, 12");
        let many: Vec<usize> = (0..40).step_by(2).collect();
        assert!(frames_list(&many).ends_with("15, …"));
    }

    #[test]
    fn camera_profile_names_are_spelled_out_without_a_maker() {
        assert_eq!(camera_profile_name(Lang::De, "Camera ST"), "Kamera: Standard");
        assert_eq!(camera_profile_name(Lang::De, "Camera VV2"), "Kamera: Lebhaft 2");
        assert_eq!(camera_profile_name(Lang::De, "Camera BW"), "Kamera: Schwarzweiß");
        assert_eq!(
            camera_profile_name(Lang::En, "Camera Landscape"),
            "Camera: Landscape"
        );
        assert_eq!(camera_profile_name(Lang::En, "Camera XY"), "Camera: XY");
        // The raw software's own profiles carry its maker's name, which the app does not show.
        let maker = "Adobe";
        let standard = format!("{maker} Standard");
        assert_eq!(
            camera_profile_name(Lang::De, &standard),
            "Standard-Profil der Raw-Software"
        );
        assert_eq!(
            camera_profile_name(Lang::De, &format!("{maker} Color")),
            "Farb-Look der Raw-Software: Farbe"
        );
        assert_eq!(
            camera_profile_name(Lang::De, &format!("{maker} Vivid")),
            "Farb-Look der Raw-Software: Lebhaft"
        );
        for lang in [Lang::De, Lang::En] {
            for n in ["Standard", "Color", "Monochrome", "Something new"] {
                let n = format!("{maker} {n}");
                assert!(!camera_profile_name(lang, &n).contains(maker), "{n}");
            }
        }
        assert_eq!(camera_profile_name(Lang::De, "My own profile"), "My own profile");
        // A missing profile is known by its file's name only: the camera in front goes.
        let file = format!("Sony ZV-E10 {maker} Standard");
        assert_eq!(
            camera_profile_name(Lang::De, profile_name_in_file(&file)),
            "Standard-Profil der Raw-Software"
        );
        assert_eq!(
            camera_profile_name(Lang::En, profile_name_in_file("Sony ILCE-7M4 Camera Vivid")),
            "Camera: Vivid"
        );
        assert_eq!(profile_name_in_file("My own profile"), "My own profile");
    }

    #[test]
    fn what_differs_is_said_in_german() {
        assert_eq!(
            differs_words(
                Lang::De,
                "timecode: there 00:00:59;28, here 01:00:00;00; keyframe 12 edited since (in the app, LightCraft or by hand); hold blacks: there on, here off"
            ),
            "Timecode: dort 00:00:59;28, hier 01:00:00;00; Keyframe 12 seitdem bearbeitet (App, LightCraft oder von Hand); Schwarz halten: dort an, hier aus"
        );
        assert_eq!(
            differs_words(
                Lang::De,
                "camera move: there none, here zoom 1.00 to 1.30, from 0.50,0.50 to 0.40,0.50"
            ),
            "Kamerafahrt: dort keine, hier Zoom 1,00 auf 1,30, von 0,50,0,50 auf 0,40,0,50"
        );
    }

    #[test]
    fn a_frame_rate_is_said_in_frames_a_second() {
        assert_eq!(
            differs_words(Lang::De, "program: there Lapsewerk 0.4.4, here Lapsewerk 0.4.5"),
            "Lapsewerk-Version: dort Lapsewerk 0.4.4, hier Lapsewerk 0.4.5"
        );
        assert_eq!(
            differs_words(Lang::De, "frame rate: there 30/1, here 30000/1001"),
            "Bildrate: dort 30 Bilder/s, hier 29,97 Bilder/s"
        );
    }

    #[test]
    fn another_frames_name_is_said_with_both_names() {
        let e =
            "out: its frames are named A1_…, not SHOT_…: give --name A1 to go on with them or replace them";
        let de = reason(Lang::De, e);
        assert!(de.contains("A1_…") && de.contains("„SHOT“"), "{de}");
    }

    #[test]
    fn command_line_reasons_are_said_in_german() {
        assert!(
            reason(Lang::De, "write failed: No space left on device (os error 28)")
                .starts_with("Datenträger voll")
        );
        assert!(
            reason(Lang::De, "out: its frames were rendered with other settings (…)")
                .contains("anderen Einstellungen")
        );
        assert_eq!(reason(Lang::De, "something new"), "something new");
        let r = reason(
            Lang::De,
            "out: its frames were rendered with other settings (another size or curve: there 1920x1080 Srgb, here 1280x720 Srgb): resuming would mix two renders; resume with the settings (and program) there, or overwrite instead",
        );
        assert!(r.contains("dort 1920x1080 Srgb, hier 1280x720 Srgb"), "{r}");
        let r = reason(
            Lang::De,
            "out: another render (process 42 on mac-studio, since 2026-11-07 22:09) is writing into it now: wait",
        );
        assert!(
            r.contains("Prozess 42 auf mac-studio, gestartet 2026-11-07 22:09"),
            "{r}"
        );
        assert!(
            reason(
                Lang::De,
                "/x: the export needs about 249 MB and 126 MB is free there (--no-space-check renders anyway)"
            )
            .contains("braucht etwa 249 MB, frei sind 126 MB")
        );
        assert_eq!(reason(Lang::En, "something new"), "something new");
    }

    #[test]
    fn durations_read_like_clocks() {
        use std::time::Duration;
        assert_eq!(clock(Duration::from_secs(0)), "0:00");
        assert_eq!(clock(Duration::from_secs(75)), "1:15");
        assert_eq!(clock(Duration::from_secs(3725)), "1:02:05");
        assert_eq!(
            with_n(DE.exposure_steps_detail, 3),
            "3 gefunden, alle werden ausgeglichen"
        );
        assert_eq!(num(Lang::De, 5.62, 1), "5,6");
        assert_eq!(num(Lang::En, 5.62, 1), "5.6");
    }
}
