//! Output validation: the optimised file must open, keep every page, keep the
//! extractable text of every page and every image must be decodable.
//!
//! The pipeline takes what it must compare *before* it starts changing the
//! document ([`expect`]), so it never needs a second copy of the input in
//! memory (a deep clone of every stream: 80 MB for a phone-photo PDF), and
//! after writing it decodes only the images it produced itself ([`check`]):
//! the others are byte-identical to the input.

use crate::error::{Error, Result};
use crate::images::decode;
use lopdf::{Document, Object};
use rayon::prelude::*;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What the output must still have: page count and the text of every page.
pub struct Expected {
    pub pages: usize,
    /// Normalised text per page (`None` where extraction failed, which is
    /// then not compared).
    pub texts: Vec<Option<String>>,
}

fn page_texts(doc: &Document) -> Vec<Option<String>> {
    let n = doc.get_pages().len() as u32;
    (1..=n)
        .into_par_iter()
        .map(|p| doc.extract_text(&[p]).ok().map(|s| norm(&s)))
        .collect()
}

/// Read what [`check`] will compare, pages in parallel.
pub fn expect(doc: &Document) -> Expected {
    let texts = page_texts(doc);
    Expected {
        pages: texts.len(),
        texts,
    }
}

/// Identity of a stream's bytes for [`check`]'s "did we write this" test.
pub fn content_key(data: &[u8]) -> (usize, u64) {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut h);
    (data.len(), h.finish())
}

fn image_streams(doc: &Document) -> Vec<(&lopdf::ObjectId, &lopdf::Stream)> {
    doc.objects
        .iter()
        .filter_map(|(id, o)| match o {
            Object::Stream(s)
                if s.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(b"Image") =>
            {
                Some((id, s))
            }
            _ => None,
        })
        .collect()
}

fn is_jpx(s: &lopdf::Stream) -> bool {
    s.filters().unwrap_or_default().last().copied() == Some(b"JPXDecode")
}

/// Parse `output_bytes` and compare it with `expected`; every image whose
/// bytes are in `written` (see [`content_key`]) must decode. Returns the
/// parsed output so the caller does not parse it again.
pub fn check(
    expected: &Expected,
    output_bytes: &[u8],
    written: &HashSet<(usize, u64)>,
) -> Result<Document> {
    let out = Document::load_mem(output_bytes)
        .map_err(|e| Error::Verification(format!("output does not parse: {e}")))?;
    let p1 = out.get_pages().len();
    if expected.pages != p1 {
        return Err(Error::Verification(format!(
            "page count changed: {} → {p1}",
            expected.pages
        )));
    }
    let texts = page_texts(&out);
    for (n, (a, b)) in expected.texts.iter().zip(&texts).enumerate() {
        if let (Some(a), Some(b)) = (a, b) {
            if a != b {
                return Err(Error::Verification(format!(
                    "text of page {} changed",
                    n + 1
                )));
            }
        }
    }
    let lens: HashSet<usize> = written.iter().map(|k| k.0).collect();
    let bad = image_streams(&out).into_par_iter().find_any(|(_, s)| {
        !is_jpx(s)
            && lens.contains(&s.content.len())
            && written.contains(&content_key(&s.content))
            && decode::decode_image(&out, s).is_none()
    });
    if let Some((id, _)) = bad {
        return Err(Error::Verification(format!(
            "image {} no longer decodes",
            id.0
        )));
    }
    Ok(out)
}

/// Stand-alone check of an output against its original document: every
/// output image must decode wherever the original's same object did.
pub fn verify(original: &Document, output_bytes: &[u8]) -> Result<()> {
    let out = check(&expect(original), output_bytes, &HashSet::new())?;
    for (id, s) in image_streams(&out) {
        if is_jpx(s) || decode::decode_image(&out, s).is_some() {
            continue;
        }
        // Some exotic colour spaces are legitimately undecodable for us; only
        // fail when the *original* had the same object decodable.
        if let Some(Object::Stream(orig)) = original.objects.get(id) {
            if decode::decode_image(original, orig).is_some() {
                return Err(Error::Verification(format!(
                    "image {} no longer decodes",
                    id.0
                )));
            }
        }
    }
    Ok(())
}
