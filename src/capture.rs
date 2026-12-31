use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::GUID;
use windows::Win32::Foundation::{COLORREF, HGLOBAL, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
    EndPaint, InvalidateRect, SelectObject, SetBkMode, SetTextColor, BITMAPINFOHEADER,
    BI_RGB, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows::Win32::Graphics::GdiPlus::{
    BitmapData, GdipBitmapLockBits, GdipBitmapUnlockBits, GdipCreateBitmapFromScan0,
    GdipCreateBitmapFromStream, GdipCreateFromHDC, GdipCreatePen1, GdipCreateSolidFill,
    GdipDeleteBrush, GdipDeleteGraphics, GdipDeletePen, GdipDisposeImage, GdipDrawImageRectI,
    GdipDrawRectangle, GdipFillRectangle, GdipGetImageHeight, GdipGetImageWidth,
    GdipSaveImageToStream, GpBitmap, GpBrush, GpGraphics, GpImage, GpPen, GpSolidFill,
    ImageLockModeRead, Status, UnitPixel,
};
const PIXEL_FORMAT_32BPP_ARGB: i32 = 0x0026_200A;
use windows::Win32::System::Com::STREAM_SEEK_SET;
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW,
    LoadCursorW, RegisterClassW, SetWindowLongPtrW, ShowWindow, CREATESTRUCTW,
    GWLP_USERDATA, IDC_CROSS, SW_SHOW, WM_CREATE, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MOUSEMOVE, WM_NCDESTROY, WM_PAINT, WM_RBUTTONUP, WNDCLASSW, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST, WS_POPUP,
};

// GDI+ PNG encoder CLSID: {557CF406-1A04-11D3-9A73-0000F81EF32E}
const CLSID_PNG_ENCODER: GUID = GUID::from_u128(0x557CF406_1A04_11D3_9A73_0000F81EF32E);
const CF_DIB: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapturePurpose {
    ScreenshotVisible,
    ScreenshotFullPage,
    ScreenshotRegion,
    QrScan,
}

pub fn decode_png_bgra(png_bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    if png_bytes.is_empty() {
        return Err("Empty image data".to_string());
    }
    unsafe {
        let Some(stream) = SHCreateMemStream(Some(png_bytes)) else {
            return Err("Failed to create memory stream".to_string());
        };
        let mut bitmap: *mut GpBitmap = ptr::null_mut();
        let st = GdipCreateBitmapFromStream(&stream, &mut bitmap);
        if st != Status(0) || bitmap.is_null() {
            return Err(format!("GDI+ decode failed (status {})", st.0));
        }

        let mut w: u32 = 0;
        let mut h: u32 = 0;
        let _ = GdipGetImageWidth(bitmap as *mut GpImage, &mut w);
        let _ = GdipGetImageHeight(bitmap as *mut GpImage, &mut h);
        if w == 0 || h == 0 {
            let _ = GdipDisposeImage(bitmap as *mut GpImage);
            return Err("Decoded image has zero dimensions".to_string());
        }

        let rect = windows::Win32::Graphics::GdiPlus::Rect {
            X: 0,
            Y: 0,
            Width: w as i32,
            Height: h as i32,
        };
        let mut data = BitmapData::default();
        let lock_st = GdipBitmapLockBits(
            bitmap,
            &rect,
            ImageLockModeRead.0 as u32,
            PIXEL_FORMAT_32BPP_ARGB,
            &mut data,
        );
        if lock_st != Status(0) {
            let _ = GdipDisposeImage(bitmap as *mut GpImage);
            return Err(format!("GdipBitmapLockBits failed (status {})", lock_st.0));
        }

        let row_bytes = (w as usize) * 4;
        let mut out = vec![0u8; row_bytes * (h as usize)];
        let stride = data.Stride;
        let base = data.Scan0 as *const u8;
        for y in 0..(h as usize) {
            let src_row = if stride >= 0 {
                base.add(y * (stride as usize))
            } else {
                base.add(((h as usize) - 1 - y) * ((-stride) as usize))
            };
            ptr::copy_nonoverlapping(src_row, out.as_mut_ptr().add(y * row_bytes), row_bytes);
        }

        let _ = GdipBitmapUnlockBits(bitmap, &mut data);
        let _ = GdipDisposeImage(bitmap as *mut GpImage);
        Ok((w, h, out))
    }
}

