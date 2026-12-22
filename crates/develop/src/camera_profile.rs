//! DNG camera profiles (`.dcp`) installed on this computer by raw software: an alternative to the
//! camera look ([`crate::Sequence::use_one_look`]) for developing a series. Nothing is installed or
//! copied: the files are read where that software keeps them, when a series is opened.

use std::path::{Path, PathBuf};

use lightcraft_engine::media::LoadedCameraProfile;

/// The folder where raw software installs camera profiles for every user.
#[cfg(target_os = "macos")]
const SYSTEM_DIR: Option<&str> = Some("/Library/Application Support/Adobe/CameraRaw/CameraProfiles");
#[cfg(target_os = "windows")]
const SYSTEM_DIR: Option<&str> = Some("C:\\ProgramData\\Adobe\\CameraRaw\\CameraProfiles");
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const SYSTEM_DIR: Option<&str> = None;

/// The user's own camera profiles, below the home folder (macOS) or the roaming application data
/// (Windows).
#[cfg(target_os = "macos")]
const USER_DIR: Option<(&str, &str)> = Some((
    "HOME",
    "Library/Application Support/Adobe/CameraRaw/CameraProfiles",
));
#[cfg(target_os = "windows")]
const USER_DIR: Option<(&str, &str)> = Some(("APPDATA", "Adobe\\CameraRaw\\CameraProfiles"));
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const USER_DIR: Option<(&str, &str)> = None;

/// A folder with more profiles than this (the system's: thousands, for every camera) is searched by
/// file name first: only files whose path below it names the camera's model are read. A smaller one
/// (the user's own) is read whole, whatever its files are called.
const SMALL_FOLDER: usize = 200;

/// A camera profile found for a camera.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundProfile {
    /// Its `ProfileName`, else the file's name.
    pub name: String,
    /// The camera it was made for (`UniqueCameraModel`).
    pub camera_model: String,
    pub path: PathBuf,
    /// Whether its brightness is matched for the camera ([`brightness_matched`]).
    pub brightness_matched: bool,
}

/// A camera profile read for developing ([`crate::Sequence::use_camera_profile`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CameraProfile {
    /// Its `ProfileName`, else the file's name.
    pub name: String,
    /// The camera it was made for (`UniqueCameraModel`).
    pub camera_model: String,
    pub path: PathBuf,
    /// A fingerprint of the file's content (never 0).
    pub fingerprint: u64,
    /// Whether it has a tone curve of its own (else LightCraft's default curve, shifted by the camera's
    /// measured exposure offset, develops it).
    pub own_tone: bool,
}

impl CameraProfile {
    /// Reads and parses the `.dcp` file at `path`.
    ///
    /// # Errors
    /// When the file cannot be read or is no camera profile.
    pub fn read(path: &Path) -> Result<(Self, LoadedCameraProfile), String> {
        let bytes = lightcraft_raw::dcp::read_dcp(path).map_err(|e| e.to_string())?;
        let loaded = LoadedCameraProfile::parse(&bytes).map_err(|e| e.to_string())?;
        let p = &loaded.profile;
        let info = Self {
            name: name_of(&p.name, path),
            camera_model: p.camera_model.trim().to_owned(),
            path: path.to_path_buf(),
            fingerprint: loaded.fingerprint,
            own_tone: p.color.profile.tone_curve.is_some(),
        };
        Ok((info, loaded))
    }

    /// The fingerprint as text (for cache keys and settings files).
    #[must_use]
    pub fn print(&self) -> String {
        format!("{:016x}", self.fingerprint)
    }

    /// Whether it was made for the camera `make` `model` names (as the catalog has them).
    #[must_use]
    pub fn fits(&self, make: &str, model: &str) -> bool {
        fits(&self.camera_model, make, model)
    }
}

/// The fingerprint of the camera profile at `path` ([`CameraProfile::print`]); `None` when it can't be read.
#[must_use]
pub fn print_of(path: &Path) -> Option<String> {
    CameraProfile::read(path).ok().map(|(p, _)| p.print())
}

/// The folders searched for camera profiles that are there: the user's own first, then the system's.
#[must_use]
pub fn profile_dirs() -> Vec<PathBuf> {
    let user =
        USER_DIR.and_then(|(var, below)| std::env::var_os(var).map(|home| PathBuf::from(home).join(below)));
    user.into_iter()
        .chain(SYSTEM_DIR.map(PathBuf::from))
        .filter(|d| d.is_dir())
        .collect()
}

/// The camera profiles installed on this computer for the camera `make` `model` ([`find_in`] of
/// [`profile_dirs`]).
#[must_use]
pub fn find_for(make: &str, model: &str) -> Vec<FoundProfile> {
    find_in(&profile_dirs(), make, model)
}

