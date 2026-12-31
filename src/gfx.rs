// everything that touches the graphics card: one device, one swapchain per window, the glass shader and text
use crate::cfg::{Look, GLASS, SOLID};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::mem::{size_of, ManuallyDrop};
use windows::core::{s, w, Interface, Result, BOOL, PCSTR};
use windows::System::DispatcherQueueController;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::WinRT::Composition::{ICompositorDesktopInterop, ICompositorInterop};
use windows::Win32::System::WinRT::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{CompositionRoundedRectangleGeometry, CompositionStretch, Compositor, SpriteVisual};
use windows_numerics::{Matrix3x2, Vector2};

pub type C = [f32; 4];

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub fn r(x: f32, y: f32, w: f32, h: f32) -> R {
    R { x, y, w, h }
}

impl R {
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn grow(&self, d: f32) -> R {
        r(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn mid(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn join(&self, o: &R) -> R {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        r(x, y, self.right().max(o.right()) - x, self.bottom().max(o.bottom()) - y)
    }
    // on the way from this one to another
    pub fn blend(&self, o: &R, t: f32) -> R {
        let m = |a: f32, b: f32| a + (b - a) * t;
        r(m(self.x, o.x), m(self.y, o.y), m(self.w, o.w), m(self.h, o.h))
    }
    fn d2(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.x + self.w, bottom: self.y + self.h }
    }
}

pub fn hex(c: u32, a: f32) -> C {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, a]
}
pub fn alpha(c: C, a: f32) -> C {
    [c[0], c[1], c[2], c[3] * a]
}
pub fn lum(c: u32) -> f32 {
    let c = hex(c, 1.0);
    c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Al {
    L,
    M,
    R,
}

// a picture behind the glass, and a blurred copy of it
pub struct Back {
    pub w: u32,
    pub h: u32,
    pub lum: f32,
    // how light it is in each part of it, GRID wide and high
    pub grid: Vec<f32>,
    pub sharp: ID2D1Bitmap1,
    soft: ID3D11ShaderResourceView,
    half: ID2D1Bitmap1,
    soft_bmp: ID2D1Bitmap1,
    done: Cell<f32>,
}

pub const GRID: (usize, usize) = (96, 54);

impl Back {
    // how light the part under a rectangle is, in pixels
    pub fn lum_in(&self, a: R) -> f32 {
        if self.grid.is_empty() {
            return self.lum;
        }
        let (kx, ky) = (GRID.0 as f32 / self.w as f32, GRID.1 as f32 / self.h as f32);
        let at = |v: f32, n: usize| (v.max(0.0) as usize).min(n - 1);
        let (x0, x1, y0, y1) = (at(a.x * kx, GRID.0), at(a.right() * kx, GRID.0), at(a.y * ky, GRID.1), at(a.bottom() * ky, GRID.1));
        let (mut t, mut n) = (0.0, 0.0);
        for y in y0..=y1 {
            for x in x0..=x1 {
                t += self.grid[y * GRID.0 + x];
                n += 1.0;
            }
        }
        t / n
    }
}

pub struct Gfx {
    dev: ID3D11Device,
    dc: ID3D11DeviceContext,
    fac: IDXGIFactory2,
    pub d2: ID2D1DeviceContext,
    dw: IDWriteFactory,
    comp: Compositor,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    cb: ID3D11Buffer,
    samp: ID3D11SamplerState,
    blend: ID3D11BlendState,
    rast: ID3D11RasterizerState,
    br: ID2D1SolidColorBrush,
    blur: ID2D1Effect,
    fonts: RefCell<HashMap<(u32, u16, Al, u8), IDWriteTextFormat>>,
    // how far down the line its letters stand, per font
    base: RefCell<HashMap<(u32, u16, bool), (f32, f32)>>,
    wide: RefCell<HashMap<(String, u32, u16), f32>>,
    s: Cell<f32>,
    // glass isn't drawn outside of this
    pub cut: Cell<Option<R>>,
    _q: Option<DispatcherQueueController>,
}

pub struct Surf {
    pub h: HWND,
    pub w: u32,
    pub ht: u32,
    sc: IDXGISwapChain1,
    rtv: Option<ID3D11RenderTargetView>,
    bmp: Option<ID2D1Bitmap1>,
    vis: SpriteVisual,
    live: Option<SpriteVisual>,
    // the only part of the live view that's seen
    hole: Option<CompositionRoundedRectangleGeometry>,
    _t: DesktopWindowTarget,
}

fn compile(entry: PCSTR, target: PCSTR) -> Result<Vec<u8>> {
    let src = include_str!("glass.hlsl");
    unsafe {
        let (mut code, mut err) = (None, None);
        let ok = D3DCompile(src.as_ptr() as _, src.len(), None, None, None::<&ID3DInclude>, entry, target, 1 << 15, 0, &mut code, Some(&mut err));
        if let Some(e) = err {
            crate::log(&String::from_utf8_lossy(std::slice::from_raw_parts(e.GetBufferPointer() as *const u8, e.GetBufferSize())));
        }
        ok?;
        let c = code.unwrap();
        Ok(std::slice::from_raw_parts(c.GetBufferPointer() as *const u8, c.GetBufferSize()).to_vec())
    }
}

fn props(opt: D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: opt,
        colorContext: ManuallyDrop::new(None),
    }
}

fn col(c: C) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: c[3] }
}

