//! Keeps the last seconds of a game's window in memory, already compressed by the graphics card, and writes them to an mp4 on demand.
//! The picture comes from Windows' own window capture and the sound from what the speakers play: nothing is put inside the game.
use ties_core::lang::{tf, tr};
use crate::lock;
use std::{collections::VecDeque, mem::ManuallyDrop, path::Path, sync::{atomic::{AtomicBool, Ordering::Relaxed}, Arc, Mutex}, thread::JoinHandle, time::{Duration, Instant}};
use windows::{core::*, Foundation::TypedEventHandler, Graphics::{Capture::*, DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat}, SizeInt32}, Win32::{
    Foundation::{HMODULE, HWND, RECT}, Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dxgi::{Common::*, IDXGIDevice}},
    Media::{Audio::*, MediaFoundation::*}, System::{Com::*, Performance::{QueryPerformanceCounter, QueryPerformanceFrequency}, Variant::VARIANT, WinRT::{Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess}, Graphics::Capture::IGraphicsCaptureItemInterop}},
}};

/// Windows counts media time in units of 100 ns.
const SEC: i64 = 10_000_000;
const RATE: u32 = 48_000;
/// What the encoder says, under the names Rust likes.
const FEED_ME: MF_EVENT_TYPE = METransformNeedInput;
const TAKE_IT: MF_EVENT_TYPE = METransformHaveOutput;
const BROKEN: MF_EVENT_TYPE = MEError;
/// Stereo, 16 bit.
const FRAME: usize = 4;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Want { pub seconds: u32, pub fps: u32, /** tallest picture; 0 = as the game draws it */ pub height: u32, pub mic: bool }
struct Packet { at: i64, key: bool, data: Arc<Vec<u8>> }
struct Chunk { at: i64, data: Arc<Vec<u8>> }
#[derive(Clone, Default)]
struct Shape { w: u32, h: u32, fps: u32, bits: u32, header: Vec<u8> }
pub struct Picture { pub w: u32, pub h: u32, pub rgb: Vec<u8> }
#[derive(Default)]
struct Ring { video: VecDeque<Packet>, sound: VecDeque<Chunk>, mic: VecDeque<Chunk>, shape: Shape, want_picture: bool, picture: Option<Picture>, error: Option<String> }

pub struct Recorder { pub pid: u32, pub want: Want, stop: Arc<AtomicBool>, ring: Arc<Mutex<Ring>>, threads: Vec<JoinHandle<()>> }
pub struct Saved { pub seconds: f64, pub w: u32, pub h: u32, pub picture: Option<Picture> }

fn now() -> i64 { let (mut c, mut f) = (0, 1); unsafe { let _ = QueryPerformanceCounter(&mut c); let _ = QueryPerformanceFrequency(&mut f); } (c as i128 * SEC as i128 / f.max(1) as i128) as i64 }
fn both(a: u32, b: u32) -> u64 { (a as u64) << 32 | b as u64 }
fn ready() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let _ = MFStartup(MF_VERSION, MFSTARTUP_FULL); } }

impl Recorder {
    pub fn start(pid: u32, window: isize, want: Want) -> Recorder {
        let (stop, ring) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Ring::default())));
        let mut threads = vec![];
        let (s, r) = (stop.clone(), ring.clone());
        threads.push(std::thread::spawn(move || { ready(); if let Err(e) = film(window, want, &s, &r) { lock(&r).error = Some(e.message()); } }));
        // Tests never listen to what the user is playing.
        for mic in [false, true].into_iter().filter(|m| (!m || want.mic) && !crate::quiet()) {
            let (s, r) = (stop.clone(), ring.clone());
            // Without a sound device the clip is silent; the device may also come back.
            threads.push(std::thread::spawn(move || { ready(); while !s.load(Relaxed) { let _ = listen(mic, want.seconds, &s, &r); for _ in 0..20 { if s.load(Relaxed) { break; } std::thread::sleep(Duration::from_millis(100)); } } }));
        }
        Recorder { pid, want, stop, ring, threads }
    }
    pub fn error(&self) -> Option<String> { lock(&self.ring).error.clone() }
    /// The window is gone or the recording broke off.
    pub fn over(&self) -> bool { self.threads[0].is_finished() }
    pub fn held(&self) -> f64 { let r = lock(&self.ring); match (r.video.front(), r.video.back()) { (Some(a), Some(b)) => (b.at - a.at) as f64 / SEC as f64, _ => 0.0 } }
    /// Takes what is in memory right now; the writing can then happen without holding the recording up.
    pub fn take(&self) -> std::result::Result<Take, String> {
        lock(&self.ring).want_picture = true;
        let t = Instant::now();
        while lock(&self.ring).picture.is_none() && t.elapsed() < Duration::from_millis(600) { std::thread::sleep(Duration::from_millis(10)); }
        let mut r = lock(&self.ring);
        if let Some(e) = &r.error { return Err(e.clone()); }
        let from = r.video.back().map_or(0, |p| p.at - self.want.seconds as i64 * SEC);
        // A film can only begin at a full picture: the last one before the wanted moment, or else the first there is.
        let first = r.video.iter().rposition(|p| p.key && p.at <= from).or_else(|| r.video.iter().position(|p| p.key)).ok_or(tr("Henüz kayıt yok, birkaç saniye sonra tekrar dene"))?;
        Ok(Take {
            video: r.video.iter().skip(first).map(|p| Packet { at: p.at, key: p.key, data: p.data.clone() }).collect(),
            sound: [&r.sound, &r.mic].map(|q| q.iter().map(|c| Chunk { at: c.at, data: c.data.clone() }).collect()),
            shape: r.shape.clone(), picture: r.picture.take(),
        })
    }
}
impl Drop for Recorder { fn drop(&mut self) { self.stop.store(true, Relaxed); for t in self.threads.drain(..) { let _ = t.join(); } } }

