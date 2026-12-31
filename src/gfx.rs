use crate::svg_icon::draw_svg_icon;
use crate::theme::Rgb;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, DeleteDC, DeleteObject,
    DrawTextW, GetTextMetricsW, SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY,
    DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_RTLREADING, DT_SINGLELINE,
    DT_VCENTER, DT_WORDBREAK,
    FW_BOLD, FW_LIGHT, FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD, HBITMAP, HDC, HFONT, HGDIOBJ, SRCCOPY,
    TEXTMETRICW, TRANSPARENT,
};

static UI_RTL: AtomicBool = AtomicBool::new(false);

pub fn set_ui_rtl(rtl: bool) {
    UI_RTL.store(rtl, Relaxed);
}

pub fn is_ui_rtl() -> bool {
    UI_RTL.load(Relaxed)
}
use windows::Win32::Graphics::GdiPlus::{
    CombineModeReplace, FillModeAlternate, GdipAddPathArc, GdipAddPathEllipse,
    GdipClosePathFigure, GdipCreateBitmapFromFile, GdipCreateBitmapFromScan0,
    GdipCreateBitmapFromStream, GdipCreateFromHDC,
    GdipCreateLineBrushFromRect, GdipCreatePath, GdipCreatePathGradientFromPath, GdipCreatePen1,
    GdipCreatePen2, GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteGraphics, GdipDeletePath,
    GdipDeletePen, GdipDisposeImage, GdipDrawEllipse, GdipDrawImageRect, GdipDrawImageRectRect,
    GdipDrawLine, GdipDrawPath, GdipFillEllipse, GdipFillPath, GdipFillPolygon, GdipFillRectangle,
    GdipGetImageGraphicsContext, GdipGetImageHeight, GdipGetImageWidth, GdipResetClip,
    GdipSetClipPath,
    GdipSetInterpolationMode, GdipSetPathGradientCenterColor, GdipSetPathGradientCenterPoint,
    GdipSetPathGradientFocusScales, GdipSetPathGradientSurroundColorsWithCount, GdipSetPenEndCap,
    GdipSetPenLineJoin, GdipSetPenStartCap, GdipSetSmoothingMode, GdiplusShutdown, GdiplusStartup,
    GdiplusStartupInput, GpBitmap, GpBrush, GpGraphics, GpImage, GpLineGradient, GpPath,
    GpPathGradient, GpPen, GpSolidFill, InterpolationModeHighQualityBicubic, LineCapRound,
    LineJoinRound, LinearGradientModeForwardDiagonal, LinearGradientModeHorizontal,
    LinearGradientModeVertical, PointF, RectF, SmoothingModeAntiAlias, Status, UnitPixel,
    WrapModeTileFlipXY,
};
use windows::Win32::UI::Shell::SHCreateMemStream;

pub struct GdiPlusGuard {
    token: usize,
}

impl GdiPlusGuard {
    pub fn init() -> Option<Self> {
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: 0,
            SuppressBackgroundThread: false.into(),
            SuppressExternalCodecs: false.into(),
        };
        let mut token: usize = 0;
        let status = unsafe { GdiplusStartup(&mut token, &input, ptr::null_mut()) };
        if status == Status(0) {
            Some(Self { token })
        } else {
            None
        }
    }
}

impl Drop for GdiPlusGuard {
    fn drop(&mut self) {
        unsafe {
            GdiplusShutdown(self.token);
        }
    }
}

pub struct GdiImage {
    ptr: *mut GpImage,
}

impl GdiImage {
    pub fn from_png_bytes(bytes: &[u8]) -> Option<Self> {
        unsafe {
            let stream = SHCreateMemStream(Some(bytes))?;
            let mut bitmap: *mut GpBitmap = ptr::null_mut();
            let status = GdipCreateBitmapFromStream(&stream, &mut bitmap);
            if status == Status(0) && !bitmap.is_null() {
                Some(Self {
                    ptr: bitmap as *mut GpImage,
                })
            } else {
                None
            }
        }
    }

    pub fn from_png_bytes_scaled(bytes: &[u8], max_w: u32, max_h: u32) -> Option<Self> {
        let src = Self::from_png_bytes(bytes)?;
        let (sw, sh) = src.dimensions();
        if sw == 0 || sh == 0 {
            return None;
        }
        if sw <= max_w && sh <= max_h {
            return Some(src);
        }
        let scale = (max_w as f32 / sw as f32).min(max_h as f32 / sh as f32);
        let tw = ((sw as f32 * scale).round() as u32).max(1);
        let th = ((sh as f32 * scale).round() as u32).max(1);
        unsafe {
            let mut dst_bmp: *mut GpBitmap = ptr::null_mut();
            // PixelFormat32bppARGB = 0x0026200A
            if GdipCreateBitmapFromScan0(
                tw as i32,
                th as i32,
                0,
                0x0026200A,
                None,
                &mut dst_bmp,
            ) != Status(0)
                || dst_bmp.is_null()
            {
                return Some(src);
            }
            let mut g: *mut GpGraphics = ptr::null_mut();
            if GdipGetImageGraphicsContext(dst_bmp as *mut GpImage, &mut g) == Status(0)
                && !g.is_null()
            {
                let _ = GdipSetSmoothingMode(g, SmoothingModeAntiAlias);
                let _ = GdipSetInterpolationMode(g, InterpolationModeHighQualityBicubic);
                let _ = GdipDrawImageRect(g, src.raw(), 0.0, 0.0, tw as f32, th as f32);
                let _ = GdipDeleteGraphics(g);
                Some(Self {
                    ptr: dst_bmp as *mut GpImage,
                })
            } else {
                let _ = GdipDisposeImage(dst_bmp as *mut GpImage);
                Some(src)
            }
        }
    }

