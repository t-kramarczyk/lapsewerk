//! DNG camera profiles (`.dcp`) installed on this computer by raw software: an alternative to the
//! camera look ([`crate::Sequence::use_one_look`]) for developing a series. Nothing is installed or
//! copied: the files are read where that software keeps them, when a series is opened.
//!
//! Besides them, the raw software's own profiles written as XMP that build on one of the camera's
//! DCP profiles (its colour look, landscape, vivid …): the DCP they name, with their
//! hue/saturation/value table after the DCP's own look table and their settings (sometimes clarity
//! or black and white; not their point curve, see [`based_look`]) applied to every frame's render
//! ([`ProfileLook`]).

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

/// The folder where raw software installs its own profiles written as XMP that build on a camera's
/// DCP profile, for every user.
#[cfg(target_os = "macos")]
const SYSTEM_LOOK_DIR: Option<&str> =
    Some("/Library/Application Support/Adobe/CameraRaw/Settings/Adobe/Profiles/Adobe Raw");
#[cfg(target_os = "windows")]
const SYSTEM_LOOK_DIR: Option<&str> =
    Some("C:\\ProgramData\\Adobe\\CameraRaw\\Settings\\Adobe\\Profiles\\Adobe Raw");
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const SYSTEM_LOOK_DIR: Option<&str> = None;

/// The user's own profiles and presets written as XMP (only those building on a DCP profile are taken).
#[cfg(target_os = "macos")]
const USER_LOOK_DIR: Option<(&str, &str)> =
    Some(("HOME", "Library/Application Support/Adobe/CameraRaw/Settings"));
#[cfg(target_os = "windows")]
const USER_LOOK_DIR: Option<(&str, &str)> = Some(("APPDATA", "Adobe\\CameraRaw\\Settings"));
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const USER_LOOK_DIR: Option<(&str, &str)> = None;

/// Most bytes of a profile file written as XMP that is read (its table makes it about 100 KB).
const MAX_XMP_BYTES: u64 = 8 << 20;

/// Most XMP files looked at in one folder (with its subfolders).
const MAX_XMP_FILES: usize = 5000;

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
    /// measured exposure offset, develops it). For a profile written as XMP: its DCP's.
    pub own_tone: bool,
    /// For a profile written as XMP: the DCP profile it builds on (its name and file). `None`: a DCP.
    pub base: Option<(String, PathBuf)>,
}

/// What a profile written as XMP adds to the DCP it builds on, besides its table: its settings but its
/// point curve, applied to every frame's render ([`Self::apply_to`]).
#[derive(Clone, Debug)]
pub struct ProfileLook {
    look: lightcraft_engine::pipeline::profiles::Look,
}

impl ProfileLook {
    /// `settings` with the look applied, as the raw software applies a profile's own settings: its sliders
    /// added to the frame's (LightCraft's rule for a profile's look), black and white. The profile's Amount
    /// is the frame's (`profile.amount`) when the profile has one.
    pub fn apply_to(&self, settings: &mut lightcraft_engine::develop::DevelopSettings) {
        let k = if self.look.supports_amount() {
            (settings.profile.amount / 100.0).clamp(0.0, 2.0)
        } else {
            1.0
        };
        let _ = self.look.apply_to(settings, k);
    }

    /// Whether the profile makes the picture black and white.
    #[must_use]
    pub fn black_and_white(&self) -> bool {
        self.look.at_full().treatment == lightcraft_engine::develop::Treatment::Bw
    }
}

impl CameraProfile {
    /// Reads and parses the `.dcp` file at `path`.
    ///
    /// # Errors
    /// When the file cannot be read or is no camera profile.
    pub fn read(path: &Path) -> Result<(Self, LoadedCameraProfile), String> {
        let bytes = lightcraft_raw::dcp::read_dcp(path).map_err(|e| e.to_string())?;
        // Said as for a profile written as XMP that is empty or damaged.
        let loaded = LoadedCameraProfile::parse(&bytes).map_err(|e| {
            if bytes.is_empty() {
                DAMAGED.to_owned()
            } else {
                format!("is empty or damaged: {e}")
            }
        })?;
        let p = &loaded.profile;
        let info = Self {
            name: name_of(&p.name, path),
            camera_model: p.camera_model.trim().to_owned(),
            path: path.to_path_buf(),
            fingerprint: loaded.fingerprint,
            own_tone: p.color.profile.tone_curve.is_some(),
            base: None,
        };
        Ok((info, loaded))
    }