// ---------- picture ----------
struct Gpu { dev: ID3D11Device, ctx: ID3D11DeviceContext, vdev: ID3D11VideoDevice, vctx: ID3D11VideoContext, mgr: IMFDXGIDeviceManager }
fn gpu() -> Result<Gpu> {
    unsafe {
        let (mut dev, mut ctx) = (None, None);
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
        let (dev, ctx) = (dev.unwrap(), ctx.unwrap());
        let _ = dev.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
        let (mut token, mut mgr) = (0, None);
        MFCreateDXGIDeviceManager(&mut token, &mut mgr)?;
        let mgr = mgr.unwrap();
        mgr.ResetDevice(&dev, token)?;
        Ok(Gpu { vdev: dev.cast()?, vctx: ctx.cast()?, dev, ctx, mgr })
    }
}

fn film_type(s: &Shape, kind: GUID) -> Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, &kind)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, both(s.w, s.h))?;
        t.SetUINT64(&MF_MT_FRAME_RATE, both(s.fps, 1))?;
        t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, both(1, 1))?;
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
        t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
        t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
        if kind == MFVideoFormat_H264 {
            t.SetUINT32(&MF_MT_AVG_BITRATE, s.bits)?;
            t.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
            if !s.header.is_empty() { t.SetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &s.header)?; }
        }
        Ok(t)
    }
}

/// The encoder that lives on the same card as the picture; on laptops with two cards the other one refuses.
fn encoder(g: &Gpu, s: &Shape) -> Result<IMFTransform> {
    unsafe {
        let (out, mut list, mut n) = (MFT_REGISTER_TYPE_INFO { guidMajorType: MFMediaType_Video, guidSubtype: MFVideoFormat_H264 }, std::ptr::null_mut(), 0u32);
        MFTEnumEx(MFT_CATEGORY_VIDEO_ENCODER, MFT_ENUM_FLAG_HARDWARE | MFT_ENUM_FLAG_SORTANDFILTER, None, Some(&out), &mut list, &mut n)?;
        let all: Vec<IMFActivate> = (0..n as usize).filter_map(|i| std::ptr::read(list.add(i))).collect();
        CoTaskMemFree(Some(list as _));
        let mut last = Error::new(MF_E_TOPO_CODEC_NOT_FOUND, tr("Ekran kartında video kodlayıcı bulunamadı"));
        for a in all {
            let tried = (|| -> Result<IMFTransform> {
                let t: IMFTransform = a.ActivateObject()?;
                t.GetAttributes()?.SetUINT32(&MF_TRANSFORM_ASYNC_UNLOCK, 1)?;
                t.ProcessMessage(MFT_MESSAGE_SET_D3D_MANAGER, g.mgr.as_raw() as usize)?;
                if let Ok(c) = t.cast::<ICodecAPI>() {
                    for (k, v) in [(&CODECAPI_AVEncCommonRateControlMode, eAVEncCommonRateControlMode_CBR.0 as u32), (&CODECAPI_AVEncCommonMeanBitRate, s.bits), (&CODECAPI_AVEncMPVGOPSize, s.fps), (&CODECAPI_AVEncMPVDefaultBPictureCount, 0)] { let _ = c.SetValue(k, &VARIANT::from(v)); }
                }
                t.SetOutputType(0, &film_type(s, MFVideoFormat_H264)?, 0)?;
                t.SetInputType(0, &film_type(s, MFVideoFormat_NV12)?, 0)?;
                Ok(t)
            })();
            match tried { Ok(t) => return Ok(t), Err(e) => { last = e; let _ = a.ShutdownObject(); } }
        }
        Err(last)
    }
}