/// The camera profiles in `dirs` (searched with their subfolders) made for the camera `make`
/// `model` names, by name. A file that can't be read or is no camera profile is passed over; of two
/// with the same name the one in the earlier folder is kept. Nothing without a model.
#[must_use]
pub fn find_in(dirs: &[PathBuf], make: &str, model: &str) -> Vec<FoundProfile> {
    let short = norm(model_only(make, model).as_str());
    if short.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<FoundProfile> = Vec::new();
    for dir in dirs {
        let files = lightcraft_engine::cmd::dcp_profiles::dcp_files(&[dir.to_string_lossy().into_owned()]);
        let by_name = files.len() > SMALL_FOLDER;
        for f in files {
            if by_name {
                let below = f.strip_prefix(dir).unwrap_or(&f).to_string_lossy().into_owned();
                if !norm(&below).contains(&short) {
                    continue;
                }
            }
            let Ok((p, _)) = CameraProfile::read(&f) else {
                continue;
            };
            if !p.fits(make, model) || out.iter().any(|o| o.name.eq_ignore_ascii_case(&p.name)) {
                continue;
            }
            out.push(FoundProfile {
                brightness_matched: brightness_matched(p.own_tone, make, model),
                name: p.name,
                camera_model: p.camera_model,
                path: p.path,
            });
        }
    }
    out.sort_by_key(|p| p.name.to_lowercase());
    out
}

/// Whether a profile renders the camera `make` `model` as bright as the raw software that made it: one with a
/// tone curve of its own does; one without (a camera's standard profile) does only for a camera whose exposure
/// offset was measured (LightCraft's `default_tone::measured_camera_ev`); for another it can look darker or lighter.
#[must_use]
pub fn brightness_matched(own_tone: bool, make: &str, model: &str) -> bool {
    // the model without the maker some cameras put in front of it ("SONY ILCE-6400")
    own_tone
        || lightcraft_engine::pipeline::default_tone::measured_camera_ev(make, &model_only(make, model))
            .is_some()
}

/// The profile among `found` that `name` names (its name, case and spacing aside).
#[must_use]
pub fn named<'a>(found: &'a [FoundProfile], name: &str) -> Option<&'a FoundProfile> {
    let want = norm(name);
    found.iter().find(|p| norm(&p.name) == want)
}

/// Whether a profile made for `unique` (its `UniqueCameraModel`) is for the camera `make` `model`:
/// the model, or the maker and the model, case and spacing aside. A profile naming no camera is for none.
fn fits(unique: &str, make: &str, model: &str) -> bool {
    !unique.trim().is_empty()
        && !model.trim().is_empty()
        && lightcraft_engine::pipeline::imported::camera_matches(
            unique,
            lightcraft_engine::pipeline::imported::PhotoCamera::new(make, model),
        )
}

/// The camera `make` `model` names, in words: the maker once (`SONY`, `SONY ILCE-7M4` → `SONY ILCE-7M4`).
#[must_use]
pub fn camera_words(make: &str, model: &str) -> String {
    let (make, model) = (make.trim(), model.trim());
    if model.to_lowercase().starts_with(&make.to_lowercase()) {
        model.to_owned()
    } else {
        format!("{make} {model}").trim().to_owned()
    }
}

/// The model without the maker in front (`Canon EOS R5` → `EOS R5`), as profile files are named.
fn model_only(make: &str, model: &str) -> String {
    let (m, k) = (norm(model), norm(make));
    match m.strip_prefix(&k).and_then(|r| r.strip_prefix(' ')) {
        Some(rest) if !k.is_empty() => rest.to_owned(),
        _ => m,
    }
}

