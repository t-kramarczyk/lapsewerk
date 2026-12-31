//! Several outputs in one render: each is what a render of it alone makes.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_lapsewerk"))
        .args(args)
        .output()
        .unwrap()
}

/// The frames in `dir`, in order.
fn frames(dir: &Path) -> Vec<Vec<u8>> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "tif"))
        .collect();
    files.sort();
    files.iter().map(|f| std::fs::read(f).unwrap()).collect()
}

#[test]
fn outputs_made_together_are_those_made_alone() {
    let dir = std::env::temp_dir().join(format!("lapsewerk-also-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let photos = dir.join("photos");
    std::fs::create_dir_all(&photos).unwrap();
    for i in 0..4 {
        let mut bytes = include_bytes!("../../../crates/develop/tests/data/frame.jpg").to_vec();
        bytes.extend_from_slice(format!("frame {i}").as_bytes());
        std::fs::write(photos.join(format!("f{i}.jpg")), bytes).unwrap();
    }
    let at = |name: &str| dir.join(name).display().to_string();
    let folder = photos.display().to_string();
    let common = ["render", &folder, "--sequence", "--sharpen", "0.3"];
    let formats = [
        ("320x180", "0.5,0.5"),
        ("180x320", "0.2,0.5"),
        ("200x200", "0.9,0.5"),
    ];
    for (k, (size, position)) in formats.iter().enumerate() {
        let out = at(&format!("alone{k}"));
        let mut args = common.to_vec();
        args.extend(["--size", size, "--position", position, "--out", &out]);
        let r = run(&args);
        assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    }
    let out = at("together0");
    let mut args = common.to_vec();
    args.extend(["--size", formats[0].0, "--position", formats[0].1, "--out", &out]);
    let also: Vec<String> = (1..formats.len())
        .map(|k| {
            format!(
                "--also=size={},position={},out={}",
                formats[k].0,
                formats[k].1.replace(',', ":"),
                at(&format!("together{k}"))
            )
        })
        .collect();
    args.extend(also.iter().map(String::as_str));
    let r = run(&args);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    for k in 0..formats.len() {
        let (a, b) = (
            frames(&dir.join(format!("alone{k}"))),
            frames(&dir.join(format!("together{k}"))),
        );
        assert_eq!(a.len(), 4);
        assert!(a == b, "output {k}");
    }
    // One stopped render goes on in every output: the frames gone are made again, the rest kept.
    std::fs::remove_file(dir.join("together1").join("together1_000003.tif")).unwrap();
    args.push("--resume");
    let r = run(&args);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    assert!(frames(&dir.join("together1")) == frames(&dir.join("alone1")));
    // Two outputs in one place, or one among the photos: refused before anything is measured.
    let clash = format!("--also=out={out}");
    let among = format!("--also=out={folder}");
    for (wrong, why) in [(clash, "of its own"), (among, "photo folder")] {
        let r = run(&[
            "render",
            &folder,
            "--sequence",
            "--overwrite",
            "--out",
            &out,
            &wrong,
        ]);
        let said = String::from_utf8_lossy(&r.stderr).into_owned();
        assert!(!r.status.success() && said.contains(why), "{said}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