/// Turns the window's picture into the colours and size the encoder wants, on the card.
struct Painter { list: ID3D11VideoProcessorEnumerator, proc: ID3D11VideoProcessor, from: (u32, u32) }
impl Painter {
    fn new(g: &Gpu, from: (u32, u32), s: &Shape) -> Result<Painter> {
        unsafe {
            let r = DXGI_RATIONAL { Numerator: s.fps, Denominator: 1 };
            let d = D3D11_VIDEO_PROCESSOR_CONTENT_DESC { InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, InputFrameRate: r, InputWidth: from.0, InputHeight: from.1, OutputFrameRate: r, OutputWidth: s.w, OutputHeight: s.h, Usage: D3D11_VIDEO_USAGE_OPTIMAL_SPEED };
            let list = g.vdev.CreateVideoProcessorEnumerator(&d)?;
            let proc = g.vdev.CreateVideoProcessor(&list, 0)?;
            // In: full range RGB. Out: BT.709, 16-235, as written in the film's type.
            g.vctx.VideoProcessorSetStreamColorSpace(&proc, 0, &D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 0 });
            g.vctx.VideoProcessorSetOutputColorSpace(&proc, &D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 1 << 2 | 1 << 4 });
            g.vctx.VideoProcessorSetStreamAutoProcessingMode(&proc, 0, false);
            // The whole picture always fits; what is left over stays black.
            let k = (s.w as f64 / from.0 as f64).min(s.h as f64 / from.1 as f64);
            let (w, h) = ((from.0 as f64 * k).round() as i32, (from.1 as f64 * k).round() as i32);
            let (x, y) = ((s.w as i32 - w) / 2, (s.h as i32 - h) / 2);
            g.vctx.VideoProcessorSetStreamSourceRect(&proc, 0, true, Some(&RECT { left: 0, top: 0, right: from.0 as i32, bottom: from.1 as i32 }));
            g.vctx.VideoProcessorSetStreamDestRect(&proc, 0, true, Some(&RECT { left: x, top: y, right: x + w, bottom: y + h }));
            Ok(Painter { list, proc, from })
        }
    }
    fn paint(&self, g: &Gpu, from: &ID3D11Texture2D, to: &ID3D11Texture2D) -> Result<()> {
        unsafe {
            let (mut i, mut o) = (None, None);
            g.vdev.CreateVideoProcessorInputView(from, &self.list, &D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { FourCC: 0, ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, ..Default::default() }, Some(&mut i))?;
            g.vdev.CreateVideoProcessorOutputView(to, &self.list, &D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, ..Default::default() }, Some(&mut o))?;
            let mut s = [D3D11_VIDEO_PROCESSOR_STREAM { Enable: true.into(), pInputSurface: ManuallyDrop::new(i), ..Default::default() }];
            let done = g.vctx.VideoProcessorBlt(&self.proc, o.as_ref().unwrap(), 0, &s);
            ManuallyDrop::drop(&mut s[0].pInputSurface);
            done
        }
    }
}

fn texture_of(f: &Direct3D11CaptureFrame) -> Result<ID3D11Texture2D> { unsafe { f.Surface()?.cast::<IDirect3DDxgiInterfaceAccess>()?.GetInterface() } }
fn nv12(g: &Gpu, s: &Shape) -> Result<ID3D11Texture2D> {
    let d = D3D11_TEXTURE2D_DESC { Width: s.w, Height: s.h, MipLevels: 1, ArraySize: 1, Format: DXGI_FORMAT_NV12, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_VIDEO_ENCODER.0) as u32, ..Default::default() };
    let mut t = None;
    unsafe { g.dev.CreateTexture2D(&d, None, Some(&mut t))?; }
    Ok(t.unwrap())
}
/// A small copy of the picture for the list of clips.
fn picture(g: &Gpu, from: &ID3D11Texture2D, size: (u32, u32)) -> Result<Picture> {
    unsafe {
        let mut d = D3D11_TEXTURE2D_DESC::default();
        from.GetDesc(&mut d);
        let (w0, h0) = (size.0.min(d.Width), size.1.min(d.Height));
        (d.Usage, d.BindFlags, d.CPUAccessFlags, d.MiscFlags) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32, 0);
        let mut t = None;
        g.dev.CreateTexture2D(&d, None, Some(&mut t))?;
        let t = t.unwrap();
        g.ctx.CopyResource(&t, from);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        g.ctx.Map(&t, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
        let w = 480.min(w0); let h = (h0 * w / w0).max(1);
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h { for x in 0..w {
            let (x0, y0, x1, y1) = (x * w0 / w, y * h0 / h, ((x + 1) * w0 / w).max(x * w0 / w + 1), ((y + 1) * h0 / h).max(y * h0 / h + 1));
            let (mut sum, mut n) = ([0u32; 3], 0);
            for yy in (y0..y1).step_by(2) { for xx in (x0..x1).step_by(2) { let p = (m.pData as *const u8).add((yy * m.RowPitch + xx * 4) as usize); for c in 0..3 { sum[c] += *p.add(2 - c) as u32; } n += 1; } }
            rgb.extend(sum.map(|v| (v / n) as u8));
        } }
        g.ctx.Unmap(&t, 0);
        Ok(Picture { w, h, rgb })
    }
}

