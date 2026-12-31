use crate::theme::Rgb;
use std::f32::consts::PI;
use std::ptr;
use windows::Win32::Graphics::GdiPlus::{
    FillModeAlternate, GdipAddPathBezier, GdipAddPathEllipse, GdipAddPathLine,
    GdipClosePathFigure, GdipCreatePath, GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush,
    GdipDeletePath, GdipDeletePen, GdipDrawPath, GdipFillPath, GdipSetPenEndCap,
    GdipSetPenLineJoin, GdipSetPenStartCap, GdipStartPathFigure, GpBrush, GpGraphics, GpPath,
    GpPen, GpSolidFill, LineCapRound, LineJoinRound, Status, UnitPixel,
};

#[derive(Debug, Clone)]
pub enum PathCmd {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
    Ellipse(f32, f32, f32, f32),
}

/// Rotates an SVG viewBox point `(x, y)` around center `(12.0, 12.0)` by `angle_deg` degrees clockwise.
pub fn rotate_svg_point(x: f32, y: f32, angle_deg: f32) -> (f32, f32) {
    if angle_deg.abs() < 0.001 {
        return (x, y);
    }
    let (sin_a, cos_a) = angle_deg.to_radians().sin_cos();
    let dx = x - 12.0;
    let dy = y - 12.0;
    (12.0 + dx * cos_a - dy * sin_a, 12.0 + dx * sin_a + dy * cos_a)
}

/// Render Hugeicons SVG (viewBox 24x24) langsung ke GDI+ GpGraphics tanpa library eksternal.
pub fn draw_svg_icon(
    graphics: *mut GpGraphics,
    svg: &str,
    cx: f32,
    cy: f32,
    size: f32,
    stroke: f32,
    color: Rgb,
    alpha: u8,
    fill: bool,
) {
    draw_svg_icon_rotated(graphics, svg, cx, cy, size, stroke, color, alpha, fill, 0.0);
}

/// Compensates for built-in padding inside Hugeicons 24x24 viewBoxes so icons read crisply
/// at compact toolbar/panel/menu sizes without changing button hit areas.
const ICON_OPTICAL_SCALE: f32 = 1.30;

/// Render filled SVG logo (viewBox 24x24, e.g. WireGuard mono brand mark) using alternate
/// fill rule without an overlaid stroke so fine interior cutouts stay crisp at toolbar sizes.
pub fn draw_svg_icon_filled(
    graphics: *mut GpGraphics,
    svg: &str,
    cx: f32,
    cy: f32,
    size: f32,
    color: Rgb,
    alpha: u8,
) {
    draw_svg_icon_inner(graphics, svg, cx, cy, size, 0.0, color, alpha, true, false, 1.0, 0.0);
}

