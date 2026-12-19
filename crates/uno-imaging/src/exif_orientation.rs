//! EXIF orientation for decoded JPEG sources: the Orientation tag (0x0112) is read from the APP1
//! `Exif` segment and the decoded pixels are rotated/flipped so the image displays upright, with
//! the natural size swapped for the transposing orientations 5-8 (CTRL-01).
//!
//! Port of:
//!   uno@2644c82a6f src/Uno.UI.Composition.Managed/ManagedImageDecoder.Jpeg.cs
//!   uno@2644c82a6f src/Uno.UI.Composition.Skia/Composition/Uno/Drawing/SkiaImageDecoder.cs
//!
//! Uno applies the orientation on decode: `SkiaImageDecoder.GetImage` draws the codec's pixels
//! under the `SKEncodedOrigin` matrix, and the managed decoder's `ApplyExifOrientation` does the
//! same remap pixel by pixel. libSkiaSharp's `sk_codec_get_pixels` returns the pixels as stored, so
//! the remap happens here, over the decoded frames, using `ApplyExifOrientation`'s mapping. Only
//! `TryDecode`'s marker walk up to the first scan is needed to find APP1.
//!
//! The bytes are untrusted (T-07-05): every read is bounds-checked against the segment, the IFD
//! entry count is bounded by the segment length, and anything malformed is orientation 1.

/// The EXIF Orientation (1-8) of a JPEG, or 1 when `bytes` is not a JPEG or carries no valid tag.
pub(crate) fn jpeg_orientation(bytes: &[u8]) -> u16 {
    if bytes.len() < 4 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return 1;
    }
    let mut orientation = 1;
    let mut p = 2; // past SOI
    while p + 1 < bytes.len() {
        if bytes[p] != 0xFF {
            p += 1;
            continue;
        }
        let marker = bytes[p + 1];
        p += 2;
        // EOI, or SOS: the metadata segments all precede the first scan.
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) || marker == 0xFF {
            if marker == 0xFF {
                p -= 1; // fill byte: re-read it as the next marker's prefix
            }
            continue; // standalone
        }
        let Some(len) = read16(bytes, p, false) else {
            break;
        };
        let start = p + 2;
        let end = p + usize::from(len);
        if len < 2 || end > bytes.len() {
            break;
        }
        if marker == 0xE1
            && let Some(value) = read_exif_orientation(bytes, start, end)
        {
            orientation = value;
        }
        p = end;
    }
    orientation
}

/// `TryReadExifOrientation`: the Orientation entry of IFD0 in an APP1 payload `d[start..end]`.
fn read_exif_orientation(d: &[u8], start: usize, end: usize) -> Option<u16> {
    let segment = d.get(start..end)?;
    if segment.len() < 14 || &segment[..5] != b"Exif\0" {
        return None;
    }
    let tiff = &segment[6..];
    let little = match tiff.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let ifd = usize::try_from(read32(tiff, 4, little)?).ok()?;
    let count = usize::from(read16(tiff, ifd, little)?);
    for i in 0..count {
        let entry = ifd.checked_add(2 + i * 12)?;
        if entry + 12 > tiff.len() {
            break;
        }
        if read16(tiff, entry, little)? == 0x0112 {
            let value = read16(tiff, entry + 8, little)?;
            return (1..=8).contains(&value).then_some(value);
        }
    }
    None
}

fn read16(d: &[u8], o: usize, little: bool) -> Option<u16> {
    let b: [u8; 2] = d.get(o..o.checked_add(2)?)?.try_into().ok()?;
    Some(if little {
        u16::from_le_bytes(b)
    } else {
        u16::from_be_bytes(b)
    })
}

fn read32(d: &[u8], o: usize, little: bool) -> Option<u32> {
    let b: [u8; 4] = d.get(o..o.checked_add(4)?)?.try_into().ok()?;
    Some(if little {
        u32::from_le_bytes(b)
    } else {
        u32::from_be_bytes(b)
    })
}

