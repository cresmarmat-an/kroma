//! What Kroma has to know about an app's life on Android.

use jni::errors::Result;
use jni::objects::JObject;
use jni::refs::Global;
use jni::{Env, JValue, JavaVM, jni_sig, jni_str, sys};
use winit::platform::android::activity::AndroidApp;

/**
    Whether Android is throwing away the screen the app runs in. It then waits, without a time
    limit, until the app's own thread has ended. The window library doesn't pass this on.
*/
pub(crate) fn screen_is_gone(android: &AndroidApp) -> bool {
    in_java(android, |env| {
        let screen: sys::jobject = android.activity_as_ptr().cast();
        // SAFETY: the reference stays valid while `android` is borrowed, and is not freed here.
        let screen = unsafe { env.as_cast_raw::<Global<JObject>>(&screen)? };
        env.call_method(&*screen, jni_str!("isDestroyed"), jni_sig!("()Z"), &[])?
            .z()
    })
    .unwrap_or(false)
}

/**
    Ends the app's process. Android likes to keep it and start the next screen in it, but the
    window library can only start once per process.
*/
pub(crate) fn end_process(android: &AndroidApp) {
    let ended = in_java(android, |env| {
        let system = jni_str!("android/os/Process");
        let process = env
            .call_static_method(system, jni_str!("myPid"), jni_sig!("()I"), &[])?
            .i()?;
        let arguments = [JValue::Int(process)];
        env.call_static_method(
            system,
            jni_str!("killProcess"),
            jni_sig!("(I)V"),
            &arguments,
        )?;
        Ok(())
    });
    if let Err(error) = ended {
        eprintln!("kroma: the app's process could not be ended: {error}");
    }
}

fn in_java<T>(android: &AndroidApp, work: impl FnOnce(&mut Env) -> Result<T>) -> Result<T> {
    // SAFETY: Android's own pointer to its Java machine lives as long as the process.
    let java = unsafe { JavaVM::from_raw(android.vm_as_ptr().cast()) };
    java.attach_current_thread(work)
}
