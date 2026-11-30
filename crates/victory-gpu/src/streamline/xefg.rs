//! Intel XeSS Frame Generation (XeSS-FG, `libxess_fg.dll`) with Intel Xe Low
//! Latency (XeLL, `libxell.dll`), which XeSS-FG needs, from the XeSS SDK's
//! `bin` (`VICTORY_XESS_DIR`, as XeSS Super Resolution).
//!
//! - `VICTORY_XEFG=1`: our swap chain is XeSS-FG's proxy swap chain, and every
//!   present is told the depth and motion vectors of the last upscaling
//!   submitted before it (XeSS Super Resolution notes them, as DLSS does for
//!   its frame generation), with the camera's constants: one frame is
//!   generated between each two the title renders.
//! - On Series S the interface is a plane of its own composed over the scene:
//!   the scene alone is given as the colour without the interface, which
//!   XeSS-FG then keeps still (`VICTORY_XEFG_UI`: XeSS-FG's UI mode, 0 auto).
//! - The title names no camera matrices: the projection is made of its field
//!   of view and depth range, the view is the identity (camera motion is in
//!   the motion vectors), as for DLSS Frame Generation.
//!
//! Anything missing (the DLLs, the swap chain, a texture) leaves our plain
//! present, with a warning in the log.
#![cfg(windows)]

use std::ffi::{CStr, c_char, c_void};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{GUID, Interface};

use super::{Library, plan};

const FG_DLL: &str = "libxess_fg.dll";
const XELL_DLL: &str = "libxell.dll";

type Handle = *mut c_void;
const SUCCESS: i32 = 0;

// xefg_swapchain.h (packed to 8 bytes, Rust's own layout for these fields).
/// (Also 1 << 2: motion vectors at the output size; 1 << 4: with the jitter in them.)
const INIT_INVERTED_DEPTH: u32 = 1 << 0;

const RES_HUDLESS_COLOR: u32 = 0;
const RES_DEPTH: u32 = 1;
const RES_MOTION_VECTOR: u32 = 2;
const VALID_ONLY_NOW: u32 = 1;

// xell.h
const XELL_SIMULATION_START: u32 = 0;
const XELL_SIMULATION_END: u32 = 1;
const XELL_RENDERSUBMIT_START: u32 = 2;
const XELL_RENDERSUBMIT_END: u32 = 3;
const XELL_PRESENT_START: u32 = 4;
const XELL_PRESENT_END: u32 = 5;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Size2 {
    x: u32,
    y: u32,
}

#[repr(C)]
struct InitParams {
    application_swap_chain: *mut c_void,
    init_flags: u32,
    max_interpolated_frames: u32,
    creation_node_mask: u32,
    visible_node_mask: u32,
    temp_buffer_heap: *mut c_void,
    buffer_heap_offset: u64,
    temp_texture_heap: *mut c_void,
    texture_heap_offset: u64,
    pipeline_library: *mut c_void,
    ui_mode: u32,
}

#[repr(C)]
struct ResourceData {
    kind: u32,
    validity: u32,
    base: Size2,
    size: Size2,
    resource: *mut c_void,
    incoming_state: u32,
}

#[repr(C)]
struct FrameConstants {
    view: [f32; 16],
    projection: [f32; 16],
    jitter_x: f32,
    jitter_y: f32,
    mv_scale_x: f32,
    mv_scale_y: f32,
    reset_history: u32,
    frame_render_time: f32,
}

#[repr(C)]
#[derive(Default)]
struct PresentStatus {
    frames_presented: u32,
    frame_gen_result: i32,
    is_frame_gen_enabled: u32,
}

#[repr(C)]
struct SleepParams {
    minimum_interval_us: u32,
    /// bLowLatencyMode (bit 0), bLowLatencyBoost (bit 1).
    bits: u32,
}

#[repr(C)]
#[derive(Default)]
struct Properties {
    required_descriptor_count: u32,
    temp_buffer_heap_size: u64,
    temp_texture_heap_size: u64,
    constant_buffer_size: u64,
    max_supported_interpolations: u32,
}

const _: () = assert!(std::mem::size_of::<Properties>() == 40);
const _: () = assert!(std::mem::size_of::<InitParams>() == 72);
const _: () = assert!(std::mem::size_of::<ResourceData>() == 40);
const _: () = assert!(std::mem::size_of::<FrameConstants>() == 152);
const _: () = assert!(std::mem::size_of::<PresentStatus>() == 12);