/// Good for fast games without filling the memory: about 12 Mbit/s for 1080p at 60.
fn bits(w: u32, h: u32, fps: u32) -> u32 { ((w * h) as f64 * fps as f64 * 0.096).clamp(4e6, 45e6) as u32 }
/// Never bigger than the game draws, and even, because colours are kept for pairs of pixels.
fn fit(w: u32, h: u32, tallest: u32) -> (u32, u32) {
    let k = if tallest == 0 { 1.0 } else { (tallest as f64 / h as f64).min(1.0) }.min(4096.0 / w as f64);
    (((w as f64 * k).round() as u32).max(128) & !1, ((h as f64 * k).round() as u32).max(96) & !1)
}
/// The picture and sequence settings in front of the first full picture, if the encoder does not hand them over itself.
fn header_in(d: &[u8]) -> Vec<u8> {
    let starts: Vec<usize> = (0..d.len().saturating_sub(3)).filter(|i| d[*i..*i + 3] == [0, 0, 1]).collect();
    let mut out = vec![];
    for (n, s) in starts.iter().enumerate() {
        if matches!(d[s + 3] & 31, 7 | 8) {
            let mut end = starts.get(n + 1).copied().unwrap_or(d.len());
            while end > s + 4 && d[end - 1] == 0 { end -= 1; }
            out.extend([0, 0, 0, 1]); out.extend(&d[s + 3..end]);
        }
    }
    out
}

fn film(window: isize, want: Want, stop: &AtomicBool, ring: &Mutex<Ring>) -> Result<()> {
    unsafe {
        let g = gpu()?;
        let rt: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&g.dev.cast::<IDXGIDevice>()?)?.cast()?;
        let item: GraphicsCaptureItem = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?.CreateForWindow(HWND(window as _))?;
        let mut size = item.Size()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&rt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 3, size)?;
        let session = pool.CreateCaptureSession(&item)?;
        let _ = session.SetIsBorderRequired(false); // Windows 11; older ones draw a yellow line around the window
        let gone = Arc::new(AtomicBool::new(false));
        let g2 = gone.clone();
        item.Closed(&TypedEventHandler::new(move |_, _| { g2.store(true, Relaxed); Ok(()) }))?;
        session.StartCapture()?;

        let (w, h) = fit(size.Width.max(1) as u32, size.Height.max(1) as u32, want.height);
        let shape = Shape { w, h, fps: want.fps, bits: bits(w, h, want.fps), header: vec![] };
        let enc = encoder(&g, &shape)?;
        lock(ring).shape = shape.clone();
        let events: IMFMediaEventGenerator = enc.cast()?;
        enc.ProcessMessage(MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, 0)?;
        enc.ProcessMessage(MFT_MESSAGE_NOTIFY_START_OF_STREAM, 0)?;
        let sheets = (0..10).map(|_| nv12(&g, &shape)).collect::<Result<Vec<_>>>()?;
        let mut painter = Painter::new(&g, (size.Width.max(1) as u32, size.Height.max(1) as u32), &shape)?;

        let step = SEC / want.fps as i64;
        let (mut last, mut sheet, mut painted, mut hungry, mut due) = (None::<Direct3D11CaptureFrame>, 0usize, false, 0u32, now());
        while !stop.load(Relaxed) && !gone.load(Relaxed) {
            let mut fresh = false;
            while let Ok(f) = pool.TryGetNextFrame() { if let Some(o) = last.replace(f) { let _ = o.Close(); } fresh = true; }
            if let (true, Some(f)) = (fresh, &last) {
                let s = f.ContentSize()?;
                if s != size && s.Width > 0 && s.Height > 0 {
                    size = SizeInt32 { Width: s.Width, Height: s.Height };
                    last = None;
                    pool.Recreate(&rt, DirectXPixelFormat::B8G8R8A8UIntNormalized, 3, size)?;
                    painter = Painter::new(&g, (size.Width as u32, size.Height as u32), &shape)?;
                    continue;
                }
                sheet = (sheet + 1) % sheets.len();
                painter.paint(&g, &texture_of(f)?, &sheets[sheet])?;
                painted = true;
            }
            if let Some(f) = &last { if lock(ring).want_picture { let p = picture(&g, &texture_of(f)?, painter.from).ok(); let mut r = lock(ring); r.picture = p; r.want_picture = false; } }
            // What the encoder has to say.
            loop {
                let e = match events.GetEvent(MF_EVENT_FLAG_NO_WAIT) { Ok(e) => e, Err(e) if e.code() == MF_E_NO_EVENTS_AVAILABLE => break, Err(e) => return Err(e) };
                match MF_EVENT_TYPE(e.GetType()? as i32) {
                    FEED_ME => hungry += 1,
                    TAKE_IT => out(&enc, ring, want.seconds)?,
                    BROKEN => return Err(Error::from_hresult(e.GetStatus()?)),
                    _ => {}
                }
            }
            let t = now();
            if t >= due {
                if painted && hungry > 0 {
                    let b = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, &sheets[sheet], 0, false)?;
                    b.SetCurrentLength(b.cast::<IMF2DBuffer>()?.GetContiguousLength()?)?;
                    let s = MFCreateSample()?;
                    s.AddBuffer(&b)?; s.SetSampleTime(due)?; s.SetSampleDuration(step)?;
                    enc.ProcessInput(0, &s, 0)?;
                    hungry -= 1;
                }
                due += step;
                if t - due > SEC / 4 { due = t; } // the PC was busy or asleep: do not try to catch up
            }
            std::thread::sleep(Duration::from_nanos(((due - now()).clamp(5_000, step) * 100) as u64).min(Duration::from_millis(4)));
        }
        let _ = session.Close(); let _ = pool.Close();
        let _ = enc.ProcessMessage(MFT_MESSAGE_NOTIFY_END_OF_STREAM, 0);
        if let Ok(s) = enc.cast::<IMFShutdown>() { let _ = s.Shutdown(); }
        Ok(())
    }
}
fn out(enc: &IMFTransform, ring: &Mutex<Ring>, seconds: u32) -> Result<()> {
    unsafe {
        let mut b = [MFT_OUTPUT_DATA_BUFFER::default()];
        let mut status = 0;
        let done = enc.ProcessOutput(0, &mut b, &mut status);
        let sample = ManuallyDrop::take(&mut b[0].pSample);
        drop(ManuallyDrop::take(&mut b[0].pEvents));
        if let Err(e) = done { return if e.code() == MF_E_TRANSFORM_STREAM_CHANGE { enc.SetOutputType(0, &enc.GetOutputAvailableType(0, 0)?, 0) } else { Err(e) }; }
        let Some(s) = sample else { return Ok(()) };
        let (at, key, buf) = (s.GetSampleTime()?, s.GetUINT32(&MFSampleExtension_CleanPoint).unwrap_or(0) == 1, s.ConvertToContiguousBuffer()?);
        let (mut p, mut n) = (std::ptr::null_mut(), 0);
        buf.Lock(&mut p, None, Some(&mut n))?;
        let data = std::slice::from_raw_parts(p, n as usize).to_vec();
        let _ = buf.Unlock();
        let mut r = lock(ring);
        if r.shape.header.is_empty() && key {
            let mut h = vec![0u8; 1024]; let mut n = 0;
            r.shape.header = match enc.GetOutputCurrentType(0).and_then(|t| t.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut h, Some(&mut n))) { Ok(()) if n > 0 => h[..n as usize].to_vec(), _ => header_in(&data) };
        }
        r.video.push_back(Packet { at, key, data: Arc::new(data) });
        // Two seconds more than asked, so there is always a full picture before the wanted moment.
        let old = at - (seconds as i64 + 2) * SEC;
        while r.video.front().is_some_and(|p| p.at < old) { r.video.pop_front(); }
        Ok(())
    }
}