pub fn crop_bgra(
    src_w: u32,
    src_h: u32,
    src: &[u8],
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) -> Result<(u32, u32, Vec<u8>), String> {
    if src_w == 0 || src_h == 0 || w == 0 || h == 0 {
        return Err("Invalid crop dimensions".to_string());
    }
    let x0 = x.min(src_w.saturating_sub(1));
    let y0 = y.min(src_h.saturating_sub(1));
    let cw = w.min(src_w - x0).max(1);
    let ch = h.min(src_h - y0).max(1);
    let mut out = vec![0u8; (cw as usize) * (ch as usize) * 4];
    for row in 0..(ch as usize) {
        let src_off = (((y0 as usize) + row) * (src_w as usize) + (x0 as usize)) * 4;
        let dst_off = row * (cw as usize) * 4;
        let len = (cw as usize) * 4;
        if src_off + len <= src.len() {
            out[dst_off..dst_off + len].copy_from_slice(&src[src_off..src_off + len]);
        }
    }
    Ok((cw, ch, out))
}

pub fn encode_bgra_to_png(w: u32, h: u32, bgra: &[u8]) -> Result<Vec<u8>, String> {
    if w == 0 || h == 0 || bgra.len() < (w as usize) * (h as usize) * 4 {
        return Err("Invalid BGRA buffer".to_string());
    }
    unsafe {
        let stride = (w as i32) * 4;
        let mut bitmap: *mut GpBitmap = ptr::null_mut();
        let st = GdipCreateBitmapFromScan0(
            w as i32,
            h as i32,
            stride,
            PIXEL_FORMAT_32BPP_ARGB,
            Some(bgra.as_ptr()),
            &mut bitmap,
        );
        if st != Status(0) || bitmap.is_null() {
            return Err(format!("GdipCreateBitmapFromScan0 failed (status {})", st.0));
        }
        let Some(stream) = SHCreateMemStream(None) else {
            let _ = GdipDisposeImage(bitmap as *mut GpImage);
            return Err("Failed to allocate PNG output stream".to_string());
        };
        let save_st = GdipSaveImageToStream(
            bitmap as *mut GpImage,
            &stream,
            &CLSID_PNG_ENCODER,
            ptr::null(),
        );
        let _ = GdipDisposeImage(bitmap as *mut GpImage);
        if save_st != Status(0) {
            return Err(format!("GdipSaveImageToStream failed (status {})", save_st.0));
        }
        let _ = stream.Seek(0, STREAM_SEEK_SET, None);
        let mut png = Vec::new();
        let mut buf = [0u8; 32768];
        loop {
            let mut read = 0u32;
            let hr = stream.Read(buf.as_mut_ptr() as *mut c_void, buf.len() as u32, Some(&mut read));
            if hr.is_err() || read == 0 {
                break;
            }
            png.extend_from_slice(&buf[..read as usize]);
        }
        Ok(png)
    }
}

