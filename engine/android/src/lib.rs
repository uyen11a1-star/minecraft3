//! MINECRAFT 3 — Android native engine (Milestone 01: engine foundation).
mod camera;
mod input;
mod renderer;

use camera::Camera;
use glam::{Mat4, Vec3, Vec4};
use input::TouchState;
use jni::objects::{JClass, JObject};
use jni::sys::{jfloat, jint};
use jni::JNIEnv;
use renderer::Renderer;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

struct Engine {
    renderer: Renderer,
    camera: Camera,
    start: Instant,
    last: Instant,
}

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);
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

fn scene(time: f32) -> Vec<(Mat4, Vec4)> {
    let mut cubes = vec![(
        Mat4::from_translation(Vec3::new(0.0, -1.0, 0.0)) * Mat4::from_scale(Vec3::new(40.0, 0.2, 40.0)),
        Vec4::new(0.35, 0.75, 0.35, 1.0),
    )];
    for x in -3i32..=3 {
        for z in -3i32..=3 {
            if (x + z) % 2 != 0 {
                continue;
            }
            let pos = Vec3::new(x as f32 * 2.5, 0.0, z as f32 * 2.5 - 2.0);
            let model = Mat4::from_translation(pos) * Mat4::from_rotation_y(time * 0.6 + (x * z) as f32);
            let tint = Vec4::new(
                0.55 + 0.15 * (x.rem_euclid(3)) as f32,
                0.55 + 0.15 * (z.rem_euclid(3)) as f32,
                0.9 - 0.1 * ((x + z).rem_euclid(4)) as f32,
                1.0,
            );
            cubes.push((model, tint));
        }
    }
    cubes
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
            let now = Instant::now();
            *lock() = Some(Engine {
                renderer,
                camera: Camera::new(),
                start: now,
                last: now,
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
    let vp = Camera::projection(e.renderer.aspect()) * e.camera.view();
    let cubes = scene(e.start.elapsed().as_secs_f32());
    if let Err(err) = e.renderer.render(vp, &cubes) {
        log::error!("render error: {err}");
    }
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
