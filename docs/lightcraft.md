# LightCraft integration

Lapsewerk develops frames with [LightCraft](https://github.com/storytold/lightcraft) (MIT OR Apache-2.0),
used as a git dependency pinned to one commit of [`t-kramarczyk/lightcraft-lapsewerk`](https://github.com/t-kramarczyk/lightcraft-lapsewerk) (`96c50af`:
upstream `db37923ad` of 21.12.2026 plus additive patches, see its `LAPSEWERK.md`). Cargo fetches it with the git CLI (`.cargo/config.toml`).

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
| `sidecar::find_sidecar` | Which frames are keyframes (have an XMP sidecar), by LightCraft's own naming rules |
| `crs_masks::masks` (patch: point colours reported) | The keyframes' masks from another raw editor, what develops and what is left out (`masks::foreign`, log line `masks:`) |
| `RenderJob::with_deep_shadows` (patch) | Keyframes edited in another raw editor: positive Shadows lifts the deepest neighbourhoods further, as that editor does (`DEEP_SHADOWS`) |
| `Session::export_job` → `RenderJob::run` | Detached renders on worker threads: linear float Rec. 2020 for measuring, 16-bit sRGB for export |

Nothing is written by these calls: no LightCraft library, no sidecars.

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
- **Process versions.** New settings take LightCraft's latest process (V10 since the 2026-11 update; 0.1.0 rendered
  with V2). Settings saved with LightCraft's full JSON keep theirs; `crs:` keyframes and frames without a sidecar
  take the latest. `Sequence::plan_of` puts every keyframe on the newest process among them (`one_process`), so a
  sequence never switches its rendering at a keyframe.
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
