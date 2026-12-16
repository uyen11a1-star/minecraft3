//! MINECRAFT 3 — Android native engine (Milestone 01: engine foundation).
mod assets;
mod camera;
mod input;
mod renderer;
mod sky;
mod world;

use camera::Camera;
use input::TouchState;
use jni::objects::{JClass, JObject};
use jni::sys::{jfloat, jint};
use jni::JNIEnv;
use renderer::Renderer;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use world::{World, EYE_HEIGHT};

struct Engine {
    renderer: Renderer,
    camera: Camera,
    world: World,
    last: Instant,
}

/// Seed of the test world, chunk streaming radius (in chunks) and per-frame time budget for streaming.
const WORLD_SEED: u32 = 0x2026_1214;
const VIEW_RADIUS: i32 = 6;
const STREAM_BUDGET: Duration = Duration::from_millis(4);

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);
/// Smoothed per-frame CPU times in ms (f32 bits): world update, visibility + sort, render call; plus draw count.
static T_UPDATE: AtomicU32 = AtomicU32::new(0);
static T_VISIBLE: AtomicU32 = AtomicU32::new(0);
static T_RENDER: AtomicU32 = AtomicU32::new(0);
static N_DRAWS: AtomicU32 = AtomicU32::new(0);
/// Profiling mode picked on the Kotlin side (0 = normal), see `debug_bits`.
static DEBUG_MODE: AtomicU32 = AtomicU32::new(0);

/// Shader switches for each profiling mode (mode 5 is half resolution, handled in Kotlin): 1 no clouds, 2 flat terrain
/// lighting, 4 no per-vertex fog/cloud shadow, 8 no discard, 16 one fixed texel, 32 constant colour, 64 flat water,
/// 128 skip sky draw, 256 skip water draw, 512 skip terrain draw.
fn debug_bits(mode: u32) -> u32 {
    match mode {
        1 => 1,
        2 => 2,
        3 => 4,
        4 => 7,
        6 => 8,
        7 => 16,
        8 => 32,
        9 => 128,
        10 => 256,
        11 => 512,
        12 => 64,
        _ => 0,
    }
}
/// GPU ms per pass (f32 bits): opaque, sky, water.
static G_PASS: [AtomicU32; 3] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];

/// Exponential moving average of `ms`, stored as f32 bits.
fn smooth(slot: &AtomicU32, ms: f32) {
    let old = f32::from_bits(slot.load(Ordering::Relaxed));
    slot.store((old * 0.9 + ms * 0.1).to_bits(), Ordering::Relaxed);
}
/// Look sensitivity multiplier (f32 bits), set from the Kotlin settings screen.
static LOOK_SENS: AtomicU32 = AtomicU32::new(0x3F80_0000); // 1.0

/// Touch state has its own lock so UI-thread touch events never wait for the render thread.
static INPUT: LazyLock<Mutex<TouchState>> = LazyLock::new(|| Mutex::new(TouchState::default()));

fn input() -> std::sync::MutexGuard<'static, TouchState> {
    INPUT.lock().unwrap_or_else(|p| p.into_inner())
}

fn lock() -> std::sync::MutexGuard<'static, Option<Engine>> {
    ENGINE.lock().unwrap_or_else(|p| p.into_inner())
}

type WindowOwner = Box<dyn std::any::Any + Send>;

#[cfg(target_os = "android")]
fn acquire_window(env: &JNIEnv, surface: &JObject) -> Option<(*mut std::ffi::c_void, WindowOwner)> {
    use ndk::native_window::NativeWindow;
    struct Owned(#[allow(dead_code)] NativeWindow);
    // The window is only used while the engine mutex is held.
    unsafe impl Send for Owned {}
    let window = unsafe { NativeWindow::from_surface(env.get_raw() as *mut _, surface.as_raw() as *mut _) }?;
    let ptr = window.ptr().as_ptr() as *mut std::ffi::c_void;
    Some((ptr, Box::new(Owned(window))))
}

#[cfg(not(target_os = "android"))]
fn acquire_window(_env: &JNIEnv, _surface: &JObject) -> Option<(*mut std::ffi::c_void, WindowOwner)> {
    None // Host builds exist only for fmt/clippy/tests.
}

#[no_mangle]
pub extern "system" fn Java_com_minecraft3_game_NativeBridge_nativeInit(_env: JNIEnv, _class: JClass) {
    #[cfg(target_os = "android")]
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("MC3"),
    );
    std::panic::set_hook(Box::new(|info| log::error!("PANIC: {info}")));
    log::info!("MINECRAFT 3 native init, v{}", env!("CARGO_PKG_VERSION"));
}

