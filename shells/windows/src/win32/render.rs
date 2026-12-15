//! Draws the shadow, the wings and the open panel with Direct2D and puts the
//! result on a layered window (docs/design/IDENTITY.md section 9).
//!
//! One frame is drawn only when the shape or the look changed: the caller
//! decides when, this module holds no timer. The drawing goes to a DIB
//! section through a Direct2D render target bound to its device context, and
//! `UpdateLayeredWindow` gives the pixels, their per-pixel alpha and the
//! window position to Windows in one call.

use std::{ffi::c_void, ptr::null_mut};

use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, POINT, RECT, SIZE},
        Graphics::{
            Direct2D::{
                Common::{
                    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F,
                    D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D1_GRADIENT_STOP,
                    D2D1_PIXEL_FORMAT,
                },
                D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_SMALL, D2D1_BITMAP_BRUSH_PROPERTIES,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_BITMAP_PROPERTIES,
                D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
                D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT, D2D1_GAMMA_2_2,
                D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES,
                D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1_RENDER_TARGET_USAGE_NONE, D2D1_ROUNDED_RECT,
                D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1CreateFactory, ID2D1Bitmap, ID2D1BitmapBrush,
                ID2D1DCRenderTarget, ID2D1Factory, ID2D1RadialGradientBrush, ID2D1SolidColorBrush,
            },
            DirectWrite::{
                DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_WEIGHT, DWRITE_MEASURING_MODE_NATURAL, DWriteCreateFactory,
                IDWriteFactory, IDWriteTextFormat,
            },
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::{
                AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
                CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject,
                GetDC, HALFTONE, HBITMAP, HDC, ReleaseDC, SRCCOPY, SelectObject, SetBrushOrgEx,
                SetStretchBltMode, StretchBlt,
            },
        },
        UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow},
    },
    core::{HRESULT, PCWSTR, Result, w},
};
use windows_numerics::{Matrix3x2, Vector2};

use crate::{
    blur,
    geometry::{self, Rect, Side, Size},
    palette::{self, Look, Rgb},
    panel::OPEN_MAX_HEIGHT,
    win32::system::Font,
};

/// Direct2D says the device is gone: build the target again.
const RECREATE_TARGET: HRESULT = HRESULT(0x8899000Cu32 as i32);

/// The bottom corners of the panel while it starts to grow.
const START_RADIUS: f32 = 10.0;

/// What to draw: the shape's size (logical pixels) and the look.
pub struct Scene<'a> {
    pub size: Size,
    pub look: Look,
    /// The wing under the pointer, if any.
    pub wing_hover: Option<Side>,
    pub title: &'a str,
}

/// The desktop under the open panel, blurred, as the panel's backdrop.
struct Backdrop {
    brush: ID2D1BitmapBrush,
    /// The size of the bitmap in its own pixels.
    bitmap: (f32, f32),
    /// The size of the area it covers, in logical pixels.
    covers: Size,
}

/// What belongs to the render target: it all goes when the device is lost.
struct Target {
    rt: ID2D1DCRenderTarget,
    fill: ID2D1SolidColorBrush,
    halo: Option<(Rgb, ID2D1RadialGradientBrush)>,
    backdrop: Option<Backdrop>,
}

pub struct Renderer {
    factory: ID2D1Factory,
    write: IDWriteFactory,
    text: IDWriteTextFormat,
    dc: HDC,
    dib: HBITMAP,
    dib_size: (i32, i32),
    dpi: f32,
    target: Option<Target>,
}

