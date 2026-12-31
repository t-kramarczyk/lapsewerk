//! `lapsewerk auto FOLDER`: a finished video without a question, as the app's one click makes it.
//!
//! It is a render with the app's own defaults; what depends on the series is chosen after its analysis
//! ([`lapsewerk_studio::auto`]). A folder worked on in the app is rendered with its project's settings.
//! Nothing there is changed or replaced: no keyframe (those following edited ones do so in memory only), no
//! project, no earlier video.

use std::path::{Path, PathBuf};

/// The folder beside the photos the app exports into.
const EXPORT_DIR: &str = "Lapsewerk-Export";

/// Runs it.
///
/// # Errors
/// As a render; or the folder holds several series and none is named.
pub fn run(rest: &[String]) -> Result<(), String> {
    let at = rest
        .iter()
        .position(|a| !a.starts_with("--"))
        .filter(|&i| i == 0)
        .ok_or("auto needs the folder first: lapsewerk auto FOLDER [--series N]")?;
    let folder = rest.get(at).cloned().unwrap_or_default();
    let given: Vec<String> = rest.iter().skip(1).cloned().collect();
    let has = |name: &str| given.iter().any(|a| a == name);
    let path = super::plain_path(Path::new(&folder));
    let app = lapsewerk_develop::project::Project::load(&path)
        .map_err(|e| e.to_string())?
        .and_then(|p| p.app);
    let worked_on = lapsewerk_studio::auto::worked_on(app.as_ref());
    let own = !has("--series") && worked_on;
    if worked_on && !own {
        println!(
            "auto:          this folder has a project; its settings are not used for a series named with --series (leave --series out to use them)"
        );
    }
    let mut args = if own {
        println!(
            "auto:          this folder has a project: rendered with its settings, nothing in it is changed (--series N, or a folder of its own, starts afresh)"
        );
        let mut project = vec!["render".to_owned(), folder.clone(), "--from-project".to_owned()];
        project.extend(given.iter().cloned());
        super::from_project(project)?.into_iter().skip(1).collect()
    } else {
        fresh(&path, &folder, &given)?
    };
    if !has("--out") {
        free_outputs(&mut args);
    }
    let mut parsed = super::parse(&args, true)?;
    // The usual folder beside the photos is made, as in the app; one elsewhere has to be there.
    if let Some(dir) = parsed.render.as_ref().and_then(|r| r.out.parent())
        && dir.ends_with(EXPORT_DIR)
        && dir.parent().is_some_and(Path::is_dir)
    {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    parsed.auto = Some(super::Auto {
        own,
        sharpen_given: has("--sharpen"),
        dust_given: ["--dust", "--clear-dust", "--no-dust"].into_iter().any(has),
        lively_given: ["--lively", "--no-lively"].into_iter().any(has),
    });
    super::camera_profile_chosen(parsed)?.map_or(Ok(()), |a| super::run(&a, None))
}

/// The options of a folder nobody has set anything for, those `given` after them (which win).
fn fresh(path: &Path, folder: &str, given: &[String]) -> Result<Vec<String>, String> {
    let all = super::frame_files(path)?;
    let series = given
        .iter()
        .position(|a| a == "--series")
        .and_then(|i| given.get(i + 1));
    let name = path
        .file_name()
        .map_or_else(|| "film".to_owned(), |n| n.to_string_lossy().into_owned());
    let (files, name) = match series {
        Some(which) => {
            let s = lapsewerk_studio::series::pick(&all, which)?;
            let first = s.key();
            let stem = Path::new(&first)
                .file_stem()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            (s.files, format!("{name}-{stem}"))
        }
        None => {
            let p = lapsewerk_studio::series::propose(&all);
            if p.ask && p.series.len() > 1 {
                super::series(&[folder.to_owned()])?;
                return Err(format!(
                    "the folder holds {} series: say which one, such as lapsewerk auto {folder:?} --series 1",
                    p.series.len()
                ));
            }
            (all, name)
        }
    };
    let mut args = vec![folder.to_owned()];
    let mut put = |words: &[&str]| args.extend(words.iter().map(|w| (*w).to_owned()));
    // As the app leaves them out: photos of another shoot, and test shots at the ends.
    let shots = lapsewerk_develop::shots(&files);
    let (foreign, mixed) = lapsewerk_studio::foreign::find_all_in(&files, &shots);
    let own = lapsewerk_studio::foreign::without(&files, &foreign, lapsewerk_studio::SkipForeign::Auto);
    let seq = lapsewerk_develop::Sequence::open(&own).map_err(|e| e.to_string())?;
    let strange: Vec<usize> = seq
        .frames()
        .iter()
        .enumerate()
        .filter(|(_, f)| foreign.iter().chain(&mixed).any(|x| x.path == f.path))
        .map(|(i, _)| i)
        .collect();
    let stray = lapsewerk_core::sequence::stray_ends_besides(seq.frames(), &strange);
    if !given.iter().any(|a| a == "--skip-first" || a == "--skip-last") {
        for (option, n) in [("--skip-first", stray.lead), ("--skip-last", stray.trail)] {
            if n > 0 {
                put(&[option, &n.to_string()]);
            }
        }
    }
    // 4K, or Full HD for photos smaller than that.
    let small = seq.source_size(0).is_some_and(|(w, h)| w.max(h) < 3840);
    put(&[
        "--size",
        if small { "1920x1080" } else { "3840x2160" },
        "--fit-orientation",
        "--fps",
        "25",
        "--deflicker",
        "8",
        "--passes",
        "2",
        "--auto-brightness",
        "--base-look",
        "--fill-gaps",
    ]);
    let gives = |name: &str| given.iter().any(|a| a == name);
    // (HDR and an editing codec have curves of their own.)
    if !gives("--hdr") && !gives("--codec") {
        put(&["--transfer", "srgb"]);
    }
    let out = path.join(EXPORT_DIR).join(name);
    if cfg!(target_os = "macos") && !gives("--sequence") && !gives("--frames") {
        put(&["--codec", "hevc", "--out", &format!("{}.mov", out.display())]);
    } else {
        // Movies are written on a Mac only: frames, as the app does.
        put(&["--sequence", "--out", &out.display().to_string()]);
    }
    args.extend(given.iter().cloned());
    Ok(args)
}

/// Gives every output in `args` a name nothing has yet (`NAME-2.mov` beside `NAME.mov`).
fn free_outputs(args: &mut [String]) {
    let Some(k) = args.iter().rposition(|a| a == "--out").map(|i| i + 1) else {
        return;
    };
    let Some(first) = args.get(k).map(PathBuf::from) else {
        return;
    };
    let stem = |p: &Path| {
        p.file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
    };
    let old = stem(&first);
    // The further formats are named after the first output.
    let renamed = |spec: &str, new: &str| -> Option<(String, PathBuf)> {
        let mut e = lapsewerk_studio::outputs::Extra::parse(spec).ok()?;
        let name = e.out.file_name()?.to_string_lossy().into_owned();
        let name = name
            .strip_prefix(&old)
            .map_or_else(|| format!("{new}-{name}"), |rest| format!("{new}{rest}"));
        e.out.set_file_name(name);
        Some((e.text(), e.out))
    };
    let also: Vec<usize> = args
        .iter()
        .enumerate()
        .filter(|(_, a)| *a == "--also")
        .map(|(i, _)| i + 1)
        .collect();
    let free = lapsewerk_studio::auto::free_name(&first, |p| {
        p.exists()
            || also
                .iter()
                .filter_map(|&i| renamed(args.get(i)?, &stem(p)))
                .any(|(_, out)| out.exists())
    });
    if free == first {
        return;
    }
    let new = stem(&free);
    for i in also {
        if let Some(a) = args.get_mut(i)
            && let Some((text, _)) = renamed(a, &new)
        {
            *a = text;
        }
    }
    if let Some(a) = args.get_mut(k) {
        *a = free.display().to_string();
    }
}