pub fn copy_bgra_to_clipboard(hwnd: HWND, w: u32, h: u32, bgra: &[u8]) -> Result<(), String> {
    if w == 0 || h == 0 || bgra.len() < (w as usize) * (h as usize) * 4 {
        return Err("Invalid image buffer for clipboard".to_string());
    }
    let header_size = std::mem::size_of::<BITMAPINFOHEADER>();
    let row_bytes = (w as usize) * 4;
    let pixels_size = row_bytes * (h as usize);
    let total_size = header_size + pixels_size;

    let bmi = BITMAPINFOHEADER {
        biSize: header_size as u32,
        biWidth: w as i32,
        biHeight: h as i32, // positive = bottom-up DIB
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: pixels_size as u32,
        ..Default::default()
    };

    unsafe {
        let hmem: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, total_size)
            .map_err(|e| format!("GlobalAlloc failed: {e}"))?;
        let ptr = GlobalLock(hmem) as *mut u8;
        if ptr.is_null() {
            return Err("GlobalLock failed".to_string());
        }
        ptr::copy_nonoverlapping(&bmi as *const _ as *const u8, ptr, header_size);
        let dst_pixels = ptr.add(header_size);
        for y in 0..(h as usize) {
            let src_y = (h as usize) - 1 - y;
            let src_off = src_y * row_bytes;
            ptr::copy_nonoverlapping(bgra.as_ptr().add(src_off), dst_pixels.add(y * row_bytes), row_bytes);
        }
        let _ = GlobalUnlock(hmem);

        if OpenClipboard(Some(hwnd)).is_err() {
            return Err("Failed to open clipboard".to_string());
        }
        let _ = EmptyClipboard();
        let res = SetClipboardData(CF_DIB, Some(windows::Win32::Foundation::HANDLE(hmem.0)));
        let _ = CloseClipboard();
        if res.is_err() {
            return Err("Failed to copy image to clipboard".to_string());
        }
    }
    Ok(())
}

pub fn decode_qr_from_bgra(w: u32, h: u32, bgra: &[u8]) -> Result<Vec<String>, String> {
    if w == 0 || h == 0 || bgra.len() < (w as usize) * (h as usize) * 4 {
        return Err("Invalid image buffer for QR scan".to_string());
    }
    let wi = w as usize;
    let hi = h as usize;
    let mut luma = Vec::with_capacity(wi * hi);
    for px in bgra.chunks_exact(4).take(wi * hi) {
        let b = px[0] as u32;
        let g = px[1] as u32;
        let r = px[2] as u32;
        luma.push(((r * 299 + g * 587 + b * 114) / 1000) as u8);
    }

    let mut img = rqrr::PreparedImage::prepare_from_greyscale(wi, hi, |x, y| luma[y * wi + x]);
    let grids = img.detect_grids();
    let mut results = Vec::new();
    for grid in grids {
        if let Ok((_meta, content)) = grid.decode() {
            let trimmed = content.trim().to_string();
            if !trimmed.is_empty() && !results.contains(&trimmed) {
                results.push(trimmed);
            }
        }
    }
    Ok(results)
}

pub fn save_screenshot_png(base_dir: &Path, png_bytes: &[u8], prefix: &str) -> Result<PathBuf, String> {
    let dir = base_dir.join("Screenshots");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create Screenshots folder: {e}"))?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let safe_prefix: String = prefix
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let base = if safe_prefix.is_empty() {
        format!("screenshot-{ts}")
    } else {
        format!("{safe_prefix}-{ts}")
    };
    let mut path = dir.join(format!("{base}.png"));
    let mut idx = 1u32;
    while path.exists() {
        path = dir.join(format!("{base}-{idx}.png"));
        idx += 1;
    }
    fs::write(&path, png_bytes).map_err(|e| format!("Failed to save screenshot: {e}"))?;
    Ok(path)
}

pub type RegionCallback = Box<dyn FnOnce(Option<(u32, u32, Vec<u8>)>)>;

struct OverlayState {
    src_w: u32,
    src_h: u32,
    bgra: Vec<u8>,
    dragging: bool,
    start_x: i32,
    start_y: i32,
    cur_x: i32,
    cur_y: i32,
    callback: Option<RegionCallback>,
}

impl OverlayState {
    fn selection_rect(&self) -> Option<(i32, i32, i32, i32)> {
        if !self.dragging {
            return None;
        }
        let x0 = self.start_x.min(self.cur_x);
        let y0 = self.start_y.min(self.cur_y);
        let x1 = self.start_x.max(self.cur_x);
        let y1 = self.start_y.max(self.cur_y);
        if (x1 - x0) < 4 || (y1 - y0) < 4 {
            return None;
        }
        Some((x0, y0, x1, y1))
    }
}

