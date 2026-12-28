//! The clipboard of Android, through its Java side.

use jni::errors::Result as JavaResult;
use jni::objects::{JObject, JString};
use jni::{Env, JValue, jni_sig, jni_str};
use winit::event_loop::ActiveEventLoop;
use winit::platform::android::ActiveEventLoopExtAndroid;
use winit::platform::android::activity::AndroidApp;
use winit::window::Window;

use super::Picture;
use crate::android::with_screen;

/// What Android calls its clipboard, and what the copied text is called there.
const SERVICE: &str = "clipboard";
const LABEL: &str = "Text";

pub(super) struct System(AndroidApp);

impl System {
    pub fn connect(events: &ActiveEventLoop, _: &Window) -> Option<Self> {
        Some(Self(events.android_app().clone()))
    }

    pub fn read(&mut self) -> Option<String> {
        let read = with_screen(&self.0, |env, screen| {
            let clipboard = clipboard(env, screen)?;
            let clip = env
                .call_method(
                    &clipboard,
                    jni_str!("getPrimaryClip"),
                    jni_sig!("()Landroid/content/ClipData;"),
                    &[],
                )?
                .l()?;
            if clip.is_null() {
                return Ok(None);
            }
            let item = env
                .call_method(
                    &clip,
                    jni_str!("getItemAt"),
                    jni_sig!("(I)Landroid/content/ClipData$Item;"),
                    &[JValue::Int(0)],
                )?
                .l()?;
            let words = env
                .call_method(
                    &item,
                    jni_str!("coerceToText"),
                    jni_sig!("(Landroid/content/Context;)Ljava/lang/CharSequence;"),
                    &[JValue::Object(screen)],
                )?
                .l()?;
            let text = env
                .call_method(
                    &words,
                    jni_str!("toString"),
                    jni_sig!("()Ljava/lang/String;"),
                    &[],
                )?
                .l()?;
            let text = env.cast_local::<JString>(text)?;
            text.try_to_string(env).map(Some)
        });
        read.unwrap_or_else(|error| {
            eprintln!("kroma: the clipboard could not be read: {error}");
            None
        })
    }

    /// Android hands out pictures as addresses of other apps, which Kroma can't open yet.
    pub fn read_image(&mut self) -> Option<Picture> {
        None
    }

    pub fn write(&mut self, text: &str) -> Result<(), String> {
        let written = with_screen(&self.0, |env, screen| {
            let clipboard = clipboard(env, screen)?;
            let (label, text) = (env.new_string(LABEL)?, env.new_string(text)?);
            let clip = env
                .call_static_method(
                    jni_str!("android/content/ClipData"),
                    jni_str!("newPlainText"),
                    jni_sig!(
                        "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;"
                    ),
                    &[JValue::Object(&label), JValue::Object(&text)],
                )?
                .l()?;
            env.call_method(
                &clipboard,
                jni_str!("setPrimaryClip"),
                jni_sig!("(Landroid/content/ClipData;)V"),
                &[JValue::Object(&clip)],
            )?;
            Ok(())
        });
        written.map_err(|error| error.to_string())
    }
}

fn clipboard<'local>(env: &mut Env<'local>, screen: &JObject) -> JavaResult<JObject<'local>> {
    let name = env.new_string(SERVICE)?;
    env.call_method(
        screen,
        jni_str!("getSystemService"),
        jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
        &[JValue::Object(&name)],
    )?
    .l()
}