type LogCallback = unsafe extern "C" fn(message: *const c_char, level: i32, user: *mut c_void);
type XellLogCallback = unsafe extern "C" fn(message: *const c_char, level: i32);

struct Functions {
    _fg: Library,
    _xell: Library,
    create: unsafe extern "C" fn(device: *mut c_void, handle: *mut Handle) -> i32,
    init_from_desc: unsafe extern "C" fn(
        handle: Handle,
        hwnd: HWND,
        desc: *const DXGI_SWAP_CHAIN_DESC1,
        fullscreen: *const c_void,
        queue: *mut c_void,
        factory: *mut c_void,
        params: *const InitParams,
    ) -> i32,
    get_swap_chain: unsafe extern "C" fn(handle: Handle, riid: *const GUID, out: *mut *mut c_void) -> i32,
    tag_resource: unsafe extern "C" fn(handle: Handle, list: *mut c_void, present_id: u32, data: *const ResourceData) -> i32,
    tag_constants: unsafe extern "C" fn(handle: Handle, present_id: u32, constants: *const FrameConstants) -> i32,
    set_enabled: unsafe extern "C" fn(handle: Handle, enable: u32) -> i32,
    set_present_id: unsafe extern "C" fn(handle: Handle, present_id: u32) -> i32,
    last_status: unsafe extern "C" fn(handle: Handle, status: *mut PresentStatus) -> i32,
    set_latency_reduction: unsafe extern "C" fn(handle: Handle, xell: Handle) -> i32,
    set_logging: unsafe extern "C" fn(handle: Handle, level: i32, callback: LogCallback, user: *mut c_void) -> i32,
    properties: unsafe extern "C" fn(handle: Handle, properties: *mut Properties) -> i32,
    xell_create: unsafe extern "C" fn(device: *mut c_void, out: *mut Handle) -> i32,
    xell_set_sleep_mode: unsafe extern "C" fn(context: Handle, params: *const SleepParams) -> i32,
    xell_marker: unsafe extern "C" fn(context: Handle, frame_id: u32, marker: u32) -> i32,
    xell_set_logging: unsafe extern "C" fn(context: Handle, level: i32, callback: XellLogCallback) -> i32,
}

// SAFETY: function pointers into modules that are never unloaded.
unsafe impl Send for Functions {}
// SAFETY: as above.
unsafe impl Sync for Functions {}

static FUNCTIONS: OnceLock<Option<Functions>> = OnceLock::new();

/// The contexts once our swap chain is XeSS-FG's.
struct Live {
    fg: Handle,
    xell: Handle,
}
// SAFETY: XeSS-FG and XeLL contexts may be called from any thread (the guide's
// "Threading"); ours are called under the lock or with atomics ordering them.
unsafe impl Send for Live {}
unsafe impl Sync for Live {}

static LIVE: OnceLock<Live> = OnceLock::new();
/// Frame generation is enabled in XeSS-FG now.
static ENABLED: AtomicBool = AtomicBool::new(false);
/// The id of the frame being made: the tags, the constants, XeLL's markers and
/// the present all name it.
static FRAME: AtomicU32 = AtomicU32::new(1);
/// Frames shown by the last present (2 with a generated one).
static SHOWN: AtomicU32 = AtomicU32::new(1);
/// Frames made between each two rendered, as the swap chain was set up.
static INTERPOLATED: AtomicU32 = AtomicU32::new(1);
// Since the last frame-rate line.
static PRESENTS_ON: AtomicU64 = AtomicU64::new(0);
static PRESENTS_OFF: AtomicU64 = AtomicU64::new(0);
static FAILED: AtomicU64 = AtomicU64::new(0);
static LAST_RESULT: Mutex<i32> = Mutex::new(0);

/// `VICTORY_XEFG=2`, `3` or `4` (`1`: 2): frames shown for each one rendered, with XeSS
/// Super Resolution on (its upscaling gives the inputs). 0 when not asked.
pub fn times() -> u32 {
    static TIMES: OnceLock<u32> = OnceLock::new();
    *TIMES.get_or_init(|| {
        let n = std::env::var("VICTORY_XEFG").ok().and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(0);
        if n == 0 || !crate::xess::enabled() { 0 } else { n.clamp(2, 4) }
    })
}