static OVERLAY_CLASS_ONCE: std::sync::Once = std::sync::Once::new();
const OVERLAY_CLASS: &str = "KryonWebRegionSelectOverlay";

pub fn open_region_select_overlay(
    parent_hwnd: HWND,
    screen_rect: RECT,
    src_w: u32,
    src_h: u32,
    bgra: Vec<u8>,
    callback: RegionCallback,
) -> Result<(), String> {
    let class_w: Vec<u16> = OVERLAY_CLASS.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let hinst = GetModuleHandleW(None).map_err(|e| format!("GetModuleHandleW failed: {e}"))?;
        OVERLAY_CLASS_ONCE.call_once(|| {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(overlay_wndproc),
                hInstance: hinst.into(),
                hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
                lpszClassName: windows::core::PCWSTR(class_w.as_ptr()),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
        });

        let w = (screen_rect.right - screen_rect.left).max(1);
        let h = (screen_rect.bottom - screen_rect.top).max(1);
        let state = Box::new(OverlayState {
            src_w,
            src_h,
            bgra,
            dragging: false,
            start_x: 0,
            start_y: 0,
            cur_x: 0,
            cur_y: 0,
            callback: Some(callback),
        });
        let raw = Box::into_raw(state);
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            windows::core::PCWSTR(class_w.as_ptr()),
            windows::core::w!("Select Region"),
            WS_POPUP,
            screen_rect.left,
            screen_rect.top,
            w,
            h,
            Some(parent_hwnd),
            None,
            Some(hinst.into()),
            Some(raw as *const c_void),
        );
        match hwnd {
            Ok(hw) if !hw.0.is_null() => {
                let _ = ShowWindow(hw, SW_SHOW);
                let _ = SetFocus(Some(hw));
                Ok(())
            }
            _ => {
                drop(Box::from_raw(raw));
                Err("Failed to create region select overlay".to_string())
            }
        }
    }
}

