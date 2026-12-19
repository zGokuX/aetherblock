//! F2 screenshots: read the finished frame and save it as a PNG in the "screenshots" folder

use std::path::PathBuf;

/// folder for screenshots: next to the game's own folder (the launcher's folder)
pub fn folder() -> PathBuf {
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())).unwrap_or_else(|| PathBuf::from("."));
    let base = if exe_dir.file_name().map(|n| n == "game").unwrap_or(false) { exe_dir.parent().map(|p| p.to_path_buf()).unwrap_or(exe_dir) } else { exe_dir };
    base.join("screenshots")
}

/// the pixels of the frame just drawn (RGBA, top row first)
pub fn grab(w: i32, h: i32) -> Vec<u8> {
    let mut px = vec![0u8; (w * h * 4) as usize];
    unsafe {
        use miniquad::gl::*;
        glBindFramebuffer(GL_FRAMEBUFFER, 0);
        glPixelStorei(0x0D05, 1); // GL_PACK_ALIGNMENT
        glReadPixels(0, 0, w, h, GL_RGBA, GL_UNSIGNED_BYTE, px.as_mut_ptr() as _);
    }
    // GL reads bottom row first
    let row = (w * 4) as usize;
    let mut out = Vec::with_capacity(px.len());
    for y in (0..h as usize).rev() {
        out.extend_from_slice(&px[y * row..(y + 1) * row]);
    }
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *t = c;
    }
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = table[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

/// a PNG file (RGB, the alpha of the frame is dropped)
pub fn png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w * h * 3 + h) as usize);
    for y in 0..h as usize {
        raw.push(0); // no filter
        for x in 0..w as usize {
            let i = (y * w as usize + x) * 4;
            raw.extend_from_slice(&rgba[i..i + 3]);
        }
    }
    let z = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6);
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut c = kind.to_vec();
        c.extend_from_slice(data);
        out.extend_from_slice(&c);
        out.extend_from_slice(&crc32(&c).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8 bit RGB
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}

/// local date and time (year, month, day, hour, minute, second)
pub fn local_time() -> (i32, u32, u32, u32, u32, u32) {
    #[cfg(windows)]
    {
        #[repr(C)]
        #[derive(Default)]
        struct SystemTime {
            year: u16,
            month: u16,
            dow: u16,
            day: u16,
            hour: u16,
            minute: u16,
            second: u16,
            ms: u16,
        }
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetLocalTime(t: *mut SystemTime);
        }
        let mut t = SystemTime::default();
        unsafe { GetLocalTime(&mut t) };
        (t.year as i32, t.month as u32, t.day as u32, t.hour as u32, t.minute as u32, t.second as u32)
    }
    #[cfg(not(windows))]
    {
        #[repr(C)]
        struct Tm {
            sec: i32,
            min: i32,
            hour: i32,
            mday: i32,
            mon: i32,
            year: i32,
            wday: i32,
            yday: i32,
            isdst: i32,
            gmtoff: i64,
            zone: *const i8,
        }
        unsafe extern "C" {
            fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm;
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let mut tm = Tm { sec: 0, min: 0, hour: 0, mday: 1, mon: 0, year: 70, wday: 0, yday: 0, isdst: 0, gmtoff: 0, zone: std::ptr::null() };
        unsafe { localtime_r(&now, &mut tm) };
        (tm.year + 1900, tm.mon as u32 + 1, tm.mday as u32, tm.hour as u32, tm.min as u32, tm.sec as u32)
    }
}

/// a free file name like "2026-12-19 14-30-05.png" (with " (2)" when taken in the same second)
pub fn file_name() -> PathBuf {
    let (y, mo, d, h, mi, s) = local_time();
    let dir = folder();
    let stem = format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}", y, mo, d, h, mi, s);
    let mut p = dir.join(format!("{}.png", stem));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{} ({}).png", stem, n));
        n += 1;
    }
    p
}

#[cfg(test)]
mod tests {
    #[test]
    fn png_is_well_formed() {
        let px = vec![255u8; 4 * 4 * 3];
        let f = super::png(4, 3, &px);
        assert_eq!(&f[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
        // IHDR crc of a known header
        assert_eq!(&f[12..16], b"IHDR");
        assert_eq!(&f[f.len() - 8..f.len() - 4], b"IEND");
        assert_eq!(super::crc32(b"IEND"), 0xAE42_6082);
    }
}