/// Whether XeSS-FG is asked (`VICTORY_XEFG`, [`times`]).
pub fn asked() -> bool {
    times() != 0
}

/// Whether our presents go through XeSS-FG's swap chain.
pub fn live() -> bool {
    LIVE.get().is_some()
}

/// Frames shown for each one rendered while XeSS-FG runs.
pub(crate) fn shown_per_frame() -> Option<u32> {
    (live() && ENABLED.load(Relaxed)).then(|| SHOWN.load(Relaxed).max(1))
}

fn dir() -> PathBuf {
    std::env::var_os("VICTORY_XESS_DIR").map_or_else(|| PathBuf::from(crate::xess::DEFAULT_DIR), PathBuf::from)
}

fn functions() -> Option<&'static Functions> {
    FUNCTIONS
        .get_or_init(|| match load() {
            Ok(f) => Some(f),
            Err(why) => {
                tracing::warn!("XeSS-FG: {why}; frame generation stays off");
                None
            }
        })
        .as_ref()
}

fn load() -> Result<Functions, String> {
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    let dir = dir();
    let open = |name: &str| -> Result<Library, String> {
        let path = dir.join(name);
        if !path.is_file() {
            return Err(format!("{} is missing", path.display()));
        }
        let file = super::wide(&path);
        // Its own folder and System32 only, never the current folder.
        // SAFETY: a NUL-terminated full path.
        let module = unsafe {
            LoadLibraryExW(file.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32)
        };
        if module.is_null() {
            return Err(format!("{name} did not load ({})", std::io::Error::last_os_error()));
        }
        Ok(Library(module))
    };
    let xell = open(XELL_DLL)?;
    let fg = open(FG_DLL)?;
    let find = |module: windows_sys::Win32::Foundation::HMODULE, dll: &str, name: &CStr| {
        // SAFETY: a loaded module and a NUL-terminated name.
        unsafe { GetProcAddress(module, name.as_ptr().cast()) }
            .map(|f| f as *const c_void)
            .ok_or_else(|| format!("{dll} has no {}", name.to_string_lossy()))
    };
    macro_rules! get {
        ($module:expr, $dll:expr, $name:literal) => {
            // SAFETY: the export of that name has the header's signature.
            unsafe { std::mem::transmute::<*const c_void, _>(find($module, $dll, $name)?) }
        };
    }
    let (f, x) = (fg.0, xell.0);
    Ok(Functions {
        create: get!(f, FG_DLL, c"xefgSwapChainD3D12CreateContext"),
        init_from_desc: get!(f, FG_DLL, c"xefgSwapChainD3D12InitFromSwapChainDesc"),
        get_swap_chain: get!(f, FG_DLL, c"xefgSwapChainD3D12GetSwapChainPtr"),
        tag_resource: get!(f, FG_DLL, c"xefgSwapChainD3D12TagFrameResource"),
        tag_constants: get!(f, FG_DLL, c"xefgSwapChainTagFrameConstants"),
        set_enabled: get!(f, FG_DLL, c"xefgSwapChainSetEnabled"),
        set_present_id: get!(f, FG_DLL, c"xefgSwapChainSetPresentId"),
        last_status: get!(f, FG_DLL, c"xefgSwapChainGetLastPresentStatus"),
        set_latency_reduction: get!(f, FG_DLL, c"xefgSwapChainSetLatencyReduction"),
        set_logging: get!(f, FG_DLL, c"xefgSwapChainSetLoggingCallback"),
        properties: get!(f, FG_DLL, c"xefgSwapChainGetProperties"),
        xell_create: get!(x, XELL_DLL, c"xellD3D12CreateContext"),
        xell_set_sleep_mode: get!(x, XELL_DLL, c"xellSetSleepMode"),
        xell_marker: get!(x, XELL_DLL, c"xellAddMarkerData"),
        xell_set_logging: get!(x, XELL_DLL, c"xellSetLoggingCallback"),
        _fg: fg,
        _xell: xell,
    })
}

unsafe extern "C" fn fg_log(message: *const c_char, level: i32, _user: *mut c_void) {
    if message.is_null() {
        return;
    }
    // SAFETY: XeSS-FG's NUL-terminated message.
    let text = unsafe { CStr::from_ptr(message) }.to_string_lossy();
    if level >= 3 { tracing::warn!("XeSS-FG error: {text}") } else { tracing::info!("XeSS-FG: {text}") }
}