impl Renderer {
    pub fn new(font: &Font) -> Result<Self> {
        // SAFETY: plain factory creation, no pointer is passed.
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        // SAFETY: as above.
        let write: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let text = text_format(&write, font)?;
        // SAFETY: a memory device context compatible with the screen.
        let dc = unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            ReleaseDC(None, screen);
            dc
        };
        Ok(Self {
            factory,
            write,
            text,
            dc,
            dib: HBITMAP::default(),
            dib_size: (0, 0),
            dpi: 96.0,
            target: None,
        })
    }

    /// The monitor's dpi changed.
    pub fn set_dpi(&mut self, dpi: f32) {
        self.dpi = dpi;
        if let Some(t) = &self.target {
            // SAFETY: the target is alive.
            unsafe { t.rt.SetDpi(dpi, dpi) };
        }
    }

    pub fn set_font(&mut self, font: &Font) -> Result<()> {
        self.text = text_format(&self.write, font)?;
        Ok(())
    }

    /// Frees the DIB section: nothing is drawn until the next frame.
    pub fn release_surface(&mut self) {
        self.free_dib();
    }

    fn free_dib(&mut self) {
        if !self.dib.is_invalid() {
            // SAFETY: the bitmap is ours, and no longer selected in use.
            unsafe {
                let _ = DeleteObject(self.dib.into());
            }
            self.dib = HBITMAP::default();
            self.dib_size = (0, 0);
        }
    }

    /// A surface of exactly `w` by `h` pixels.
    fn ensure_dib(&mut self, w: i32, h: i32) -> Result<()> {
        if self.dib_size == (w, h) {
            return Ok(());
        }
        self.free_dib();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                // Negative: rows run from the top.
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = null_mut();
        // SAFETY: `info` describes a 32 bit surface; `bits` is only written.
        unsafe {
            self.dib = CreateDIBSection(Some(self.dc), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            SelectObject(self.dc, self.dib.into());
        }
        self.dib_size = (w, h);
        Ok(())
    }

    fn target(&mut self) -> Result<&mut Target> {
        if self.target.is_none() {
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 0.0,
                dpiY: 0.0,
                usage: D2D1_RENDER_TARGET_USAGE_NONE,
                minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
            };
            // SAFETY: the properties are complete.
            let rt = unsafe { self.factory.CreateDCRenderTarget(&props)? };
            // SAFETY: the target was just created.
            let fill = unsafe {
                rt.SetDpi(self.dpi, self.dpi);
                rt.CreateSolidColorBrush(&color(Rgb::BLACK, 1.0), None)?
            };
            self.target = Some(Target {
                rt,
                fill,
                halo: None,
                backdrop: None,
            });
        }
        Ok(self.target.as_mut().expect("just created"))
    }

    /// Whether a blurred backdrop is held.
    pub fn has_backdrop(&self) -> bool {
        self.target.as_ref().is_some_and(|t| t.backdrop.is_some())
    }

    pub fn clear_backdrop(&mut self) {
        if let Some(t) = &mut self.target {
            t.backdrop = None;
        }
    }

    /// Copies `area` of the screen (physical pixels), shrinks it, blurs it and
    /// keeps it as the panel's backdrop. `covers` is the same area in logical
    /// pixels. The caller has kept its own window out of the capture.
    pub fn capture_backdrop(&mut self, area: Rect, covers: Size) -> Result<()> {
        let bw = (covers.w / blur::SHRINK as f32).floor().max(1.0) as i32;
        let bh = (covers.h / blur::SHRINK as f32).floor().max(1.0) as i32;
        let mut pixels = vec![0u8; (bw * bh * 4) as usize];
        // SAFETY: the DIB below is `bw` by `bh` pixels of 4 bytes, which is
        // what `pixels` holds, and every handle is released before leaving.
        let copied = unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: bw,
                    biHeight: -bh,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = null_mut();
            let mut ok = false;
            if let Ok(dib) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                let old = SelectObject(dc, dib.into());
                SetStretchBltMode(dc, HALFTONE);
                let _ = SetBrushOrgEx(dc, 0, 0, None);
                ok = StretchBlt(
                    dc,
                    0,
                    0,
                    bw,
                    bh,
                    Some(screen),
                    area.left,
                    area.top,
                    area.width(),
                    area.height(),
                    SRCCOPY,
                )
                .as_bool();
                if ok {
                    let len = pixels.len();
                    pixels.copy_from_slice(std::slice::from_raw_parts(bits as *const u8, len));
                }
                SelectObject(dc, old);
                let _ = DeleteObject(dib.into());
            }
            let _ = DeleteDC(dc);
            ReleaseDC(None, screen);
            ok
        };
        self.clear_backdrop();
        if !copied {
            return Ok(());
        }
        blur::blur(&mut pixels, bw as usize, bh as usize);
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
        };
        let t = self.target()?;
        // SAFETY: `pixels` holds `bw` by `bh` pixels, `bw * 4` bytes a row.
        let bitmap: ID2D1Bitmap = unsafe {
            t.rt.CreateBitmap(
                D2D_SIZE_U {
                    width: bw as u32,
                    height: bh as u32,
                },
                Some(pixels.as_ptr() as *const c_void),
                (bw * 4) as u32,
                &props,
            )?
        };
        let brush_props = D2D1_BITMAP_BRUSH_PROPERTIES {
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
        };
        // SAFETY: the bitmap belongs to this target.
        let brush = unsafe { t.rt.CreateBitmapBrush(&bitmap, Some(&brush_props), None)? };
        t.backdrop = Some(Backdrop {
            brush,
            bitmap: (bw as f32, bh as f32),
            covers,
        });
        Ok(())
    }

    /// Draws one frame and gives it to the window, whose top-left corner goes
    /// to `shape`'s. `moving` says the shape is changing size: the surface is
    /// then the one of the largest shape, so it is not rebuilt at each frame.
    pub fn draw(
        &mut self,
        hwnd: HWND,
        scene: &Scene,
        shape: Rect,
        scale: f32,
        moving: bool,
    ) -> Result<()> {
        let (pw, ph) = (shape.width().max(1), shape.height().max(1));
        let (sw, sh) = if moving {
            (
                (geometry::OPEN_WIDTH * scale).ceil() as i32 + 2,
                (OPEN_MAX_HEIGHT * scale).ceil() as i32 + 2,
            )
        } else {
            (pw, ph)
        };
        self.ensure_dib(sw.max(pw), sh.max(ph))?;
        let dc = self.dc;
        let text = self.text.clone();
        let factory = self.factory.clone();
        let t = self.target()?;
        let bounds = RECT {
            left: 0,
            top: 0,
            right: pw,
            bottom: ph,
        };
        // SAFETY: the DC holds the DIB selected above, `bounds` is inside it.
        unsafe {
            t.rt.BindDC(dc, &bounds)?;
            t.rt.BeginDraw();
            t.rt.Clear(Some(&color(Rgb::BLACK, 0.0)));
        }
        let drawn = paint(t, &factory, &text, scene);
        // SAFETY: matches the BeginDraw above.
        let ended = unsafe { t.rt.EndDraw(None, None) };
        if let Err(e) = ended {
            if e.code() == RECREATE_TARGET {
                self.target = None;
            }
            return Err(e);
        }
        drawn?;
        let at = POINT {
            x: shape.left,
            y: shape.top,
        };
        let size = SIZE { cx: pw, cy: ph };
        let from = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: every pointer is to a local that outlives the call.
        unsafe {
            UpdateLayeredWindow(
                hwnd,
                None,
                Some(&at),
                Some(&size),
                Some(dc),
                Some(&from),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        self.free_dib();
        // SAFETY: the DC is ours.
        unsafe {
            let _ = DeleteDC(self.dc);
        }
    }
}

fn text_format(write: &IDWriteFactory, font: &Font) -> Result<IDWriteTextFormat> {
    // SAFETY: `face` is NUL-terminated.
    unsafe {
        write.CreateTextFormat(
            PCWSTR(font.face.as_ptr()),
            None,
            DWRITE_FONT_WEIGHT(font.weight),
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            font.size,
            w!("en-us"),
        )
    }
}

fn color(c: Rgb, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a,
    }
}