// ---------- sound ----------
fn listen(mic: bool, seconds: u32, stop: &AtomicBool, ring: &Mutex<Ring>) -> Result<()> {
    unsafe {
        let dev = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)?.GetDefaultAudioEndpoint(if mic { eCapture } else { eRender }, if mic { eCommunications } else { eConsole })?;
        let c: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
        let f = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 2, nSamplesPerSec: RATE, wBitsPerSample: 16, nBlockAlign: FRAME as u16, nAvgBytesPerSec: RATE * FRAME as u32, cbSize: 0 };
        let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | if mic { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK };
        c.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, SEC / 2, 0, &f, None)?;
        let cap: IAudioCaptureClient = c.GetService()?;
        c.Start()?;
        while !stop.load(Relaxed) {
            while cap.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut fl, mut at) = (std::ptr::null_mut(), 0u32, 0u32, 0u64);
                cap.GetBuffer(&mut p, &mut n, &mut fl, None, Some(&mut at))?;
                let quiet = fl & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                let at = if fl & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 != 0 || at == 0 { now() - n as i64 * SEC / RATE as i64 } else { at as i64 };
                if !quiet && n > 0 {
                    let data = std::slice::from_raw_parts(p, n as usize * FRAME).to_vec();
                    let mut r = lock(ring);
                    let q = if mic { &mut r.mic } else { &mut r.sound };
                    q.push_back(Chunk { at, data: Arc::new(data) });
                    let old = at - (seconds as i64 + 3) * SEC;
                    while q.front().is_some_and(|c| c.at < old) { q.pop_front(); }
                }
                cap.ReleaseBuffer(n)?;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        c.Stop()
    }
}
/// One unbroken track from the pieces. Silence is not delivered, so gaps are filled; small jumps in the clock are ignored.
fn track(chunks: &[Chunk], from: i64, frames: usize, into: &mut [i16]) {
    let mut next = None::<i64>;
    for c in chunks {
        let at = ((c.at - from) as f64 * RATE as f64 / SEC as f64).round() as i64;
        let at = next.filter(|n| (at - n).abs() < RATE as i64 / 40).unwrap_or(at);
        next = Some(at + (c.data.len() / FRAME) as i64);
        for (i, f) in c.data.chunks_exact(FRAME).enumerate() {
            let k = at + i as i64;
            if k < 0 || k as usize >= frames { continue; }
            for ch in 0..2 { let s = &mut into[k as usize * 2 + ch]; *s = s.saturating_add(i16::from_le_bytes([f[ch * 2], f[ch * 2 + 1]])); }
        }
    }
}

