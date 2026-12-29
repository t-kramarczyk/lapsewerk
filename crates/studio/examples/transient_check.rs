//! Runs the sky clean-up over a folder of 16-bit PPM frames: `transient_check IN OUT [moving|all] [birds]`.
//! Prints what was found and the time a frame; for measuring with planted trails.

use lapsewerk_core::temporal::Image16;
use lapsewerk_core::transient::{LightTrails, TransientParams};
use lapsewerk_studio::stage::{AstroParams, RepairParams, Stage};

fn read(path: &std::path::Path) -> Option<Image16> {
    let b = std::fs::read(path).ok()?;
    let mut at = 0;
    let mut head = Vec::new();
    while head.len() < 4 {
        let end = at + b.get(at..)?.iter().position(u8::is_ascii_whitespace)?;
        head.push(std::str::from_utf8(b.get(at..end)?).ok()?.to_owned());
        at = end + 1;
    }
    let data = b
        .get(at..)?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_be_bytes(*c))
        .collect();
    Image16::new(head.get(1)?.parse().ok()?, head.get(2)?.parse().ok()?, data)
}

fn write(path: &std::path::Path, img: &Image16) -> std::io::Result<()> {
    let mut b = format!("P6\n{} {}\n65535\n", img.width, img.height).into_bytes();
    b.extend(img.data.iter().flat_map(|v| v.to_be_bytes()));
    std::fs::write(path, b)
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(from), Some(to)) = (args.first(), args.get(1)) else {
        return Ok(());
    };
    std::fs::create_dir_all(to)?;
    let mut files: Vec<_> = std::fs::read_dir(from)?
        .filter_map(|e| Some(e.ok()?.path()))
        .collect();
    files.retain(|p| p.extension().is_some_and(|e| e == "ppm"));
    files.sort();
    let given = |w: &str| args.iter().any(|a| a == w);
    let params = TransientParams {
        trails: if given("all") {
            LightTrails::All
        } else if given("moving") {
            LightTrails::Moving
        } else {
            LightTrails::Keep
        },
        birds: given("birds"),
    };
    let mut stage = Stage::new(None, 1, AstroParams::default(), &RepairParams::default(), 0);
    let mut out = Vec::new();
    let mut n = 0;
    let mut save = |frames: Vec<Image16>| -> std::io::Result<()> {
        for f in frames {
            if let Some(name) = files.get(n).and_then(|p| p.file_name()) {
                write(&std::path::Path::new(to).join(name), &f)?;
            }
            n += 1;
        }
        Ok(())
    };
    for (i, f) in files.iter().enumerate() {
        let Some(img) = read(f) else { continue };
        if i == 0 {
            let sky = lapsewerk_core::astro::sky_matte(&img).or_else(|| lapsewerk_core::astro::all_sky(&img));
            if let (Some(m), true) = (&sky, given("matte")) {
                let mut b = format!("P5\n{} {}\n255\n", m.width, m.height).into_bytes();
                b.extend(&m.data);
                std::fs::write(std::path::Path::new(to).join("matte.pgm"), b)?;
            }
            stage.set_transients(params, sky, false);
        }
        out.push(i);
        save(stage.push(i, img))?;
    }
    save(stage.finish())?;
    if let Some(t) = stage.transients() {
        println!("no_sky {} looked {:?}", t.no_sky, t.looked);
        for (what, list) in [("trail", &t.trails), ("single", &t.single)] {
            for (f, s) in list.iter().flat_map(|(f, v)| v.iter().map(move |s| (f, s))) {
                println!(
                    "{what} {f} {:.1} {:.1} {:.1} {:.1} {:.1} {:.4}",
                    s.a.0, s.a.1, s.b.0, s.b.1, s.half, s.peak
                );
            }
        }
        println!("birds {:?}", t.birds);
        println!("s/frame {:.3}", t.time.as_secs_f64() / out.len().max(1) as f64);
    }
    Ok(())
}