#[no_mangle]
pub extern "system" fn Java_com_minecraft3_game_NativeBridge_nativeSurfaceCreated(
    env: JNIEnv,
    _class: JClass,
    surface: JObject,
) {
    let Some((ptr, owner)) = acquire_window(&env, &surface) else {
        log::error!("ANativeWindow_fromSurface returned null");
        return;
    };
    match Renderer::new(ptr, owner) {
        Ok(renderer) => {
            let world = World::new(WORLD_SEED, VIEW_RADIUS);
            let mut camera = Camera::new();
            camera.pos = world.spawn_point();
            *lock() = Some(Engine {
                renderer,
                camera,
                world,
                last: Instant::now(),
            });
            log::info!("Vulkan renderer created");
        }
        Err(e) => log::error!("Renderer init failed: {e}"),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_minecraft3_game_NativeBridge_nativeSurfaceChanged(
    _env: JNIEnv,
    _class: JClass,
    width: jint,
    _height: jint,
) {
    input().set_width(width as f32);
    if let Some(e) = lock().as_mut() {
        e.renderer.mark_resized();
    }
}

#[no_mangle]
pub extern "system" fn Java_com_minecraft3_game_NativeBridge_nativeSurfaceDestroyed(_env: JNIEnv, _class: JClass) {
    *lock() = None;
    input().cancel_all();
    log::info!("Renderer destroyed");
}

#[no_mangle]
pub extern "system" fn Java_com_minecraft3_game_NativeBridge_nativeFrame(_env: JNIEnv, _class: JClass) {
    let mut guard = lock();
    let Some(e) = guard.as_mut() else {
        drop(guard);
        std::thread::sleep(std::time::Duration::from_millis(16));
        return;
    };
    let now = Instant::now();
    let dt = (now - e.last).as_secs_f32().min(0.1);
    e.last = now;
    let (look, mv) = {
        let mut t = input();
        (t.take_look(), t.move_vec())
    };
    let sens = f32::from_bits(LOOK_SENS.load(Ordering::Relaxed));
    e.camera.update(dt, mv, look * sens);
    // No physics yet: the eye glides over the terrain surface.
    let ground = e.world.ground_height(e.camera.pos.x, e.camera.pos.z) + EYE_HEIGHT;
    e.camera.pos.y += (ground - e.camera.pos.y) * (1.0 - (-12.0 * dt).exp());
    e.renderer
        .set_debug_bits(debug_bits(DEBUG_MODE.load(Ordering::Relaxed)));
    let t0 = Instant::now();
    e.world.update(e.camera.pos, STREAM_BUDGET, &mut e.renderer);
    let t1 = Instant::now();
    let vp = Camera::projection(e.renderer.aspect()) * e.camera.view();
    let mut draws = e.world.visible(vp);
    // Nearest chunks first: opaque overdraw drops, and water is drawn in reverse (far to near).
    let cam = e.camera.pos;
    let dist2 = |d: &(renderer::MeshId, glam::Vec3)| (d.1.x + 8.0 - cam.x).powi(2) + (d.1.z + 8.0 - cam.z).powi(2);
    draws.sort_by(|a, b| dist2(a).total_cmp(&dist2(b)));
    let t2 = Instant::now();
    if let Err(err) = e.renderer.render(vp, &draws) {
        log::error!("render error: {err}");
    }
    let t3 = Instant::now();
    smooth(&T_UPDATE, (t1 - t0).as_secs_f32() * 1000.0);
    smooth(&T_VISIBLE, (t2 - t1).as_secs_f32() * 1000.0);
    smooth(&T_RENDER, (t3 - t2).as_secs_f32() * 1000.0);
    N_DRAWS.store(draws.len() as u32, Ordering::Relaxed);
    for (slot, ms) in G_PASS.iter().zip(e.renderer.gpu_ms()) {
        slot.store(ms.to_bits(), Ordering::Relaxed);
    }
}

/// One-line frame breakdown for the HUD (CPU ms per stage, chunks drawn).
#[no_mangle]
pub extern "system" fn Java_com_minecraft3_game_NativeBridge_nativeStats(
    env: JNIEnv,
    _class: JClass,
) -> jni::sys::jstring {
    let ms = |s: &AtomicU32| f32::from_bits(s.load(Ordering::Relaxed));
    let gpu = [&G_PASS[0], &G_PASS[1], &G_PASS[2]].map(ms);
    let gpu_line = if gpu.iter().sum::<f32>() > 0.0 {
        format!("gpu opq {:.1} sky {:.1} wtr {:.1} ms", gpu[0], gpu[1], gpu[2])
    } else {
        "gpu n/a".to_string()
    };
    let text = format!(
        "upd {:.1} vis {:.1} rnd {:.1} ms | {} chunks\n{}\ndbg {}",
        ms(&T_UPDATE),
        ms(&T_VISIBLE),
        ms(&T_RENDER),
        N_DRAWS.load(Ordering::Relaxed),
        gpu_line,
        DEBUG_MODE.load(Ordering::Relaxed)
    );
    env.new_string(text)
        .map(|j| j.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_minecraft3_game_NativeBridge_nativeTouch(
    _env: JNIEnv,
    _class: JClass,
    action: jint,
    pointer_id: jint,
    x: jfloat,
    y: jfloat,
) {
    let mut t = input();
    if action == 3 {
        t.cancel_all();
    } else {
        t.event(action, pointer_id, x, y);
    }
}

#[no_mangle]
pub extern "system" fn Java_com_minecraft3_game_NativeBridge_nativeSetSensitivity(
    _env: JNIEnv,
    _class: JClass,
    value: jfloat,
) {
    // Clamp so a bad value can never make the camera uncontrollable.
    LOOK_SENS.store(value.clamp(0.1, 3.0).to_bits(), Ordering::Relaxed);
}

/// Profiling mode from the Kotlin side (volume-up cycles it while the FPS overlay is on).
#[no_mangle]
pub extern "system" fn Java_com_minecraft3_game_NativeBridge_nativeSetDebug(_env: JNIEnv, _class: JClass, mode: jint) {
    DEBUG_MODE.store(mode.max(0) as u32, Ordering::Relaxed);
}