    pub fn from_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Self> {
        let expected = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
        if width == 0 || height == 0 || rgba.len() < expected {
            return None;
        }
        // Build a top-down 32-bit BGRA BMP in memory so GDI+ owns its pixel buffer safely.
        let file_header_len = 14usize;
        let info_header_len = 40usize;
        let pixel_offset = (file_header_len + info_header_len) as u32;
        let total_size = pixel_offset as usize + expected;
        let mut bmp = Vec::with_capacity(total_size);
        bmp.extend_from_slice(b"BM");
        bmp.extend_from_slice(&(total_size as u32).to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&pixel_offset.to_le_bytes());

        bmp.extend_from_slice(&(info_header_len as u32).to_le_bytes());
        bmp.extend_from_slice(&(width as i32).to_le_bytes());
        bmp.extend_from_slice(&(-(height as i32)).to_le_bytes()); // top-down
        bmp.extend_from_slice(&1u16.to_le_bytes()); // planes
        bmp.extend_from_slice(&32u16.to_le_bytes()); // bpp
        bmp.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        bmp.extend_from_slice(&(expected as u32).to_le_bytes());
        bmp.extend_from_slice(&0i32.to_le_bytes());
        bmp.extend_from_slice(&0i32.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());

        for px in rgba[..expected].chunks_exact(4) {
            bmp.push(px[2]); // B
            bmp.push(px[1]); // G
            bmp.push(px[0]); // R
            bmp.push(px[3]); // A
        }
        Self::from_png_bytes(&bmp)
    }

    pub fn from_webp_bytes(bytes: &[u8]) -> Option<Self> {
        let (w, h, rgba) = decode_webp_rgba(bytes)?;
        Self::from_rgba(w, h, &rgba)
    }

    pub fn from_webp_bytes_thumb(bytes: &[u8], max_w: u32, max_h: u32) -> Option<Self> {
        let (w, h, rgba) = decode_webp_rgba(bytes)?;
        if w <= max_w && h <= max_h {
            return Self::from_rgba(w, h, &rgba);
        }
        let scale = (max_w as f32 / w as f32).min(max_h as f32 / h as f32);
        let tw = ((w as f32 * scale).round() as u32).max(1);
        let th = ((h as f32 * scale).round() as u32).max(1);
        let small = downscale_rgba_bilinear(&rgba, w, h, tw, th);
        Self::from_rgba(tw, th, &small)
    }

    pub fn from_image_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            Self::from_webp_bytes(bytes)
        } else {
            Self::from_png_bytes(bytes)
        }
    }

    pub fn from_file(path: &std::path::Path) -> Option<Self> {
        let bytes = std::fs::read(path).ok()?;
        if let Some(img) = Self::from_image_bytes(&bytes) {
            return Some(img);
        }
        let wide = windows::core::HSTRING::from(path.as_os_str());
        unsafe {
            let mut bitmap: *mut GpBitmap = ptr::null_mut();
            if GdipCreateBitmapFromFile(&wide, &mut bitmap) == Status(0) && !bitmap.is_null() {
                Some(Self {
                    ptr: bitmap as *mut GpImage,
                })
            } else {
                None
            }
        }
    }

    pub fn dimensions(&self) -> (u32, u32) {
        let (mut w, mut h) = (0u32, 0u32);
        unsafe {
            let _ = GdipGetImageWidth(self.ptr, &mut w);
            let _ = GdipGetImageHeight(self.ptr, &mut h);
        }
        (w, h)
    }

    pub fn raw(&self) -> *mut GpImage {
        self.ptr
    }
}

impl Drop for GdiImage {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                let _ = GdipDisposeImage(self.ptr);
            }
        }
    }
}

pub struct GfxAssets {
    pub icon_small: Option<GdiImage>,
    pub logo_large: Option<GdiImage>,
    dpi: u32,
    pub font_ui: HFONT,
    pub font_ui_sm: HFONT,
    pub font_ui_bold: HFONT,
    pub font_title: HFONT,
    pub font_subtitle: HFONT,
    pub font_clock: HFONT,
    pub font_badge: HFONT,
    pub edit_height: i32,
}

impl GfxAssets {
    pub fn new(dpi: u32) -> Self {
        let mut assets = Self {
            icon_small: GdiImage::from_png_bytes(include_bytes!("../assets/icon.png")),
            logo_large: GdiImage::from_png_bytes(include_bytes!("../assets/logo.png")),
            dpi,
            font_ui: HFONT::default(),
            font_ui_sm: HFONT::default(),
            font_ui_bold: HFONT::default(),
            font_title: HFONT::default(),
            font_subtitle: HFONT::default(),
            font_clock: HFONT::default(),
            font_badge: HFONT::default(),
            edit_height: 20,
        };
        assets.rebuild_fonts(dpi);
        assets
    }