/// Lower case, single spaces.
fn norm(s: &str) -> String {
    s.split_whitespace()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// A profile's name: its `ProfileName`, else the file's name without `.dcp`.
fn name_of(profile_name: &str, path: &Path) -> String {
    let n = profile_name.trim();
    if n.is_empty() {
        path.file_stem().map_or_else(
            || "Camera profile".to_owned(),
            |s| s.to_string_lossy().into_owned(),
        )
    } else {
        n.to_owned()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_profile_without_its_own_tone_is_matched_only_for_a_measured_camera() {
        use super::brightness_matched;
        assert!(brightness_matched(true, "SONY", "ILCE-6700"));
        assert!(!brightness_matched(false, "SONY", "ILCE-6700"));
        assert!(brightness_matched(false, "SONY", "ILCE-6400"));
        assert!(brightness_matched(false, "SONY", "SONY ILCE-6400"));
    }

    use super::*;
    use lightcraft_raw::dcp::{DcpProfile, write_dcp};
    use lightcraft_raw::{ColorData, Mat3};

    /// A profile of our own numbers (sRGB's matrix) for `camera`.
    fn profile(name: &str, camera: &str) -> Vec<u8> {
        let xyz_to_cam = Mat3([
            [3.2406, -1.5372, -0.4986],
            [-0.9689, 1.8758, 0.0415],
            [0.0557, -0.2040, 1.0570],
        ]);
        write_dcp(&DcpProfile {
            name: name.into(),
            camera_model: camera.into(),
            color: ColorData {
                illuminant: [21, 0],
                color_matrix: [Some(xyz_to_cam), None],
                ..Default::default()
            },
        })
        .unwrap()
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lapsewerk-dcp-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn profiles_for_the_camera_are_found_by_their_camera_and_name() {
        let user = temp_dir("user");
        let system = temp_dir("system");
        std::fs::create_dir_all(user.join("deep/er")).unwrap();
        std::fs::write(
            user.join("deep/er/mine.dcp"),
            profile("My Look", "Testmaker TM-1"),
        )
        .unwrap();
        std::fs::write(user.join("other.dcp"), profile("Other Camera", "Testmaker TM-2")).unwrap();
        std::fs::write(user.join("broken.dcp"), b"IIRC not a profile").unwrap();
        std::fs::write(user.join("cut.dcp"), &profile("Cut", "Testmaker TM-1")[..40]).unwrap();
        std::fs::write(user.join("notes.txt"), b"hello").unwrap();
        // the same name in the system's folder: the user's is kept
        std::fs::write(
            system.join("Testmaker TM-1 Mine.dcp"),
            profile("my look", "Testmaker TM-1"),
        )
        .unwrap();
        std::fs::write(
            system.join("Testmaker TM-1 Standard.dcp"),
            profile("Standard", "TESTMAKER  tm-1"),
        )
        .unwrap();
        // no ProfileName: named after the file
        std::fs::write(
            system.join("Testmaker TM-1 Plain.dcp"),
            profile("", "Testmaker TM-1"),
        )
        .unwrap();

        let found = find_in(&[user.clone(), system.clone()], "TESTMAKER", "TM-1");
        let names: Vec<&str> = found.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["My Look", "Standard", "Testmaker TM-1 Plain"]);
        assert_eq!(found[0].path, user.join("deep/er/mine.dcp"));
        assert_eq!(found[1].camera_model, "TESTMAKER  tm-1");
        assert_eq!(
            named(&found, "  my   LOOK ").map(|p| p.name.as_str()),
            Some("My Look")
        );
        assert!(named(&found, "Vivid").is_none());
        // the maker inside the model, as some cameras record it
        assert_eq!(
            find_in(std::slice::from_ref(&system), "Testmaker", "Testmaker TM-1").len(),
            3
        );
        // another camera, or none known: nothing
        assert!(find_in(&[user.clone(), system.clone()], "Testmaker", "TM-3").is_empty());
        assert!(find_in(&[user.clone(), system.clone()], "", "").is_empty());
        let _ = std::fs::remove_dir_all(&user);
        let _ = std::fs::remove_dir_all(&system);
    }

    #[test]
    fn a_large_folder_is_searched_by_file_name() {
        let dir = temp_dir("large");
        for i in 0..=SMALL_FOLDER {
            std::fs::write(dir.join(format!("Testmaker TM-9 {i}.dcp")), b"not read").unwrap();
        }
        std::fs::create_dir_all(dir.join("Testmaker TM-1")).unwrap();
        std::fs::write(
            dir.join("Testmaker TM-1/a.dcp"),
            profile("By Folder", "Testmaker TM-1"),
        )
        .unwrap();
        // named for no camera: not read in a large folder
        std::fs::write(dir.join("unnamed.dcp"), profile("Hidden", "Testmaker TM-1")).unwrap();
        let found = find_in(std::slice::from_ref(&dir), "Testmaker", "TM-1");
        assert_eq!(
            found.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["By Folder"]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_profile_is_read_with_its_fingerprint() {
        let dir = temp_dir("read");
        let a = dir.join("a.dcp");
        std::fs::write(&a, profile("A", "Testmaker TM-1")).unwrap();
        let (p, _) = CameraProfile::read(&a).unwrap();
        assert_eq!(
            (p.name.as_str(), p.camera_model.as_str()),
            ("A", "Testmaker TM-1")
        );
        assert!(p.fits("Testmaker", "TM-1") && !p.fits("Testmaker", "TM-2"));
        assert_eq!(print_of(&a), Some(p.print()));
        std::fs::write(&a, profile("A", "Testmaker TM-2")).unwrap();
        assert_ne!(
            print_of(&a),
            Some(p.print()),
            "another content, another fingerprint"
        );
        assert!(CameraProfile::read(&dir.join("missing.dcp")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