unsafe extern "C" fn xell_log(message: *const c_char, level: i32) {
    if message.is_null() {
        return;
    }
    // SAFETY: XeLL's NUL-terminated message.
    let text = unsafe { CStr::from_ptr(message) }.to_string_lossy();
    if level >= 3 { tracing::warn!("XeLL error: {text}") } else { tracing::info!("XeLL: {text}") }
}

/// The creation flags: the title's (Grand Theft Auto VI: inverted depth,
/// motion vectors at the render size, without the jitter), or
/// `VICTORY_XEFG_FLAGS` (XeSS-FG's bits).
fn init_flags() -> u32 {
    std::env::var("VICTORY_XEFG_FLAGS")
        .ok()
        .and_then(|v| {
            let v = v.trim();
            v.strip_prefix("0x").map_or_else(|| v.parse().ok(), |h| u32::from_str_radix(h, 16).ok())
        })
        .unwrap_or(INIT_INVERTED_DEPTH)
}

/// Our swap chain, made by XeSS-FG for `hwnd` on `queue` (its proxy); `None`
/// to make it as before (not asked, the DLLs missing, or a failure: logged).
pub(crate) fn swap_chain(
    device: &ID3D12Device,
    factory: &IDXGIFactory2,
    queue: &ID3D12CommandQueue,
    hwnd: HWND,
    desc: &DXGI_SWAP_CHAIN_DESC1,
) -> Option<IDXGISwapChain3> {
    if !asked() || live() {
        return None;
    }
    let f = functions()?;
    let mut fg: Handle = std::ptr::null_mut();
    let mut xell: Handle = std::ptr::null_mut();
    // SAFETY: a live device and handles to fill.
    let code = unsafe { (f.create)(device.as_raw(), &mut fg) };
    if code != SUCCESS || fg.is_null() {
        tracing::warn!(code, "XeSS-FG: its context was not made; presents stay plain");
        return None;
    }
    // SAFETY: a made context and our callback, which lives for the run.
    unsafe { (f.set_logging)(fg, 2, fg_log, std::ptr::null_mut()) };
    // SAFETY: as above.
    let code = unsafe { (f.xell_create)(device.as_raw(), &mut xell) };
    if code != SUCCESS || xell.is_null() {
        tracing::warn!(code, "XeSS-FG: XeLL's context was not made (XeSS-FG needs it); presents stay plain");
        return None;
    }
    // SAFETY: a made context and filled parameters.
    unsafe {
        (f.xell_set_logging)(xell, 2, xell_log);
        let sleep = SleepParams { minimum_interval_us: 0, bits: 1 };
        let code = (f.xell_set_sleep_mode)(xell, &sleep);
        if code != SUCCESS {
            tracing::warn!(code, "XeSS-FG: XeLL's low latency mode was refused");
        }
        let code = (f.set_latency_reduction)(fg, xell);
        if code != SUCCESS {
            tracing::warn!(code, "XeSS-FG: XeLL was not connected; presents stay plain");
            return None;
        }
    }
    let ui_mode = std::env::var("VICTORY_XEFG_UI").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
    let flags = init_flags();
    // Frames made between each two rendered: as asked, at most what this card and driver take
    // (Intel Graphics Software may lower it).
    let mut properties = Properties::default();
    // SAFETY: a made context and a structure to fill.
    let code = unsafe { (f.properties)(fg, &mut properties) };
    let most = if code == SUCCESS { properties.max_supported_interpolations.max(1) } else { 1 };
    let wanted = times() - 1;
    let interpolations = wanted.min(most);
    if interpolations < wanted {
        tracing::warn!(asked = wanted + 1, most = most + 1, "XeSS-FG: this card or driver shows fewer frames for each rendered one than asked");
    }
    INTERPOLATED.store(interpolations, Relaxed);
    let params = InitParams {
        application_swap_chain: std::ptr::null_mut(),
        init_flags: flags,
        max_interpolated_frames: interpolations,
        creation_node_mask: 0,
        visible_node_mask: 0,
        temp_buffer_heap: std::ptr::null_mut(),
        buffer_heap_offset: 0,
        temp_texture_heap: std::ptr::null_mut(),
        texture_heap_offset: 0,
        pipeline_library: std::ptr::null_mut(),
        ui_mode,
    };
    // SAFETY: our window, queue and factory, and a filled description.
    let code = unsafe {
        (f.init_from_desc)(fg, hwnd, desc, std::ptr::null(), queue.as_raw(), factory.as_raw(), &params)
    };
    if code != SUCCESS {
        tracing::warn!(code, "XeSS-FG: its swap chain was not made; presents stay plain");
        return None;
    }
    let mut made: *mut c_void = std::ptr::null_mut();
    // SAFETY: an initialised context and a pointer to fill.
    let code = unsafe { (f.get_swap_chain)(fg, &IDXGISwapChain3::IID, &mut made) };
    if code != SUCCESS || made.is_null() {
        tracing::warn!(code, "XeSS-FG: its swap chain could not be had; presents stay plain");
        return None;
    }
    // SAFETY: the proxy swap chain, with the reference it gave us.
    let swap_chain = unsafe { IDXGISwapChain3::from_raw(made) };
    let _ = LIVE.set(Live { fg, xell });
    // SAFETY: the frame's first marker.
    unsafe { (f.xell_marker)(xell, FRAME.load(Relaxed), XELL_SIMULATION_START) };
    tracing::info!(
        width = desc.Width,
        height = desc.Height,
        format = desc.Format.0,
        flags = format_args!("{flags:#x}"),
        ui_mode,
        shown_per_rendered = interpolations + 1,
        card_most = most + 1,
        "XeSS-FG: our swap chain is XeSS-FG's (frame generation with XeLL)"
    );
    Some(swap_chain)
}