fn point(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}

fn paint(
    t: &mut Target,
    factory: &ID2D1Factory,
    text: &IDWriteTextFormat,
    scene: &Scene,
) -> Result<()> {
    let Size { w, h } = scene.size;
    let open = geometry::open_progress(w);
    let wings = geometry::wings_progress(w);
    let fade = geometry::halo_fade(open);
    if fade > 0.0 {
        draw_halo(t, scene, w, h, geometry::halo_opacity(wings) * fade)?;
        if wings > 0.05 {
            draw_wings(t, factory, scene, wings * fade)?;
        }
    }
    let alpha = geometry::panel_alpha(open);
    if alpha > 0.0 {
        draw_panel(t, factory, text, scene, open, alpha)?;
    }
    Ok(())
}

/// The shadow: a soft ellipse of the accent color, strongest on the top edge.
fn draw_halo(t: &mut Target, scene: &Scene, w: f32, h: f32, opacity: f32) -> Result<()> {
    if opacity <= 0.003 {
        return Ok(());
    }
    let accent = scene.look.accent;
    if t.halo.as_ref().is_none_or(|(c, _)| *c != accent) {
        let stop = |position: f32, a: f32| D2D1_GRADIENT_STOP {
            position,
            color: color(accent, a),
        };
        let stops = [
            stop(0.0, 1.0),
            stop(0.4, 0.55),
            stop(0.75, 0.15),
            stop(1.0, 0.0),
        ];
        // SAFETY: the stops are a complete, ordered list.
        let brush = unsafe {
            let collection =
                t.rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP)?;
            let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: point(0.0, 0.0),
                gradientOriginOffset: point(0.0, 0.0),
                radiusX: 1.0,
                radiusY: 1.0,
            };
            t.rt.CreateRadialGradientBrush(&props, None, &collection)?
        };
        t.halo = Some((accent, brush));
    }
    let (_, brush) = t.halo.as_ref().expect("just made");
    let centre = point(w / 2.0, 0.0);
    // SAFETY: the brush and the target are alive.
    unsafe {
        brush.SetOpacity(opacity);
        brush.SetCenter(centre);
        brush.SetRadiusX(w / 2.0);
        brush.SetRadiusY(h);
        t.rt.FillEllipse(
            &D2D1_ELLIPSE {
                point: centre,
                radiusX: w / 2.0,
                radiusY: h,
            },
            brush,
        );
    }
    Ok(())
}

