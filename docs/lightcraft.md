# LightCraft integration

Lapsewerk develops frames with [LightCraft](https://github.com/storytold/lightcraft) (MIT OR Apache-2.0),
used as a git dependency pinned to one commit of [`t-kramarczyk/lightcraft-lapsewerk`](https://github.com/t-kramarczyk/lightcraft-lapsewerk) (`dfc75ea`:
upstream `b96ad15ef` of 27.12.2026 plus additive patches, see its `LAPSEWERK.md`). Cargo fetches it with the git CLI (`.cargo/config.toml`).

## What is used

| LightCraft | Used for |
|---|---|
| `Session::new().with_fs()` + `library.import` | Opening frames in memory; reads each frame's XMP sidecar (`lc:settings`, else `crs:`) |
| `Session::develop_of`, `source_info` | A frame's settings and as-shot white balance |
| `develop::controls::{CONTROLS, get, set, indexed_instances}` | Numeric controls by id: what keyframes interpolate |
| `pipeline::local::normalize_wb` | Making white balance explicit (Kelvin) so a sequence keeps one |
| `files::camera_look_of`, `SequenceLook`, `fs_loader_for_sequence` (patch) | One look for every frame (a shared camera look, or none fitted to any frame); hot pixels repaired in the mosaic |
| `RawImage::repair_samples` (patch) | Replacing hot pixels with same-colour neighbours before demosaicing |
| `sidecar::parse_sidecar` (patches 5, 6) | A crs sidecar's crop and masks turned by the file's orientation (portrait raws) |
| `SourceRef::File::max_edge` | Loading the source at the size the output needs (+25 %, `no_binning_below`) |
| `lightcraft_raw::decode` + `normalized` | Raw sensor brightness, to verify exposure steps |
| `look_profiles::read_based_xmp`, `color_table::look_table::{decode, stacked}`, `profiles::Look::apply_to` (patch) | A profile written as XMP that builds on a DCP (`crs:CameraProfile` + `crs:LookTable`): the DCP with its own look table and then the file's, the file's settings on every render (`camera_profile::read_for`) |
| `sidecar::find_sidecar` | Which frames are keyframes (have an XMP sidecar with develop settings), by LightCraft's own naming rules. One `parse_sidecar` can't read, or finds no settings in, is none (`Sequence::unreadable_sidecars`) |
| `crs_masks::masks` (patch: point colours reported) | The keyframes' masks from another raw editor, what develops and what is left out (`masks::foreign`, log line `masks:`) |
| `RenderJob::with_deep_shadows` (patch) | Keyframes edited in another raw editor: positive Shadows lifts the deepest neighbourhoods further, closer to that editor's pictures (`DEEP_SHADOWS`); negative Shadows is given at half (`NEGATIVE_SHADOWS`). Both fitted to finished pictures of our own series, see *Tuned numbers* |
| `crs::to_partial` (patch) | A keyframe's white balance "Auto" with its Kelvin and tint is that Kelvin; where it differs from photo to photo, the white balance smoothing applies as for "As Shot" (`Sequence::wb_follows_camera`). A temperature or tint out of reach counts as not given (`Sequence::unusable_white_balance`) |
| `finish::apply_vignette` (patch) | A lightening vignette is a gain: black corners stay black |
| `pipeline::local::late_tables` (patch) | A camera profile's tables (a chosen DCP's on every raw, and those a DNG brings itself) are applied after the white balance, as the DNG specification orders it; no values per camera, no calibration of bodies |
| `Session::export_job` → `RenderJob::run` | Detached renders on worker threads: linear float Rec. 2020 for measuring, 16-bit sRGB for export |

Nothing is written by these calls: no LightCraft library, no sidecars.

## Tuned numbers

