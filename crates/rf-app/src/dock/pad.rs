//! Precision Touchpad HID reports. Some pads split a frame over multiple
//! reports with zero contact count on continuation packets. Keep the
//! advertised number of remaining slots and require three active tips.
use super::motion::Motion;
use std::{
    mem::size_of,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Devices::HumanInterfaceDevice::*,
        Foundation::HANDLE,
        UI::{Input::*, WindowsAndMessaging::*},
    },
    core::w,
};

pub fn register() -> windows::core::Result<()> {
    unsafe {
        let hwnd = CreateWindowExW(
            Default::default(),
            w!("STATIC"),
            w!("RustyFiles pad"),
            Default::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )?;
        RegisterRawInputDevices(
            &[RAWINPUTDEVICE {
                usUsagePage: 13,
                usUsage: 5,
                dwFlags: RIDEV_INPUTSINK,
                hwndTarget: hwnd,
            }],
            size_of::<RAWINPUTDEVICE>() as u32,
        )
    }
}

#[derive(Default)]
pub struct Pad {
    device: HANDLE,
    descriptor: Vec<u64>,
    fingers: Vec<(u16, i32, i32)>,
    pending: usize,
    points: Vec<(i32, i32)>,
    motion: Motion,
    pub active: bool,
    pub recent: Option<Instant>,
    last: Option<Instant>,
}

impl Pad {
    fn data(&self) -> PHIDP_PREPARSED_DATA {
        PHIDP_PREPARSED_DATA(self.descriptor.as_ptr() as isize)
    }

    unsafe fn init(&mut self, device: HANDLE) -> Option<()> {
        *self = Self::default();
        let mut len = 0;
        unsafe {
            GetRawInputDeviceInfoW(Some(device), RIDI_PREPARSEDDATA, None, &mut len);
            if len == 0 || len > 1048576 {
                return None;
            }
            self.descriptor.resize((len as usize).div_ceil(8), 0);
            if GetRawInputDeviceInfoW(
                Some(device),
                RIDI_PREPARSEDDATA,
                Some(self.descriptor.as_mut_ptr().cast()),
                &mut len,
            ) == u32::MAX
            {
                return None;
            }
            let mut caps = HIDP_CAPS::default();
            if HidP_GetCaps(self.data(), &mut caps) != HIDP_STATUS_SUCCESS {
                return None;
            }
            let mut count = caps.NumberInputValueCaps;
            let mut values = vec![HIDP_VALUE_CAPS::default(); count as usize];
            if HidP_GetValueCaps(HidP_Input, values.as_mut_ptr(), &mut count, self.data()) != HIDP_STATUS_SUCCESS {
                return None;
            }
            for c in &values {
                if c.UsagePage != 1 || c.LinkUsage != 0x22 || c.LogicalMax <= 0 {
                    continue;
                }
                let link = c.LinkCollection;
                if !self.fingers.iter().any(|f| f.0 == link) {
                    self.fingers.push((link, 0, 0))
                }
                let f = self.fingers.iter_mut().find(|f| f.0 == link)?;
                let (lo, hi) = if c.IsRange {
                    (c.Anonymous.Range.UsageMin, c.Anonymous.Range.UsageMax)
                } else {
                    let u = c.Anonymous.NotRange.Usage;
                    (u, u)
                };
                if lo <= 48 && hi >= 48 {
                    f.1 = c.LogicalMax
                }
                if lo <= 49 && hi >= 49 {
                    f.2 = c.LogicalMax
                }
            }
        }
        self.fingers.retain(|f| f.1 > 0 && f.2 > 0);
        self.device = device;
        log::info!("Precision touchpad: {} contact collections", self.fingers.len());
        Some(())
    }

    pub fn expire(&mut self, emit: &mut impl FnMut(usize)) {
        if self.last.is_some_and(|t| t.elapsed() > Duration::from_millis(350)) {
            self.finish(emit);
            self.last = None;
        }
    }
    fn finish(&mut self, emit: &mut impl FnMut(usize)) {
        self.motion.feed(None);
        self.pending = 0;
        if self.active {
            self.active = false;
            self.recent = Some(Instant::now());
            emit(6);
        }
    }

    pub fn input(&mut self, msg: &MSG, mut emit: impl FnMut(usize)) {
        let mut buf = [0u64; 1024];
        let mut len = size_of::<[u64; 1024]>() as u32;
        let h = size_of::<RAWINPUTHEADER>();
        unsafe {
            let n = GetRawInputData(
                HRAWINPUT(msg.lParam.0 as _),
                RID_INPUT,
                Some(buf.as_mut_ptr().cast()),
                &mut len,
                h as u32,
            ) as usize;
            if n < h + 8 || n > 8192 {
                return;
            }
            let header = buf.as_ptr().cast::<RAWINPUTHEADER>().read();
            if header.dwType != RIM_TYPEHID.0 {
                return;
            }
            if self.descriptor.is_empty() || header.hDevice != self.device {
                self.finish(&mut emit);
                if self.init(header.hDevice).is_none() {
                    return;
                }
            }
            let bytes = std::slice::from_raw_parts_mut(buf.as_mut_ptr().cast::<u8>(), n);
            let size = u32::from_ne_bytes(bytes[h..h + 4].try_into().unwrap()) as usize;
            if size == 0 {
                return;
            }
            for report in bytes[h + 8..].chunks_exact_mut(size) {
                let data = self.data();
                let value = |page, link, usage, r: &[u8]| {
                    let mut v = 0;
                    (HidP_GetUsageValue(HidP_Input, page, link, usage, &mut v, data, r) == HIDP_STATUS_SUCCESS)
                        .then_some(v)
                };
                let Some(count) = value(13, None, 0x54, report) else {
                    continue;
                };
                self.last = Some(Instant::now());
                if count != 0 || self.pending == 0 {
                    if count != 3 {
                        self.finish(&mut emit);
                        continue;
                    }
                    self.pending = 3;
                    self.points.clear();
                }
                for &(link, sx, sy) in &self.fingers {
                    let mut buttons = [0; 16];
                    let mut k = 16;
                    if HidP_GetUsages(HidP_Input, 13, Some(link), buttons.as_mut_ptr(), &mut k, data, report)
                        != HIDP_STATUS_SUCCESS
                    {
                        continue;
                    }
                    let down = buttons.contains(&0x42);
                    if down {
                        if let (Some(x), Some(y)) = (value(1, Some(link), 48, report), value(1, Some(link), 49, report))
                        {
                            self.points.push((
                                (x as i64 * 1000 / sx as i64).min(1000) as i32,
                                (y as i64 * 1000 / sy as i64).min(1000) as i32,
                            ));
                        }
                    }
                    self.pending -= 1;
                    if self.pending == 0 {
                        break;
                    }
                }
                if self.pending != 0 {
                    continue;
                }
                if self.points.len() != 3 {
                    self.finish(&mut emit);
                    continue;
                }
                let (x, y) = self.points.iter().fold((0, 0), |(x, y), p| (x + p.0, y + p.1));
                self.active = true;
                if let Some(id) = self.motion.feed(Some((x / 3, y / 3))) {
                    emit(id + 10)
                }
            }
        }
    }
}