    /// Reads the profile at `path` for the camera `make` `model`: a `.dcp` file ([`Self::read`]), or a
    /// profile written as XMP that builds on one of the camera's DCP profiles ([`profile_dirs`]): that
    /// DCP with the file's table after its own look table, and the file's settings ([`ProfileLook`]).
    ///
    /// # Errors
    /// When the file cannot be read, is no such profile, or the DCP it builds on is not installed for
    /// the camera.
    pub fn read_for(
        path: &Path,
        make: &str,
        model: &str,
    ) -> Result<(Self, LoadedCameraProfile, Option<ProfileLook>), String> {
        read_for_in(path, &profile_dirs(), make, model)
    }

    /// What it is, in words for the command line and delivery notes: `DCP camera profile <name>`, or
    /// `profile <name> on the DCP camera profile <base>` for one written as XMP.
    #[must_use]
    pub fn words(&self) -> String {
        match &self.base {
            None => format!("DCP camera profile {}", self.name),
            Some((base, _)) => format!("profile {} on the DCP camera profile {base}", self.name),
        }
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
    if is_xmp(path) {
        // (its content only: the DCP it builds on depends on the camera)
        let bytes = std::fs::read(path).ok()?;
        return Some(format!("{:016x}", fnv(0, &bytes) | 1));
    }
    CameraProfile::read(path).ok().map(|(p, _)| p.print())
}

/// What an empty or damaged profile file is said to be, a `.dcp` and one written as XMP alike.
const DAMAGED: &str = "is empty or damaged: no profile in it";

/// Checks the profile file at `path` (a `.dcp` or one written as XMP) before the photos are
/// opened: readable, and a profile. Whether the DCP a profile written as XMP builds on is installed
/// for the camera is checked when it is used ([`CameraProfile::read_for`]).
///
/// # Errors
/// When the file cannot be read or is no camera profile (empty or damaged, a preset …).
pub fn check(path: &Path) -> Result<(), String> {
    if is_xmp(path) {
        based_look(path).map(drop)
    } else {
        CameraProfile::read(path).map(drop)
    }
}

/// Whether `path` names an XMP file (by its extension).
fn is_xmp(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xmp"))
}

/// FNV-1a of `bytes`, continuing from `seed` (0: from the start).
fn fnv(seed: u64, bytes: &[u8]) -> u64 {
    let mut h = if seed == 0 { 0xcbf2_9ce4_8422_2325 } else { seed };
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// A profile written as XMP that builds on a DCP profile, read ([`based_look`]).
struct Based {
    name: String,
    base: String,
    table: lightcraft_raw::profile::HsvTable,
    look: lightcraft_engine::pipeline::profiles::Look,
    /// The camera it is restricted to (empty: any).
    camera: String,
    bytes: Vec<u8>,
}

/// The profile written as XMP at `path` when it builds on a DCP profile (`crs:CameraProfile`) with a
/// hue/saturation/value table of its own and no colour table; else why not.
fn based_look(path: &Path) -> Result<Based, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > MAX_XMP_BYTES {
        return Err("is no profile file".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    // Empty, or no settings in it at all (cut off, overwritten): not a preset either.
    if !String::from_utf8_lossy(&bytes).contains("crs:") {
        return Err(DAMAGED.into());
    }
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let b = lightcraft_engine::look_profiles::read_based_xmp(&name, &bytes)?
        .ok_or("is a preset, not a profile")?;
    let base = b.base_profile.ok_or("builds on no camera profile")?;
    let table = b
        .look_table
        .ok_or("has no table of its own")?
        .map_err(|e| format!("its table can't be read: {e}"))?;
    if b.look.info.color_table != lightcraft_engine::cmd::lut_profiles::ColorTable::None {
        return Err("has a colour table, which a camera profile can't carry".into());
    }
    let mut settings = lightcraft_engine::develop::DevelopSettings::default()
        .merged(&b.look.info.settings)
        .map_err(|e| e.to_string())?;
    // Its point curves are left out: applied as LightCraft applies a point curve, the colour look's
    // took a series edited with it further from the raw software's renders of the same keyframes
    // (mean ΔE 8.2 → 8.9, 0.7 L* darker, more colour clipped), while its table alone came a little
    // closer. Its sliders (clarity, highlights …) and black and white stay.
    settings.curve = lightcraft_engine::develop::DevelopSettings::default().curve;
    let look = lightcraft_engine::pipeline::profiles::Look::new(&settings, b.look.info.supports_amount);
    Ok(Based {
        name: b.look.name,
        base,
        table,
        look,
        camera: b.look.info.camera_model,
        bytes,
    })
}

/// [`CameraProfile::read_for`] with the DCP profiles searched in `dirs`.
fn read_for_in(
    path: &Path,
    dirs: &[PathBuf],
    make: &str,
    model: &str,
) -> Result<(CameraProfile, LoadedCameraProfile, Option<ProfileLook>), String> {
    if !is_xmp(path) {
        return CameraProfile::read(path).map(|(p, l)| (p, l, None));
    }
    let b = based_look(path)?;
    let found = find_in(dirs, make, model);
    let base = named(&found, &b.base).ok_or_else(|| {
        format!(
            "builds on the camera profile “{}”, which is not installed for the {}",
            b.base,
            camera_words(make, model)
        )
    })?;
    let (base_info, base_loaded) = CameraProfile::read(&base.path)?;
    let mut dcp = (*base_loaded.profile).clone();
    // The file's table changes the DCP's rendering, its own look table included (the same file serves
    // every camera): the DCP's table and then the file's, as one.
    dcp.color.profile.look_table = Some(match dcp.color.profile.look_table.take() {
        Some(own) => lightcraft_engine::pipeline::color_table::look_table::stacked(&own, &b.table),
        None => b.table,
    });
    let info = CameraProfile {
        name: b.name,
        camera_model: base_info.camera_model.clone(),
        path: path.to_path_buf(),
        fingerprint: fnv(base_loaded.fingerprint, &b.bytes) | 1,
        own_tone: base_info.own_tone,
        base: Some((base_info.name.clone(), base_info.path.clone())),
    };
    let loaded = LoadedCameraProfile {
        profile: std::sync::Arc::new(dcp),
        fingerprint: info.fingerprint,
    };
    let look = (!b.look.is_empty()).then_some(ProfileLook { look: b.look });
    Ok((info, loaded, look))
}

/// The folders searched for profiles written as XMP that are there: the user's own first, then the system's.
#[must_use]
pub fn look_dirs() -> Vec<PathBuf> {
    let user = USER_LOOK_DIR
        .and_then(|(var, below)| std::env::var_os(var).map(|home| PathBuf::from(home).join(below)));
    user.into_iter()
        .chain(SYSTEM_LOOK_DIR.map(PathBuf::from))
        .filter(|d| d.is_dir())
        .collect()
}

/// The XMP files in `dir` and its subfolders (at most [`MAX_XMP_FILES`]), sorted.
fn xmp_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            match e.file_type() {
                Ok(t) if t.is_dir() => todo.push(p),
                Ok(t) if t.is_file() && is_xmp(&p) => out.push(p),
                _ => {}
            }
            if out.len() >= MAX_XMP_FILES {
                break;
            }
        }
    }
    out.sort();
    out
}

