use std::any::Any;
use std::ffi::c_void;
use std::fs::File;
use std::io::Read;
use std::os::unix::io::FromRawFd;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};

use gecko::flipper::si::pad::{self, PadStatus};
use gecko::input::InputSink;
use gecko::{ExecutionMode, GameCube, HostInput};
use jni::objects::{JClass, JObject};
use jni::sys::{jint, jstring};
use jni::JNIEnv;
use raw_window_handle::{AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle};

const DISC_HEADER_LEN: usize = 0x400;

const PAD_NEUTRAL: PadStatus = PadStatus {
    buttons: 0,
    stick_x: pad::STICK_CENTER,
    stick_y: pad::STICK_CENTER,
    substick_x: pad::STICK_CENTER,
    substick_y: pad::STICK_CENTER,
    trigger_left: 0,
    trigger_right: 0,
    connected: true,
};

static PAD: Mutex<PadStatus> = Mutex::new(PAD_NEUTRAL);
static RUNNING: AtomicBool = AtomicBool::new(false);
static FRAME_COUNT: AtomicU64 = AtomicU64::new(0);
static FPS_MILLI: AtomicU32 = AtomicU32::new(0);
static LOG_INIT: Once = Once::new();

struct AndroidPad;

impl InputSink for AndroidPad {
    fn sample(&mut self) -> HostInput {
        HostInput::Gc(*PAD.lock().unwrap())
    }
}

fn init_logging() {
    LOG_INIT.call_once(|| {
        #[cfg(target_os = "android")]
        android_logger::init_once(
            android_logger::Config::default()
                .with_max_level(log::LevelFilter::Info)
                // Keep FtCube's own info lines (adapter, disc, startup) but
                // silence Cranelift's multi-thousand-line IR dumps, which
                // previously pushed native panic lines out of logcat.
                .with_filter(
                    android_logger::FilterBuilder::new()
                        .parse("warn,ftcube_android=info")
                        .build(),
                )
                .with_tag("FtCube"),
        );
        log::info!("FtCube 0.2.0 native core starting");

        // Preserve the complete panic message, location and Rust backtrace in
        // logcat. The Android error dialog has a "Copy log" button that copies
        // the message plus recent logcat for this process.
        std::panic::set_hook(Box::new(|info| {
            let payload = if let Some(message) = info.payload().downcast_ref::<&str>() {
                (*message).to_string()
            } else if let Some(message) = info.payload().downcast_ref::<String>() {
                message.clone()
            } else {
                "unknown panic payload".to_string()
            };
            let location = info
                .location()
                .map(|location| {
                    format!(
                        "{}:{}:{}",
                        location.file(),
                        location.line(),
                        location.column()
                    )
                })
                .unwrap_or_else(|| "unknown location".to_string());
            let backtrace = std::backtrace::Backtrace::force_capture();
            let thread = std::thread::current();
            let thread_name = thread.name().unwrap_or("unnamed");
            log::error!(
                "native panic on thread '{thread_name}': {payload}\nlocation: {location}\nbacktrace:\n{backtrace}"
            );
        }));
    });
}

fn inspect_fd(fd: i32) -> String {
    if fd < 0 {
        return "Error: invalid file descriptor.".to_string();
    }

    let mut file = unsafe { File::from_raw_fd(fd) };
    let mut header = [0u8; DISC_HEADER_LEN];
    if let Err(error) = file.read_exact(&mut header) {
        return format!("Error reading disc header:\n{error}");
    }

    match ftcube_core::DiscHeader::parse(&header) {
        Ok(disc) => disc.report(),
        Err(error) => format!(
            "Could not parse a GameCube disc header:\n{error}\n\nSelect a GameCube ISO/GCM dump."
        ),
    }
}

fn read_disc(fd: i32) -> Result<Vec<u8>, String> {
    if fd < 0 {
        return Err("invalid disc file descriptor".to_string());
    }

    let mut file = unsafe { std::fs::File::from_raw_fd(fd) };
    let mut data = Vec::new();
    file.read_to_end(&mut data)
        .map_err(|error| format!("could not read disc image: {error}"))?;
    if data.len() < 0x440 {
        return Err("disc image is too small to be a GameCube ISO".to_string());
    }
    Ok(data)
}