/// Render Hugeicons SVG (viewBox 24x24) diputar `angle_deg` derajat di sekitar titik tengah ikon.
#[allow(clippy::too_many_arguments)]
pub fn draw_svg_icon_rotated(
    graphics: *mut GpGraphics,
    svg: &str,
    cx: f32,
    cy: f32,
    size: f32,
    stroke: f32,
    color: Rgb,
    alpha: u8,
    fill: bool,
    angle_deg: f32,
) {
    draw_svg_icon_inner(
        graphics,
        svg,
        cx,
        cy,
        size,
        stroke,
        color,
        alpha,
        fill,
        true,
        ICON_OPTICAL_SCALE,
        angle_deg,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_svg_icon_inner(
    graphics: *mut GpGraphics,
    svg: &str,
    cx: f32,
    cy: f32,
    size: f32,
    stroke: f32,
    color: Rgb,
    alpha: u8,
    fill: bool,
    draw_stroke: bool,
    optical_scale: f32,
    angle_deg: f32,
) {
    let cmds = parse_svg_commands(svg);
    if cmds.is_empty() || graphics.is_null() {
        return;
    }

    let render_size = size * optical_scale;
    let scale = render_size / 24.0;
    let ox = cx - render_size * 0.5;
    let oy = cy - render_size * 0.5;
    let tx_pt = |x: f32, y: f32| {
        let (rx, ry) = rotate_svg_point(x, y, angle_deg);
        (ox + rx * scale, oy + ry * scale)
    };

    unsafe {
        let mut path: *mut GpPath = ptr::null_mut();
        if GdipCreatePath(FillModeAlternate, &mut path) != Status(0) || path.is_null() {
            return;
        }
        let (mut cur_x, mut cur_y) = (0.0f32, 0.0f32);
        let (mut start_x, mut start_y) = (0.0f32, 0.0f32);

        for cmd in &cmds {
            match *cmd {
                PathCmd::MoveTo(x, y) => {
                    let _ = GdipStartPathFigure(path);
                    cur_x = x;
                    cur_y = y;
                    start_x = x;
                    start_y = y;
                }
                PathCmd::LineTo(x, y) => {
                    let (sx, sy) = tx_pt(cur_x, cur_y);
                    let (ex, ey) = tx_pt(x, y);
                    let _ = GdipAddPathLine(path, sx, sy, ex, ey);
                    cur_x = x;
                    cur_y = y;
                }
                PathCmd::CubicTo(x1, y1, x2, y2, x, y) => {
                    let (sx, sy) = tx_pt(cur_x, cur_y);
                    let (cx1, cy1) = tx_pt(x1, y1);
                    let (cx2, cy2) = tx_pt(x2, y2);
                    let (ex, ey) = tx_pt(x, y);
                    let _ = GdipAddPathBezier(path, sx, sy, cx1, cy1, cx2, cy2, ex, ey);
                    cur_x = x;
                    cur_y = y;
                }
                PathCmd::Close => {
                    let _ = GdipClosePathFigure(path);
                    cur_x = start_x;
                    cur_y = start_y;
                }
                PathCmd::Ellipse(ex, ey, rx, ry) => {
                    let _ = GdipStartPathFigure(path);
                    let (rex, rey) = rotate_svg_point(ex, ey, angle_deg);
                    let _ = GdipAddPathEllipse(
                        path,
                        ox + (rex - rx) * scale,
                        oy + (rey - ry) * scale,
                        rx * 2.0 * scale,
                        ry * 2.0 * scale,
                    );
                }
            }
        }

        if fill {
            let mut brush: *mut GpSolidFill = ptr::null_mut();
            if GdipCreateSolidFill(color.argb(alpha), &mut brush) == Status(0) && !brush.is_null() {
                let _ = GdipFillPath(graphics, brush as *mut GpBrush, path);
                let _ = GdipDeleteBrush(brush as *mut GpBrush);
            }
        }

        if draw_stroke {
            let mut pen: *mut GpPen = ptr::null_mut();
            if GdipCreatePen1(color.argb(alpha), stroke.max(1.0), UnitPixel, &mut pen) == Status(0)
                && !pen.is_null()
            {
                let _ = GdipSetPenStartCap(pen, LineCapRound);
                let _ = GdipSetPenEndCap(pen, LineCapRound);
                let _ = GdipSetPenLineJoin(pen, LineJoinRound);
                let _ = GdipDrawPath(graphics, pen, path);
                let _ = GdipDeletePen(pen);
            }
        }

        let _ = GdipDeletePath(path);
    }
}

pub fn parse_svg_commands(svg: &str) -> Vec<PathCmd> {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(rel) = svg[pos..].find('<') {
        let start = pos + rel;
        let Some(end_rel) = svg[start..].find('>') else {
            break;
        };
        let tag = &svg[start + 1..start + end_rel];
        pos = start + end_rel + 1;
        let trimmed = tag.trim();
        if trimmed.starts_with('/') || trimmed.starts_with('?') || trimmed.starts_with('!') {
            continue;
        }
        let name_end = trimmed
            .find(|c: char| c.is_ascii_whitespace() || c == '/')
            .unwrap_or(trimmed.len());
        let name = &trimmed[..name_end];
        let attrs = &trimmed[name_end..];

        match name {
            "path" => {
                if let Some(d) = get_attr(attrs, "d") {
                    parse_path_data(d, &mut out);
                }
            }
            "circle" => {
                let cx = get_attr_f32(attrs, "cx").unwrap_or(0.0);
                let cy = get_attr_f32(attrs, "cy").unwrap_or(0.0);
                let r = get_attr_f32(attrs, "r").unwrap_or(0.0);
                if r > 0.0 {
                    out.push(PathCmd::Ellipse(cx, cy, r, r));
                }
            }
            "ellipse" => {
                let cx = get_attr_f32(attrs, "cx").unwrap_or(0.0);
                let cy = get_attr_f32(attrs, "cy").unwrap_or(0.0);
                let rx = get_attr_f32(attrs, "rx").unwrap_or(0.0);
                let ry = get_attr_f32(attrs, "ry").unwrap_or(0.0);
                if rx > 0.0 && ry > 0.0 {
                    out.push(PathCmd::Ellipse(cx, cy, rx, ry));
                }
            }
            "line" => {
                let x1 = get_attr_f32(attrs, "x1").unwrap_or(0.0);
                let y1 = get_attr_f32(attrs, "y1").unwrap_or(0.0);
                let x2 = get_attr_f32(attrs, "x2").unwrap_or(0.0);
                let y2 = get_attr_f32(attrs, "y2").unwrap_or(0.0);
                out.push(PathCmd::MoveTo(x1, y1));
                out.push(PathCmd::LineTo(x2, y2));
            }
            "rect" => {
                let x = get_attr_f32(attrs, "x").unwrap_or(0.0);
                let y = get_attr_f32(attrs, "y").unwrap_or(0.0);
                let w = get_attr_f32(attrs, "width").unwrap_or(0.0);
                let h = get_attr_f32(attrs, "height").unwrap_or(0.0);
                let r = get_attr_f32(attrs, "rx")
                    .or_else(|| get_attr_f32(attrs, "ry"))
                    .unwrap_or(0.0)
                    .min(w * 0.5)
                    .min(h * 0.5);
                if w > 0.0 && h > 0.0 {
                    if r <= 0.01 {
                        out.push(PathCmd::MoveTo(x, y));
                        out.push(PathCmd::LineTo(x + w, y));
                        out.push(PathCmd::LineTo(x + w, y + h));
                        out.push(PathCmd::LineTo(x, y + h));
                        out.push(PathCmd::Close);
                    } else {
                        let k = 0.55228475 * r;
                        out.push(PathCmd::MoveTo(x + r, y));
                        out.push(PathCmd::LineTo(x + w - r, y));
                        out.push(PathCmd::CubicTo(x + w - r + k, y, x + w, y + r - k, x + w, y + r));
                        out.push(PathCmd::LineTo(x + w, y + h - r));
                        out.push(PathCmd::CubicTo(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h));
                        out.push(PathCmd::LineTo(x + r, y + h));
                        out.push(PathCmd::CubicTo(x + r - k, y + h, x, y + h - r + k, x, y + h - r));
                        out.push(PathCmd::LineTo(x, y + r));
                        out.push(PathCmd::CubicTo(x, y + r - k, x + r - k, y, x + r, y));
                        out.push(PathCmd::Close);
                    }
                }
            }
            "polyline" | "polygon" => {
                if let Some(pts_str) = get_attr(attrs, "points") {
                    let nums = collect_numbers(pts_str);
                    if nums.len() >= 2 {
                        out.push(PathCmd::MoveTo(nums[0], nums[1]));
                        for pair in nums[2..].chunks_exact(2) {
                            out.push(PathCmd::LineTo(pair[0], pair[1]));
                        }
                        if name == "polygon" {
                            out.push(PathCmd::Close);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    out
}

fn get_attr<'a>(attrs: &'a str, key: &str) -> Option<&'a str> {
    let mut i = 0;
    let bytes = attrs.as_bytes();
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let k_start = i;
        while i < bytes.len() && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() && bytes[i] != b'/' {
            i += 1;
        }
        let k = &attrs[k_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let quote = bytes[i];
        if quote == b'"' || quote == b'\'' {
            i += 1;
            let v_start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            let v = &attrs[v_start..i];
            if i < bytes.len() {
                i += 1;
            }
            if k == key {
                return Some(v);
            }
        }
    }
    None
}

fn get_attr_f32(attrs: &str, key: &str) -> Option<f32> {
    get_attr(attrs, key)?.trim().parse::<f32>().ok()
}

fn collect_numbers(s: &str) -> Vec<f32> {
    let mut sc = Scanner::new(s);
    let mut v = Vec::new();
    while let Some(n) = sc.next_number() {
        v.push(n);
    }
    v
}

struct Scanner<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Scanner<'a> {
    fn new(s: &'a str) -> Self {
        Self { bytes: s.as_bytes(), pos: 0 }
    }

    fn skip_ws_comma(&mut self) {
        while self.pos < self.bytes.len()
            && (self.bytes[self.pos].is_ascii_whitespace() || self.bytes[self.pos] == b',')
        {
            self.pos += 1;
        }
    }

    fn peek_cmd(&mut self) -> Option<u8> {
        self.skip_ws_comma();
        if self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_alphabetic() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            Some(b)
        } else {
            None
        }
    }

    fn has_number(&mut self) -> bool {
        self.skip_ws_comma();
        if self.pos >= self.bytes.len() {
            return false;
        }
        let b = self.bytes[self.pos];
        b.is_ascii_digit() || b == b'-' || b == b'+' || b == b'.'
    }

    fn next_number(&mut self) -> Option<f32> {
        self.skip_ws_comma();
        let start = self.pos;
        if self.pos < self.bytes.len() && (self.bytes[self.pos] == b'-' || self.bytes[self.pos] == b'+') {
            self.pos += 1;
        }
        let mut seen_dot = false;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_digit() {
                self.pos += 1;
            } else if b == b'.' && !seen_dot {
                seen_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos < self.bytes.len() && (self.bytes[self.pos] == b'e' || self.bytes[self.pos] == b'E') {
            self.pos += 1;
            if self.pos < self.bytes.len() && (self.bytes[self.pos] == b'-' || self.bytes[self.pos] == b'+') {
                self.pos += 1;
            }
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
        }
        if self.pos == start {
            return None;
        }
        std::str::from_utf8(&self.bytes[start..self.pos]).ok()?.parse::<f32>().ok()
    }

    fn next_flag(&mut self) -> Option<bool> {
        self.skip_ws_comma();
        if self.pos >= self.bytes.len() {
            return None;
        }
        let b = self.bytes[self.pos];
        if b == b'0' || b == b'1' {
            self.pos += 1;
            Some(b == b'1')
        } else {
            self.next_number().map(|n| n != 0.0)
        }
    }
}

fn parse_path_data(d: &str, out: &mut Vec<PathCmd>) {
    let mut sc = Scanner::new(d);
    let mut cmd = b'M';
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let (mut last_cx, mut last_cy) = (0.0f32, 0.0f32);
    let mut prev_cmd = b' ';

    loop {
        if let Some(c) = sc.peek_cmd() {
            cmd = c;
        } else if !sc.has_number() {
            break;
        }

        match cmd {
            b'M' | b'm' => {
                let Some(x) = sc.next_number() else { break };
                let Some(y) = sc.next_number() else { break };
                let (nx, ny) = if cmd == b'm' { (cx + x, cy + y) } else { (x, y) };
                out.push(PathCmd::MoveTo(nx, ny));
                cx = nx; cy = ny; sx = nx; sy = ny;
                prev_cmd = cmd;
                cmd = if cmd == b'm' { b'l' } else { b'L' };
            }
            b'L' | b'l' => {
                let Some(x) = sc.next_number() else { break };
                let Some(y) = sc.next_number() else { break };
                let (nx, ny) = if cmd == b'l' { (cx + x, cy + y) } else { (x, y) };
                out.push(PathCmd::LineTo(nx, ny));
                cx = nx; cy = ny;
                prev_cmd = cmd;
            }
            b'H' | b'h' => {
                let Some(x) = sc.next_number() else { break };
                let nx = if cmd == b'h' { cx + x } else { x };
                out.push(PathCmd::LineTo(nx, cy));
                cx = nx;
                prev_cmd = cmd;
            }
            b'V' | b'v' => {
                let Some(y) = sc.next_number() else { break };
                let ny = if cmd == b'v' { cy + y } else { y };
                out.push(PathCmd::LineTo(cx, ny));
                cy = ny;
                prev_cmd = cmd;
            }
            b'C' | b'c' => {
                let Some(x1) = sc.next_number() else { break };
                let Some(y1) = sc.next_number() else { break };
                let Some(x2) = sc.next_number() else { break };
                let Some(y2) = sc.next_number() else { break };
                let Some(x) = sc.next_number() else { break };
                let Some(y) = sc.next_number() else { break };
                let (ax1, ay1, ax2, ay2, nx, ny) = if cmd == b'c' {
                    (cx + x1, cy + y1, cx + x2, cy + y2, cx + x, cy + y)
                } else {
                    (x1, y1, x2, y2, x, y)
                };
                out.push(PathCmd::CubicTo(ax1, ay1, ax2, ay2, nx, ny));
                last_cx = ax2; last_cy = ay2;
                cx = nx; cy = ny;
                prev_cmd = cmd;
            }
            b'S' | b's' => {
                let Some(x2) = sc.next_number() else { break };
                let Some(y2) = sc.next_number() else { break };
                let Some(x) = sc.next_number() else { break };
                let Some(y) = sc.next_number() else { break };
                let (ax1, ay1) = if matches!(prev_cmd, b'C' | b'c' | b'S' | b's') {
                    (2.0 * cx - last_cx, 2.0 * cy - last_cy)
                } else {
                    (cx, cy)
                };
                let (ax2, ay2, nx, ny) = if cmd == b's' {
                    (cx + x2, cy + y2, cx + x, cy + y)
                } else {
                    (x2, y2, x, y)
                };
                out.push(PathCmd::CubicTo(ax1, ay1, ax2, ay2, nx, ny));
                last_cx = ax2; last_cy = ay2;
                cx = nx; cy = ny;
                prev_cmd = cmd;
            }
            b'Q' | b'q' => {
                let Some(qx) = sc.next_number() else { break };
                let Some(qy) = sc.next_number() else { break };
                let Some(x) = sc.next_number() else { break };
                let Some(y) = sc.next_number() else { break };
                let (aqx, aqy, nx, ny) = if cmd == b'q' {
                    (cx + qx, cy + qy, cx + x, cy + y)
                } else {
                    (qx, qy, x, y)
                };
                let c1x = cx + (2.0 / 3.0) * (aqx - cx);
                let c1y = cy + (2.0 / 3.0) * (aqy - cy);
                let c2x = nx + (2.0 / 3.0) * (aqx - nx);
                let c2y = ny + (2.0 / 3.0) * (aqy - ny);
                out.push(PathCmd::CubicTo(c1x, c1y, c2x, c2y, nx, ny));
                last_cx = aqx; last_cy = aqy;
                cx = nx; cy = ny;
                prev_cmd = cmd;
            }
            b'T' | b't' => {
                let Some(x) = sc.next_number() else { break };
                let Some(y) = sc.next_number() else { break };
                let (aqx, aqy) = if matches!(prev_cmd, b'Q' | b'q' | b'T' | b't') {
                    (2.0 * cx - last_cx, 2.0 * cy - last_cy)
                } else {
                    (cx, cy)
                };
                let (nx, ny) = if cmd == b't' { (cx + x, cy + y) } else { (x, y) };
                let c1x = cx + (2.0 / 3.0) * (aqx - cx);
                let c1y = cy + (2.0 / 3.0) * (aqy - cy);
                let c2x = nx + (2.0 / 3.0) * (aqx - nx);
                let c2y = ny + (2.0 / 3.0) * (aqy - ny);
                out.push(PathCmd::CubicTo(c1x, c1y, c2x, c2y, nx, ny));
                last_cx = aqx; last_cy = aqy;
                cx = nx; cy = ny;
                prev_cmd = cmd;
            }
            b'A' | b'a' => {
                let Some(rx) = sc.next_number() else { break };
                let Some(ry) = sc.next_number() else { break };
                let Some(x_rot) = sc.next_number() else { break };
                let Some(large_arc) = sc.next_flag() else { break };
                let Some(sweep) = sc.next_flag() else { break };
                let Some(x) = sc.next_number() else { break };
                let Some(y) = sc.next_number() else { break };
                let (nx, ny) = if cmd == b'a' { (cx + x, cy + y) } else { (x, y) };
                arc_to_cubics(cx, cy, rx, ry, x_rot, large_arc, sweep, nx, ny, out);
                cx = nx; cy = ny;
                prev_cmd = cmd;
            }
            b'Z' | b'z' => {
                out.push(PathCmd::Close);
                cx = sx; cy = sy;
                prev_cmd = cmd;
            }
            _ => break,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn arc_to_cubics(
    x1: f32,
    y1: f32,
    rx_in: f32,
    ry_in: f32,
    phi_deg: f32,
    large_arc: bool,
    sweep: bool,
    x2: f32,
    y2: f32,
    out: &mut Vec<PathCmd>,
) {
    if (x1 - x2).abs() < 1e-4 && (y1 - y2).abs() < 1e-4 {
        return;
    }
    let mut rx = rx_in.abs();
    let mut ry = ry_in.abs();
    if rx < 1e-4 || ry < 1e-4 {
        out.push(PathCmd::LineTo(x2, y2));
        return;
    }

    let phi = phi_deg * PI / 180.0;
    let cos_p = phi.cos();
    let sin_p = phi.sin();
    let dx = (x1 - x2) * 0.5;
    let dy = (y1 - y2) * 0.5;
    let x1p = cos_p * dx + sin_p * dy;
    let y1p = -sin_p * dx + cos_p * dy;

    let lam = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lam > 1.0 {
        let s = lam.sqrt();
        rx *= s;
        ry *= s;
    }

    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
    let den = (rx2 * y1p2 + ry2 * x1p2).max(1e-6);
    let sign = if large_arc == sweep { -1.0 } else { 1.0 };
    let coef = sign * (num / den).sqrt();
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * (-ry * x1p / rx);

    let cx = cos_p * cxp - sin_p * cyp + (x1 + x2) * 0.5;
    let cy = sin_p * cxp + cos_p * cyp + (y1 + y2) * 0.5;

    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let det = ux * vy - uy * vx;
        det.atan2(dot)
    };

    let theta1 = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dtheta = angle(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        (-x1p - cxp) / rx,
        (-y1p - cyp) / ry,
    );
    if !sweep && dtheta > 0.0 {
        dtheta -= 2.0 * PI;
    } else if sweep && dtheta < 0.0 {
        dtheta += 2.0 * PI;
    }

    let segs = (dtheta.abs() / (PI * 0.5)).ceil().max(1.0) as usize;
    let step = dtheta / segs as f32;
    let t = (4.0 / 3.0) * (step * 0.25).tan();

    for i in 0..segs {
        let a1 = theta1 + i as f32 * step;
        let a2 = a1 + step;
        let (s1, c1) = a1.sin_cos();
        let (s2, c2) = a2.sin_cos();

        let p1x = c1 - t * s1;
        let p1y = s1 + t * c1;
        let p2x = c2 + t * s2;
        let p2y = s2 - t * c2;

        let map = |px: f32, py: f32| -> (f32, f32) {
            let ex = rx * px;
            let ey = ry * py;
            (cos_p * ex - sin_p * ey + cx, sin_p * ex + cos_p * ey + cy)
        };
        let (ax1, ay1) = map(p1x, p1y);
        let (ax2, ay2) = map(p2x, p2y);
        let (ex, ey) = map(c2, s2);
        out.push(PathCmd::CubicTo(ax1, ay1, ax2, ay2, ex, ey));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_embedded_hugeicons() {
        let svgs = [
            include_str!("../assets/icons/arrow-left-01.svg"),
            include_str!("../assets/icons/arrow-right-01.svg"),
            include_str!("../assets/icons/reload.svg"),
            include_str!("../assets/icons/home-01.svg"),
            include_str!("../assets/icons/shield-01.svg"),
            include_str!("../assets/icons/search-01.svg"),
            include_str!("../assets/icons/star.svg"),
            include_str!("../assets/icons/sidebar-left.svg"),
            include_str!("../assets/icons/puzzle.svg"),
            include_str!("../assets/icons/cpu.svg"),
            include_str!("../assets/icons/more-horizontal.svg"),
            include_str!("../assets/icons/fire.svg"),
            include_str!("../assets/icons/paint-board.svg"),
            include_str!("../assets/icons/settings-01.svg"),
            include_str!("../assets/icons/download-01.svg"),
            include_str!("../assets/icons/clock-01.svg"),
            include_str!("../assets/icons/key-01.svg"),
            include_str!("../assets/icons/globe-02.svg"),
            include_str!("../assets/icons/volume-high.svg"),
            include_str!("../assets/icons/volume-mute-02.svg"),
            include_str!("../assets/icons/note-01.svg"),
            include_str!("../assets/icons/folder-01.svg"),
            include_str!("../assets/icons/keyboard.svg"),
            include_str!("../assets/icons/user.svg"),
            include_str!("../assets/icons/information-circle.svg"),
            include_str!("../assets/icons/logout-01.svg"),
            include_str!("../assets/icons/delete-02.svg"),
            include_str!("../assets/icons/tick-02.svg"),
            include_str!("../assets/icons/plus-sign.svg"),
            include_str!("../assets/icons/cancel-01.svg"),
            include_str!("../assets/icons/minus-sign.svg"),
            include_str!("../assets/icons/square.svg"),
            include_str!("../assets/icons/pin.svg"),
            include_str!("../assets/icons/incognito.svg"),
            include_str!("../assets/icons/lock-password.svg"),
            include_str!("../assets/icons/refresh.svg"),
            include_str!("../assets/icons/bookmark-01.svg"),
            include_str!("../assets/icons/printer.svg"),
            include_str!("../assets/icons/floppy-disk.svg"),
            include_str!("../assets/icons/maximize-screen.svg"),
            include_str!("../assets/icons/sun-01.svg"),
            include_str!("../assets/icons/moon-02.svg"),
            include_str!("../assets/icons/cloud-upload.svg"),
            include_str!("../assets/icons/upload-01.svg"),
            include_str!("../assets/icons/arrow-up-right-01.svg"),
        ];
        for (idx, svg) in svgs.iter().enumerate() {
            let cmds = parse_svg_commands(svg);
            assert!(!cmds.is_empty(), "SVG #{idx} produced empty commands");
        }
    }

    #[test]
    fn rotates_svg_points_around_viewbox_center() {
        let eps = 0.001;
        let p0 = rotate_svg_point(12.0, 2.0, 0.0);
        assert!((p0.0 - 12.0).abs() < eps && (p0.1 - 2.0).abs() < eps);

        let p90 = rotate_svg_point(12.0, 2.0, 90.0);
        assert!((p90.0 - 22.0).abs() < eps && (p90.1 - 12.0).abs() < eps);

        let p180 = rotate_svg_point(12.0, 2.0, 180.0);
        assert!((p180.0 - 12.0).abs() < eps && (p180.1 - 22.0).abs() < eps);

        let p360 = rotate_svg_point(12.0, 2.0, 360.0);
        assert!((p360.0 - 12.0).abs() < eps && (p360.1 - 2.0).abs() < eps);
    }
}