const TEXT: u8 = 0;
const ICON: u8 = 1;
const WHOLE: u8 = 2;
const NOSTYLE: Option<&ID2D1StrokeStyle> = None;

impl Gfx {
    pub fn new() -> Result<Self> {
        unsafe {
            let q = CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            })
            .ok();
            let (mut dev, mut dc) = (None, None);
            for kind in [D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
                let ok = D3D11CreateDevice(
                    None::<&IDXGIAdapter>,
                    kind,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut dev),
                    None,
                    Some(&mut dc),
                );
                if ok.is_ok() {
                    break;
                }
            }
            let (dev, dc) = (dev.ok_or(windows::core::Error::from(E_FAIL))?, dc.ok_or(windows::core::Error::from(E_FAIL))?);
            let dx: IDXGIDevice = dev.cast()?;
            let fac: IDXGIFactory2 = dx.GetAdapter()?.GetParent()?;
            let f2: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2 = f2.CreateDevice(&dx)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            d2.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let br = d2.CreateSolidColorBrush(&col([1.0; 4]), None)?;
            let blur = d2.CreateEffect(&CLSID_D2D1GaussianBlur)?;

            let (mut vs, mut ps, mut cb, mut samp, mut blend, mut rast) = (None, None, None, None, None, None);
            dev.CreateVertexShader(&compile(s!("vs"), s!("vs_5_0"))?, None::<&ID3D11ClassLinkage>, Some(&mut vs))?;
            dev.CreatePixelShader(&compile(s!("ps"), s!("ps_5_0"))?, None::<&ID3D11ClassLinkage>, Some(&mut ps))?;
            dev.CreateBuffer(
                &D3D11_BUFFER_DESC { ByteWidth: 176, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() },
                None,
                Some(&mut cb),
            )?;
            dev.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    ComparisonFunc: D3D11_COMPARISON_NEVER,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut samp),
            )?;
            let mut bd = D3D11_BLEND_DESC::default();
            bd.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            dev.CreateBlendState(&bd, Some(&mut blend))?;
            dev.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    ScissorEnable: true.into(),
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut rast),
            )?;
            Ok(Self {
                dw: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                comp: Compositor::new()?,
                vs: vs.unwrap(),
                ps: ps.unwrap(),
                cb: cb.unwrap(),
                samp: samp.unwrap(),
                blend: blend.unwrap(),
                rast: rast.unwrap(),
                fonts: Default::default(),
                base: Default::default(),
                wide: Default::default(),
                s: Cell::new(1.0),
                cut: Cell::new(None),
                dev,
                dc,
                fac,
                d2,
                br,
                blur,
                _q: q,
            })
        }
    }

    // live: also put the system's blurred view of what's behind the window under it
    pub fn surf(&self, h: HWND, w: u32, ht: u32, live: bool) -> Result<Surf> {
        unsafe {
            let sc = self.fac.CreateSwapChainForComposition(
                &self.dev,
                &DXGI_SWAP_CHAIN_DESC1 {
                    Width: w.max(1),
                    Height: ht.max(1),
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 2,
                    Scaling: DXGI_SCALING_STRETCH,
                    SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                    AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                    ..Default::default()
                },
                None::<&IDXGIOutput>,
            )?;
            let t = self.comp.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(h, false)?;
            let root = self.comp.CreateContainerVisual()?;
            root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
            let live = if live {
                let on = BOOL(1);
                let _ = DwmSetWindowAttribute(h, DWMWA_USE_HOSTBACKDROPBRUSH, &on as *const _ as _, 4);
                let v = self.comp.CreateSpriteVisual()?;
                v.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
                v.SetBrush(&self.comp.CreateHostBackdropBrush()?)?;
                root.Children()?.InsertAtBottom(&v)?;
                Some(v)
            } else {
                None
            };
            let vis = self.comp.CreateSpriteVisual()?;
            let brush = self.comp.CreateSurfaceBrushWithSurface(&self.comp.cast::<ICompositorInterop>()?.CreateCompositionSurfaceForSwapChain(&sc)?)?;
            brush.SetStretch(CompositionStretch::None)?;
            brush.SetHorizontalAlignmentRatio(0.0)?;
            brush.SetVerticalAlignmentRatio(0.0)?;
            vis.SetBrush(&brush)?;
            vis.SetSize(Vector2 { X: w as f32, Y: ht as f32 })?;
            root.Children()?.InsertAtTop(&vis)?;
            t.SetRoot(&root)?;
            Ok(Surf { h, w: w.max(1), ht: ht.max(1), sc, rtv: None, bmp: None, vis, live, hole: None, _t: t })
        }
    }

    // --- backdrops

    fn tex(&self, w: u32, h: u32) -> Result<(ID3D11ShaderResourceView, ID2D1Bitmap1)> {
        unsafe {
            let (mut t, mut v) = (None, None);
            self.dev.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: w,
                    Height: h,
                    MipLevels: 1,
                    ArraySize: 1,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
                    ..Default::default()
                },
                None,
                Some(&mut t),
            )?;
            let t = t.unwrap();
            self.dev.CreateShaderResourceView(&t, None, Some(&mut v))?;
            let b = self.d2.CreateBitmapFromDxgiSurface(&t.cast::<IDXGISurface>()?, Some(&props(D2D1_BITMAP_OPTIONS_TARGET)))?;
            Ok((v.unwrap(), b))
        }
    }

    pub fn back(&self, w: u32, h: u32, paint: impl FnOnce(&Gfx)) -> Result<Back> {
        let (w, h) = (w.max(2), h.max(2));
        let (_, sharp) = self.tex(w, h)?;
        let (_, half) = self.tex(w / 2, h / 2)?;
        let (soft, soft_bmp) = self.tex(w / 2, h / 2)?;
        self.on(&sharp, || paint(self));
        Ok(Back { w, h, lum: 0.3, grid: vec![], sharp, soft, half, soft_bmp, done: Cell::new(-1.0) })
    }

    fn on(&self, b: &ID2D1Bitmap1, f: impl FnOnce()) {
        unsafe {
            self.d2.SetTarget(b);
            self.d2.BeginDraw();
            self.d2.SetTransform(&Matrix3x2::identity());
            f();
            let _ = self.d2.EndDraw(None, None);
            self.d2.SetTarget(None::<&ID2D1Image>);
        }
    }

    // blurs once and keeps it until another radius is asked for
    fn soften(&self, b: &Back, px: f32) {
        let px = px.max(0.0);
        if (b.done.get() - px).abs() < 0.05 {
            return;
        }
        b.done.set(px);
        unsafe {
            let to = r(0.0, 0.0, (b.w / 2) as f32, (b.h / 2) as f32).d2();
            self.on(&b.half, || self.d2.DrawBitmap(&b.sharp, Some(&to), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None));
            // half the size, and a slider's blur is about twice the deviation
            let dev = px * 0.25;
            self.blur.SetInput(0, &b.half, true);
            let _ = self.blur.SetValue(D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32, D2D1_PROPERTY_TYPE_FLOAT, &dev.to_le_bytes());
            let _ = self.blur.SetValue(D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &1u32.to_le_bytes());
            self.on(&b.soft_bmp, || {
                if dev < 0.05 {
                    self.d2.DrawBitmap(&b.half, None, 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
                } else if let Ok(o) = self.blur.GetOutput() {
                    self.d2.DrawImage(&o, None, None, D2D1_INTERPOLATION_MODE_LINEAR, D2D1_COMPOSITE_MODE_SOURCE_OVER);
                }
            });
            self.blur.SetInput(0, None::<&ID2D1Image>, true);
        }
    }

    // --- the glass itself; rect in dips, off: where the surface sits on the backdrop, in pixels
    #[allow(clippy::too_many_arguments)]
    pub fn glass(&self, f: &Surf, a: R, rad: f32, mode: usize, k: &Look, min: f32, back: Option<(&Back, f32, f32)>, fade: f32, shadow: f32) {
        self.glass2(f, a, rad, mode, k, min, back, fade, shadow, None);
    }
    // bump: a second piece it has grown, and that one's radius
    #[allow(clippy::too_many_arguments)]
    pub fn glass2(&self, f: &Surf, a: R, rad: f32, mode: usize, k: &Look, min: f32, back: Option<(&Back, f32, f32)>, fade: f32, shadow: f32, bump: Option<(R, f32)>) {
        let s = self.s.get();
        if let Some((b, ..)) = back {
            self.soften(b, k.blur * s);
        }
        let c = hex(k.color, 1.0);
        let shs = SHADOW * s;
        let (bx, by, bw, bh) = back.map_or((0.0, 0.0, 1.0, 1.0), |(b, x, y)| (x, y, b.w as f32, b.h as f32));
        let ink = hex(k.line_c, 1.0);
        let ang = k.angle.to_radians();
        let (mut lx, mut ly) = (-ang.cos(), -ang.sin());
        if k.roam && back.is_some() {
            // a lamp in the middle, a bit above the screen
            let (x, y) = (bw * 0.5 - bx - (a.x + a.w / 2.0) * s, -bh * 0.12 - by - (a.y + a.h / 2.0) * s);
            let n = x.hypot(y).max(1.0);
            (lx, ly) = (x / n, y / n);
        }
        let (t, tr) = bump.unwrap_or_default();
        let p: [f32; 44] = [
            a.x * s,
            a.y * s,
            a.w * s,
            a.h * s,
            bx,
            by,
            bw,
            bh,
            c[0],
            c[1],
            c[2],
            k.opacity.max(min),
            rad * s,
            mode as f32,
            fade,
            back.is_some() as u8 as f32,
            k.refract * s,
            k.depth * s,
            k.disp,
            k.spec,
            lx,
            ly,
            k.frost,
            k.tint,
            k.sat,
            k.bright,
            shadow,
            shs,
            if k.line { k.border } else { 0.0 },
            s,
            k.line_w,
            k.line_own as u8 as f32,
            ink[0],
            ink[1],
            ink[2],
            k.small as u8 as f32,
            t.x * s,
            t.y * s,
            t.w * s,
            t.h * s,
            tr * s,
            bump.is_some() as u8 as f32,
            12.0 * s,
            0.0,
        ];
        let e = if bump.is_some() { a.join(&t) } else { a };
        let e = e.grow(if shadow > 0.0 { SHADOW } else { 2.0 });
        let e = self.cut.get().map_or(e, |c| {
            let (x, y) = (e.x.max(c.x), e.y.max(c.y));
            r(x, y, (e.right().min(c.right()) - x).max(0.0), (e.bottom().min(c.bottom()) - y).max(0.0))
        });
        unsafe {
            let dc = &self.dc;
            dc.UpdateSubresource(&self.cb, 0, None, p.as_ptr() as _, 0, 0);
            dc.OMSetRenderTargets(Some(&[f.rtv.clone()]), None::<&ID3D11DepthStencilView>);
            dc.OMSetBlendState(&self.blend, None, u32::MAX);
            dc.RSSetState(&self.rast);
            dc.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: f.w as f32, Height: f.ht as f32, MaxDepth: 1.0, ..Default::default() }]));
            dc.RSSetScissorRects(Some(&[RECT {
                left: (e.x * s) as i32,
                top: (e.y * s) as i32,
                right: (e.right() * s).ceil() as i32,
                bottom: (e.bottom() * s).ceil() as i32,
            }]));
            dc.IASetInputLayout(None::<&ID3D11InputLayout>);
            dc.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            dc.VSSetShader(&self.vs, None);
            dc.PSSetShader(&self.ps, None);
            dc.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
            dc.PSSetSamplers(0, Some(&[Some(self.samp.clone())]));
            dc.PSSetShaderResources(0, Some(&[back.map(|(b, ..)| b.soft.clone())]));
            dc.Draw(3, 0);
            dc.PSSetShaderResources(0, Some(&[None]));
        }
    }

    // --- drawing, all in dips

    pub fn scale(&self) -> f32 {
        self.s.get()
    }
    // move by (x, y) and scale by k around (cx, cy)
    pub fn xf(&self, x: f32, y: f32, k: f32, cx: f32, cy: f32) {
        let s = self.s.get();
        unsafe {
            self.d2.SetTransform(&Matrix3x2 { M11: k * s, M12: 0.0, M21: 0.0, M22: k * s, M31: (cx - cx * k + x) * s, M32: (cy - cy * k + y) * s });
        }
    }
    // turned around (cx, cy)
    pub fn spin(&self, a: f32, cx: f32, cy: f32) {
        let s = self.s.get();
        let (n, c) = a.sin_cos();
        unsafe {
            self.d2.SetTransform(&Matrix3x2 { M11: c * s, M12: n * s, M21: -n * s, M22: c * s, M31: (cx - cx * c + cy * n) * s, M32: (cy - cx * n - cy * c) * s });
        }
    }
    pub fn xf0(&self) {
        self.xf(0.0, 0.0, 1.0, 0.0, 0.0);
    }
    pub fn fill(&self, a: R, rad: f32, c: C) {
        if c[3] <= 0.002 || a.w <= 0.0 || a.h <= 0.0 {
            return;
        }
        unsafe {
            self.br.SetColor(&col(c));
            let k = rad.min(a.w / 2.0).min(a.h / 2.0);
            self.d2.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.d2(), radiusX: k, radiusY: k }, &self.br);
        }
    }
    pub fn stroke(&self, a: R, rad: f32, c: C, w: f32) {
        unsafe {
            self.br.SetColor(&col(c));
            let k = rad.min(a.w / 2.0).min(a.h / 2.0);
            self.d2.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.d2(), radiusX: k, radiusY: k }, &self.br, w, NOSTYLE);
        }
    }
    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, c: C, w: f32) {
        unsafe {
            self.br.SetColor(&col(c));
            self.d2.DrawLine(Vector2 { X: x0, Y: y0 }, Vector2 { X: x1, Y: y1 }, &self.br, w, NOSTYLE);
        }
    }
    pub fn clip(&self, a: R) {
        unsafe { self.d2.PushAxisAlignedClip(&a.d2(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE) }
    }
    pub fn unclip(&self) {
        unsafe { self.d2.PopAxisAlignedClip() }
    }
    pub fn layer(&self, a: R, op: f32) {
        unsafe {
            let p = D2D1_LAYER_PARAMETERS {
                contentBounds: a.d2(),
                geometricMask: ManuallyDrop::new(None),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: op.clamp(0.0, 1.0),
                opacityBrush: ManuallyDrop::new(None),
                layerOptions: D2D1_LAYER_OPTIONS_NONE,
            };
            // the plain PushLayer of the render target, not the device context's
            let t: &ID2D1RenderTarget = &self.d2;
            t.PushLayer(&p, None::<&ID2D1Layer>);
        }
    }
    pub fn unlayer(&self) {
        unsafe { self.d2.PopLayer() }
    }
    pub fn bmp(&self, b: &ID2D1Bitmap1, a: R, op: f32) {
        unsafe { self.d2.DrawBitmap(b, Some(&a.d2()), op.clamp(0.0, 1.0), D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None) }
    }
    // a piece of a picture, in its pixels
    pub fn part(&self, b: &ID2D1Bitmap1, from: R, a: R, op: f32) {
        unsafe { self.d2.DrawBitmap(b, Some(&a.d2()), op.clamp(0.0, 1.0), D2D1_INTERPOLATION_MODE_LINEAR, Some(&from.d2()), None) }
    }
    pub fn bmp_from(&self, w: u32, h: u32, px: &[u8]) -> Option<ID2D1Bitmap1> {
        unsafe { self.d2.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(px.as_ptr() as _), w * 4, &props(D2D1_BITMAP_OPTIONS_NONE)).ok() }
    }

    // --- text

    fn font(&self, size: f32, wt: u16, al: Al, kind: u8) -> IDWriteTextFormat {
        self.fonts
            .borrow_mut()
            .entry(((size * 100.0) as u32, wt, al, kind))
            .or_insert_with(|| unsafe {
                let fam = if kind == ICON { w!("Segoe Fluent Icons") } else { w!("Segoe UI Variable Text") };
                let f = self
                    .dw
                    .CreateTextFormat(
                        fam,
                        None::<&IDWriteFontCollection>,
                        DWRITE_FONT_WEIGHT(wt as i32),
                        DWRITE_FONT_STYLE_NORMAL,
                        DWRITE_FONT_STRETCH_NORMAL,
                        size,
                        w!("en-us"),
                    )
                    .unwrap();
                let _ = f.SetTextAlignment(match al {
                    Al::L => DWRITE_TEXT_ALIGNMENT_LEADING,
                    Al::M => DWRITE_TEXT_ALIGNMENT_CENTER,
                    Al::R => DWRITE_TEXT_ALIGNMENT_TRAILING,
                });
                let _ = f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
                let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                if kind == TEXT {
                    if let Ok(s) = self.dw.CreateEllipsisTrimmingSign(&f) {
                        let _ = f.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() }, &s);
                    }
                }
                f
            })
            .clone()
    }
    fn put(&self, t: &str, a: R, size: f32, wt: u16, c: C, al: Al, kind: u8) {
        if c[3] <= 0.004 || t.is_empty() {
            return;
        }
        let u: Vec<u16> = t.encode_utf16().collect();
        let f = self.font(size, wt, al, kind);
        let (up, lh) = *self.base.borrow_mut().entry(((size * 100.0) as u32, wt, kind == ICON)).or_insert_with(|| unsafe {
            let mut m = [DWRITE_LINE_METRICS::default()];
            let mut n = 0;
            if let Ok(l) = self.dw.CreateTextLayout(&[120], &f, 999.0, 99.0) {
                let _ = l.GetLineMetrics(Some(&mut m), &mut n);
            }
            (m[0].baseline, m[0].height)
        });
        // Direct2D would push each line to a whole pixel, which makes moving text jump; so it doesn't,
        // and the letters are put on a whole pixel here whenever their box is on one
        let s = self.s.get();
        let b = ((a.h - lh) / 2.0 + up) * s;
        let a = R { y: a.y + (b.round() - b) / s, ..a };
        unsafe {
            self.br.SetColor(&col(c));
            self.d2.DrawText(&u, &f, &a.d2(), &self.br, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT | D2D1_DRAW_TEXT_OPTIONS_NO_SNAP, DWRITE_MEASURING_MODE_NATURAL);
        }
    }
    pub fn text(&self, t: &str, a: R, size: f32, wt: u16, c: C, al: Al) {
        self.put(t, a, size, wt, c, al, TEXT);
    }
    // never shortened, for a box that's still growing around it
    pub fn whole(&self, t: &str, a: R, size: f32, wt: u16, c: C, al: Al) {
        self.put(t, a, size, wt, c, al, WHOLE);
    }
    pub fn glyph(&self, t: &str, a: R, size: f32, c: C) {
        self.put(t, a, size, 400, c, Al::M, ICON);
    }
    pub fn width(&self, t: &str, size: f32, wt: u16) -> f32 {
        let k = (t.to_string(), (size * 100.0) as u32, wt);
        if let Some(w) = self.wide.borrow().get(&k) {
            return *w;
        }
        let w = *self.stops(t, size, wt).last().unwrap();
        let mut m = self.wide.borrow_mut();
        if m.len() > 2000 {
            m.clear();
        }
        m.insert(k, w);
        w
    }
    // where the caret goes before each character, and after the last
    pub fn stops(&self, t: &str, size: f32, wt: u16) -> Vec<f32> {
        let u: Vec<u16> = t.encode_utf16().collect();
        let mut out = vec![];
        unsafe {
            let Ok(l) = self.dw.CreateTextLayout(&u, &self.font(size, wt, Al::L, TEXT), 9999.0, 99.0) else {
                return vec![0.0; t.chars().count() + 1];
            };
            let mut at = 0u32;
            let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
            for c in t.chars() {
                let _ = l.HitTestTextPosition(at, false, &mut x, &mut y, &mut m);
                out.push(x);
                at += c.len_utf16() as u32;
            }
            let mut tm = DWRITE_TEXT_METRICS::default();
            let _ = l.GetMetrics(&mut tm);
            out.push(tm.widthIncludingTrailingWhitespace);
        }
        out
    }
}

