//! Intel XeSS Super Resolution in place of the title's FidelityFX upscaling
//! (`VICTORY_XESS=1`; off by default), from Intel's `libxess.dll` loaded at
//! run time from a folder of the user's (`VICTORY_XESS_DIR`, default
//! [`DEFAULT_DIR`]).
//!
//! The title's `ffxDispatch` of an upscale (served by
//! `victory_hle::modules::fidelityfx`, as for DLSS) is done by XeSS instead,
//! from the same colour, depth, motion vectors, exposure and reactive mask
//! into the same output, at the same place of the title's command list:
//! - motion vectors: FidelityFX's and XeSS's both point from the current
//!   pixel to the previous one; FidelityFX's scale into render pixels is
//!   XeSS's velocity scale (`VICTORY_XESS_MV`, two multipliers, if a sign is
//!   off);
//! - jitter: both in pixels, applied to the projection the same way
//!   (`VICTORY_XESS_JITTER`, two multipliers);
//! - the context's flags become XeSS's: inverted depth, display-resolution
//!   motion vectors, motion vectors with the jitter in them, low dynamic
//!   range colour, auto exposure or an exposure texture, a reactive mask.
//!
//! The XeSS mode is the one whose input range holds the title's render size
//! for its output (`xessGetOptimalInputResolution`): the title keeps its own
//! render size. The context is made again when the output, the mode or the
//! flags change. Anything missing (the DLL, the device, a texture) leaves the
//! title's own upscaling, with a warning in the log.
#![cfg(windows)]

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::Interface;

use crate::streamline::{COLOUR, DEPTH, EXPOSURE, MOTION, OUTPUT, REACTIVE, Upscale, plan};

/// Where `libxess.dll` is looked for without `VICTORY_XESS_DIR`.
pub const DEFAULT_DIR: &str = r"F:\VIctory-NVIDIA\intel-sdk\xess\bin";
const DLL: &str = "libxess.dll";

// The SDK's types (xess.h, xess_d3d12.h; packed to 8 bytes, which is Rust's
// own layout for these fields).
type Context = *mut c_void;
type Result = i32;
const SUCCESS: Result = 0;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct Size2 {
    x: u32,
    y: u32,
}

const QUALITY_ULTRA_PERFORMANCE: i32 = 100;
const QUALITY_PERFORMANCE: i32 = 101;
const QUALITY_BALANCED: i32 = 102;
const QUALITY_QUALITY: i32 = 103;
const QUALITY_ULTRA_QUALITY: i32 = 104;
const QUALITY_ULTRA_QUALITY_PLUS: i32 = 105;
const QUALITY_AA: i32 = 106;
/// From the least upscaling to the most: the first whose range holds the
/// render size is taken.
const QUALITIES: [(i32, &str); 7] = [
    (QUALITY_AA, "native AA"),
    (QUALITY_ULTRA_QUALITY_PLUS, "ultra quality plus"),
    (QUALITY_ULTRA_QUALITY, "ultra quality"),
    (QUALITY_QUALITY, "quality"),
    (QUALITY_BALANCED, "balanced"),
    (QUALITY_PERFORMANCE, "performance"),
    (QUALITY_ULTRA_PERFORMANCE, "ultra performance"),
];

const FLAG_HIGH_RES_MV: u32 = 1 << 0;
const FLAG_INVERTED_DEPTH: u32 = 1 << 1;
const FLAG_EXPOSURE_SCALE_TEXTURE: u32 = 1 << 2;
const FLAG_RESPONSIVE_PIXEL_MASK: u32 = 1 << 3;
const FLAG_LDR_INPUT_COLOR: u32 = 1 << 6;
const FLAG_JITTERED_MV: u32 = 1 << 7;
const FLAG_ENABLE_AUTOEXPOSURE: u32 = 1 << 8;

#[repr(C)]
struct InitParams {
    output: Size2,
    quality: i32,
    flags: u32,
    creation_node_mask: u32,
    visible_node_mask: u32,
    temp_buffer_heap: *mut c_void,
    buffer_heap_offset: u64,
    temp_texture_heap: *mut c_void,
    texture_heap_offset: u64,
    pipeline_library: *mut c_void,
}