    pub fn rebuild_fonts(&mut self, dpi: u32) {
        self.free_fonts();
        self.dpi = dpi;
        self.font_ui = create_ui_font(dpi, 13, FW_NORMAL.0 as i32);
        self.font_ui_sm = create_ui_font(dpi, 12, FW_MEDIUM.0 as i32);
        self.font_ui_bold = create_ui_font(dpi, 13, FW_SEMIBOLD.0 as i32);
        self.font_title = create_ui_font(dpi, 32, FW_BOLD.0 as i32);
        self.font_subtitle = create_ui_font(dpi, 14, FW_NORMAL.0 as i32);
        self.font_clock = create_ui_font(dpi, 92, FW_LIGHT.0 as i32);
        self.font_badge = create_ui_font(dpi, 11, FW_SEMIBOLD.0 as i32);
        self.edit_height = measure_font_height(self.font_ui).max((18 * dpi as i32 + 48) / 96);
    }

    #[allow(dead_code)]
    pub fn dpi(&self) -> u32 {
        self.dpi
    }

    fn free_fonts(&mut self) {
        unsafe {
            for f in [
                &mut self.font_ui,
                &mut self.font_ui_sm,
                &mut self.font_ui_bold,
                &mut self.font_title,
                &mut self.font_subtitle,
                &mut self.font_clock,
                &mut self.font_badge,
            ] {
                if !f.is_invalid() {
                    let _ = DeleteObject(HGDIOBJ(f.0));
                    *f = HFONT::default();
                }
            }
        }
    }
}

pub fn measure_font_height(font: HFONT) -> i32 {
    unsafe {
        let dc = windows::Win32::Graphics::Gdi::GetDC(None);
        if dc.is_invalid() {
            return 20;
        }
        let old = SelectObject(dc, HGDIOBJ(font.0));
        let mut tm = TEXTMETRICW::default();
        let ok = GetTextMetricsW(dc, &mut tm).as_bool();
        let _ = SelectObject(dc, old);
        let _ = windows::Win32::Graphics::Gdi::ReleaseDC(None, dc);
        if ok { tm.tmHeight + 2 } else { 20 }
    }
}

impl Drop for GfxAssets {
    fn drop(&mut self) {
        self.free_fonts();
    }
}

pub fn create_ui_font(dpi: u32, logical_px: i32, weight: i32) -> HFONT {
    let height = -((logical_px * dpi as i32 + 48) / 96);
    let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
    let mut name = [0u16; 32];
    let copy_len = face.len().min(32);
    name[..copy_len].copy_from_slice(&face[..copy_len]);
    let lf = windows::Win32::Graphics::Gdi::LOGFONTW {
        lfHeight: height,
        lfWeight: weight,
        lfQuality: CLEARTYPE_QUALITY,
        lfFaceName: name,
        ..Default::default()
    };
    unsafe { CreateFontW(
        lf.lfHeight, 0, 0, 0, lf.lfWeight, 0, 0, 0,
        lf.lfCharSet,
        lf.lfOutPrecision,
        lf.lfClipPrecision,
        lf.lfQuality,
        lf.lfPitchAndFamily as u32,
        windows::core::PCWSTR(lf.lfFaceName.as_ptr()),
    ) }
}

pub struct DoubleBuffer {
    target_hdc: HDC,
    mem_dc: HDC,
    bitmap: HBITMAP,
    old_bitmap: HGDIOBJ,
    width: i32,
    height: i32,
}

impl DoubleBuffer {
    pub fn new(target_hdc: HDC, width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 {
            return None;
        }
        unsafe {
            let mem_dc = CreateCompatibleDC(Some(target_hdc));
            if mem_dc.is_invalid() {
                return None;
            }
            let bitmap = CreateCompatibleBitmap(target_hdc, width, height);
            if bitmap.is_invalid() {
                let _ = DeleteDC(mem_dc);
                return None;
            }
            let old_bitmap = SelectObject(mem_dc, HGDIOBJ(bitmap.0));
            Some(Self {
                target_hdc,
                mem_dc,
                bitmap,
                old_bitmap,
                width,
                height,
            })
        }
    }

    pub fn hdc(&self) -> HDC {
        self.mem_dc
    }

    pub fn present(&self) {
        unsafe {
            let _ = BitBlt(
                self.target_hdc,
                0,
                0,
                self.width,
                self.height,
                Some(self.mem_dc),
                0,
                0,
                SRCCOPY,
            );
        }
    }
}

impl Drop for DoubleBuffer {
    fn drop(&mut self) {
        self.present();
        unsafe {
            let _ = SelectObject(self.mem_dc, self.old_bitmap);
            let _ = DeleteObject(HGDIOBJ(self.bitmap.0));
            let _ = DeleteDC(self.mem_dc);
        }
    }
}

pub struct Canvas {
    graphics: *mut GpGraphics,
}

impl Canvas {
    pub fn from_hdc(hdc: HDC) -> Option<Self> {
        let mut graphics: *mut GpGraphics = ptr::null_mut();
        unsafe {
            let status = GdipCreateFromHDC(hdc, &mut graphics);
            if status == Status(0) && !graphics.is_null() {
                let _ = GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
                let _ = GdipSetInterpolationMode(graphics, InterpolationModeHighQualityBicubic);
                Some(Self { graphics })
            } else {
                None
            }
        }
    }

