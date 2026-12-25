//! Whether the user turned movement off in their system.

use winit::event_loop::ActiveEventLoop;

/// Asks the system. Where Kroma can't, the answer is no.
#[cfg_attr(not(target_os = "android"), expect(unused_variables))]
pub(crate) fn is_wanted(events: &ActiveEventLoop) -> bool {
    #[cfg(target_os = "windows")]
    return windows();
    #[cfg(target_os = "macos")]
    return macos();
    #[cfg(target_os = "ios")]
    return ios();
    #[cfg(target_os = "android")]
    return android(events);
    #[cfg(not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "android"
    )))]
    false
}

/// The setting is called "Animation effects".
#[cfg(target_os = "windows")]
fn windows() -> bool {
    use std::ffi::c_void;

    /// `SPI_GETCLIENTAREAANIMATION`.
    const ANIMATION: u32 = 0x1042;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, number: u32, answer: *mut c_void, how: u32) -> i32;
    }

    let mut animates: i32 = 1;
    // SAFETY: for this action, Windows writes one `BOOL`, which is an `i32`.
    let answered =
        unsafe { SystemParametersInfoW(ANIMATION, 0, (&raw mut animates).cast(), 0) } != 0;
    answered && animates == 0
}

/// The setting is called "Reduce motion".
#[cfg(target_os = "macos")]
fn macos() -> bool {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};

    /*
        SAFETY: the class has this method, which returns an object or nothing. The event loop only
        runs on the main thread, where Apple wants its interface to be used.
    */
    let workspace: Option<Retained<AnyObject>> =
        unsafe { msg_send![class!(NSWorkspace), sharedWorkspace] };
    workspace.is_some_and(|workspace| {
        // SAFETY: the method takes nothing and says yes or no.
        unsafe { msg_send![&*workspace, accessibilityDisplayShouldReduceMotion] }
    })
}

/// The setting is called "Reduce Motion".
#[cfg(target_os = "ios")]
fn ios() -> bool {
    #[link(name = "UIKit", kind = "framework")]
    unsafe extern "C" {
        safe fn UIAccessibilityIsReduceMotionEnabled() -> bool;
    }
    UIAccessibilityIsReduceMotionEnabled()
}

/// The setting is called "Remove animations".
#[cfg(target_os = "android")]
fn android(events: &ActiveEventLoop) -> bool {
    use jni::{JValue, jni_sig, jni_str};
    use winit::platform::android::ActiveEventLoopExtAndroid;

    const DURATION: &str = "animator_duration_scale";
    let duration = crate::android::with_screen(events.android_app(), |env, screen| {
        let settings = env
            .call_method(
                screen,
                jni_str!("getContentResolver"),
                jni_sig!("()Landroid/content/ContentResolver;"),
                &[],
            )?
            .l()?;
        let name = env.new_string(DURATION)?;
        env.call_static_method(
            jni_str!("android/provider/Settings$Global"),
            jni_str!("getFloat"),
            jni_sig!("(Landroid/content/ContentResolver;Ljava/lang/String;F)F"),
            &[
                JValue::Object(&settings),
                JValue::Object(&name),
                JValue::Float(1.0),
            ],
        )?
        .f()
    });
    duration.is_ok_and(|duration| duration == 0.0)
}