/// `ApplyExifOrientation`: `src` (`w` x `h`, 4 bytes per pixel) remapped for `orientation`,
/// returned with its new size (`h` x `w` for orientations 5-8).
pub(crate) fn orient_pixels(
    src: &[u8],
    w: usize,
    h: usize,
    orientation: u16,
) -> (usize, usize, Vec<u8>) {
    let swap = orientation >= 5;
    let (nw, nh) = if swap { (h, w) } else { (w, h) };
    let mut dst = vec![0u8; nw * nh * 4];
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = match orientation {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (h - 1 - y, x),
                7 => (h - 1 - y, w - 1 - x),
                8 => (y, w - 1 - x),
                _ => (x, y),
            };
            let s = (y * w + x) * 4;
            let o = (dy * nw + dx) * 4;
            dst[o..o + 4].copy_from_slice(&src[s..s + 4]);
        }
    }
    (nw, nh, dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A JPEG prefix: SOI, an APP1 Exif segment with one IFD0 entry, then SOS.
    fn jpeg_with_orientation(little: bool, value: u16) -> Vec<u8> {
        let mut tiff = Vec::new();
        let w16 = |v: u16| {
            if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            }
        };
        let w32 = |v: u32| {
            if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            }
        };
        tiff.extend_from_slice(if little { b"II" } else { b"MM" });
        tiff.extend_from_slice(&w16(42));
        tiff.extend_from_slice(&w32(8));
        tiff.extend_from_slice(&w16(1)); // one entry
        tiff.extend_from_slice(&w16(0x0112));
        tiff.extend_from_slice(&w16(3)); // SHORT
        tiff.extend_from_slice(&w32(1));
        tiff.extend_from_slice(&w16(value));
        tiff.extend_from_slice(&[0, 0]);
        tiff.extend_from_slice(&w32(0)); // no next IFD
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&tiff);
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1];
        jpeg.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
        jpeg.extend_from_slice(&app1);
        jpeg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x02, 0xFF, 0xD9]);
        jpeg
    }

    #[test]
    fn reads_the_orientation_in_both_byte_orders() {
        assert_eq!(jpeg_orientation(&jpeg_with_orientation(true, 6)), 6);
        assert_eq!(jpeg_orientation(&jpeg_with_orientation(false, 8)), 8);
        assert_eq!(
            jpeg_orientation(&jpeg_with_orientation(true, 9)),
            1,
            "out of range"
        );
        assert_eq!(jpeg_orientation(b"\x89PNG\r\n\x1a\n"), 1, "not a JPEG");
    }

    /// T-07-05: every truncation of a valid segment, and a lying IFD offset, give orientation 1
    /// without panicking.
    #[test]
    fn truncated_or_malformed_exif_is_orientation_one() {
        let full = jpeg_with_orientation(false, 6);
        for len in 0..full.len() - 6 {
            let orientation = jpeg_orientation(&full[..len]);
            assert!(orientation == 1, "truncated at {len}: {orientation}");
        }
        let mut lying = full.clone();
        lying[4 + 2 + 6 + 4..4 + 2 + 6 + 8].copy_from_slice(&0xFFFF_FFF0u32.to_be_bytes());
        assert_eq!(jpeg_orientation(&lying), 1);
        let mut huge_len = full;
        huge_len[4..6].copy_from_slice(&0xFFFFu16.to_be_bytes());
        assert_eq!(jpeg_orientation(&huge_len), 1);
    }

    #[test]
    fn orientations_rotate_and_flip() {
        // A 2x1 row [1, 2]: 6 (rotate clockwise) gives the column 1 over 2, 8 (anticlockwise)
        // 2 over 1, and 2 (mirror) the row [2, 1].
        let src = [1, 1, 1, 1, 2, 2, 2, 2];
        let (w, h, dst) = orient_pixels(&src, 2, 1, 6);
        assert_eq!((w, h), (1, 2));
        assert_eq!(dst, [1, 1, 1, 1, 2, 2, 2, 2]);
        let (w, h, dst) = orient_pixels(&src, 2, 1, 8);
        assert_eq!((w, h), (1, 2));
        assert_eq!(dst, [2, 2, 2, 2, 1, 1, 1, 1]);
        let (_, _, dst) = orient_pixels(&src, 2, 1, 2);
        assert_eq!(dst, [2, 2, 2, 2, 1, 1, 1, 1]);
    }
}