    pub fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, color: Rgb, alpha: u8) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        unsafe {
            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(color.argb(alpha), &mut brush) == Status(0) && !brush.is_null() {
                let _ = GdipFillRectangle(self.graphics, brush as *mut GpBrush, x, y, w, h);
                let _ = GdipDeleteBrush(brush as *mut GpBrush);
            }
        }
    }

    pub fn fill_round_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, color: Rgb, alpha: u8) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let path = make_round_rect_path(x, y, w, h, r);
        if path.is_null() {
            return;
        }
        unsafe {
            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(color.argb(alpha), &mut brush) == Status(0) && !brush.is_null() {
                let _ = GdipFillPath(self.graphics, brush as *mut GpBrush, path);
                let _ = GdipDeleteBrush(brush as *mut GpBrush);
            }
            let _ = GdipDeletePath(path);
        }
    }

    pub fn stroke_round_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        stroke: f32,
        color: Rgb,
        alpha: u8,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let path = make_round_rect_path(x, y, w, h, r);
        if path.is_null() {
            return;
        }
        unsafe {
            let mut pen: *mut GpPen = ptr::null_mut();
            if GdipCreatePen1(color.argb(alpha), stroke, UnitPixel, &mut pen) == Status(0)
                && !pen.is_null()
            {
                let _ = GdipDrawPath(self.graphics, pen, path);
                let _ = GdipDeletePen(pen);
            }
            let _ = GdipDeletePath(path);
        }
    }

    pub fn set_clip_round_rect(&self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let path = make_round_rect_path(x, y, w, h, r);
        if path.is_null() {
            return;
        }
        unsafe {
            let _ = GdipSetClipPath(self.graphics, path, CombineModeReplace);
            let _ = GdipDeletePath(path);
        }
    }

    pub fn reset_clip(&self) {
        unsafe {
            let _ = GdipResetClip(self.graphics);
        }
    }

    pub fn draw_line(
        &self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        stroke: f32,
        color: Rgb,
        alpha: u8,
    ) {
        unsafe {
            let mut pen: *mut GpPen = ptr::null_mut();
            if GdipCreatePen1(color.argb(alpha), stroke, UnitPixel, &mut pen) == Status(0)
                && !pen.is_null()
            {
                let _ = GdipSetPenStartCap(pen, LineCapRound);
                let _ = GdipSetPenEndCap(pen, LineCapRound);
                let _ = GdipDrawLine(self.graphics, pen, x1, y1, x2, y2);
                let _ = GdipDeletePen(pen);
            }
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, r: f32, color: Rgb, alpha: u8) {
        unsafe {
            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(color.argb(alpha), &mut brush) == Status(0) && !brush.is_null() {
                let _ = GdipFillEllipse(
                    self.graphics,
                    brush as *mut GpBrush,
                    cx - r,
                    cy - r,
                    r * 2.0,
                    r * 2.0,
                );
                let _ = GdipDeleteBrush(brush as *mut GpBrush);
            }
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, r: f32, stroke: f32, color: Rgb, alpha: u8) {
        unsafe {
            let mut pen: *mut GpPen = ptr::null_mut();
            if GdipCreatePen1(color.argb(alpha), stroke, UnitPixel, &mut pen) == Status(0)
                && !pen.is_null()
            {
                let _ = GdipDrawEllipse(self.graphics, pen, cx - r, cy - r, r * 2.0, r * 2.0);
                let _ = GdipDeletePen(pen);
            }
        }
    }

    #[allow(dead_code)]
    pub fn stroke_polyline(&self, points: &[(f32, f32)], stroke: f32, color: Rgb, alpha: u8, closed: bool) {
        if points.len() < 2 {
            return;
        }
        unsafe {
            let mut path: *mut GpPath = ptr::null_mut();
            if GdipCreatePath(FillModeAlternate, &mut path) != Status(0) || path.is_null() {
                return;
            }
            for w in points.windows(2) {
                let _ = windows::Win32::Graphics::GdiPlus::GdipAddPathLine(
                    path, w[0].0, w[0].1, w[1].0, w[1].1,
                );
            }
            if closed {
                let _ = GdipClosePathFigure(path);
            }
            let mut pen: *mut GpPen = ptr::null_mut();
            if GdipCreatePen1(color.argb(alpha), stroke, UnitPixel, &mut pen) == Status(0)
                && !pen.is_null()
            {
                let _ = GdipSetPenStartCap(pen, LineCapRound);
                let _ = GdipSetPenEndCap(pen, LineCapRound);
                let _ = GdipSetPenLineJoin(pen, LineJoinRound);
                let _ = GdipDrawPath(self.graphics, pen, path);
                let _ = GdipDeletePen(pen);
            }
            let _ = GdipDeletePath(path);
        }
    }

    pub fn stroke_arc(
        &self,
        cx: f32,
        cy: f32,
        r: f32,
        start_deg: f32,
        sweep_deg: f32,
        stroke: f32,
        color: Rgb,
        alpha: u8,
    ) {
        unsafe {
            let mut path: *mut GpPath = ptr::null_mut();
            if GdipCreatePath(FillModeAlternate, &mut path) != Status(0) || path.is_null() {
                return;
            }
            let _ = GdipAddPathArc(path, cx - r, cy - r, r * 2.0, r * 2.0, start_deg, sweep_deg);
            let mut pen: *mut GpPen = ptr::null_mut();
            if GdipCreatePen1(color.argb(alpha), stroke, UnitPixel, &mut pen) == Status(0)
                && !pen.is_null()
            {
                let _ = GdipSetPenStartCap(pen, LineCapRound);
                let _ = GdipSetPenEndCap(pen, LineCapRound);
                let _ = GdipDrawPath(self.graphics, pen, path);
                let _ = GdipDeletePen(pen);
            }
            let _ = GdipDeletePath(path);
        }
    }

    /// Renders a tapered Comet Ring Loader using the KryonWeb icon palette
    /// (Cyan -> Violet -> Amber) with a glowing leading head.
    pub fn draw_comet_ring_loader(
        &self,
        cx: f32,
        cy: f32,
        r: f32,
        head_deg: f32,
        head_stroke: f32,
        track_color: Rgb,
    ) {
        let lerp_rgb = |a: Rgb, b: Rgb, t: f32| -> Rgb {
            let t = t.clamp(0.0, 1.0);
            Rgb(
                (a.0 as f32 + (b.0 as f32 - a.0 as f32) * t).round() as u8,
                (a.1 as f32 + (b.1 as f32 - a.1 as f32) * t).round() as u8,
                (a.2 as f32 + (b.2 as f32 - a.2 as f32) * t).round() as u8,
            )
        };

        // Palette sampled from assets/icon.png (KryonWeb ribbon icon)
        let cyan = Rgb::new(0x18, 0xD8, 0xF0);
        let violet = Rgb::new(0x9B, 0x51, 0xE0);
        let amber = Rgb::new(0xFA, 0x96, 0x32);
        let core = Rgb::new(0xFF, 0xF7, 0xE6);

        // Faint circular track behind the comet tail
        self.stroke_circle(cx, cy, r, (head_stroke * 0.60).max(0.8), track_color, 90);

        let sweep_deg = 260.0f32;
        let segments = 20usize;
        let seg_step = sweep_deg / segments as f32;
        let tail_start = head_deg - sweep_deg;

        for i in 0..segments {
            let t0 = i as f32 / segments as f32;
            let t = (i as f32 + 0.5) / segments as f32;
            let color = if t < 0.5 {
                lerp_rgb(cyan, violet, t * 2.0)
            } else {
                lerp_rgb(violet, amber, (t - 0.5) * 2.0)
            };
            let alpha = (t.powf(1.35) * 255.0).round().clamp(12.0, 255.0) as u8;
            let seg_stroke = (head_stroke * (0.28 + 0.72 * t)).max(0.7);
            let seg_start = tail_start + t0 * sweep_deg;
            let seg_sweep = seg_step + 2.5; // slight overlap eliminates hairline seams
            self.stroke_arc(cx, cy, r, seg_start, seg_sweep, seg_stroke, color, alpha);
        }

        // Glowing comet head at the leading tip
        let ang = head_deg.to_radians();
        let hx = cx + ang.cos() * r;
        let hy = cy + ang.sin() * r;
        let glow_r = head_stroke * 2.1;
        let core_r = (head_stroke * 0.68).max(1.2);
        self.fill_radial_glow(hx, hy, glow_r, glow_r, amber, 135);
        self.fill_circle(hx, hy, core_r, core, 255);
    }

    pub fn draw_image(&self, img: &GdiImage, x: f32, y: f32, w: f32, h: f32) {
        unsafe {
            let _ = GdipDrawImageRect(self.graphics, img.raw(), x, y, w, h);
        }
    }

    pub fn draw_image_cover(&self, img: &GdiImage, x: f32, y: f32, w: f32, h: f32) {
        let (iw, ih) = img.dimensions();
        if iw == 0 || ih == 0 || w <= 0.0 || h <= 0.0 {
            return;
        }
        let img_aspect = iw as f32 / ih as f32;
        let dst_aspect = w / h;
        let (sx, sy, sw, sh) = if img_aspect > dst_aspect {
            let sw = ih as f32 * dst_aspect;
            ((iw as f32 - sw) * 0.5, 0.0, sw, ih as f32)
        } else {
            let sh = iw as f32 / dst_aspect;
            (0.0, (ih as f32 - sh) * 0.5, iw as f32, sh)
        };
        unsafe {
            let _ = GdipDrawImageRectRect(
                self.graphics,
                img.raw(),
                x, y, w, h,
                sx, sy, sw, sh,
                UnitPixel,
                ptr::null(),
                0,
                ptr::null_mut(),
            );
        }
    }

    #[allow(dead_code)]
    pub fn fill_polygon(&self, points: &[(f32, f32)], color: Rgb, alpha: u8) {
        if points.len() < 3 {
            return;
        }
        let pts: Vec<PointF> = points.iter().map(|&(px, py)| PointF { X: px, Y: py }).collect();
        unsafe {
            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(color.argb(alpha), &mut brush) == Status(0) && !brush.is_null() {
                let _ = GdipFillPolygon(
                    self.graphics,
                    brush as *mut GpBrush,
                    pts.as_ptr(),
                    pts.len() as i32,
                    FillModeAlternate,
                );
                let _ = GdipDeleteBrush(brush as *mut GpBrush);
            }
        }
    }

    pub fn draw_hugeicon(&self, svg: &str, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8, fill: bool) {
        draw_svg_icon(self.graphics, svg, cx, cy, s, stroke, color, alpha, fill);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_hugeicon_rotated(&self, svg: &str, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8, fill: bool, angle_deg: f32) {
        crate::svg_icon::draw_svg_icon_rotated(self.graphics, svg, cx, cy, s, stroke, color, alpha, fill, angle_deg);
    }

    pub fn icon_check(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/tick-02.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_flame(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/fire.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_ram(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/cpu.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_folder(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/folder-01.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_palette(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/paint-board.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_keyboard(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/keyboard.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_user(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/user.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_info(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/information-circle.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_power(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/logout-01.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_trash(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/delete-02.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    #[allow(dead_code)]
    pub fn icon_cloud_upload(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/cloud-upload.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    #[allow(dead_code)]
    pub fn icon_external(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/arrow-up-right-01.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    #[allow(dead_code)]
    pub fn icon_refresh(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/refresh.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_upload(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/upload-01.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_copy(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        let w = s * 0.62;
        let h = s * 0.72;
        let r = (s * 0.14).max(1.2);
        // Back rectangle (top-right offset)
        self.stroke_round_rect(cx - w * 0.25, cy - h * 0.62, w, h, r, stroke, color, (alpha as f32 * 0.78) as u8);
        // Front rectangle (bottom-left)
        self.stroke_round_rect(cx - w * 0.72, cy - h * 0.22, w, h, r, stroke, color, alpha);
    }

    pub fn icon_install_app(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        let half = s * 0.44;
        // Tray / base box
        self.draw_line(cx - half, cy + s * 0.10, cx - half, cy + half, stroke, color, alpha);
        self.draw_line(cx - half, cy + half, cx + half, cy + half, stroke, color, alpha);
        self.draw_line(cx + half, cy + half, cx + half, cy + s * 0.10, stroke, color, alpha);
        // Down arrow into tray
        self.draw_line(cx, cy - half, cx, cy + s * 0.18, stroke, color, alpha);
        self.draw_line(cx - s * 0.22, cy - s * 0.04, cx, cy + s * 0.18, stroke, color, alpha);
        self.draw_line(cx + s * 0.22, cy - s * 0.04, cx, cy + s * 0.18, stroke, color, alpha);
    }

    pub fn fill_linear_gradient_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        c1: Rgb,
        a1: u8,
        c2: Rgb,
        a2: u8,
        mode: i32,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let rect = RectF { X: x, Y: y, Width: w, Height: h };
        let gmode = match mode {
            0 => LinearGradientModeHorizontal,
            2 => LinearGradientModeForwardDiagonal,
            _ => LinearGradientModeVertical,
        };
        unsafe {
            let mut brush: *mut GpLineGradient = ptr::null_mut();
            if GdipCreateLineBrushFromRect(
                &rect,
                c1.argb(a1),
                c2.argb(a2),
                gmode,
                WrapModeTileFlipXY,
                &mut brush,
            ) == Status(0)
                && !brush.is_null()
            {
                let _ = GdipFillRectangle(self.graphics, brush as *mut GpBrush, x, y, w, h);
                let _ = GdipDeleteBrush(brush as *mut GpBrush);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn fill_linear_gradient_round_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        c1: Rgb,
        a1: u8,
        c2: Rgb,
        a2: u8,
        vertical: bool,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let path = make_round_rect_path(x, y, w, h, r);
        if path.is_null() {
            return;
        }
        let rect = RectF { X: x, Y: y, Width: w, Height: h };
        let gmode = if vertical {
            LinearGradientModeVertical
        } else {
            LinearGradientModeHorizontal
        };
        unsafe {
            let mut brush: *mut GpLineGradient = ptr::null_mut();
            if GdipCreateLineBrushFromRect(
                &rect,
                c1.argb(a1),
                c2.argb(a2),
                gmode,
                WrapModeTileFlipXY,
                &mut brush,
            ) == Status(0)
                && !brush.is_null()
            {
                let _ = GdipFillPath(self.graphics, brush as *mut GpBrush, path);
                let _ = GdipDeleteBrush(brush as *mut GpBrush);
            }
            let _ = GdipDeletePath(path);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn stroke_gradient_round_rect(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        stroke: f32,
        c1: Rgb,
        c2: Rgb,
        alpha: u8,
    ) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let path = make_round_rect_path(x, y, w, h, r);
        if path.is_null() {
            return;
        }
        let rect = RectF { X: x, Y: y, Width: w, Height: h };
        unsafe {
            let mut brush: *mut GpLineGradient = ptr::null_mut();
            if GdipCreateLineBrushFromRect(
                &rect,
                c1.argb(alpha),
                c2.argb(alpha),
                LinearGradientModeHorizontal,
                WrapModeTileFlipXY,
                &mut brush,
            ) == Status(0)
                && !brush.is_null()
            {
                let mut pen: *mut GpPen = ptr::null_mut();
                if GdipCreatePen2(brush as *mut GpBrush, stroke, UnitPixel, &mut pen) == Status(0)
                    && !pen.is_null()
                {
                    let _ = GdipDrawPath(self.graphics, pen, path);
                    let _ = GdipDeletePen(pen);
                }
                let _ = GdipDeleteBrush(brush as *mut GpBrush);
            }
            let _ = GdipDeletePath(path);
        }
    }

    pub fn fill_radial_glow(&self, cx: f32, cy: f32, rx: f32, ry: f32, color: Rgb, center_alpha: u8) {
        if rx <= 1.0 || ry <= 1.0 {
            return;
        }
        unsafe {
            let mut path: *mut GpPath = ptr::null_mut();
            if GdipCreatePath(FillModeAlternate, &mut path) != Status(0) || path.is_null() {
                return;
            }
            let _ = GdipAddPathEllipse(path, cx - rx, cy - ry, rx * 2.0, ry * 2.0);
            let mut pg: *mut GpPathGradient = ptr::null_mut();
            if GdipCreatePathGradientFromPath(path, &mut pg) == Status(0) && !pg.is_null() {
                let center_pt = PointF { X: cx, Y: cy };
                let _ = GdipSetPathGradientCenterPoint(pg, &center_pt);
                let _ = GdipSetPathGradientCenterColor(pg, color.argb(center_alpha));
                let surround = color.argb(0);
                let mut count: i32 = 1;
                let _ = GdipSetPathGradientSurroundColorsWithCount(pg, &surround, &mut count);
                let _ = GdipSetPathGradientFocusScales(pg, 0.12, 0.12);
                let _ = GdipFillPath(self.graphics, pg as *mut GpBrush, path);
                let _ = GdipDeleteBrush(pg as *mut GpBrush);
            }
            let _ = GdipDeletePath(path);
        }
    }

    pub fn stroke_rect(&self, x: f32, y: f32, w: f32, h: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.stroke_round_rect(x, y, w, h, 0.0, stroke, color, alpha);
    }

    // --- Crisp DPI-scaled Hugeicons SVG icons ---

    pub fn icon_back(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/arrow-left-01.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_forward(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/arrow-right-01.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_reload(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/reload.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn icon_reload_rotated(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8, angle_deg: f32) {
        self.draw_hugeicon_rotated(include_str!("../assets/icons/reload.svg"), cx, cy, s, stroke, color, alpha, false, angle_deg);
    }

    pub fn icon_close(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/cancel-01.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_plus(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/plus-sign.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_minimize(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/minus-sign.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_maximize(
        &self,
        cx: f32,
        cy: f32,
        s: f32,
        stroke: f32,
        color: Rgb,
        alpha: u8,
        maximized: bool,
    ) {
        if maximized {
            let h = s * 0.50;
            self.stroke_round_rect(cx - h * 0.75, cy - h * 1.05, h * 1.75, h * 1.75, 1.0, stroke, color, alpha);
            self.stroke_round_rect(cx - h * 1.05, cy - h * 0.7, h * 1.75, h * 1.75, 1.0, stroke, color, alpha);
        } else {
            self.draw_hugeicon(include_str!("../assets/icons/square.svg"), cx, cy, s * 0.92, stroke, color, alpha, false);
        }
    }

    pub fn icon_home(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/home-01.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_shield(
        &self,
        cx: f32,
        cy: f32,
        s: f32,
        stroke: f32,
        color: Rgb,
        alpha: u8,
        active: bool,
    ) {
        self.draw_hugeicon(include_str!("../assets/icons/shield-01.svg"), cx, cy, s, stroke, color, alpha, false);
        if active {
            self.draw_hugeicon(include_str!("../assets/icons/tick-02.svg"), cx, cy + s * 0.02, s * 0.48, stroke * 0.95, color, alpha, false);
        }
    }

    pub fn icon_wireguard(&self, cx: f32, cy: f32, s: f32, color: Rgb, alpha: u8) {
        crate::svg_icon::draw_svg_icon_filled(
            self.graphics,
            include_str!("../assets/icons/wireguard.svg"),
            cx,
            cy,
            s,
            color,
            alpha,
        );
    }

    pub fn icon_private(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/incognito.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    #[allow(dead_code)]
    pub fn icon_theme(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8, is_dark: bool) {
        let svg = if is_dark {
            include_str!("../assets/icons/moon-02.svg")
        } else {
            include_str!("../assets/icons/sun-01.svg")
        };
        self.draw_hugeicon(svg, cx, cy, s, stroke, color, alpha, false);
    }

    #[allow(dead_code)]
    pub fn icon_menu_dots(&self, cx: f32, cy: f32, s: f32, color: Rgb, alpha: u8) {
        let r = (s * 0.11).max(1.3);
        let gap = s * 0.34;
        self.fill_circle(cx, cy - gap, r, color, alpha);
        self.fill_circle(cx, cy, r, color, alpha);
        self.fill_circle(cx, cy + gap, r, color, alpha);
    }

    pub fn icon_lock(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/lock-password.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_search(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/search-01.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_star(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8, filled: bool) {
        self.draw_hugeicon(include_str!("../assets/icons/star.svg"), cx, cy, s, stroke, color, alpha, filled);
    }

    pub fn icon_sidebar(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/sidebar-left.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_download(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/download-01.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_history(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/clock-01.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_key(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/key-01.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_translate(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/globe-02.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_speaker(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8, muted: bool) {
        let svg = if muted {
            include_str!("../assets/icons/volume-mute-02.svg")
        } else {
            include_str!("../assets/icons/volume-high.svg")
        };
        self.draw_hugeicon(svg, cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_note(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/note-01.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_puzzle(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/puzzle.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    pub fn icon_settings(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/settings-01.svg"), cx, cy, s, stroke, color, alpha, false);
    }

    #[allow(dead_code)]
    pub fn icon_pin(&self, cx: f32, cy: f32, s: f32, stroke: f32, color: Rgb, alpha: u8) {
        self.draw_hugeicon(include_str!("../assets/icons/pin.svg"), cx, cy, s, stroke, color, alpha, false);
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        if !self.graphics.is_null() {
            unsafe {
                let _ = GdipDeleteGraphics(self.graphics);
            }
        }
    }
}

fn make_round_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> *mut GpPath {
    let r = radius.max(0.0).min(w * 0.5).min(h * 0.5);
    let d = r * 2.0;
    unsafe {
        let mut path: *mut GpPath = ptr::null_mut();
        if GdipCreatePath(FillModeAlternate, &mut path) != Status(0) || path.is_null() {
            return ptr::null_mut();
        }
        if r <= 0.1 {
            let _ = windows::Win32::Graphics::GdiPlus::GdipAddPathRectangle(path, x, y, w, h);
        } else {
            let _ = GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
            let _ = GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
            let _ = GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
            let _ = GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
        }
        let _ = GdipClosePathFigure(path);
        path
    }
}

pub fn draw_text_ellipsis(hdc: HDC, font: HFONT, text: &str, rect: RECT, color: Rgb) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    if wide.is_empty() {
        return;
    }
    let mut rc = rect;
    let flags = if is_ui_rtl() {
        DT_RIGHT | DT_RTLREADING | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX
    } else {
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX
    };
    unsafe {
        let old = SelectObject(hdc, HGDIOBJ(font.0));
        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextColor(hdc, COLORREF(color.colorref()));
        let _ = DrawTextW(hdc, &mut wide, &mut rc, flags);
        let _ = SelectObject(hdc, old);
    }
}

pub fn draw_text_right(hdc: HDC, font: HFONT, text: &str, rect: RECT, color: Rgb) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    if wide.is_empty() {
        return;
    }
    let mut rc = rect;
    let flags = if is_ui_rtl() {
        DT_LEFT | DT_RTLREADING | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX
    } else {
        DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX
    };
    unsafe {
        let old = SelectObject(hdc, HGDIOBJ(font.0));
        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextColor(hdc, COLORREF(color.colorref()));
        let _ = DrawTextW(hdc, &mut wide, &mut rc, flags);
        let _ = SelectObject(hdc, old);
    }
}

pub fn draw_text_centered(hdc: HDC, font: HFONT, text: &str, rect: RECT, color: Rgb) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    if wide.is_empty() {
        return;
    }
    let mut rc = rect;
    let mut flags = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX;
    if is_ui_rtl() {
        flags |= DT_RTLREADING;
    }
    unsafe {
        let old = SelectObject(hdc, HGDIOBJ(font.0));
        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextColor(hdc, COLORREF(color.colorref()));
        let _ = DrawTextW(hdc, &mut wide, &mut rc, flags);
        let _ = SelectObject(hdc, old);
    }
}

pub fn draw_text_wrapped(hdc: HDC, font: HFONT, text: &str, rect: RECT, color: Rgb) {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    if wide.is_empty() {
        return;
    }
    let mut rc = rect;
    let flags = if is_ui_rtl() {
        DT_RIGHT | DT_RTLREADING | DT_WORDBREAK | DT_NOPREFIX
    } else {
        DT_LEFT | DT_WORDBREAK | DT_NOPREFIX
    };
    unsafe {
        let old = SelectObject(hdc, HGDIOBJ(font.0));
        let _ = SetBkMode(hdc, TRANSPARENT);
        let _ = SetTextColor(hdc, COLORREF(color.colorref()));
        let _ = DrawTextW(hdc, &mut wide, &mut rc, flags);
        let _ = SelectObject(hdc, old);
    }
}

pub fn decode_webp_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    let (w, h) = decoder.dimensions();
    let total = (w as usize).checked_mul(h as usize)?;
    if decoder.has_alpha() {
        let mut rgba = vec![0u8; total.checked_mul(4)?];
        decoder.read_image(&mut rgba).ok()?;
        Some((w, h, rgba))
    } else {
        let mut rgb = vec![0u8; total.checked_mul(3)?];
        decoder.read_image(&mut rgb).ok()?;
        let mut rgba = Vec::with_capacity(total * 4);
        for px in rgb.chunks_exact(3) {
            rgba.push(px[0]);
            rgba.push(px[1]);
            rgba.push(px[2]);
            rgba.push(255);
        }
        Some((w, h, rgba))
    }
}

fn downscale_rgba_bilinear(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32) -> Vec<u8> {
    let mut out = vec![0u8; (dw * dh * 4) as usize];
    let rx = sw as f32 / dw as f32;
    let ry = sh as f32 / dh as f32;
    for y in 0..dh {
        let sy = ((y as f32 + 0.5) * ry - 0.5).clamp(0.0, (sh.saturating_sub(1)) as f32);
        let y0 = sy.floor() as u32;
        let y1 = (y0 + 1).min(sh.saturating_sub(1));
        let fy = sy - y0 as f32;
        for x in 0..dw {
            let sx = ((x as f32 + 0.5) * rx - 0.5).clamp(0.0, (sw.saturating_sub(1)) as f32);
            let x0 = sx.floor() as u32;
            let x1 = (x0 + 1).min(sw.saturating_sub(1));
            let fx = sx - x0 as f32;

            let i00 = ((y0 * sw + x0) * 4) as usize;
            let i10 = ((y0 * sw + x1) * 4) as usize;
            let i01 = ((y1 * sw + x0) * 4) as usize;
            let i11 = ((y1 * sw + x1) * 4) as usize;
            let oi = ((y * dw + x) * 4) as usize;
            for c in 0..4 {
                let top = src[i00 + c] as f32 * (1.0 - fx) + src[i10 + c] as f32 * fx;
                let bot = src[i01 + c] as f32 * (1.0 - fx) + src[i11 + c] as f32 * fx;
                out[oi + c] = (top * (1.0 - fy) + bot * fy).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}