// ---------- file ----------
pub struct Take { video: Vec<Packet>, sound: [Vec<Chunk>; 2], shape: Shape, picture: Option<Picture> }
fn sample(data: &[u8], at: i64, long: i64) -> Result<IMFSample> {
    unsafe {
        let b = MFCreateMemoryBuffer(data.len() as u32)?;
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None)?;
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        b.Unlock()?; b.SetCurrentLength(data.len() as u32)?;
        let s = MFCreateSample()?;
        s.AddBuffer(&b)?; s.SetSampleTime(at)?; s.SetSampleDuration(long)?;
        Ok(s)
    }
}
fn sound_type(aac: bool) -> Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
        t.SetGUID(&MF_MT_SUBTYPE, if aac { &MFAudioFormat_AAC } else { &MFAudioFormat_PCM })?;
        for (k, v) in [(&MF_MT_AUDIO_NUM_CHANNELS, 2), (&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE), (&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)] { t.SetUINT32(k, v)?; }
        if aac { t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000)?; } else { t.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, FRAME as u32)?; t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * FRAME as u32)?; }
        Ok(t)
    }
}
impl Take {
    /// The picture is copied as it is; only the sound is compressed here.
    pub fn write(self, file: &Path) -> std::result::Result<Saved, String> {
        ready();
        let part = file.with_extension("part.mp4");
        let done = self.put(&part).map_err(|e| tf("Klip yazılamadı: {0}", &[&(e.message())]));
        let done = done.and_then(|s| std::fs::rename(&part, file).map(|_| s).map_err(|e| tf("Klip yazılamadı: {0}", &[&e])));
        if done.is_err() { let _ = std::fs::remove_file(&part); }
        done.map(|seconds| Saved { seconds, w: self.shape.w, h: self.shape.h, picture: self.picture })
    }
    fn put(&self, file: &Path) -> Result<f64> {
        unsafe {
            let (from, step) = (self.video[0].at, SEC / self.shape.fps as i64);
            let long = self.video[self.video.len() - 1].at + step - from;
            let mut a = None;
            MFCreateAttributes(&mut a, 2)?;
            let a = a.unwrap();
            a.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
            a.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
            let w = MFCreateSinkWriterFromURL(&HSTRING::from(file.as_os_str()), None, &a)?;
            let kind = film_type(&self.shape, MFVideoFormat_H264)?;
            let v = w.AddStream(&kind)?;
            w.SetInputMediaType(v, &kind, None)?;
            let s = w.AddStream(&sound_type(true)?)?;
            w.SetInputMediaType(s, &sound_type(false)?, None)?;
            w.BeginWriting()?;
            let frames = (long as f64 / SEC as f64 * RATE as f64) as usize;
            let mut pcm = vec![0i16; frames * 2];
            for t in &self.sound { track(t, from, frames, &mut pcm); }
            let mut heard = 0usize;
            for (i, p) in self.video.iter().enumerate() {
                let next = self.video.get(i + 1).map_or(p.at + step, |n| n.at);
                let x = sample(&p.data, p.at - from, (next - p.at).max(1))?;
                if p.key { x.SetUINT32(&MFSampleExtension_CleanPoint, 1)?; }
                w.WriteSample(v, &x)?;
                // Sound follows the picture in pieces of a tenth of a second.
                while heard < frames && heard as i64 * SEC / RATE as i64 <= p.at - from {
                    let n = (RATE as usize / 10).min(frames - heard);
                    let bytes: Vec<u8> = pcm[heard * 2..(heard + n) * 2].iter().flat_map(|v| v.to_le_bytes()).collect();
                    w.WriteSample(s, &sample(&bytes, heard as i64 * SEC / RATE as i64, n as i64 * SEC / RATE as i64)?)?;
                    heard += n;
                }
            }
            w.Finalize()?;
            Ok(long as f64 / SEC as f64)
        }
    }
}

