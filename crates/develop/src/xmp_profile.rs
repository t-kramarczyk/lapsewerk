//! The camera profile the keyframes were edited with, as raw software notes it in their sidecars
//! (`crs:CameraProfile`): only read and said, so a series can be developed with the same profile
//! when it is installed (nothing is chosen by itself).

use crate::Sequence;

/// The camera profile the sidecar `text` names (`crs:CameraProfile`, as an attribute or an
/// element), when it names one; "Embedded" (a JPEG's or DNG's own) is none.
#[must_use]
pub fn camera_profile_in(text: &str) -> Option<String> {
    const KEY: &str = "crs:CameraProfile";
    let mut from = 0;
    // An attribute: the key followed by `=` (not `crs:CameraProfileDigest=`).
    let value = loop {
        let at = from + text.get(from..)?.find(KEY)?;
        let rest = text.get(at + KEY.len()..)?;
        from = at + KEY.len();
        if let Some(r) = rest.trim_start().strip_prefix('=') {
            let r = r.trim_start();
            let quote = r.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            let inner = r.get(1..)?;
            break inner.get(..inner.find(quote)?)?.to_owned();
        }
        // An element: `<crs:CameraProfile>…</crs:CameraProfile>`.
        if text.get(..at).is_some_and(|b| b.ends_with('<'))
            && let Some(r) = rest.strip_prefix('>')
        {
            break r.get(..r.find("</")?)?.to_owned();
        }
    };
    let name = unescape(value.trim());
    (!name.is_empty() && !name.eq_ignore_ascii_case("embedded")).then_some(name)
}

/// XML's five entities as text.
fn unescape(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

impl Sequence {
    /// The camera profile the keyframes' sidecars name (`crs:CameraProfile`): the one most of them
    /// name, and how many do. `None` when none names one.
    #[must_use]
    pub fn keyframes_camera_profile(&self) -> Option<(String, usize)> {
        let mut counts: Vec<(String, usize)> = Vec::new();
        for f in self.keyframe_frames() {
            let Some(name) = self
                .sidecar(f)
                .and_then(|p| std::fs::read_to_string(p).ok())
                .and_then(|t| camera_profile_in(&t))
            else {
                continue;
            };
            match counts.iter_mut().find(|(n, _)| *n == name) {
                Some((_, c)) => *c += 1,
                None => counts.push((name, 1)),
            }
        }
        // The most named; of two as often, the first met.
        counts
            .into_iter()
            .fold(None, |best: Option<(String, usize)>, (n, c)| match best {
                Some((bn, bc)) if bc >= c => Some((bn, bc)),
                _ => Some((n, c)),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::camera_profile_in;

    #[test]
    fn reads_the_profile_as_attribute_or_element() {
        let attr =
            r#"<rdf:Description crs:CameraProfileDigest="AB12" crs:CameraProfile="Camera ST" crs:Look="x"/>"#;
        assert_eq!(camera_profile_in(attr).as_deref(), Some("Camera ST"));
        let elem = "<rdf:Description>\n <crs:CameraProfile>Camera Neutral &amp; more</crs:CameraProfile>\n</rdf:Description>";
        assert_eq!(camera_profile_in(elem).as_deref(), Some("Camera Neutral & more"));
        assert_eq!(
            camera_profile_in(r#"crs:CameraProfile = 'Std' "#).as_deref(),
            Some("Std")
        );
        assert_eq!(camera_profile_in(r#"crs:CameraProfile="Embedded""#), None);
        assert_eq!(camera_profile_in(r#"crs:CameraProfileDigest="AB12""#), None);
        assert_eq!(camera_profile_in(r#"crs:CameraProfile="""#), None);
        assert_eq!(camera_profile_in("no profile here"), None);
    }
}
