//! Windows Precision Touchpad delivers discrete custom shortcuts for three-finger swipes.
//! Open the existing glass switcher directly. Never hold a synthetic Alt key.
use crate::shell::switcher::{self, OpenRequest};
use futures::{StreamExt, channel::mpsc};
use gpui::App;
use rf_win::switcher::chord::Effect;
use std::{cell::Cell, rc::Rc, time::Duration};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{RegisterHotKey, MOD_CONTROL, MOD_SHIFT, MOD_NOREPEAT, VK_F8, VK_F9, VK_F10, VK_F11},
    WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY},
};

pub(super) fn start(cx: &mut App) {
    let (tx, mut rx) = mpsc::unbounded::<usize>();
    std::thread::spawn(move || unsafe {
        for (id, key) in [(1, VK_F9), (2, VK_F10), (3, VK_F11), (4, VK_F8)] {
            if let Err(e) = RegisterHotKey(None, id, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, key.0 as u32) {
                log::warn!("touchpad: shortcut {id} unavailable: {e}");
                continue;
            }
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if msg.message == WM_HOTKEY && tx.unbounded_send(msg.wParam.0).is_err() {
                break;
            }
        }
    });
    cx.spawn(async move |cx| {
        let generation = Rc::new(Cell::new(0_u64));
        let ours = Rc::new(Cell::new(false));
        while let Some(id) = rx.next().await {
            let backwards = id == 2;
            cx.update(|cx| {
                if id == 4 {
                    // Invalidate any pending horizontal selection before cancelling.
                    generation.set(generation.get().wrapping_add(1));
                    if switcher::is_open(cx) {
                        switcher::apply_effect(Effect::Cancel, cx);
                    } else {
                        crate::shell::keylayer::toggle_show_desktop();
                    }
                    return;
                }
                if switcher::is_open(cx) {
                    if !ours.get() { return; }
                    switcher::apply_effect(Effect::Step { backwards }, cx);
                } else {
                    let owner = ours.clone();
                    let serial = generation.clone();
                    let req = OpenRequest {
                        backwards,
                        on_closed: Some(Rc::new(move |_, _| {
                            owner.set(false);
                            serial.set(serial.get().wrapping_add(1));
                        })),
                        ..Default::default()
                    };
                    if !switcher::open(req, cx) { return; }
                    ours.set(true);
                }
                if id == 3 {
                    // Swipe up is sticky like Task View, until a selection or Escape.
                    generation.set(generation.get().wrapping_add(1));
                    return;
                }
                let ticket = generation.get().wrapping_add(1);
                generation.set(ticket);
                let serial = generation.clone();
                let owner = ours.clone();
                cx.spawn(async move |cx| {
                    cx.background_executor().timer(Duration::from_millis(800)).await;
                    if owner.get() && serial.get() == ticket {
                        cx.update(|cx| switcher::apply_effect(Effect::Choose, cx));
                    }
                }).detach();
            });
        }
    }).detach();
}