#[repr(C)]
struct ExecuteParams {
    color: *mut c_void,
    velocity: *mut c_void,
    depth: *mut c_void,
    exposure_scale: *mut c_void,
    responsive_mask: *mut c_void,
    output: *mut c_void,
    jitter_x: f32,
    jitter_y: f32,
    exposure_scale_value: f32,
    reset_history: u32,
    input_width: u32,
    input_height: u32,
    input_color_base: Size2,
    input_motion_vector_base: Size2,
    input_depth_base: Size2,
    input_responsive_mask_base: Size2,
    reserved0: Size2,
    output_color_base: Size2,
    descriptor_heap: *mut c_void,
    descriptor_heap_offset: u32,
}

const _: () = assert!(std::mem::size_of::<InitParams>() == 64);
const _: () = assert!(std::mem::size_of::<ExecuteParams>() == 136);

type CreateContext = unsafe extern "C" fn(device: *mut c_void, context: *mut Context) -> Result;
type Init = unsafe extern "C" fn(context: Context, params: *const InitParams) -> Result;
type Execute = unsafe extern "C" fn(context: Context, list: *mut c_void, params: *const ExecuteParams) -> Result;
type OptimalInput = unsafe extern "C" fn(
    context: Context,
    output: *const Size2,
    quality: i32,
    optimal: *mut Size2,
    min: *mut Size2,
    max: *mut Size2,
) -> Result;
type SetScale = unsafe extern "C" fn(context: Context, x: f32, y: f32) -> Result;
type DestroyContext = unsafe extern "C" fn(context: Context) -> Result;
type GetVersion = unsafe extern "C" fn(version: *mut [u16; 4]) -> Result;

struct Functions {
    create_context: CreateContext,
    init: Init,
    execute: Execute,
    optimal_input: OptimalInput,
    set_velocity_scale: SetScale,
    set_jitter_scale: SetScale,
    destroy_context: DestroyContext,
}

// SAFETY: plain function pointers into a module that is never unloaded.
unsafe impl Send for Functions {}
// SAFETY: as above.
unsafe impl Sync for Functions {}

/// Whether XeSS is to take the title's upscale dispatches (`VICTORY_XESS=1`).
pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_XESS").is_none_or(|v| v != "0"))
}

/// The XeSS mode named by `VICTORY_XESS` (`quality`, `balanced`,
/// `performance`; `1` or anything else: none, the range decides).
fn preferred() -> Option<(i32, &'static str)> {
    let name = std::env::var("VICTORY_XESS").ok()?.trim().to_ascii_lowercase();
    let quality = match name.as_str() {
        "quality" => QUALITY_QUALITY,
        "balanced" => QUALITY_BALANCED,
        "performance" => QUALITY_PERFORMANCE,
        _ => return None,
    };
    QUALITIES.iter().copied().find(|q| q.0 == quality)
}

/// The scene's scale the title is patched to for `VICTORY_XESS`'s mode
/// (`balanced`, `performance`); `None` keeps the title's own (2/3: XeSS quality).
pub fn render_mode() -> Option<&'static str> {
    match std::env::var("VICTORY_XESS").ok()?.trim().to_ascii_lowercase().as_str() {
        "balanced" => Some("balanced"),
        "performance" => Some("performance"),
        _ => None,
    }
}

/// `"x,y"` multipliers from `name` (1, 1 when unset or not two numbers).
fn pair(name: &str) -> [f32; 2] {
    plan::pair(std::env::var(name).ok().as_deref())
}

fn functions() -> Option<&'static Functions> {
    static LOADED: OnceLock<Option<Functions>> = OnceLock::new();
    LOADED
        .get_or_init(|| match load() {
            Ok(f) => Some(f),
            Err(why) => {
                tracing::warn!("XeSS: {why}; the title's own upscaling runs");
                None
            }
        })
        .as_ref()
}