impl Picture {
    pub fn rgb_png(&self) -> Vec<u8> {
        let mut out = vec![];
        let mut e = png::Encoder::new(&mut out, self.w, self.h);
        e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight);
        let _ = e.write_header().and_then(|mut w| w.write_image_data(&self.rgb));
        out
    }
}
/// Copies a piece of one of our films into a new file without compressing it again.
pub fn cut(src: &Path, dst: &Path, from: f64, to: f64) -> std::result::Result<f64, String> {
    ready();
    let done = (|| -> Result<f64> { unsafe {
        let rd = MFCreateSourceReaderFromURL(&HSTRING::from(src.as_os_str()), None)?;
        let mut a = None; MFCreateAttributes(&mut a, 1)?; let a = a.unwrap();
        a.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)?;
        let w = MFCreateSinkWriterFromURL(&HSTRING::from(dst.as_os_str()), None, &a)?;
        let ends = [MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32];
        let mut lanes = vec![];
        for s in ends { if let Ok(t) = rd.GetNativeMediaType(s, 0) { rd.SetStreamSelection(s, true)?; let i = w.AddStream(&t)?; w.SetInputMediaType(i, &t, None)?; lanes.push((s, i)); } }
        w.BeginWriting()?;
        let at = windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from((from * SEC as f64) as i64);
        rd.SetCurrentPosition(&GUID::zeroed(), &at)?;
        let (end, mut zero, mut last) = ((to * SEC as f64) as i64, None::<i64>, 0i64);
        for (s, i) in lanes {
            loop {
                let (mut fl, mut at, mut x) = (0, 0, None);
                rd.ReadSample(s, 0, None, Some(&mut fl), Some(&mut at), Some(&mut x))?;
                if fl & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 || at >= end { break; }
                let Some(x) = x else { continue };
                // Everything counts from the first picture; sound before it is left out.
                let zero = *zero.get_or_insert(at);
                if at < zero { continue; }
                x.SetSampleTime(at - zero)?;
                w.WriteSample(i, &x)?;
                last = last.max(at - zero + x.GetSampleDuration().unwrap_or(0));
            }
        }
        w.Finalize()?;
        Ok(last as f64 / SEC as f64)
    } })();
    done.map_err(|e| { let _ = std::fs::remove_file(dst); tf("Klip kesilemedi: {0}", &[&(e.message())]) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_and_headers() {
        assert_eq!((fit(1920, 1080, 1080), fit(2560, 1600, 1080), fit(1366, 767, 0), fit(1280, 720, 1080)), ((1920, 1080), (1728, 1080), (1366, 766), (1280, 720)));
        assert!((11_000_000..13_000_000).contains(&bits(1920, 1080, 60)));
        assert_eq!(header_in(&[0, 0, 0, 1, 0x67, 1, 2, 0, 0, 0, 1, 0x68, 3, 0, 0, 1, 0x65, 9]), [0, 0, 0, 1, 0x67, 1, 2, 0, 0, 0, 1, 0x68, 3]);
    }
    #[test]
    fn sound_has_no_holes() {
        let c = |at: i64, v: i16, n: usize| Chunk { at, data: Arc::new(std::iter::repeat_n(v.to_le_bytes(), n * 2).flatten().collect()) };
        let mut out = vec![0i16; 4800 * 2];
        // The second piece claims to start 1 ms late: that is the clock, not a pause. The third really comes later.
        track(&[c(0, 5, 480), c(SEC / 100 + SEC / 1000, 6, 480), c(SEC / 20, 7, 480)], 0, 4800, &mut out);
        assert_eq!((out[479 * 2], out[480 * 2], out[959 * 2], out[960 * 2], out[2400 * 2]), (5, 6, 6, 0, 7));
        track(&[c(0, i16::MAX, 480)], 0, 4800, &mut out);
        assert_eq!(out[0], i16::MAX);
    }
    /// Films a window of our own that stands outside the screen, then reads the file back. Plays no sound and never takes the keyboard.
    #[test]
    #[ignore]
    fn real_clip() {
        use windows_sys::Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::*};
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let class: Vec<u16> = "Static\0".encode_utf16().collect();
            let w = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_LAYERED, class.as_ptr(), class.as_ptr(), WS_POPUP, crate::screens::FAR as i32, 0, 1280, 720, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
            ShowWindow(w, SW_SHOWNOACTIVATE);
            tx.send(w as isize).unwrap();
            let (t, mut m) = (Instant::now(), std::mem::zeroed::<MSG>());
            while t.elapsed().as_secs() < 14 {
                while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&m); }
                // Ordinary drawing is cut off outside the screen; a layered window takes a whole picture instead.
                let (screen, k) = (GetDC(std::ptr::null_mut()), t.elapsed().as_millis() as i32);
                let (dc, bmp) = (CreateCompatibleDC(screen), CreateCompatibleBitmap(screen, 1280, 720));
                let old = SelectObject(dc, bmp as _);
                let r = |l, c| { let b = CreateSolidBrush(c); FillRect(dc, &windows_sys::Win32::Foundation::RECT { left: l, top: 0, right: l + 640, bottom: 720 }, b); DeleteObject(b as _); };
                r(0, 0x0000C8); r(640, if k / 100 % 2 == 0 { 0x00C800 } else { 0xC80000 });
                let (size, zero, blend) = (windows_sys::Win32::Foundation::SIZE { cx: 1280, cy: 720 }, windows_sys::Win32::Foundation::POINT { x: 0, y: 0 }, BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 0 });
                UpdateLayeredWindow(w, screen, std::ptr::null(), &size, dc, &zero, 0, &blend, ULW_ALPHA);
                SelectObject(dc, old); DeleteObject(bmp as _); DeleteDC(dc); ReleaseDC(std::ptr::null_mut(), screen);
                std::thread::sleep(Duration::from_millis(8));
            }
            DestroyWindow(w);
        });
        let window = rx.recv().unwrap();
        let r = Recorder::start(std::process::id(), window, Want { seconds: 5, fps: 60, height: 1080, mic: false });
        std::thread::sleep(Duration::from_secs(9));
        let (held, error, (packets, pieces)) = (r.held(), r.error(), { let k = lock(&r.ring); (k.video.len(), k.sound.len()) });
        println!("held {held:.2} s, error {error:?}, packets {packets}, sound pieces {pieces}");
        let file = std::env::temp_dir().join(format!("ties-clip-{}.mp4", std::process::id()));
        let t = Instant::now();
        let s = r.take().unwrap().write(&file).unwrap();
        println!("{:.2} s, {}x{}, {} KB, written in {} ms", s.seconds, s.w, s.h, std::fs::metadata(&file).unwrap().len() / 1024, t.elapsed().as_millis());
        let p = s.picture.expect("picture");
        let at = |x: u32| { let i = ((p.h / 2 * p.w + x) * 3) as usize; [p.rgb[i], p.rgb[i + 1], p.rgb[i + 2]] };
        println!("picture {}x{} left {:?} right {:?}", p.w, p.h, at(p.w / 4), at(p.w * 3 / 4));
        assert!(s.seconds > 4.9 && s.seconds < 7.5);
        assert!(at(p.w / 4)[0] > 180 && at(p.w / 4)[1] < 40);
        // What a player would see.
        ready();
        unsafe {
            let mut a = None; MFCreateAttributes(&mut a, 1).unwrap(); let a = a.unwrap();
            a.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).unwrap();
            let rd = MFCreateSourceReaderFromURL(&HSTRING::from(file.as_os_str()), &a).unwrap();
            let t = MFCreateMediaType().unwrap(); t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).unwrap(); t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).unwrap();
            let v = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            rd.SetCurrentMediaType(v, None, &t).unwrap();
            assert!(rd.GetNativeMediaType(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32, 0).is_ok(), "sound track");
            let (mut n, mut first, mut last, mut left, mut changes, mut old) = (0, None, 0, [0u8; 3], 0, false);
            loop {
                let (mut fl, mut at, mut x) = (0, 0, None);
                rd.ReadSample(v, 0, None, Some(&mut fl), Some(&mut at), Some(&mut x)).unwrap();
                if fl & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { break; }
                let Some(x) = x else { continue };
                let b = x.ConvertToContiguousBuffer().unwrap(); let (mut q, mut len) = (std::ptr::null_mut(), 0); b.Lock(&mut q, None, Some(&mut len)).unwrap();
                let d = std::slice::from_raw_parts(q, len as usize);
                let px = |x: usize| { let i = (360 * s.w as usize + x) * 4; [d[i + 2], d[i + 1], d[i]] };
                left = px(320); let green = px(960)[1] > 100; if n > 0 && green != old { changes += 1; } old = green;
                b.Unlock().unwrap();
                first.get_or_insert(at); last = at; n += 1;
            }
            println!("decoded {n} frames over {:.2} s, left {left:?}, right side changed {changes} times", (last - first.unwrap()) as f64 / SEC as f64);
            assert!(left[0] > 180 && left[1] < 30 && left[2] < 30, "colours");
            assert!((n as f64 / s.seconds - 60.0).abs() < 3.0, "steady 60");
        }
        let piece = file.with_extension("cut.mp4");
        let long = cut(&file, &piece, 2.2, 4.0).unwrap();
        println!("cut out {long:.2} s, {} KB", std::fs::metadata(&piece).unwrap().len() / 1024);
        assert!((1.7..3.0).contains(&long));
        std::fs::remove_file(&piece).unwrap();
        let t = Instant::now(); drop(r); println!("stopped in {} ms", t.elapsed().as_millis());
        if let Some(to) = std::env::var_os("TIES_KEEP_CLIP") { std::fs::copy(&file, to).unwrap(); }
        std::fs::remove_file(&file).unwrap();
    }
}
