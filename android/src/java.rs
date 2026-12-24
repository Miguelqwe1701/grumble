//! The functions of `Core.java`.

use crate::{
    brain::Rect,
    react::{Battery, Clock},
    Facts, Phone,
};
use jni::{
    objects::{JClass, JString},
    sys::{jboolean, jbyteArray, jfloat, jfloatArray, jint, jstring},
    JNIEnv,
};
use std::{path::Path, ptr::null_mut, sync::Mutex};

static PHONE: Mutex<Option<Phone>> = Mutex::new(None);

/// Do something with him, if he is awake. After a panic he starts fresh next time.
fn with<T>(f: impl FnOnce(&mut Phone) -> T) -> Option<T> {
    let mut phone = PHONE.lock().unwrap_or_else(|e| e.into_inner());
    let p = phone.as_mut()?;
    // A panic may not cross into Java.
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(p))) {
        Ok(v) => Some(v),
        Err(_) => {
            *phone = None;
            None
        }
    }
}

fn text(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}

fn bytes(env: &mut JNIEnv, b: Option<Vec<u8>>) -> jbyteArray {
    b.and_then(|b| env.byte_array_from_slice(&b).ok()).map_or(null_mut(), |a| a.into_raw())
}

#[no_mangle]
pub extern "system" fn Java_com_migood_grumble_Core_open(mut env: JNIEnv, _: JClass, dir: JString) {
    let dir = text(&mut env, &dir);
    let mut phone = PHONE.lock().unwrap_or_else(|e| e.into_inner());
    if phone.is_none() {
        *phone = std::panic::catch_unwind(|| Phone::open(Path::new(&dir))).ok();
    }
}

#[no_mangle]
pub extern "system" fn Java_com_migood_grumble_Core_screen(_: JNIEnv, _: JClass, l: jint, t: jint, r: jint, b: jint, scale: jfloat, keyboard: jboolean) {
    with(|p| p.screen(Rect::new(l.into(), t.into(), r.into(), b.into()), scale.into(), keyboard != 0));
}

/// Returns: the wait in milliseconds, how many gremlins, 16 numbers for each of them, and
/// then 6 numbers for the snack if there is one. `battery` is -1 when unknown.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "system" fn Java_com_migood_grumble_Core_tick(
    env: JNIEnv,
    _: JClass,
    dt: jfloat,
    hour: jint,
    minute: jint,
    month: jint,
    day: jint,
    battery: jint,
    charging: jint,
) -> jfloatArray {
    let clock = Clock { hour: hour as u32, minute: minute as u32, month: month as u32, day: day as u32 };
    let battery = u8::try_from(battery).ok().map(|percent| Battery { percent, charging: charging != 0 });
    let out = with(|p| {
        let wait = p.tick(dt.into(), Facts { clock, battery });
        let shots = p.shots();
        let mut out = vec![wait as f32, shots.len() as f32];
        for s in shots {
            let flag = |b: bool| f32::from(u8::from(b));
            out.extend([s.pack_no as f32, s.the_move as f32, s.frame as f32, s.x as f32, s.y as f32, s.size as f32]);
            out.extend([flag(s.right), s.angle as f32, s.wide as f32, s.tall as f32, s.feet as f32]);
            out.extend(s.hat.map_or([-1.0, 0.0, 0.0, 0.0, 0.0], |h| [h.hat as f32, h.x as f32, h.y as f32, h.tilt as f32, h.size as f32]));
        }
        if let Some(s) = p.snack() {
            out.extend([s.food as f32, s.bites as f32, f32::from(u8::from(s.right)), s.x as f32, s.y as f32, s.size as f32]);
        }
        out
    });
    let Some(out) = out else { return null_mut() };
    let Ok(a) = env.new_float_array(out.len() as i32) else { return null_mut() };
    let _ = env.set_float_array_region(&a, 0, &out);
    a.into_raw()
}

