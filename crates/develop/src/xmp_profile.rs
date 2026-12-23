//! The camera profile the keyframes were edited with, as raw software notes it in their sidecars
//! (`crs:CameraProfile`): only read and said, so a series can be developed with the same profile
//! when it is installed (nothing is chosen by itself).

use crate::Sequence;

/// The camera profile the sidecar `text` names (`crs:CameraProfile`, as an attribute or an
/// element), when it names one; "Embedded" (a JPEG's or DNG's own) is none.
#[must_use]
pub fn camera_profile_in(text: &str) -> Option<String> {
    let name = value_of(text, "crs:CameraProfile")?;
    (!name.is_empty() && !name.eq_ignore_ascii_case("embedded")).then_some(name)
}

/// The profile the sidecar `text` was edited with: the profile written as XMP that its `crs:Look` names
/// when that one builds on a camera profile of its own (its `crs:Parameters` name one: the raw
/// software notes such a profile as its base camera profile and the look), else
/// [`camera_profile_in`].
#[must_use]
pub fn profile_in(text: &str) -> Option<String> {
    look_on_base_in(text).or_else(|| camera_profile_in(text))
}

/// The name of the `crs:Look` in `text` when its parameters name a camera profile it builds on.
fn look_on_base_in(text: &str) -> Option<String> {
    let at = text.find("<crs:Look>")?;
    let rest = text.get(at..)?;
    let block = rest.get(..rest.find("</crs:Look>")?)?;
    let params = block.get(block.find("<crs:Parameters")?..)?;
    camera_profile_in(params)?;
    // the look's own name, before its parameters
    let own = block.get(..block.find("<crs:Parameters")?)?;
    value_of(own, "crs:Name").filter(|n| !n.is_empty())
}

/// The value of `key` in `text`, as an attribute or a simple element, unescaped and trimmed.
fn value_of(text: &str, key: &str) -> Option<String> {
    let mut from = 0;
    // An attribute: the key followed by `=` (not `crs:CameraProfileDigest=`).
    let value = loop {
        let at = from + text.get(from..)?.find(key)?;
        let rest = text.get(at + key.len()..)?;
        from = at + key.len();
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
    Some(unescape(value.trim()))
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
    /// The profile the keyframes' sidecars name ([`profile_in`]: a profile written as XMP on a camera
    /// profile, else `crs:CameraProfile`): the one most of them name, and how many do. `None` when none
    /// names one.
    #[must_use]
    pub fn keyframes_camera_profile(&self) -> Option<(String, usize)> {
        let mut counts: Vec<(String, usize)> = Vec::new();
        for f in self.keyframe_frames() {
            let Some(name) = self
                .sidecar(f)
                .and_then(|p| std::fs::read_to_string(p).ok())
                .and_then(|t| profile_in(&t))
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
    use super::{camera_profile_in, profile_in};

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

    #[test]
    fn a_look_on_its_own_camera_profile_is_the_profile_edited_with() {
        let on_base = r#"<rdf:Description crs:CameraProfile="Base Standard">
 <crs:Look>
  <rdf:Description crs:Amount="1" crs:Name="Base Colour" crs:UUID="AB">
  <crs:Group><rdf:Alt><rdf:li xml:lang="x-default">Profiles</rdf:li></rdf:Alt></crs:Group>
  <crs:Parameters><rdf:Description crs:CameraProfile="Base Standard" crs:LookTable="CD"/></crs:Parameters>
  </rdf:Description>
 </crs:Look>
</rdf:Description>"#;
        assert_eq!(profile_in(on_base).as_deref(), Some("Base Colour"));
        assert_eq!(camera_profile_in(on_base).as_deref(), Some("Base Standard"));
        // a look over whatever profile the photo has (no camera profile of its own): the camera profile
        let creative = on_base.replace(
            r#"crs:CameraProfile="Base Standard" crs:LookTable"#,
            r#"crs:LookTable"#,
        );
        assert_eq!(profile_in(&creative).as_deref(), Some("Base Standard"));
        // no look at all
        assert_eq!(
            profile_in(r#"crs:CameraProfile="Camera ST""#).as_deref(),
            Some("Camera ST")
        );
    }
}
