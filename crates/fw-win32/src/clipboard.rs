use crate::Win32Error;

/// Build a standard bottom-up 32-bit `CF_DIB` buffer (`BITMAPINFOHEADER` + BGRA pixels)
/// with alpha composited onto a white background for universal Win32 app compatibility.
pub fn build_dib_buffer(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, Win32Error> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| Win32Error::ClipboardFailed("image dimensions overflow".to_string()))?;
    if rgba.len() != expected || width == 0 || height == 0 {
        return Err(Win32Error::ClipboardFailed("invalid RGBA buffer dimensions".to_string()));
    }

    let mut out = Vec::with_capacity(40 + expected);
    // BITMAPINFOHEADER (40 bytes)
    out.extend_from_slice(&40u32.to_le_bytes()); // biSize
    out.extend_from_slice(&(width as i32).to_le_bytes()); // biWidth
    out.extend_from_slice(&(height as i32).to_le_bytes()); // biHeight (positive = bottom-up)
    out.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    out.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    out.extend_from_slice(&0u32.to_le_bytes()); // biCompression (BI_RGB)
    out.extend_from_slice(&(expected as u32).to_le_bytes()); // biSizeImage
    out.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    out.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    out.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

    let row_bytes = (width as usize) * 4;
    for y in (0..height as usize).rev() {
        let row_start = y * row_bytes;
        let row = &rgba[row_start..row_start + row_bytes];
        for px in row.as_chunks::<4>().0 {
            let [r, g, b, a] = *px;
            let (fr, fg, fb) = if a == 255 {
                (r, g, b)
            } else {
                let alpha = a as u16;
                let inv = 255 - alpha;
                (
                    ((r as u16 * alpha + 255 * inv) / 255) as u8,
                    ((g as u16 * alpha + 255 * inv) / 255) as u8,
                    ((b as u16 * alpha + 255 * inv) / 255) as u8,
                )
            };
            out.extend_from_slice(&[fb, fg, fr, 255]);
        }
    }

    Ok(out)
}

#[cfg(windows)]
mod platform {
    use std::ptr;
    use std::thread;
    use std::time::Duration;

    use windows::core::w;
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    use super::build_dib_buffer;
    use crate::Win32Error;

    const CF_DIB: u32 = 8;
    const CF_UNICODETEXT: u32 = 13;

    struct ClipboardGuard;

    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }

    fn open_clipboard_with_retry() -> Result<ClipboardGuard, Win32Error> {
        let mut last_err = String::new();
        for attempt in 0..5 {
            let res = unsafe { OpenClipboard(HWND::default()) };
            if res.is_ok() {
                return Ok(ClipboardGuard);
            }
            last_err = res.err().map(|e| e.to_string()).unwrap_or_default();
            if attempt < 4 {
                thread::sleep(Duration::from_millis(15));
            }
        }
        Err(Win32Error::ClipboardFailed(format!(
            "could not open Windows clipboard: {last_err}"
        )))
    }

    fn set_global_format(format: u32, bytes: &[u8]) -> Result<(), Win32Error> {
        unsafe {
            let hglobal: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, bytes.len())
                .map_err(|e| Win32Error::ClipboardFailed(format!("GlobalAlloc failed: {e}")))?;
            let ptr = GlobalLock(hglobal);
            if ptr.is_null() {
                let _ = GlobalFree(hglobal);
                return Err(Win32Error::ClipboardFailed("GlobalLock returned null".to_string()));
            }
            ptr::copy_nonoverlapping(bytes.as_ptr(), ptr.cast::<u8>(), bytes.len());
            let _ = GlobalUnlock(hglobal);

            // Once SetClipboardData succeeds, Windows owns `hglobal` and frees it later.
            if let Err(err) = SetClipboardData(format, HANDLE(hglobal.0)) {
                let _ = GlobalFree(hglobal);
                return Err(Win32Error::ClipboardFailed(format!("SetClipboardData failed: {err}")));
            }
        }
        Ok(())
    }

    pub fn copy_text_to_clipboard(text: &str) -> Result<(), Win32Error> {
        let mut utf16: Vec<u16> = text.encode_utf16().collect();
        utf16.push(0);
        let bytes: Vec<u8> = utf16.iter().flat_map(|u| u.to_le_bytes()).collect();

        let _guard = open_clipboard_with_retry()?;
        unsafe {
            EmptyClipboard()
                .map_err(|e| Win32Error::ClipboardFailed(format!("EmptyClipboard failed: {e}")))?;
        }
        set_global_format(CF_UNICODETEXT, &bytes)
    }

    pub fn copy_image_to_clipboard(
        width: u32,
        height: u32,
        rgba: &[u8],
        png_bytes: &[u8],
    ) -> Result<(), Win32Error> {
        let dib = build_dib_buffer(width, height, rgba)?;

        let _guard = open_clipboard_with_retry()?;
        unsafe {
            EmptyClipboard()
                .map_err(|e| Win32Error::ClipboardFailed(format!("EmptyClipboard failed: {e}")))?;
        }

        // Modern apps (Discord, LINE, Chrome, Figma, Word) read `"PNG"` first to preserve alpha.
        if !png_bytes.is_empty() {
            let png_fmt = unsafe { RegisterClipboardFormatW(w!("PNG")) };
            if png_fmt != 0 {
                let _ = set_global_format(png_fmt, png_bytes);
            }
        }

        // Classic Win32 apps fall back to standard 32-bit bottom-up CF_DIB.
        set_global_format(CF_DIB, &dib)
    }
}

#[cfg(not(windows))]
mod platform {
    use crate::Win32Error;

    pub fn copy_text_to_clipboard(_text: &str) -> Result<(), Win32Error> {
        Ok(())
    }

    pub fn copy_image_to_clipboard(
        _width: u32,
        _height: u32,
        _rgba: &[u8],
        _png_bytes: &[u8],
    ) -> Result<(), Win32Error> {
        Ok(())
    }
}

pub use platform::{copy_image_to_clipboard, copy_text_to_clipboard};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dib_buffer_encodes_bottom_up_bgra_with_white_alpha_flatten() {
        // 2x2 image:
        // Row 0 (top):    red opaque [255,0,0,255], transparent [0,0,0,0]
        // Row 1 (bottom): blue opaque [0,0,255,255], green 50% [0,255,0,128]
        let rgba = [
            255, 0, 0, 255, 0, 0, 0, 0, // top
            0, 0, 255, 255, 0, 255, 0, 128, // bottom
        ];
        let dib = build_dib_buffer(2, 2, &rgba).expect("valid RGBA should build DIB");
        assert_eq!(dib.len(), 40 + 16);
        assert_eq!(u32::from_le_bytes(dib[0..4].try_into().unwrap()), 40);
        assert_eq!(i32::from_le_bytes(dib[4..8].try_into().unwrap()), 2);
        assert_eq!(i32::from_le_bytes(dib[8..12].try_into().unwrap()), 2);
        assert_eq!(u16::from_le_bytes(dib[14..16].try_into().unwrap()), 32);

        // First stored row is bottom row (blue opaque BGRA, green flattened onto white).
        assert_eq!(&dib[40..44], &[255, 0, 0, 255]);
        assert_eq!(dib[44], 127); // B
        assert_eq!(dib[45], 255); // G
        assert_eq!(dib[46], 127); // R
        assert_eq!(dib[47], 255); // A

        // Second stored row is top row (red opaque BGRA, fully transparent -> white).
        assert_eq!(&dib[48..52], &[0, 0, 255, 255]);
        assert_eq!(&dib[52..56], &[255, 255, 255, 255]);
    }
}