/// A row-major copy of a Streamline-layout matrix (rows as stored).
fn flat(m: &super::abi::Float4x4) -> [f32; 16] {
    std::array::from_fn(|i| m[i / 4][i % 4])
}

fn enable(f: &Functions, live: &Live, on: bool) {
    if ENABLED.swap(on, Relaxed) != on {
        // SAFETY: an initialised context.
        let code = unsafe { (f.set_enabled)(live.fg, u32::from(on)) };
        tracing::info!(on, code, frame = FRAME.load(Relaxed), "XeSS-FG: frame generation switched");
    }
}

/// Into `list` (the last list before our Present): with a fresh upscaling,
/// the frame's depth, motion vectors and (on Series S, `two_planes`) the scene
/// without the interface, tagged for XeSS-FG to copy now, and the frame's
/// constants. Frame generation runs only on frames that have them.
pub(crate) fn before_present(list: &ID3D12GraphicsCommandList, size: [u32; 2], format: DXGI_FORMAT, base: (&ID3D12Resource, u32), two_planes: bool) {
    let (Some(live), Some(f)) = (LIVE.get(), FUNCTIONS.get().and_then(Option::as_ref)) else { return };
    let frame = FRAME.load(Relaxed);
    let wanted = super::framegen_wanted() != 0 && crate::queue::line_on();
    let fresh = if wanted { super::fresh_inputs() } else { None };
    let Some(inputs) = fresh else {
        enable(f, live, false);
        PRESENTS_OFF.fetch_add(1, Relaxed);
        return;
    };
    let camera = inputs.camera;
    let motion_size = camera.motion_size();
    let tag = |kind: u32, texture: &ID3D12Resource, state: u32, size: [u32; 2]| -> i32 {
        let data = ResourceData {
            kind,
            validity: VALID_ONLY_NOW,
            base: Size2::default(),
            size: Size2 { x: size[0], y: size[1] },
            resource: texture.as_raw(),
            incoming_state: state,
        };
        // SAFETY: an initialised context, our open list, a live texture in
        // that state when the list runs.
        unsafe { (f.tag_resource)(live.fg, list.as_raw(), frame, &data) }
    };
    let mut code = tag(RES_DEPTH, &inputs.depth.0, inputs.depth.1, camera.render);
    if code == SUCCESS {
        code = tag(RES_MOTION_VECTOR, &inputs.motion.0, inputs.motion.1, motion_size);
    }
    let mut hudless = false;
    if code == SUCCESS && two_planes {
        // SAFETY: a live texture.
        let desc = unsafe { base.0.GetDesc() };
        if [desc.Width as u32, desc.Height] == size && desc.Format == format {
            hudless = tag(RES_HUDLESS_COLOR, base.0, base.1, size) == SUCCESS;
        } else {
            once!(warn, scene = ?[desc.Width as u32, desc.Height], back_buffer = ?size, "XeSS-FG: the scene is not the back buffer's size or format; the interface moves with it");
        }
    }
    if code != SUCCESS {
        FAILED.fetch_add(1, Relaxed);
        once!(warn, code, "XeSS-FG: a texture was not taken; frame generation off for such frames");
        enable(f, live, false);
        PRESENTS_OFF.fetch_add(1, Relaxed);
        return;
    }
    let ordered = camera.planes_in_order();
    let aspect = camera.render[0].max(1) as f32 / camera.render[1].max(1) as f32;
    let projection = plan::projection(ordered.near, ordered.far, ordered.fov_y, aspect, camera.depth_inverted());
    let constants = FrameConstants {
        view: flat(&plan::IDENTITY),
        projection: flat(&projection),
        jitter_x: camera.jitter[0],
        jitter_y: camera.jitter[1],
        mv_scale_x: camera.motion_scale[0],
        mv_scale_y: camera.motion_scale[1],
        reset_history: u32::from(camera.reset),
        frame_render_time: inputs.frame_ms,
    };
    // SAFETY: an initialised context and filled constants.
    let code = unsafe { (f.tag_constants)(live.fg, frame, &constants) };
    if code != SUCCESS {
        FAILED.fetch_add(1, Relaxed);
        once!(warn, code, "XeSS-FG: the frame's constants were refused");
        enable(f, live, false);
        PRESENTS_OFF.fetch_add(1, Relaxed);
        return;
    }
    once!(
        info,
        render = ?camera.render,
        motion = ?motion_size,
        back_buffer = ?size,
        hudless,
        near = ordered.near,
        far = ordered.far,
        fov = camera.fov_y,
        jitter = ?camera.jitter,
        mv_scale = ?camera.motion_scale,
        "XeSS-FG: first frame given its depth, motion vectors and constants"
    );
    enable(f, live, true);
    PRESENTS_ON.fetch_add(1, Relaxed);
}