unsafe extern "system" fn overlay_wndproc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return LRESULT(0);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut OverlayState;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *ptr;

    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let cw = (rc.right - rc.left).max(1);
            let ch = (rc.bottom - rc.top).max(1);

            let mem_dc = CreateCompatibleDC(Some(hdc));
            let mem_bmp = CreateCompatibleBitmap(hdc, cw, ch);
            let old_bmp = SelectObject(mem_dc, mem_bmp.into());

            let mut g: *mut GpGraphics = ptr::null_mut();
            if GdipCreateFromHDC(mem_dc, &mut g) == Status(0) && !g.is_null() {
                let mut src_bmp: *mut GpBitmap = ptr::null_mut();
                if GdipCreateBitmapFromScan0(
                    state.src_w as i32,
                    state.src_h as i32,
                    (state.src_w as i32) * 4,
                    PIXEL_FORMAT_32BPP_ARGB,
                    Some(state.bgra.as_ptr()),
                    &mut src_bmp,
                ) == Status(0)
                    && !src_bmp.is_null()
                {
                    let _ = GdipDrawImageRectI(g, src_bmp as *mut GpImage, 0, 0, cw, ch);

                    // Dim overlay
                    let mut dim: *mut GpSolidFill = ptr::null_mut();
                    let _ = GdipCreateSolidFill(0x88000000, &mut dim);
                    if let Some((x0, y0, x1, y1)) = state.selection_rect() {
                        if !dim.is_null() {
                            let _ = GdipFillRectangle(g, dim as *mut GpBrush, 0.0, 0.0, cw as f32, y0 as f32);
                            let _ = GdipFillRectangle(g, dim as *mut GpBrush, 0.0, y1 as f32, cw as f32, (ch - y1) as f32);
                            let _ = GdipFillRectangle(g, dim as *mut GpBrush, 0.0, y0 as f32, x0 as f32, (y1 - y0) as f32);
                            let _ = GdipFillRectangle(g, dim as *mut GpBrush, x1 as f32, y0 as f32, (cw - x1) as f32, (y1 - y0) as f32);
                        }
                        let mut pen: *mut GpPen = ptr::null_mut();
                        let _ = GdipCreatePen1(0xFF38BDF8, 2.0, UnitPixel, &mut pen);
                        if !pen.is_null() {
                            let _ = GdipDrawRectangle(
                                g,
                                pen,
                                x0 as f32,
                                y0 as f32,
                                (x1 - x0) as f32,
                                (y1 - y0) as f32,
                            );
                            let _ = GdipDeletePen(pen);
                        }
                    } else if !dim.is_null() {
                        let _ = GdipFillRectangle(g, dim as *mut GpBrush, 0.0, 0.0, cw as f32, ch as f32);
                    }
                    if !dim.is_null() {
                        let _ = GdipDeleteBrush(dim as *mut GpBrush);
                    }
                    let _ = GdipDisposeImage(src_bmp as *mut GpImage);
                }
                let _ = GdipDeleteGraphics(g);
            }

            let _ = SetBkMode(mem_dc, TRANSPARENT);
            let _ = SetTextColor(mem_dc, COLORREF(0x00FFFFFF));
            let _ = BitBlt(hdc, 0, 0, cw, ch, Some(mem_dc), 0, 0, SRCCOPY);
            SelectObject(mem_dc, old_bmp);
            let _ = DeleteObject(mem_bmp.into());
            let _ = DeleteDC(mem_dc);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            state.dragging = true;
            state.start_x = x;
            state.start_y = y;
            state.cur_x = x;
            state.cur_y = y;
            let _ = SetCapture(hwnd);
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if state.dragging {
                state.cur_x = (lparam.0 & 0xFFFF) as i16 as i32;
                state.cur_y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            let sel = state.selection_rect();
            state.dragging = false;
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let cw = (rc.right - rc.left).max(1) as f32;
            let ch = (rc.bottom - rc.top).max(1) as f32;
            let result = sel.and_then(|(x0, y0, x1, y1)| {
                let sx = state.src_w as f32 / cw;
                let sy = state.src_h as f32 / ch;
                let bx = (x0.max(0) as f32 * sx).round() as u32;
                let by = (y0.max(0) as f32 * sy).round() as u32;
                let bw = ((x1 - x0).max(8) as f32 * sx).round() as u32;
                let bh = ((y1 - y0).max(8) as f32 * sy).round() as u32;
                crop_bgra(state.src_w, state.src_h, &state.bgra, bx, by, bw, bh).ok()
            });
            if let Some(cb) = state.callback.take() {
                cb(result);
            }
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_RBUTTONUP => {
            if let Some(cb) = state.callback.take() {
                cb(None);
            }
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wparam.0 as u32 == VK_ESCAPE.0 as u32 {
                if let Some(cb) = state.callback.take() {
                    cb(None);
                }
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            if let Some(cb) = state.callback.take() {
                cb(None);
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Box::from_raw(ptr));
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_bgra_within_bounds() {
        let mut src = vec![0u8; 4 * 4 * 4];
        // Mark pixel (2, 1) with RGBA = (10, 20, 30, 255)
        let idx = (4 + 2) * 4;
        src[idx..idx + 4].copy_from_slice(&[30, 20, 10, 255]);
        let (cw, ch, out) = crop_bgra(4, 4, &src, 2, 1, 10, 10).unwrap();
        assert_eq!((cw, ch), (2, 3));
        assert_eq!(&out[0..4], &[30, 20, 10, 255]);
    }

    #[test]
    fn saves_screenshot_png_with_unique_names() {
        let tmp = std::env::temp_dir().join(format!("kryonweb_shot_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let p1 = save_screenshot_png(&tmp, b"png1", "visible").unwrap();
        let p2 = save_screenshot_png(&tmp, b"png2", "visible").unwrap();
        assert!(p1.is_file());
        assert!(p2.is_file());
        assert_ne!(p1, p2);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn qr_decoder_handles_blank_image_without_error() {
        let bgra = vec![255u8; 64 * 64 * 4];
        let found = decode_qr_from_bgra(64, 64, &bgra).unwrap();
        assert!(found.is_empty());
    }
}
