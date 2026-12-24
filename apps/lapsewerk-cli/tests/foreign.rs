//! The command line with photos of another shoot among a series': named in the log, left out by
//! default (`--skip-foreign auto`), kept with `--skip-foreign off`; the originals untouched.

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Twelve photos every 30 s; the sixth, by its number, from a night months before.
    fn series(name: &str) -> PathBuf {
        photos(name, 12, |i| {
            if i == 5 {
                "2024:09:12 21:11:26".to_owned()
            } else {
                format!("2025:01:19 18:{:02}:{:02}", i / 2, (i % 2) * 30)
            }
        })
    }

    /// `n` photos taken when `when` says.
    fn photos(name: &str, n: usize, when: impl Fn(usize) -> String) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lapsewerk-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let jpeg = include_bytes!("../../../crates/develop/tests/data/frame.jpg");
        for i in 0..n {
            let when = when(i);
            let mut bytes = lapsewerk_develop::jpeg_taken_at(jpeg, &when, "ILCE-6400");
            bytes.extend_from_slice(format!("frame {i}").as_bytes());
            std::fs::write(dir.join(format!("f{i:03}.jpg")), bytes).unwrap();
        }
        dir
    }

    fn analyze(dir: &Path, extra: &[&str]) -> String {
        run(&["analyze"], dir, &[&["--edge", "64"], extra].concat())
    }

    /// `lapsewerk WORDS DIR EXTRA…`'s log (it must succeed).
    fn run(words: &[&str], dir: &Path, extra: &[&str]) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_lapsewerk"))
            .args(words)
            .arg(dir)
            .args(extra)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            out.status.success(),
            "{text}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        text
    }

    #[test]
    fn a_photo_of_another_night_is_named_and_left_out() {
        let dir = series("foreign");
        let original = std::fs::read(dir.join("f005.jpg")).unwrap();
        let log = analyze(&dir, &[]);
        assert!(
            log.lines().any(|l| l
                == "foreign photos: 1 photo(s) do not fit the series in time (taken on 2024-09-12): f005.jpg; left out (--skip-foreign off keeps them)"),
            "{log}"
        );
        assert!(log.lines().any(|l| l == "frames:        11"), "{log}");
        // Kept when asked: named still, every photo counted.
        let log = analyze(&dir, &["--skip-foreign", "off"]);
        assert!(log.contains("f005.jpg; kept (--skip-foreign off)"), "{log}");
        assert!(log.lines().any(|l| l == "frames:        12"), "{log}");
        assert_eq!(std::fs::read(dir.join("f005.jpg")).unwrap(), original);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_command_line_project_with_the_foreign_photo_in_says_the_numbers_move() {
        // Imported with it in (as `import` before 0.4.3 did): left out now, the frame numbers from
        // its place on are one lower than in the project's list, said.
        let dir = series("cliold");
        let log = run(&["import"], &dir, &["--skip-foreign", "off"]);
        assert!(log.lines().any(|l| l == "frames:        12"), "{log}");
        // The keyframe list as render says it (none here).
        assert!(
            log.lines().any(|l| l == "keyframes:     frame(s) [] (from 1)"),
            "{log}"
        );
        let log = analyze(&dir, &[]);
        assert!(
            log.contains("the project's frame list (made by import before Lapsewerk 0.4.3, or with --skip-foreign off) holds 1 of them as frames: left out now, so from frame 6 on the frame numbers are up to 1 lower"),
            "{log}"
        );
        // Kept, nothing moves: not said.
        let log = analyze(&dir, &["--skip-foreign", "off"]);
        assert!(!log.contains("the project's frame list"), "{log}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_app_project_from_before_keeps_the_warning_in_the_foreign_line() {
        let dir = series("appold");
        std::fs::write(
            dir.join("lapsewerk.json"),
            r#"{"lapsewerk":1,"frames":[{"file":"f000.jpg"}],"app":{"reached":2,"skip":[0,0],"render":["--out","x.mov"]}}"#,
        )
        .unwrap();
        let log = analyze(&dir, &["--skip-foreign", "off"]);
        let line = log
            .lines()
            .find(|l| l.starts_with("foreign photos:"))
            .unwrap_or_default();
        assert!(
            line.contains("as in the video of this project saved before Lapsewerk 0.4.3")
                && line.contains("--skip-foreign auto leaves them out, but then the frame numbers"),
            "{log}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn without_sidecars_the_white_balance_is_said_fixed() {
        let dir = series("wbfixed");
        let log = analyze(&dir, &[]);
        assert!(
            log.lines().any(|l| l
                == "white balance: the first photo's as shot on every frame (no sidecars set one): fixed, nothing to smooth"),
            "{log}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_says_camera_only_sidecars_as_render_does() {
        let dir = series("asshot");
        for i in 0..12 {
            std::fs::write(
                dir.join(format!("f{i:03}.xmp")),
                r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/" crs:Version="15.0" crs:ProcessVersion="11.0" crs:WhiteBalance="As Shot" crs:HasSettings="True"/></rdf:RDF></x:xmpmeta>"#,
            )
            .unwrap();
        }
        let log = run(&["import"], &dir, &[]);
        assert!(
            log.contains("11 sidecar(s) hold only the camera's white balance"),
            "{log}"
        );
        assert!(
            log.lines()
                .any(|l| l.starts_with("keyframes:     frame(s) [1, 2,")),
            "{log}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_block_of_another_day_is_no_test_shots_too() {
        // Thirty photos every 30 s, then four of another day: a block too large to be stray photos,
        // said as such, and not again as test shots (--skip-last).
        let dir = photos("block", 34, |i| {
            if i < 30 {
                format!("2025:01:19 18:{:02}:{:02}", i / 2, (i % 2) * 30)
            } else {
                format!("2025:04:20 12:00:{:02}", (i - 30) * 10)
            }
        });
        let log = analyze(&dir, &[]);
        assert!(log.contains("too many to be stray photos"), "{log}");
        assert!(!log.contains("--skip-last"), "{log}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