/// The wing icons, bare, in the ink that reads on the accent. Placeholders
/// until addons give their own: activity bars on the left, a play symbol on
/// the right.
fn draw_wings(t: &mut Target, factory: &ID2D1Factory, scene: &Scene, strength: f32) -> Result<()> {
    let ink = scene.look.wing_ink();
    for side in [Side::Left, Side::Right] {
        let slot = geometry::wing_slot(side, scene.size.w);
        let opacity = strength * palette::wing_opacity(scene.wing_hover == Some(side));
        // SAFETY: the brush belongs to this target.
        unsafe { t.fill.SetColor(&color(ink, opacity)) };
        let (cx, cy) = (
            (slot.left + slot.right) / 2.0,
            (slot.top + slot.bottom) / 2.0,
        );
        match side {
            Side::Left => {
                for (k, height) in [8.0f32, 14.0, 10.0].into_iter().enumerate() {
                    let x = cx - 8.5 + k as f32 * 7.0;
                    // SAFETY: as above.
                    unsafe {
                        t.rt.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: D2D_RECT_F {
                                    left: x,
                                    top: cy - height / 2.0,
                                    right: x + 3.0,
                                    bottom: cy + height / 2.0,
                                },
                                radiusX: 1.5,
                                radiusY: 1.5,
                            },
                            &t.fill,
                        );
                    }
                }
            }
            Side::Right => {
                let geo = triangle(factory, cx, cy)?;
                // SAFETY: as above.
                unsafe { t.rt.FillGeometry(&geo, &t.fill, None) };
            }
        }
    }
    Ok(())
}

