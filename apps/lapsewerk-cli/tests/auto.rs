//! `lapsewerk auto`: a video without a question, and nothing there is replaced.
#![allow(clippy::unwrap_used)]

use std::process::Command;

/// Dust plain to see goes without asking and is said; `--no-dust` leaves it in.
#[test]
fn dust_plain_to_see_is_removed_and_said() {
    let dir = std::env::temp_dir().join(format!("lapsewerk-auto-dust-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let photos = dir.join("photos");
    std::fs::create_dir_all(&photos).unwrap();
    let (w, h) = (480usize, 320usize);
    for i in 0..8u64 {
        // Clouds drifting over a sky, a dark spot staying.
        let shift = i as f32 * 41.0;
        let rgb: Vec<u8> = (0..w * h * 3)
            .map(|k| {
                let (x, y) = ((k / 3 % w) as f32, (k / 3 / w) as f32);
                let clouds = 6.0 * ((x + shift) / 47.0).sin() * ((y + 0.6 * shift) / 31.0).cos();
                let d = (x - 330.0).hypot(y - 200.0) / 6.0;
                ((130.0 + clouds) * (1.0 - 0.14 * (-2.0 * d * d).exp())).round() as u8
            })
            .collect();
        let path = photos.join(format!("f{i}.jpg"));
        lapsewerk_video::picture::write_jpeg(&path, w, h, &rgb, None).unwrap();
        let taken = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000 + 10 * i);
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(taken).unwrap();
    }
    let run = |more: &[&str]| {
        let r = Command::new(env!("CARGO_BIN_EXE_lapsewerk"))
            .arg("auto")
            .arg(&photos)
            .args(["--sequence", "--size", "320x180"])
            .args(more)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&r.stdout).into_owned();
        assert!(r.status.success(), "{said}{}", String::from_utf8_lossy(&r.stderr));
        said
    };
    let said = run(&[]);
    assert!(said.contains("auto:          1 dust spot(s) removed"), "{said}");
    let said = run(&["--no-dust"]);
    assert!(!said.contains("dust:") && !said.contains("dust spot"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_becomes_a_video_and_an_earlier_one_stays() {
    let dir = std::env::temp_dir().join(format!("lapsewerk-auto-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let photos = dir.join("photos");
    std::fs::create_dir_all(&photos).unwrap();
    for i in 0..4 {
        let mut bytes = include_bytes!("../../../crates/develop/tests/data/frame.jpg").to_vec();
        bytes.extend_from_slice(format!("frame {i}").as_bytes());
        std::fs::write(photos.join(format!("f{i}.jpg")), bytes).unwrap();
    }
    let run = |more: &[&str]| {
        let r = Command::new(env!("CARGO_BIN_EXE_lapsewerk"))
            .arg("auto")
            .arg(&photos)
            .args(more)
            .output()
            .unwrap();
        (
            r.status.success(),
            String::from_utf8_lossy(&r.stdout).into_owned(),
        )
    };
    // Frames instead of a movie, small: what is given wins over what is chosen.
    let made = photos.join("Lapsewerk-Export");
    let small = ["--sequence", "--size", "320x180"];
    let (ok, said) = run(&small);
    assert!(ok, "{said}");
    assert!(said.contains("auto:"), "{said}");
    let list = || -> Vec<String> {
        let mut all: Vec<String> = std::fs::read_dir(&made)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        all.sort();
        all
    };
    let first = list();
    assert_eq!(first.len(), 1, "{first:?}");
    // With the lively look, said here and beside the frames; left out when asked.
    assert!(said.contains("auto:          lively look"), "{said}");
    let info = |name: &str| std::fs::read_to_string(made.join(name).join("INFO.txt")).unwrap();
    assert!(info(&first[0]).contains("look       lively"));
    let (ok, said) = run(&["--sequence", "--size", "320x180", "--no-lively"]);
    assert!(ok && !said.contains("lively look"), "{said}");
    let natural = list().into_iter().find(|n| *n != first[0]).unwrap();
    assert!(!info(&natural).contains("look       lively"));
    // Frames of one look are not gone on with in the other; in its own they are.
    let there = made.join(&natural).display().to_string();
    let resume = ["--sequence", "--size", "320x180", "--resume", "--out", &there];
    let tif = |k: usize| made.join(&natural).join(format!("{natural}_{k:06}.tif"));
    let whole = std::fs::read(tif(2)).unwrap();
    std::fs::remove_file(tif(2)).unwrap();
    assert!(!run(&resume).0 && !tif(2).exists());
    let (ok, said) = run(&[&resume[..], &["--no-lively"]].concat());
    assert!(ok, "{said}");
    assert!(std::fs::read(tif(2)).unwrap() == whole);
    assert_eq!(list().len(), 2, "{:?}", list());
    // No project is made or changed by it, and a folder that is missing elsewhere is not made.
    assert!(!photos.join("lapsewerk.json").exists());
    // Automatic keyframes between edited ones follow them in the video alone: no file is changed.
    let cli = |args: &[&str]| {
        let r = Command::new(env!("CARGO_BIN_EXE_lapsewerk"))
            .args(args)
            .output()
            .unwrap();
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
        String::from_utf8_lossy(&r.stdout).into_owned()
    };
    let folder = photos.display().to_string();
    cli(&["analyze", &folder, "--write-keyframes"]);
    let files = || -> Vec<(String, Vec<u8>)> {
        let mut all: Vec<(String, Vec<u8>)> = std::fs::read_dir(&photos)
            .unwrap()
            .map(|e| e.unwrap())
            .filter(|e| e.path().is_file() && !e.file_name().to_string_lossy().starts_with('.'))
            .map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                (name, std::fs::read(e.path()).unwrap())
            })
            .collect();
        all.sort();
        all
    };
    let xmp = |f: usize| photos.join(format!("f{f}.xmp"));
    let made: Vec<usize> = (0..4).filter(|f| xmp(*f).exists()).collect();
    let (first, last) = (made[0], made[made.len() - 1]);
    assert!(last > first, "{made:?}");
    // One more automatic one between them; then the first and the last edited: it follows.
    std::fs::copy(xmp(first), xmp(first + 1)).unwrap();
    for (f, stops) in [(first, "1.0"), (last, "-1.0")] {
        let text = std::fs::read_to_string(xmp(f)).unwrap();
        let edited = text.replacen(
            "\"light\":{\"exposure\":0.0",
            &format!("\"light\":{{\"exposure\":{stops}"),
            1,
        );
        assert!(edited != text);
        std::fs::write(xmp(f), edited).unwrap();
    }
    let before = files();
    let made_dir = dir.join("usual");
    let made_file = |to: &std::path::Path, more: &[&str]| -> Vec<String> {
        let mut all = vec!["--out".to_owned(), to.display().to_string()];
        all.extend(more.iter().map(|m| (*m).to_owned()));
        all
    };
    assert!(before.iter().any(|(n, _)| n == "lapsewerk.json"));
    let (ok, said) = run(&small);
    assert!(ok, "{said}");
    assert!(said.contains("follow"), "{said}");
    // Edited by hand: the photos say how they look.
    assert!(!said.contains("lively look"), "{said}");
    assert!(files() == before, "{said}");
    // The ordinary way sets it in its file, as before.
    let usual = made_file(&made_dir, &["--sequence", "--size", "320x180"]);
    cli(&[
        &["render", folder.as_str()],
        &usual.iter().map(String::as_str).collect::<Vec<_>>()[..],
    ]
    .concat());
    assert!(files() != before);
    let away = dir.join("gone/x.mov").display().to_string();
    assert!(!run(&["--out", &away]).0);
    let _ = std::fs::remove_dir_all(&dir);
}