fn run_emulator(fd: i32, window: *mut c_void, width: u32, height: u32) -> Result<(), String> {
    let width = width.max(320);
    let height = height.max(240);

    log::info!("loading disc image");
    let disc = read_disc(fd)?;
    log::info!("disc image loaded: {} bytes", disc.len());
    let dvd = gecko_image::load_dvd(disc);

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::VULKAN,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });

    let window = NonNull::new(window).ok_or("ANativeWindow was null")?;
    let raw_handle = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(window));
    let target = wgpu::SurfaceTargetUnsafe::RawHandle {
        // wgpu 29 requires a display handle. On Android it is an empty marker;
        // the real native window is `ANativeWindow` in `raw_window_handle`.
        raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())),
        raw_window_handle: raw_handle,
    };
    let surface = unsafe { instance.create_surface_unsafe(target) }
        .map_err(|error| format!("could not create Vulkan surface: {error}"))?;

    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
    }))
    .expect("no Vulkan adapter available");

    let adapter_info = adapter.get_info();
    log::info!(
        "Vulkan adapter: {} ({:?}, {:?})",
        adapter_info.name,
        adapter_info.device_type,
        adapter_info.backend
    );

    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
        .map_err(|error| format!("could not create Vulkan device: {error}"))?;

    // wgpu's default uncaptured-error handler panics. On Android drivers a
    // single validation/OOM error would then kill the render worker thread and
    // surface later as a useless `SendError`. Log the real error instead.
    device.on_uncaptured_error(Arc::new(|error| {
        log::error!("wgpu uncaptured error: {error}");
    }));

    let caps = surface.get_capabilities(&adapter);
    let format = caps
        .formats
        .iter()
        .copied()
        .find(|format| format.is_srgb())
        .or_else(|| caps.formats.first().copied())
        .ok_or("surface has no supported texture format")?;

    let mut config = surface
        .get_default_config(&adapter, width, height)
        .ok_or("surface is not supported by the Vulkan adapter")?;
    config.format = format;
    config.present_mode = wgpu::PresentMode::Fifo;
    config.desired_maximum_frame_latency = 2;
    surface.configure(&device, &config);

    let (renderer, sink) = backend_wgpu::sink::Renderer::new(
        device.clone(),
        queue.clone(),
        format,
        backend_wgpu::sink::TargetAspect::Ratio(4.0 / 3.0),
        1,
    );

    let mut emulator = GameCube::with_ipl_hle(dvd);
    emulator.set_execution_mode(ExecutionMode::Jit);
    emulator.render_sink = Box::new(sink);
    emulator.set_input_sink(Box::new(AndroidPad));

    log::info!("emulator initialised; entering frame loop");
    FRAME_COUNT.store(0, Ordering::Relaxed);
    FPS_MILLI.store(0, Ordering::Relaxed);

    let frame_time = Duration::from_nanos(16_666_667);
    let mut next_frame = Instant::now();
    let mut fps_window = Instant::now();
    let mut frames_in_window = 0u32;

    while RUNNING.load(Ordering::Relaxed) {
        emulator.sample_host_input();
        emulator.run_until_vsync();

        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                surface.configure(&device, &config);
                continue;
            }
            _ => {
                std::thread::sleep(Duration::from_millis(2));
                continue;
            }
        };

        let view = frame.texture.create_view(&Default::default());
        renderer.blit(&queue, &view, (config.width, config.height));
        frame.present();

        FRAME_COUNT.fetch_add(1, Ordering::Relaxed);
        frames_in_window += 1;

        let now = Instant::now();
        let fps_elapsed = now.duration_since(fps_window);
        if fps_elapsed >= Duration::from_secs(1) {
            let fps = frames_in_window as f64 / fps_elapsed.as_secs_f64();
            FPS_MILLI.store((fps * 1000.0) as u32, Ordering::Relaxed);
            frames_in_window = 0;
            fps_window = now;
        }

        next_frame += frame_time;
        let now = Instant::now();
        if next_frame > now {
            std::thread::sleep(next_frame - now);
        } else if now.duration_since(next_frame) > frame_time * 4 {
            next_frame = now;
        }
    }

    log::info!("frame loop stopped");
    Ok(())
}