/// The profiles written as XMP in `dirs` that build on one of `dcps` (the camera's DCP profiles, by
/// name) and are not restricted to another camera; named as they name themselves. A file that names
/// a DCP profile's name, or one already found, is passed over.
fn looks_in(dirs: &[PathBuf], dcps: &[FoundProfile], make: &str, model: &str) -> Vec<FoundProfile> {
    let mut out: Vec<FoundProfile> = Vec::new();
    for f in dirs.iter().flat_map(|d| xmp_files(d)) {
        // (a quick look at the text first: most XMP files there are presets)
        let Ok(head) = std::fs::metadata(&f).map(|m| m.len()) else {
            continue;
        };
        if head > MAX_XMP_BYTES
            || !std::fs::read(&f).is_ok_and(|b| {
                let t = String::from_utf8_lossy(&b);
                t.contains("crs:LookTable") && t.contains("crs:CameraProfile")
            })
        {
            continue;
        }
        let Ok(b) = based_look(&f) else {
            continue;
        };
        if !b.camera.trim().is_empty() && !fits(&b.camera, make, model) {
            continue;
        }
        let Some(base) = named(dcps, &b.base) else {
            continue;
        };
        if named(dcps, &b.name).is_some() || named(&out, &b.name).is_some() {
            continue;
        }
        out.push(FoundProfile {
            name: b.name,
            camera_model: base.camera_model.clone(),
            path: f,
            brightness_matched: base.brightness_matched,
        });
    }
    out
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
/// [`profile_dirs`]), with the profiles written as XMP in [`look_dirs`] that build on one of them.
#[must_use]
pub fn find_for(make: &str, model: &str) -> Vec<FoundProfile> {
    with_looks(find_in(&profile_dirs(), make, model), &look_dirs(), make, model)
}

/// `dcps` (the camera's DCP profiles) with the profiles written as XMP in `dirs` that build on them
/// ([`looks_in`]), by name.
fn with_looks(dcps: Vec<FoundProfile>, dirs: &[PathBuf], make: &str, model: &str) -> Vec<FoundProfile> {
    let looks = looks_in(dirs, &dcps, make, model);
    let mut all = dcps;
    all.extend(looks);
    all.sort_by_key(|p| p.name.to_lowercase());
    all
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

/// How much of the camera's exposure offset a profile with a tone curve of its own is given
/// ([`own_curve_exposure`]). All of it comes closest to the finished pictures, but the brighter film's colours flicker
/// 9 % more (a mountain series, 507 frames; the limit is 5 %); half stays inside.
const OWN_CURVE_SHARE: f64 = 0.5;

/// The exposure (stops) a profile with a tone curve of its own gets on the camera `make` `model`: a raw that is no DNG
/// does not say the exposure offset its camera counts on. LightCraft adds the measured one
/// (`default_tone::measured_camera_ev`) only to its own default curve, so a profile that brings a curve came out
/// darker. The offset was measured with a profile without a curve on a time-lapse of its own; against finished pictures
/// of two day series through a profile with a curve, neither of them that one, it brings ΔE 5.2 to 4.0 and 10.7 to 8.4,
/// of which [`OWN_CURVE_SHARE`] is used. `None`: no curve, a camera not measured, or the ILCE-7M4, whose series
/// flickered 15 % more in colour with it and for which there are no finished pictures through such a profile.
#[must_use]
pub fn own_curve_exposure(own_tone: bool, make: &str, model: &str) -> Option<f64> {
    let model = model_only(make, model);
    lightcraft_engine::pipeline::default_tone::measured_camera_ev(make, &model)
        .filter(|_| own_tone && !model.trim().eq_ignore_ascii_case("ILCE-7M4"))
        .map(|ev| f64::from(ev) * OWN_CURVE_SHARE)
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
    fn a_profile_with_a_curve_gets_a_measured_cameras_exposure_offset() {
        use super::own_curve_exposure;
        assert!(own_curve_exposure(true, "SONY", "ILCE-6400").is_some_and(|e| e > 0.0));
        assert_eq!(own_curve_exposure(false, "SONY", "ILCE-6400"), None);
        for left_out in ["ILCE-6700", "ILCE-7M4", "SONY ILCE-7M4"] {
            assert_eq!(own_curve_exposure(true, "SONY", left_out), None, "{left_out}");
        }
    }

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
            default_black_render: 0,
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
    fn an_empty_profile_file_is_called_empty_not_a_preset() {
        let dir = temp_dir("empty");
        let empty = dir.join("empty.xmp");
        std::fs::write(&empty, b"").unwrap();
        let why = based_look(&empty).err().unwrap_or_default();
        assert!(why.contains("empty") && !why.contains("preset"), "{why}");
        let _ = std::fs::remove_dir_all(dir);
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

    /// A profile written as XMP of our own numbers: builds on `base`, with a table and a point curve.
    fn look_xmp(name: &str, base: &str, kind: &str, camera: &str) -> String {
        let table = lightcraft_engine::pipeline::color_table::look_table::encode::table(
            [6, 4, 3],
            |v, _, _| [3.0 * v as f32, 0.9, 1.0],
            0,
        );
        format!(
            r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
 <rdf:Description rdf:about="" xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
   crs:PresetType="{kind}" crs:UUID="0A0A0A0A0A0A0A0A0A0A0A0A0A0A0A0A" crs:SupportsAmount="False"
   crs:CameraModelRestriction="{camera}" crs:CameraProfile="{base}"
   crs:LookTable="0B0B" crs:Table_0B0B="{table}" crs:Clarity2012="+20" crs:HasSettings="True">
  <crs:Name><rdf:Alt><rdf:li xml:lang="x-default">{name}</rdf:li></rdf:Alt></crs:Name>
  <crs:ToneCurvePV2012><rdf:Seq><rdf:li>0, 0</rdf:li><rdf:li>64, 48</rdf:li><rdf:li>255, 255</rdf:li></rdf:Seq></crs:ToneCurvePV2012>
 </rdf:Description></rdf:RDF></x:xmpmeta>"#
        )
    }

    #[test]
    fn a_profile_written_as_xmp_builds_on_the_cameras_dcp() {
        let dcps = temp_dir("based-dcp");
        let looks = temp_dir("based-xmp");
        std::fs::write(dcps.join("base.dcp"), profile("Base Standard", "Testmaker TM-1")).unwrap();
        std::fs::create_dir_all(looks.join("deep")).unwrap();
        let mine = looks.join("deep/Mine.xmp");
        std::fs::write(&mine, look_xmp("Mine", "Base Standard", "Look", "")).unwrap();
        // on a profile not installed, a preset, for another camera, the name of a DCP: none of them
        std::fs::write(looks.join("a.xmp"), look_xmp("Elsewhere", "Missing", "Look", "")).unwrap();
        std::fs::write(
            looks.join("b.xmp"),
            look_xmp("Preset", "Base Standard", "Normal", ""),
        )
        .unwrap();
        std::fs::write(
            looks.join("c.xmp"),
            look_xmp("Other", "Base Standard", "Look", "Testmaker TM-2"),
        )
        .unwrap();
        std::fs::write(
            looks.join("d.xmp"),
            look_xmp("Base Standard", "Base Standard", "Look", ""),
        )
        .unwrap();
        let dirs = [dcps.clone()];
        let found = with_looks(
            find_in(&dirs, "Testmaker", "TM-1"),
            std::slice::from_ref(&looks),
            "Testmaker",
            "TM-1",
        );
        assert_eq!(
            found.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["Base Standard", "Mine"]
        );
        assert_eq!(found[1].path, mine);

        let (base, base_loaded) = CameraProfile::read(&dcps.join("base.dcp")).unwrap();
        let (p, loaded, look) = read_for_in(&mine, &dirs, "Testmaker", "TM-1").unwrap();
        assert_eq!(p.name, "Mine");
        assert_eq!(p.base.as_ref().map(|(n, _)| n.as_str()), Some("Base Standard"));
        assert!(p.words().contains("Mine") && p.words().contains("Base Standard"));
        assert_ne!(p.fingerprint, base.fingerprint);
        assert_eq!(loaded.fingerprint, p.fingerprint);
        // the DCP's matrices, the file's table
        assert_eq!(
            loaded.profile.color.color_matrix,
            base_loaded.profile.color.color_matrix
        );
        let t = loaded.profile.color.profile.look_table.as_ref().unwrap();
        assert_eq!((t.hue_divisions, t.sat_divisions, t.val_divisions), (6, 4, 3));
        // its sliders go into every frame, its point curve does not
        let plain = lightcraft_engine::develop::DevelopSettings::default();
        let mut s = plain.clone();
        look.unwrap().apply_to(&mut s);
        assert_ne!(s, plain);
        assert_eq!(s.curve, plain.curve);
        assert_ne!(print_of(&mine), None);
        // the base not installed for this camera
        assert!(read_for_in(&mine, &dirs, "Testmaker", "TM-3").is_err());
        let _ = std::fs::remove_dir_all(&dcps);
        let _ = std::fs::remove_dir_all(&looks);
    }

    /// The raw software's own profiles written as XMP, where it is installed: skipped elsewhere.
    #[test]
    fn installed_profiles_written_as_xmp_read_with_their_table() {
        let found = find_for("SONY", "ZV-E10");
        let Some(p) = found.iter().find(|p| is_xmp(&p.path)) else {
            eprintln!("skipped: no profile written as XMP installed for the test camera");
            return;
        };
        let (info, loaded, _) = CameraProfile::read_for(&p.path, "SONY", "ZV-E10").unwrap();
        assert!(info.base.is_some());
        let t = loaded.profile.color.profile.look_table.as_ref().unwrap();
        assert!(t.hue_divisions > 1 && t.sat_divisions > 1 && t.val_divisions > 1);
    }
}
