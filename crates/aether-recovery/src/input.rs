//! Pure-Rust Linux evdev input reader supporting both touchscreen and hardware buttons
//! (`Volume Up`, `Volume Down`, `Power`) so recovery works even without touch drivers.

use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::AsRawFd;

const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;

const KEY_VOLUMEDOWN: u16 = 114;
const KEY_VOLUMEUP: u16 = 115;
const KEY_POWER: u16 = 116;
const BTN_TOUCH: u16 = 0x14a;

const ABS_MT_POSITION_X: u16 = 0x35;
const ABS_MT_POSITION_Y: u16 = 0x36;

// _IOR('E', 0x40 + axis, struct input_absinfo) where sizeof(input_absinfo) == 24
const EVIOCGABS_BASE: libc::c_ulong = 0x8018_4540;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct InputAbsInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct InputEvent {
    tv_sec: libc::c_long,
    tv_usec: libc::c_long,
    ev_type: u16,
    code: u16,
    value: i32,
}

#[derive(Debug, Clone, Copy)]
pub enum RecoveryInput {
    Up,
    Down,
    Select,
    Tap { x: f32, y: f32 },
}

struct EventDev {
    file: File,
    max_x: i32,
    max_y: i32,
    cur_x: i32,
    cur_y: i32,
    touching: bool,
    moved: bool,
}

pub struct InputHub {
    devs: Vec<EventDev>,
    screen_w: f32,
    screen_h: f32,
}

impl InputHub {
    pub fn open_all(screen_w: f32, screen_h: f32) -> Self {
        let mut devs = Vec::new();
        if let Ok(entries) = fs::read_dir("/dev/input") {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !name.starts_with("event") {
                    continue;
                }
                let Ok(file) = OpenOptions::new()
                    .read(true)
                    .custom_flags(libc::O_NONBLOCK)
                    .open(entry.path())
                else {
                    continue;
                };
                let max_x = get_abs_max(file.as_raw_fd(), ABS_MT_POSITION_X).unwrap_or(screen_w as i32);
                let max_y = get_abs_max(file.as_raw_fd(), ABS_MT_POSITION_Y).unwrap_or(screen_h as i32);
                devs.push(EventDev {
                    file,
                    max_x: max_x.max(1),
                    max_y: max_y.max(1),
                    cur_x: 0,
                    cur_y: 0,
                    touching: false,
                    moved: false,
                });
            }
        }
        Self {
            devs,
            screen_w,
            screen_h,
        }
    }

    pub fn poll(&mut self) -> Vec<RecoveryInput> {
        let mut out = Vec::new();
        let ev_size = std::mem::size_of::<InputEvent>();
        let mut buf = vec![0u8; ev_size * 16];

        for dev in &mut self.devs {
            loop {
                match dev.file.read(&mut buf) {
                    Ok(n) if n >= ev_size => {
                        let count = n / ev_size;
                        for i in 0..count {
                            let ev: InputEvent = unsafe {
                                std::ptr::read_unaligned(buf.as_ptr().add(i * ev_size) as *const InputEvent)
                            };
                            match ev.ev_type {
                                EV_KEY if ev.value == 1 => match ev.code {
                                    KEY_VOLUMEUP => out.push(RecoveryInput::Up),
                                    KEY_VOLUMEDOWN => out.push(RecoveryInput::Down),
                                    KEY_POWER => out.push(RecoveryInput::Select),
                                    BTN_TOUCH => {
                                        dev.touching = true;
                                        dev.moved = false;
                                    }
                                    _ => {}
                                },
                                EV_KEY if ev.value == 0 && ev.code == BTN_TOUCH => {
                                    if dev.touching {
                                        dev.touching = false;
                                        let x = (dev.cur_x as f32 / dev.max_x as f32) * self.screen_w;
                                        let y = (dev.cur_y as f32 / dev.max_y as f32) * self.screen_h;
                                        out.push(RecoveryInput::Tap { x, y });
                                    }
                                }
                                EV_ABS => match ev.code {
                                    ABS_MT_POSITION_X => {
                                        dev.cur_x = ev.value;
                                        dev.moved = true;
                                    }
                                    ABS_MT_POSITION_Y => {
                                        dev.cur_y = ev.value;
                                        dev.moved = true;
                                    }
                                    _ => {}
                                },
                                _ => {}
                            }
                        }
                    }
                    _ => break,
                }
            }
        }
        out
    }
}

fn get_abs_max(fd: libc::c_int, axis: u16) -> Option<i32> {
    let mut info = InputAbsInfo::default();
    let req = EVIOCGABS_BASE + axis as libc::c_ulong;
    let rc = unsafe { libc::ioctl(fd, req as _, &mut info) };
    if rc == 0 && info.maximum > 0 {
        Some(info.maximum)
    } else {
        None
    }
}
