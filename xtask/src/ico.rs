//! `cargo xtask ico <out.ico> <in.png>…`: pack PNG images into a Windows `.ico`.
//!
//! Vista and later read PNG-compressed icon entries, so each PNG is stored as is. The size comes
//! from the PNG's IHDR chunk; 256 px is written as 0, per the ICO format.

use std::path::Path;

/// Width and height from a PNG's IHDR chunk.
pub fn png_size(png: &[u8]) -> Result<(u32, u32), String> {
    const SIG: &[u8] = b"\x89PNG\r\n\x1a\n";
    let field = |range: std::ops::Range<usize>| png.get(range).ok_or_else(|| "not a PNG file".to_string());
    // The first chunk must be an IHDR of exactly 13 bytes; a PNG whose first chunk claims
    // any other length is malformed even when the signature and type look right.
    if field(0..8)? != SIG || field(8..12)? != 13u32.to_be_bytes() || field(12..16)? != b"IHDR" {
        return Err("not a PNG file".into());
    }
    let be = |b: &[u8]| -> Result<u32, String> { b.try_into().map(u32::from_be_bytes).map_err(|_| "not a PNG file".to_string()) };
    let (w, h) = (be(field(16..20)?)?, be(field(20..24)?)?);
    if w == 0 || h == 0 {
        return Err("not a PNG file".into());
    }
    Ok((w, h))
}

/// An ICO file holding `pngs`, which must be square and at most 256 px.
pub fn pack(pngs: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    let count = u16::try_from(pngs.len()).map_err(|_| "too many PNGs".to_string())?;
    if count == 0 {
        return Err("need at least one PNG".into());
    }
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type: icon
    out.extend_from_slice(&count.to_le_bytes());
    let mut offset = 6 + 16 * pngs.len();
    let mut seen: Vec<u32> = Vec::new();
    for png in pngs {
        let (w, h) = png_size(png)?;
        if w != h || w > 256 {
            return Err(format!("icon images must be square and at most 256 px, got {w}x{h}"));
        }
        // Two entries of one size would leave which image Windows shows to chance.
        if seen.contains(&w) {
            return Err(format!("duplicate {w} px image"));
        }
        seen.push(w);
        let dim = u8::try_from(w).unwrap_or(0); // 256 px is stored as 0
        out.extend_from_slice(&[dim, dim, 0, 0]); // width, height, palette size, reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // colour planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        let len = u32::try_from(png.len()).map_err(|_| "PNG too large for an .ico".to_string())?;
        let at = u32::try_from(offset).map_err(|_| ".ico too large".to_string())?;
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&at.to_le_bytes());
        offset = offset.saturating_add(png.len());
    }
    for png in pngs {
        out.extend_from_slice(png);
    }
    Ok(out)
}

pub fn run(args: &[&str]) -> Result<(), String> {
    let [out, inputs @ ..] = args else {
        return Err("usage: cargo xtask ico <out.ico> <in.png>…".into());
    };
    let pngs = inputs.iter().map(|p| std::fs::read(p).map_err(|e| format!("read {p}: {e}"))).collect::<Result<Vec<_>, _>>()?;
    let ico = pack(&pngs)?;
    std::fs::write(Path::new(out), &ico).map_err(|e| format!("write {out}: {e}"))?;
    println!("{out}: {} images, {} bytes", pngs.len(), ico.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_png(size: u32) -> Vec<u8> {
        fake_png_wh(size, size)
    }

    fn fake_png_wh(w: u32, h: u32) -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v.extend_from_slice(&[8, 6, 0, 0, 0, 1, 2, 3, 4]);
        v
    }

    #[test]
    fn packs_directory_and_payloads() {
        let a = fake_png(16);
        let b = fake_png(256);
        let ico = pack(&[a.clone(), b.clone()]).unwrap();
        assert_eq!(&ico[..6], &[0, 0, 1, 0, 2, 0]);
        // Entry 0: 16 px at offset 6 + 32.
        assert_eq!(&ico[6..8], &[16, 16]);
        assert_eq!(u32::from_le_bytes(ico[14..18].try_into().unwrap()), a.len() as u32);
        assert_eq!(u32::from_le_bytes(ico[18..22].try_into().unwrap()), 38);
        // Entry 1: 256 px stored as 0, right after the first payload.
        assert_eq!(&ico[22..24], &[0, 0]);
        assert_eq!(u32::from_le_bytes(ico[34..38].try_into().unwrap()), 38 + a.len() as u32);
        assert_eq!(&ico[38..38 + a.len()], &a[..]);
        assert_eq!(&ico[38 + a.len()..], &b[..]);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(pack(&[]).is_err());
        assert!(pack(&[fake_png(512)]).is_err());
        assert!(pack(&[b"GIF89a".to_vec()]).is_err());
        assert_eq!(png_size(&fake_png(48)).unwrap(), (48, 48));
    }

    #[test]
    fn png_size_rejects_malformed_headers() {
        let good = fake_png_wh(48, 32);
        assert_eq!(png_size(&good).unwrap(), (48, 32));
        // Every truncation before the height is complete is refused, never a panic.
        for cut in 0..24 {
            assert!(png_size(&good[..cut]).is_err(), "prefix of {cut} bytes");
        }
        let mut bad = good.clone();
        bad[0] = 0; // signature
        assert!(png_size(&bad).is_err());
        let mut bad = good.clone();
        bad[8..12].copy_from_slice(&12u32.to_be_bytes()); // IHDR is always 13 bytes
        assert!(png_size(&bad).is_err());
        let mut bad = good.clone();
        bad[12..16].copy_from_slice(b"IDAT"); // first chunk is not the header
        assert!(png_size(&bad).is_err());
        assert!(png_size(&fake_png_wh(0, 32)).is_err());
        assert!(png_size(&fake_png_wh(32, 0)).is_err());
    }

    #[test]
    fn pack_rejects_non_square_oversized_and_duplicate_sizes() {
        assert!(pack(&[fake_png_wh(32, 16)]).is_err());
        assert!(pack(&[fake_png(257)]).is_err());
        assert!(pack(&[fake_png(32), fake_png(32)]).is_err());
        // The same sizes in another order, and the 256 px boundary, still pack.
        assert!(pack(&[fake_png(256), fake_png(16), fake_png(255)]).is_ok());
    }

    #[test]
    fn run_reports_usage_missing_input_and_writes_the_pack() {
        assert!(run(&[]).unwrap_err().contains("usage:"));
        assert!(run(&["out.ico"]).unwrap_err().contains("at least one"));
        let missing = run(&["out.ico", "no-such-icon-input.png"]).unwrap_err();
        assert!(missing.contains("read no-such-icon-input.png"), "{missing}");
        let dir = std::env::temp_dir().join(format!("xiri-xtask-ico-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (fake_png(16), fake_png(32));
        let (pa, pb, out) = (dir.join("a.png"), dir.join("b.png"), dir.join("out.ico"));
        std::fs::write(&pa, &a).unwrap();
        std::fs::write(&pb, &b).unwrap();
        run(&[out.to_str().unwrap(), pa.to_str().unwrap(), pb.to_str().unwrap()]).unwrap();
        assert_eq!(std::fs::read(&out).unwrap(), pack(&[a, b]).unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn committed_icon_is_valid() {
        let path = crate::root().join("assets/app-icon/xiri-launcher.ico");
        let Ok(ico) = std::fs::read(&path) else { return };
        assert_eq!(&ico[..4], &[0, 0, 1, 0]);
        let n = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        assert!(n >= 4, "expected several sizes in {}", path.display());
    }
}