fn triangle(
    factory: &ID2D1Factory,
    cx: f32,
    cy: f32,
) -> Result<windows::Win32::Graphics::Direct2D::ID2D1PathGeometry> {
    // SAFETY: a closed figure of three points.
    unsafe {
        let geo = factory.CreatePathGeometry()?;
        let sink = geo.Open()?;
        sink.BeginFigure(point(cx - 4.0, cy - 6.0), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(point(cx + 6.0, cy));
        sink.AddLine(point(cx - 4.0, cy + 6.0));
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(geo)
    }
}

/// The panel: a flat top on the screen edge, rounded bottom corners.
fn panel_path(
    factory: &ID2D1Factory,
    w: f32,
    h: f32,
    r: f32,
) -> Result<windows::Win32::Graphics::Direct2D::ID2D1PathGeometry> {
    let arc = |x: f32, y: f32| D2D1_ARC_SEGMENT {
        point: point(x, y),
        size: windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F {
            width: r,
            height: r,
        },
        rotationAngle: 0.0,
        sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
        arcSize: D2D1_ARC_SIZE_SMALL,
    };
    // SAFETY: a closed figure, every point given.
    unsafe {
        let geo = factory.CreatePathGeometry()?;
        let sink = geo.Open()?;
        sink.BeginFigure(point(0.0, 0.0), D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLine(point(w, 0.0));
        sink.AddLine(point(w, h - r));
        sink.AddArc(&arc(w - r, h));
        sink.AddLine(point(r, h));
        sink.AddArc(&arc(0.0, h - r));
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(geo)
    }
}

fn draw_panel(
    t: &mut Target,
    factory: &ID2D1Factory,
    text: &IDWriteTextFormat,
    scene: &Scene,
    open: f32,
    alpha: f32,
) -> Result<()> {
    let Size { w, h } = scene.size;
    let look = &scene.look;
    let radius = (START_RADIUS + (geometry::OPEN_RADIUS - START_RADIUS) * open).min(h);
    let geo = panel_path(factory, w, h, radius)?;
    // With transparency on, the blurred desktop shows under an 88 % tint.
    if let (true, Some(b)) = (look.transparency, &t.backdrop) {
        let (bw, bh) = b.bitmap;
        let transform = Matrix3x2 {
            m11: b.covers.w / bw,
            m12: 0.0,
            m21: 0.0,
            m22: b.covers.h / bh,
            // The backdrop covers the full open width, centred on the shape.
            m31: -(b.covers.w - w) / 2.0,
            m32: 0.0,
        };
        // SAFETY: the brush belongs to this target.
        unsafe {
            b.brush.SetOpacity(alpha);
            b.brush.SetTransform(&transform);
            t.rt.FillGeometry(&geo, &b.brush, None);
        }
    }
    let tint = if look.transparency && t.backdrop.is_some() {
        alpha * look.tint_opacity()
    } else {
        alpha
    };
    // SAFETY: the brush belongs to this target.
    unsafe {
        t.fill.SetColor(&color(look.tint(), tint));
        t.rt.FillGeometry(&geo, &t.fill, None);
        let stroke = look.stroke();
        t.fill.SetColor(&color(stroke.color, stroke.alpha * alpha));
        t.rt.DrawGeometry(&geo, &t.fill, 1.0, None);
    }
    if open > 0.6 {
        let wide: Vec<u16> = scene.title.encode_utf16().collect();
        // SAFETY: the brush and the format are alive.
        unsafe {
            t.fill.SetColor(&color(look.text_primary(), 1.0));
            t.rt.DrawText(
                &wide,
                text,
                &D2D_RECT_F {
                    left: 16.0,
                    top: 12.0,
                    right: w - 16.0,
                    bottom: h - 8.0,
                },
                &t.fill,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }
    Ok(())
}