fn java_string(env: &mut JNIEnv<'_>, value: String) -> jstring {
    match env.new_string(value) {
        Ok(string) => string.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

fn panic_text(payload: Box<dyn Any + Send>) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        (*message).to_string()
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message.clone()
    } else {
        "unknown native panic".to_string()
    }
}

#[no_mangle]
pub extern "system" fn Java_com_ftcube_app_MainActivity_nativeCoreVersion(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jstring {
    java_string(&mut env, ftcube_core::version_string())
}

#[no_mangle]
pub extern "system" fn Java_com_ftcube_app_MainActivity_nativeInspectDisc(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    fd: jint,
) -> jstring {
    java_string(&mut env, inspect_fd(fd))
}

#[no_mangle]
pub extern "system" fn Java_com_ftcube_app_MainActivity_nativeSelfTest(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jstring {
    let report = match ftcube_core::run_self_test() {
        Ok(report) => report,
        Err(error) => format!("Self-test failed:\n{error}"),
    };
    java_string(&mut env, report)
}

#[no_mangle]
pub extern "system" fn Java_com_ftcube_app_GameActivity_nativeRun(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
    fd: jint,
    surface: JObject<'_>,
    width: jint,
    height: jint,
) -> jstring {
    init_logging();

    if RUNNING.swap(true, Ordering::SeqCst) {
        drop(unsafe { File::from_raw_fd(fd) });
        return java_string(&mut env, "An emulator session is already running.".to_string());
    }

    let raw_env = env.get_raw();
    let raw_surface = surface.into_raw();
    let window = unsafe {
        ANativeWindow_fromSurface(raw_env.cast(), raw_surface.cast())
    };

    if window.is_null() {
        RUNNING.store(false, Ordering::SeqCst);
        drop(unsafe { File::from_raw_fd(fd) });
        return java_string(&mut env, "Could not get ANativeWindow from Surface.".to_string());
    }

    let result = catch_unwind(AssertUnwindSafe(|| {
        run_emulator(fd, window, width.max(1) as u32, height.max(1) as u32)
    }));

    unsafe { ANativeWindow_release(window) };
    RUNNING.store(false, Ordering::SeqCst);

    let message = match result {
        Ok(Ok(())) => return std::ptr::null_mut(),
        Ok(Err(error)) => error,
        Err(payload) => format!("native crash: {}", panic_text(payload)),
    };

    log::error!("{message}");
    java_string(&mut env, message)
}

#[no_mangle]
pub extern "system" fn Java_com_ftcube_app_GameActivity_nativeStop(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
) {
    RUNNING.store(false, Ordering::SeqCst);
}

#[no_mangle]
pub extern "system" fn Java_com_ftcube_app_GameActivity_nativeSetPad(
    _env: JNIEnv<'_>,
    _class: JClass<'_>,
    buttons: jint,
    stick_x: jint,
    stick_y: jint,
    substick_x: jint,
    substick_y: jint,
    trigger_left: jint,
    trigger_right: jint,
) {
    let mut pad = PAD.lock().unwrap();
    pad.buttons = buttons as u16;
    pad.stick_x = stick_x.clamp(0, 255) as u8;
    pad.stick_y = stick_y.clamp(0, 255) as u8;
    pad.substick_x = substick_x.clamp(0, 255) as u8;
    pad.substick_y = substick_y.clamp(0, 255) as u8;
    pad.trigger_left = trigger_left.clamp(0, 255) as u8;
    pad.trigger_right = trigger_right.clamp(0, 255) as u8;
    pad.connected = true;
}

#[no_mangle]
pub extern "system" fn Java_com_ftcube_app_GameActivity_nativeStatus(
    mut env: JNIEnv<'_>,
    _class: JClass<'_>,
) -> jstring {
    let fps = FPS_MILLI.load(Ordering::Relaxed) as f64 / 1000.0;
    let frames = FRAME_COUNT.load(Ordering::Relaxed);
    java_string(
        &mut env,
        format!("{fps:.1} FPS  ·  {frames} frames presented"),
    )
}

#[cfg_attr(target_os = "android", link(name = "android"))]
extern "C" {
    fn ANativeWindow_fromSurface(env: *mut c_void, surface: *mut c_void) -> *mut c_void;
    fn ANativeWindow_release(window: *mut c_void);
}