// how far the shadow reaches, in dips
pub const SHADOW: f32 = 26.0;

impl Surf {
    pub fn size(&mut self, g: &Gfx, w: u32, h: u32) {
        let (w, h) = (w.max(1), h.max(1));
        if (w, h) == (self.w, self.ht) {
            return;
        }
        (self.w, self.ht) = (w, h);
        self.rtv = None;
        self.bmp = None;
        unsafe {
            g.d2.SetTarget(None::<&ID2D1Image>);
            g.dc.ClearState();
            g.dc.Flush();
            if let Err(e) = self.sc.ResizeBuffers(2, w, h, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SWAP_CHAIN_FLAG(0)) {
                crate::log(&format!("resize {w}x{h}: {e}"));
            }
        }
        let _ = self.vis.SetSize(Vector2 { X: w as f32, Y: h as f32 });
    }

    pub fn fade(&self, k: f32) {
        let _ = self.vis.SetOpacity(k);
        if let Some(v) = &self.live {
            let _ = v.SetOpacity(k);
        }
    }

    pub fn live(&self, on: bool) {
        if let Some(v) = &self.live {
            let _ = v.SetIsVisible(on);
        }
    }

    // the live view only inside of this
    pub fn hug(&mut self, g: &Gfx, a: R, rad: f32) -> Result<()> {
        let Some(v) = &self.live else { return Ok(()) };
        if self.hole.is_none() {
            let q = g.comp.CreateRoundedRectangleGeometry()?;
            v.SetClip(&g.comp.CreateGeometricClipWithGeometry(&q)?)?;
            self.hole = Some(q);
        }
        let (q, s) = (self.hole.as_ref().unwrap(), g.s.get());
        q.SetOffset(Vector2 { X: a.x * s, Y: a.y * s })?;
        q.SetSize(Vector2 { X: a.w * s, Y: a.h * s })?;
        q.SetCornerRadius(Vector2 { X: rad * s, Y: rad * s })
    }