/// What this one is saying, or null.
#[no_mangle]
pub extern "system" fn Java_com_migood_grumble_Core_words(env: JNIEnv, _: JClass, n: jint) -> jstring {
    let words = with(|p| p.words(n as usize)).flatten();
    words.and_then(|w| env.new_string(w).ok()).map_or(null_mut(), |s| s.into_raw())
}

#[no_mangle]
pub extern "system" fn Java_com_migood_grumble_Core_picture(mut env: JNIEnv, _: JClass, pack: jint, the_move: jint, frame: jint) -> jbyteArray {
    let png = with(|p| p.picture(pack as u32, the_move as usize, frame as usize)).flatten();
    bytes(&mut env, png)
}

/// `what`: 0 grab, 1 move, 2 let go, 3 tap.
#[no_mangle]
pub extern "system" fn Java_com_migood_grumble_Core_touch(_: JNIEnv, _: JClass, n: jint, what: jint, x: jfloat, y: jfloat) {
    let (n, x, y) = (n as usize, x.into(), y.into());
    with(|p| match what {
        0 => p.grab(n, x, y),
        1 => p.drag(n, x, y),
        2 => p.let_go(n),
        _ => p.tap(n),
    });
}

#[no_mangle]
pub extern "system" fn Java_com_migood_grumble_Core_feed(mut env: JNIEnv, _: JClass, food: JString) {
    let food = text(&mut env, &food);
    with(|p| p.feed(&food));
}

#[no_mangle]
pub extern "system" fn Java_com_migood_grumble_Core_set(mut env: JNIEnv, _: JClass, name: JString, value: JString) {
    let (name, value) = (text(&mut env, &name), text(&mut env, &value));
    with(|p| p.set(&name, &value));
}

#[no_mangle]
pub extern "system" fn Java_com_migood_grumble_Core_get(mut env: JNIEnv, _: JClass, name: JString) -> jstring {
    let name = text(&mut env, &name);
    let value = with(|p| p.get(&name)).unwrap_or_default();
    env.new_string(value).map_or(null_mut(), |s| s.into_raw())
}

/// Asks him to get a picture of this size. False if he has no time.
#[no_mangle]
pub extern "system" fn Java_com_migood_grumble_Core_fetch(_: JNIEnv, _: JClass, wide: jint, tall: jint) -> jboolean {
    with(|p| p.fetch(wide.into(), tall.into())).unwrap_or(false).into()
}

/// The left and top of the picture he brought, or null when it is gone.
#[no_mangle]
pub extern "system" fn Java_com_migood_grumble_Core_gift(env: JNIEnv, _: JClass) -> jfloatArray {
    let Some((x, y)) = with(|p| p.gift()).flatten() else { return null_mut() };
    let Ok(a) = env.new_float_array(2) else { return null_mut() };
    let _ = env.set_float_array_region(&a, 0, &[x as f32, y as f32]);
    a.into_raw()
}

#[no_mangle]
pub extern "system" fn Java_com_migood_grumble_Core_moveGift(_: JNIEnv, _: JClass, x: jfloat, y: jfloat, held: jboolean) {
    with(|p| p.move_gift(x.into(), y.into(), held != 0));
}

#[no_mangle]
pub extern "system" fn Java_com_migood_grumble_Core_closeGift(_: JNIEnv, _: JClass) {
    with(Phone::close_gift);
}

/// "pack, move, picture, words" of one of his own drawings, with a line break between them.
#[no_mangle]
pub extern "system" fn Java_com_migood_grumble_Core_drawing(env: JNIEnv, _: JClass) -> jstring {
    let text = with(|p| p.drawing()).map(|(pack, the_move, i, words)| format!("{pack}\n{the_move}\n{i}\n{words}")).unwrap_or_default();
    env.new_string(text).map_or(null_mut(), |s| s.into_raw())
}

#[no_mangle]
pub extern "system" fn Java_com_migood_grumble_Core_save(_: JNIEnv, _: JClass) {
    with(Phone::save);
}