/// Right before our Present: the frame's id for XeSS-FG and XeLL's markers.
pub(crate) fn present_starting() {
    let (Some(live), Some(f)) = (LIVE.get(), FUNCTIONS.get().and_then(Option::as_ref)) else { return };
    let frame = FRAME.load(Relaxed);
    // SAFETY: initialised contexts.
    unsafe {
        (f.xell_marker)(live.xell, frame, XELL_SIMULATION_END);
        (f.xell_marker)(live.xell, frame, XELL_RENDERSUBMIT_START);
        (f.xell_marker)(live.xell, frame, XELL_RENDERSUBMIT_END);
        (f.set_present_id)(live.fg, frame);
        (f.xell_marker)(live.xell, frame, XELL_PRESENT_START);
    }
}

/// Right after our Present: its last marker, what XeSS-FG reports, and the
/// next frame's first marker.
pub(crate) fn present_done() {
    let (Some(live), Some(f)) = (LIVE.get(), FUNCTIONS.get().and_then(Option::as_ref)) else { return };
    let frame = FRAME.fetch_add(1, Relaxed);
    let mut status = PresentStatus::default();
    // SAFETY: initialised contexts and a structure to fill.
    unsafe {
        (f.xell_marker)(live.xell, frame, XELL_PRESENT_END);
        if (f.last_status)(live.fg, &mut status) == SUCCESS {
            SHOWN.store(status.frames_presented.max(1), Relaxed);
            let mut last = LAST_RESULT.lock().unwrap_or_else(|e| e.into_inner());
            if *last != status.frame_gen_result {
                *last = status.frame_gen_result;
                tracing::info!(
                    frame,
                    result = status.frame_gen_result,
                    shown = status.frames_presented,
                    enabled = status.is_frame_gen_enabled,
                    "XeSS-FG: the present's result changed"
                );
            }
        }
        (f.xell_marker)(live.xell, frame + 1, XELL_SIMULATION_START);
    }
}

/// For the frame-rate line.
pub(crate) fn line() {
    if !live() {
        return;
    }
    let [on, off, failed] = [&PRESENTS_ON, &PRESENTS_OFF, &FAILED].map(|c| c.swap(0, Relaxed));
    tracing::info!(
        "XeSS-FG: {on} presents with frame generation, {off} without, {failed} failures; {} frames shown by the last",
        SHOWN.load(Relaxed)
    );
}