    // what was drawn since begin()
    pub fn copy(&self, g: &Gfx) -> Result<ID2D1Bitmap1> {
        let (v, b) = g.tex(self.w, self.ht)?;
        unsafe {
            let from: ID3D11Texture2D = self.sc.GetBuffer(0)?;
            g.dc.CopyResource(&v.GetResource()?, &from);
        }
        Ok(b)
    }

    // clears the frame; then glass(), then pen()
    pub fn begin(&mut self, g: &Gfx, s: f32) -> Result<()> {
        g.s.set(s);
        unsafe {
            if self.rtv.is_none() {
                let t: ID3D11Texture2D = self.sc.GetBuffer(0)?;
                g.dev.CreateRenderTargetView(&t, None, Some(&mut self.rtv))?;
                self.bmp =
                    Some(g.d2.CreateBitmapFromDxgiSurface(&t.cast::<IDXGISurface>()?, Some(&props(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)))?);
            }
            g.dc.ClearRenderTargetView(self.rtv.as_ref().unwrap(), &[0.0; 4]);
        }
        Ok(())
    }

    pub fn pen(&self, g: &Gfx, f: impl FnOnce()) {
        unsafe {
            g.d2.SetTarget(self.bmp.as_ref().unwrap());
            g.d2.BeginDraw();
            g.xf0();
            f();
            if let Err(e) = g.d2.EndDraw(None, None) {
                crate::log(&format!("draw: {e}"));
            }
            g.d2.SetTarget(None::<&ID2D1Image>);
        }
    }

    pub fn show(&self) {
        let hr = unsafe { self.sc.Present(0, DXGI_PRESENT(0)) };
        if hr == DXGI_ERROR_DEVICE_REMOVED || hr == DXGI_ERROR_DEVICE_RESET {
            crate::again("the graphics card was reset");
        }
    }
}

pub fn live_blur(mode: usize, k: &Look) -> bool {
    k.blur > 0.5 && (mode == GLASS || k.opacity < 0.995 || mode != SOLID)
}