fn load() -> std::result::Result<Functions, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
    };
    let dir = std::env::var_os("VICTORY_XESS_DIR").map_or_else(|| PathBuf::from(DEFAULT_DIR), PathBuf::from);
    let path = dir.join(DLL);
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // Its own folder and System32 only, never the current folder.
    // SAFETY: a NUL-terminated full path.
    let module = unsafe {
        LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32)
    };
    if module.is_null() {
        return Err(format!("{} did not load ({})", path.display(), std::io::Error::last_os_error()));
    }
    let find = |name: &std::ffi::CStr| -> std::result::Result<*const (), String> {
        // SAFETY: a loaded module and a NUL-terminated name.
        unsafe { GetProcAddress(module, name.as_ptr().cast()) }
            .map(|f| f as *const ())
            .ok_or_else(|| format!("{DLL} has no {}", name.to_string_lossy()))
    };
    // SAFETY: the SDK's signatures for these exports (xess.h, xess_d3d12.h).
    let f = unsafe {
        Functions {
            create_context: std::mem::transmute::<*const (), CreateContext>(find(c"xessD3D12CreateContext")?),
            init: std::mem::transmute::<*const (), Init>(find(c"xessD3D12Init")?),
            execute: std::mem::transmute::<*const (), Execute>(find(c"xessD3D12Execute")?),
            optimal_input: std::mem::transmute::<*const (), OptimalInput>(find(c"xessGetOptimalInputResolution")?),
            set_velocity_scale: std::mem::transmute::<*const (), SetScale>(find(c"xessSetVelocityScale")?),
            set_jitter_scale: std::mem::transmute::<*const (), SetScale>(find(c"xessSetJitterScale")?),
            destroy_context: std::mem::transmute::<*const (), DestroyContext>(find(c"xessDestroyContext")?),
        }
    };
    let mut version = [0u16; 4];
    if let Ok(get) = find(c"xessGetVersion") {
        // SAFETY: the SDK's signature; a structure of three u16 and a reserved one.
        unsafe { std::mem::transmute::<*const (), GetVersion>(get)(&mut version) };
    }
    tracing::info!(
        version = format_args!("{}.{}.{}", version[0], version[1], version[2]),
        dll = %path.display(),
        "XeSS: Super Resolution loaded; it takes the title's FidelityFX upscalings (VICTORY_XESS=1)"
    );
    Ok(f)
}

/// The XeSS context, made for one output size, mode and set of flags.
struct Made {
    context: Context,
    output: Size2,
    flags: u32,
    /// The input range of the mode.
    range: (Size2, Size2),
}

// SAFETY: the context is used under [`MADE`]'s lock only.
unsafe impl Send for Made {}

static MADE: Mutex<Option<Made>> = Mutex::new(None);
/// Upscalings recorded by XeSS, and those it could not record, since the start.
static DONE: AtomicU64 = AtomicU64::new(0);
static FAILED: AtomicU64 = AtomicU64::new(0);

/// The XeSS flags for a FidelityFX camera and the textures it gives.
fn flags_of(camera: &plan::Camera, exposure: bool, reactive: bool) -> u32 {
    let mut flags = 0;
    if camera.depth_inverted() {
        flags |= FLAG_INVERTED_DEPTH;
    }
    if camera.display_motion_vectors() {
        flags |= FLAG_HIGH_RES_MV;
    }
    if camera.flags & plan::FFX_MOTION_VECTORS_JITTER_CANCELLATION != 0 {
        flags |= FLAG_JITTERED_MV;
    }
    if camera.flags & plan::FFX_HIGH_DYNAMIC_RANGE == 0 {
        flags |= FLAG_LDR_INPUT_COLOR;
    }
    if exposure {
        flags |= FLAG_EXPOSURE_SCALE_TEXTURE;
    } else if camera.flags & plan::FFX_AUTO_EXPOSURE != 0 {
        flags |= FLAG_ENABLE_AUTOEXPOSURE;
    }
    if reactive {
        flags |= FLAG_RESPONSIVE_PIXEL_MASK;
    }
    flags
}

