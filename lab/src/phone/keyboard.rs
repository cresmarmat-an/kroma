//! The line to `KeyboardView.java`, which talks to the phone's keyboard.

use std::ops::Range;
use std::sync::{Mutex, PoisonError};

use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JClass, JObject, JString};
use jni::refs::Global;
use jni::{EnvUnowned, JavaVM, jni_sig, jni_str, sys};
use kroma::AndroidApp;

/// What was typed so far.
#[derive(Clone, Debug, Default)]
pub(crate) struct Typed {
    pub text: String,
    /// The bytes of the word the keyboard may still replace.
    pub unsure: Range<usize>,
}

static TYPED: Mutex<Option<Typed>> = Mutex::new(None);

/// The newest text from the keyboard.
pub(crate) fn typed() -> Typed {
    TYPED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .unwrap_or_default()
}

/// Asks Android to show its keyboard.
pub(crate) fn open(android: &AndroidApp) -> jni::errors::Result<()> {
    // SAFETY: Android's own pointer to its Java machine lives as long as the process.
    let java = unsafe { JavaVM::from_raw(android.vm_as_ptr().cast()) };
    java.attach_current_thread(|env| {
        let activity: sys::jobject = android.activity_as_ptr().cast();
        // SAFETY: the reference stays valid while `android` is borrowed, and is not freed here.
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&activity)? };
        env.call_method(&*activity, jni_str!("showKeyboard"), jni_sig!("()V"), &[])?;
        Ok(())
    })
}

/// Called by Java after every change. Java counts in UTF-16 units, Rust in bytes.
#[unsafe(no_mangle)]
extern "system" fn Java_dev_kroma_lab_KeyboardView_changed<'local>(
    mut env: EnvUnowned<'local>,
    _: JClass<'local>,
    text: JString<'local>,
    unsure_start: sys::jint,
    unsure_end: sys::jint,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let text = text.try_to_string(env)?;
        let start = byte_at(&text, unsure_start);
        let end = byte_at(&text, unsure_end).max(start);
        let typed = Typed {
            text,
            unsure: start..end,
        };
        *TYPED.lock().unwrap_or_else(PoisonError::into_inner) = Some(typed);
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// The byte where a UTF-16 position falls. Java says -1 when there is none.
fn byte_at(text: &str, position: sys::jint) -> usize {
    let position = usize::try_from(position).unwrap_or(0);
    let mut units = 0;
    for (byte, letter) in text.char_indices() {
        if units >= position {
            return byte;
        }
        units += letter.len_utf16();
    }
    text.len()
}
