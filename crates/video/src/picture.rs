//! A single picture with a word on what it is: a 16-bit TIFF and a JPEG, sRGB.

use crate::Error;
use lightcraft_codecs::encode::{
    ChromaSubsampling, EncodeImage, EncodeMeta, Samples, TiffCompression, encode_jpeg, encode_tiff,
};
use lightcraft_codecs::icc::write_named;
use lightcraft_codecs::space::NamedSpace;
use std::path::Path;

/// The XMP that says a picture is put together of several photos (IPTC's digital source type) and how.
#[must_use]
pub fn composite_xmp(words: &str) -> String {
    let words = words
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:Iptc4xmpExt="http://iptc.org/std/Iptc4xmpExt/2008-02-29/" Iptc4xmpExt:DigitalSourceType="http://cv.iptc.org/newscodes/digitalsourcetype/compositeCapture"><dc:description><rdf:Alt><rdf:li xml:lang="x-default">{words}</rdf:li></rdf:Alt></dc:description></rdf:Description></rdf:RDF></x:xmpmeta>"#
    )
}

/// Writes `bytes` whole or not at all.
fn put(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let tmp = path.with_file_name(format!(
        ".{}.{}.tmp",
        path.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        std::process::id()
    ));
    let done = std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path));
    done.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        Error::Encoder(format!("{}: {e}", path.display()))
    })
}

/// A 16-bit TIFF of sRGB values, with `xmp`.
///
/// # Errors
/// When it cannot be made or written.
pub fn write_tiff(path: &Path, width: usize, height: usize, rgb: &[u16], xmp: &str) -> Result<(), Error> {
    let icc = write_named(NamedSpace::Srgb);
    let meta = EncodeMeta {
        icc: Some(&icc),
        xmp: Some(xmp),
        ..EncodeMeta::default()
    };
    let img = EncodeImage::new(width as u32, height as u32, 3, Samples::U16(rgb));
    let bytes =
        encode_tiff(&img, TiffCompression::Deflate, &meta).map_err(|e| Error::Encoder(e.to_string()))?;
    put(path, &bytes)
}

/// A JPEG of sRGB values, with `xmp` when there is any.
///
/// # Errors
/// When it cannot be made or written.
pub fn write_jpeg(
    path: &Path,
    width: usize,
    height: usize,
    rgb: &[u8],
    xmp: Option<&str>,
) -> Result<(), Error> {
    let icc = write_named(NamedSpace::Srgb);
    let meta = EncodeMeta {
        icc: Some(&icc),
        xmp,
        ..EncodeMeta::default()
    };
    let img = EncodeImage::new(width as u32, height as u32, 3, Samples::U8(rgb));
    let bytes =
        encode_jpeg(&img, 95, ChromaSubsampling::S444, &meta).map_err(|e| Error::Encoder(e.to_string()))?;
    put(path, &bytes)
}