/// A context for `output`, `render` and `flags`: the one made, or a new one.
fn context_for(f: &Functions, made: &mut Option<Made>, output: Size2, render: Size2, flags: u32) -> std::result::Result<Context, String> {
    let fits = |m: &Made| {
        m.output == output
            && m.flags == flags
            && (m.range.0.x..=m.range.1.x).contains(&render.x)
            && (m.range.0.y..=m.range.1.y).contains(&render.y)
    };
    if let Some(m) = made.as_ref()
        && fits(m)
    {
        return Ok(m.context);
    }
    if let Some(old) = made.take() {
        // (Its last execution may still be on the card: the title's lists are waited for
        // before they are reset, and XeSS keeps its resources until the context goes; a
        // context is made again only when the title's sizes change, between scenes.)
        // SAFETY: a context we made.
        unsafe { (f.destroy_context)(old.context) };
    }
    let host = crate::host::host().ok_or("no host device")?;
    let mut context: Context = std::ptr::null_mut();
    // SAFETY: a live device and a handle to fill.
    let code = unsafe { (f.create_context)(host.device.as_raw(), &mut context) };
    if code != SUCCESS || context.is_null() {
        return Err(format!("xessD3D12CreateContext failed ({code})"));
    }
    // The mode whose input range holds the title's render size.
    // The mode asked for in F1 first (`VICTORY_XESS=quality|balanced|performance`;
    // the title renders at its scale, see the app's run.rs), else the others.
    let mut chosen = None;
    let asked = preferred();
    let order = asked.into_iter().chain(QUALITIES.iter().copied().filter(|q| Some(*q) != asked));
    for (quality, name) in order {
        let (mut optimal, mut min, mut max) = (Size2::default(), Size2::default(), Size2::default());
        // SAFETY: a made context and structures to fill.
        let code = unsafe { (f.optimal_input)(context, &output, quality, &mut optimal, &mut min, &mut max) };
        if code == SUCCESS && (min.x..=max.x).contains(&render.x) && (min.y..=max.y).contains(&render.y) {
            chosen = Some((quality, name, (min, max), optimal));
            break;
        }
    }
    let Some((quality, name, range, optimal)) = chosen else {
        // SAFETY: a context we made.
        unsafe { (f.destroy_context)(context) };
        return Err(format!("no XeSS mode takes a {render:?} render for a {output:?} output"));
    };
    let params = InitParams {
        output,
        quality,
        flags,
        creation_node_mask: 0,
        visible_node_mask: 0,
        temp_buffer_heap: std::ptr::null_mut(),
        buffer_heap_offset: 0,
        temp_texture_heap: std::ptr::null_mut(),
        texture_heap_offset: 0,
        pipeline_library: std::ptr::null_mut(),
    };
    // SAFETY: a made context and filled parameters.
    let code = unsafe { (f.init)(context, &params) };
    if code != SUCCESS {
        // SAFETY: a context we made.
        unsafe { (f.destroy_context)(context) };
        return Err(format!("xessD3D12Init failed ({code})"));
    }
    let mv = pair("VICTORY_XESS_MV");
    let jitter = pair("VICTORY_XESS_JITTER");
    // SAFETY: an initialised context.
    unsafe { (f.set_jitter_scale)(context, jitter[0], jitter[1]) };
    tracing::info!(
        output = ?output,
        render = ?render,
        mode = name,
        optimal = ?optimal,
        range = ?range,
        flags = format_args!("{flags:#x}"),
        "XeSS: context made"
    );
    // (The velocity scale is set per upscaling: it follows the title's.)
    let _ = mv;
    *made = Some(Made { context, output, flags, range });
    Ok(context)
}

/// Takes the title's upscaling `up`: true if XeSS records it (the title's
/// own must not run), false if the title's own is to run.
pub fn upscale(up: &Upscale) -> bool {
    if !enabled() || functions().is_none() {
        return false;
    }
    if [COLOUR, DEPTH, MOTION, OUTPUT].iter().any(|&i| up.resources[i].0.is_null()) {
        once("a required texture (colour, depth, motion vectors, output) is missing");
        return false;
    }
    if up.camera.render.contains(&0) || up.camera.output.contains(&0) {
        once("an empty render or output size");
        return false;
    }
    let up = *up;
    crate::list::external(up.list, Box::new(move |host| record(host, &up)))
}

/// Each reason XeSS left an upscaling to the title, once.
fn once(why: &'static str) {
    static SEEN: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if !seen.contains(&why) {
        seen.push(why);
        tracing::warn!("XeSS: the title's own upscaling ran: {why}");
    }
}