Some numbers come neither from a specification nor from a measurement of a camera. They were fitted so that Lapsewerk comes close to
finished pictures of our own series that had been developed in another raw editor with the same sidecars: the exposure offsets
of Sony bodies (`CAMERA_EV` in LightCraft, since 0.4.1), `DEEP_SHADOWS` (since 0.4.2; 1.6 stops from 0.4.4) and
`NEGATIVE_SHADOWS` (from 0.4.4), and `OWN_CURVE_SHARE` (from 0.4.5): half of a camera's `CAMERA_EV` also under a camera profile with a
tone curve of its own, for the Sony 24 MP APS-C bodies. The offset was measured on another series; all of it came closer to the finished
pictures of two day series (ΔE 5.2 → 4.0, 10.7 → 8.4, half: 4.2 and 9.5) but flickered 9 % more in colour, half 4 %. Not for the ILCE-7M4 (15 % more).
Tried for 0.4.5 and left out: less or no `DEEP_SHADOWS` (0.8, 0) and weaker Shadows (0.7, 0.85). Their gain rested on one night series; without it the
development series came out worse, and the series held back were unchanged (7.70 → 7.68). Weaker Highlights, Blacks ×1.5 or 0, no
Whites, Contrast, Clarity, Dehaze, Vibrance or Saturation: no gain on average, or a single series only. The layout of a profile XMP's look table (since 0.4.2) was worked out from installed profile files,
not from a published description; Lapsewerk ships none of them and reads the user's own at run time. Details, and what was not kept
apart while doing so, are in LightCraft's `LAPSEWERK.md` ("where the tuned numbers and the look-table format come from").

## Rules

- **Exposure past ±5 stops.** `controls::set` clamps to the slider range; Lapsewerk adds ramp and deflicker
  offsets to `light.exposure` directly, which the pipeline renders exactly. Such values are never written back
  into a sidecar.
- **White balance.** Keyframes take white balance as explicit Kelvin/tint; "as shot" would follow the camera's
  auto white balance frame by frame and flicker.
- **White balance under a camera profile.** With a DCP chosen (`--camera-profile`), LightCraft develops each frame
  through the profile's matrices: a Kelvin/tint is turned into the camera neutral by them (`CameraColor`,
  `color::rebalance`, DNG spec chapter 6), and its decoder reads "as shot" through them too. `Session::source_info`
  gives the as-shot white of the camera's own scale until a frame has been decoded with the profile (a Sony A7 IV:
  4728 K / +7 against 5262 K / +16 through its standard DCP), so `Sequence::settings` reads it from the file itself
  (`lightcraft_raw::probe_info`, `DcpProfile::applied_to`, `color::as_shot_white_of`, once a frame) before it
  makes "as shot" explicit.
- **Process versions.** Settings saved with LightCraft's full JSON keep theirs. `crs:` keyframes and frames without a sidecar
  develop with a fixed one, V28 (`PROCESS` in `crates/develop`), not with LightCraft's newest (V37). Until 0.4.4 the newest was V28.
  Measured on the 16 compared series (mean ΔE to the finished pictures; V28 7.46, before the update 7.45): V30 (gentler Dehaze) 7.35, but one
  night series 0.44 further away than with 0.4.4; V31 (even Blacks steps) alone 7.50, one series 0.60 further away; both together 7.28,
  one series 0.47 further away and the day series worse (6.91 → 7.54). At most 0.3 per series is allowed. V37 changes nothing without a mask
  with Moiré or positive Noise. Raising `PROCESS` needs these measurements again. `Sequence::plan_of` puts every keyframe on the newest process among them (`one_process`), so a
  sequence never switches its rendering at a keyframe.
- **Measuring look.** The measuring pass renders with the camera look, fitted per file to its embedded JPEG. Since the update of 27.12.2026
  LightCraft refuses a fit whose colour channels cancel strongly (upstream #6584); in one series before sunrise that changes the measured
  brightness and tonal range of some frames by up to 0.13 stops, and with it Highlights (ΔE 9.5 → 9.6). All other series: rounding only.
- **Updating the pin.** Read LightCraft's changes since the pinned commit (develop model, `process` versions,
  render API), update `rev`, run `cargo test` and the analysis on the reference sequence, compare the CSV.
- **Video colour.** Frames are rendered as 16-bit sRGB (gamut-mapped by LightCraft) and written unchanged,
  tagged Rec. 709 primaries/matrix with the sRGB transfer curve (`--transfer 709` tags Rec. 709 instead).
- **HDR video.** `--hdr pq|hlg` renders with `hdr.enabled` and `hdr.max_ev` = the chosen headroom as
  `OutputDepth::F32Hdr` in Rec. 2020 (SDR white 1); the frames go through the stages as the sRGB curve of
  `value / peak` and the encoder's table makes PQ or HLG (`lapsewerk_core::hdr`, SDR white 203 cd/m², BT.2408).
  HEVC PQ carries HDR10 static metadata: mastering display Rec. 2020, D65, the peak; MaxCLL the peak (an upper
  bound: the metadata go in before the frames are rendered), MaxFALL 0 (not measured).
- **Renderer crashes.** Workers run each job under `catch_unwind`: a crash in one frame fails that frame
  (measuring) or the export (movie), never hangs it.
