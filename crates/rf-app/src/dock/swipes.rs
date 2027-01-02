//! Precision Touchpad motion and discrete keyboard fallback.
//! IDs 1-4: right, left, up, down. Raw steps add 10. 5 toggles the taskbar, 6 ends contact.
//! Open the existing glass switcher directly. Never hold a synthetic Alt key.
use crate::shell::switcher::{self, OpenRequest};
use futures::{StreamExt, channel::mpsc};
use gpui::App;
use rf_win::switcher::chord::Effect;
use std::{cell::Cell, rc::Rc, time::Duration};
use windows::Win32::UI::{
    Input::KeyboardAndMouse::{RegisterHotKey, MOD_CONTROL, MOD_SHIFT, MOD_NOREPEAT, VK_H, VK_F8, VK_F9, VK_F10, VK_F11},
    WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY},
};

pub(super) fn start(cx: &mut App) {
    let (tx, mut rx) = mpsc::unbounded::<usize>();
    std::thread::spawn(move || unsafe {
        for (id, key) in [(1, VK_F9), (2, VK_F10), (3, VK_F11), (4, VK_F8), (5, VK_H)] {
            if let Err(e) = RegisterHotKey(None, id, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, key.0 as u32) {
                log::warn!("touchpad: shortcut {id} unavailable: {e}");
                continue;
            }
        }
        use windows::Win32::UI::WindowsAndMessaging::{WM_INPUT, WM_TIMER, DispatchMessageW, SetTimer};
        let mut pad = super::pad::Pad::default();
        if let Err(e) = super::pad::register() {
            log::warn!("Touchpad unavailable: {e}");
        }
        let mut send = |id| { let _ = tx.unbounded_send(id); };
        let mut timer = 0;
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if msg.message == WM_INPUT {
                pad.input(&msg, &mut send);
                if pad.active && timer == 0 { timer = SetTimer(None, 0, 100, None); }
            } else if msg.message == WM_TIMER {
                pad.expire(&mut send);
                if !pad.active {
                    let _ = windows::Win32::UI::WindowsAndMessaging::KillTimer(None, timer);
                    timer = 0;
                }
            } else if msg.message == WM_HOTKEY {
                if msg.wParam.0 == 5 || !(pad.active || pad.recent.is_some_and(|t| t.elapsed().as_millis()<240)) {
                    send(msg.wParam.0);
                }
            }
            DispatchMessageW(&msg);
        }
    });
    cx.spawn(async move |cx| {
        let generation = Rc::new(Cell::new(0_u64));
        let ours = Rc::new(Cell::new(false));
        let mut pending = false;
        while let Some(id) = rx.next().await {
            let raw = id > 10;
            let id = if raw { id-10 } else { id };
            if id == 5 {
                cx.update(|cx| {
                    crate::settings::update(cx, |s| s.shell_hide_taskbar = !s.shell_hide_taskbar);
                    crate::shell::taskbar_hide::on_settings(cx);
                });
                continue;
            }
            if id == 6 && !pending { continue; }
            pending = raw && id <= 2;
            let backwards = id == 2;
            cx.update(|cx| {
                if id != 6 {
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
                        if id == 3 { generation.set(generation.get().wrapping_add(1)); return; }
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
                    if raw {
                        generation.set(generation.get().wrapping_add(1));
                        return;
                    }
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
