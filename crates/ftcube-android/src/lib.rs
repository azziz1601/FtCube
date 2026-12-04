use std::fs::File;
use std::io::Read;
use std::os::unix::io::FromRawFd;

use jni::objects::JClass;
use jni::sys::{jint, jstring};
use jni::JNIEnv;

const DISC_HEADER_LEN: usize = 0x400;

fn inspect_fd(fd: i32) -> String {
    if fd < 0 {
        return "Error: invalid file descriptor.".to_string();
    }

    // The Java shell detaches the descriptor before handing it to Rust, so Rust
    // owns and closes it when `file` is dropped.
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

fn java_string(env: &mut JNIEnv<'_>, value: String) -> jstring {
    match env.new_string(value) {
        Ok(string) => string.into_raw(),
        Err(_) => std::ptr::null_mut(),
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