/// Records the XeSS execution of `up` into `host`'s list.
fn record(host: &crate::host::HostList, up: &Upscale) -> bool {
    let Some(f) = functions() else { return false };
    let camera = up.camera;
    let fail = |why: &str| {
        FAILED.fetch_add(1, Relaxed);
        tracing::warn!("XeSS: the upscaling was not recorded: {why} (the output keeps what it had)");
        false
    };
    const SHADER_READ: u32 = 0x40;
    const UNORDERED: u32 = 0x8;
    let used = |i: usize| {
        !up.resources[i].0.is_null() && (i != EXPOSURE || camera.flags & plan::FFX_AUTO_EXPOSURE == 0)
    };
    let mut textures: [Option<ID3D12Resource>; 7] = Default::default();
    for i in [COLOUR, DEPTH, MOTION, EXPOSURE, REACTIVE, OUTPUT] {
        if !used(i) {
            continue;
        }
        let resource = up.resources[i].0;
        if i != OUTPUT && crate::external::prepare_input(host, resource).is_none() {
            return fail("an input could not be prepared");
        }
        let wanted = if i == OUTPUT { UNORDERED } else { SHADER_READ };
        let Some((texture, legal)) = crate::external::host_texture(host, resource, wanted) else {
            return fail("a texture has no host copy");
        };
        if legal != wanted {
            if i == EXPOSURE || i == REACTIVE {
                // (Optional: XeSS goes without it.)
                continue;
            }
            return fail("a texture cannot be in the state XeSS needs");
        }
        textures[i] = Some(texture);
    }
    let output = Size2 { x: camera.output[0], y: camera.output[1] };
    let render = Size2 { x: camera.render[0], y: camera.render[1] };
    let flags = flags_of(&camera, textures[EXPOSURE].is_some(), textures[REACTIVE].is_some());
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    let context = match context_for(f, &mut made, output, render, flags) {
        Ok(c) => c,
        Err(why) => return fail(&why),
    };
    // FidelityFX's scale takes the motion vectors into render pixels; XeSS's
    // velocity is in pixels of the size the vectors cover.
    let mv = pair("VICTORY_XESS_MV");
    // SAFETY: an initialised context.
    unsafe { (f.set_velocity_scale)(context, camera.motion_scale[0] * mv[0], camera.motion_scale[1] * mv[1]) };
    let raw = |i: usize| textures[i].as_ref().map_or(std::ptr::null_mut(), |t| t.as_raw());
    let params = ExecuteParams {
        color: raw(COLOUR),
        velocity: raw(MOTION),
        depth: raw(DEPTH),
        exposure_scale: raw(EXPOSURE),
        responsive_mask: raw(REACTIVE),
        output: raw(OUTPUT),
        jitter_x: camera.jitter[0],
        jitter_y: camera.jitter[1],
        exposure_scale_value: 1.0,
        reset_history: u32::from(camera.reset),
        input_width: render.x,
        input_height: render.y,
        input_color_base: Size2::default(),
        input_motion_vector_base: Size2::default(),
        input_depth_base: Size2::default(),
        input_responsive_mask_base: Size2::default(),
        reserved0: Size2::default(),
        output_color_base: Size2::default(),
        descriptor_heap: std::ptr::null_mut(),
        descriptor_heap_offset: 0,
    };
    // SAFETY: an open command list of ours, live textures in the states XeSS
    // wants, an initialised context.
    let code = unsafe { (f.execute)(context, host.list.as_raw(), &params) };
    drop(made);
    if code != SUCCESS {
        return fail(&format!("xessD3D12Execute failed ({code})"));
    }
    crate::external::output_written(up.resources[OUTPUT].0);
    if crate::streamline::xefg::live() {
        crate::streamline::note_upscale(host, up);
    }
    let n = DONE.fetch_add(1, Relaxed) + 1;
    if n == 1 || n.is_multiple_of(5000) {
        tracing::info!(
            upscalings = n,
            failed = FAILED.load(Relaxed),
            render = ?camera.render,
            output = ?camera.output,
            jitter = ?camera.jitter,
            motion_scale = ?camera.motion_scale,
            pre_exposure = up.pre_exposure,
            reset = camera.reset,
            "XeSS: upscaling recorded in place of the title's FidelityFX"
        );
    }
    true
}
