//! Direct Linux framebuffer writer (`/dev/graphics/fb0` or `/dev/fb0`).
//! Supports 32-bit RGBX/BGRA/ARGB and 16-bit RGB565 panels with automatic
//! `mmap` -> `pwrite` fallback for MediaTek/Android kernels that disallow fb0 mmap.

use std::fs::OpenOptions;
use std::io::Write;
use std::os::unix::fs::FileExt;
use std::os::unix::io::AsRawFd;
use tiny_skia::Pixmap;

const FBIOGET_VSCREENINFO: libc::c_ulong = 0x4600;
const FBIOGET_FSCREENINFO: libc::c_ulong = 0x4602;
const FBIOPAN_DISPLAY: libc::c_ulong = 0x4606;
const FBIOBLANK: libc::c_ulong = 0x4611;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct FbBitfield {
    offset: u32,
    length: u32,
    msb_right: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct FbVarScreenInfo {
    xres: u32,
    yres: u32,
    xres_virtual: u32,
    yres_virtual: u32,
    xoffset: u32,
    yoffset: u32,
    bits_per_pixel: u32,
    grayscale: u32,
    red: FbBitfield,
    green: FbBitfield,
    blue: FbBitfield,
    transp: FbBitfield,
    nonstd: u32,
    activate: u32,
    height: u32,
    width: u32,
    accel_flags: u32,
    pixclock: u32,
    left_margin: u32,
    right_margin: u32,
    upper_margin: u32,
    lower_margin: u32,
    hsync_len: u32,
    vsync_len: u32,
    sync: u32,
    vmode: u32,
    rotate: u32,
    colorspace: u32,
    reserved: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FbFixScreenInfo {
    id: [u8; 16],
    smem_start: libc::c_ulong,
    smem_len: u32,
    fb_type: u32,
    type_aux: u32,
    visual: u32,
    xpanstep: u16,
    ypanstep: u16,
    ywrapstep: u16,
    line_length: u32,
    mmio_start: libc::c_ulong,
    mmio_len: u32,
    accel: u32,
    capabilities: u16,
    reserved: [u16; 2],
}

impl Default for FbFixScreenInfo {
    fn default() -> Self {
        Self {
            id: [0; 16],
            smem_start: 0,
            smem_len: 0,
            fb_type: 0,
            type_aux: 0,
            visual: 0,
            xpanstep: 0,
            ypanstep: 0,
            ywrapstep: 0,
            line_length: 0,
            mmio_start: 0,
            mmio_len: 0,
            accel: 0,
            capabilities: 0,
            reserved: [0; 2],
        }
    }
}

pub struct Framebuffer {
    file: std::fs::File,
    map: *mut u8,
    map_len: usize,
    staging: Vec<u8>,
    use_mmap: bool,
    pub width: u32,
    pub height: u32,
    stride: usize,
    bpp: u32,
    vinfo: FbVarScreenInfo,
}

impl Framebuffer {
    pub fn open() -> Result<Self, String> {
        let paths = ["/dev/graphics/fb0", "/dev/fb0"];
        let mut file_opt = None;
        for p in paths {
            if let Ok(f) = OpenOptions::new().read(true).write(true).open(p) {
                eprintln!("[fb] opened {}", p);
                file_opt = Some(f);
                break;
            }
        }
        let file = file_opt.ok_or_else(|| "Не найден /dev/graphics/fb0 или /dev/fb0".to_string())?;
        let fd = file.as_raw_fd();

        let mut vinfo = FbVarScreenInfo::default();
        let mut finfo = FbFixScreenInfo::default();
        unsafe {
            if libc::ioctl(fd, FBIOGET_VSCREENINFO as _, &mut vinfo) < 0 {
                return Err(format!("FBIOGET_VSCREENINFO failed: {}", std::io::Error::last_os_error()));
            }
            if libc::ioctl(fd, FBIOGET_FSCREENINFO as _, &mut finfo) < 0 {
                return Err(format!("FBIOGET_FSCREENINFO failed: {}", std::io::Error::last_os_error()));
            }
            let _ = libc::ioctl(fd, FBIOBLANK as _, 0 as libc::c_int);
        }

        // Light up begonia lm36273 backlight cleanly (`0 -> target` avoids skipped BL_ENABLE).
        if let Ok(max_s) = std::fs::read_to_string("/sys/class/leds/lcd-backlight/max_brightness") {
            if let Ok(max) = max_s.trim().parse::<u32>() {
                let target = ((max * 72) / 100).max(1);
                let _ = std::fs::write("/sys/class/leds/lcd-backlight/brightness", "0");
                let _ = std::fs::write("/sys/class/leds/lcd-backlight/brightness", target.to_string());
            }
        }

        let stride = finfo.line_length as usize;
        let frame_len = stride.saturating_mul(vinfo.yres as usize);
        let map_len = (finfo.smem_len as usize).max(frame_len);
        if frame_len == 0 || vinfo.xres == 0 || vinfo.yres == 0 {
            return Err("Некорректные параметры framebuffer".into());
        }

        eprintln!(
            "[fb] {}x{} bpp={} stride={} smem={} r={} g={} b={} a={}",
            vinfo.xres, vinfo.yres, vinfo.bits_per_pixel, stride, finfo.smem_len,
            vinfo.red.offset, vinfo.green.offset, vinfo.blue.offset, vinfo.transp.offset
        );

        let map = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                map_len,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                fd,
                0,
            )
        };
        let (ptr, use_mmap) = if map == libc::MAP_FAILED {
            eprintln!("[fb] mmap failed ({}), using pwrite fallback", std::io::Error::last_os_error());
            (std::ptr::null_mut(), false)
        } else {
            (map as *mut u8, true)
        };

        Ok(Self {
            file,
            map: ptr,
            map_len,
            staging: if use_mmap { Vec::new() } else { vec![0u8; frame_len] },
            use_mmap,
            width: vinfo.xres,
            height: vinfo.yres,
            stride,
            bpp: vinfo.bits_per_pixel,
            vinfo,
        })
    }

    pub fn present(&mut self, pixmap: &Pixmap) {
        let sw = pixmap.width();
        let sh = pixmap.height();
        let src = pixmap.data();
        let dw = self.width;
        let dh = self.height;

        let r_shift = self.vinfo.red.offset;
        let g_shift = self.vinfo.green.offset;
        let b_shift = self.vinfo.blue.offset;
        let a_shift = self.vinfo.transp.offset;
        let has_alpha = self.vinfo.transp.length > 0;

        let dst: &mut [u8] = if self.use_mmap {
            unsafe { std::slice::from_raw_parts_mut(self.map, self.map_len) }
        } else {
            &mut self.staging
        };

        for y in 0..dh {
            let sy = ((y as u64 * sh as u64) / dh as u64) as usize;
            let row_off = y as usize * self.stride;
            for x in 0..dw {
                let sx = ((x as u64 * sw as u64) / dw as u64) as usize;
                let si = (sy * sw as usize + sx) * 4;
                let r = src[si];
                let g = src[si + 1];
                let b = src[si + 2];

                match self.bpp {
                    32 => {
                        let di = row_off + x as usize * 4;
                        if di + 3 < dst.len() {
                            let val: u32 = ((r as u32) << r_shift)
                                | ((g as u32) << g_shift)
                                | ((b as u32) << b_shift)
                                | if has_alpha { 0xFFu32 << a_shift } else { 0 };
                            dst[di..di + 4].copy_from_slice(&val.to_ne_bytes());
                        }
                    }
                    16 => {
                        let di = row_off + x as usize * 2;
                        if di + 1 < dst.len() {
                            let rgb565: u16 = (((r as u16) & 0xF8) << 8)
                                | (((g as u16) & 0xFC) << 3)
                                | ((b as u16) >> 3);
                            dst[di..di + 2].copy_from_slice(&rgb565.to_ne_bytes());
                        }
                    }
                    _ => {}
                }
            }
        }

        if !self.use_mmap {
            if self.file.write_all_at(&self.staging, 0).is_err() {
                let _ = self.file.flush();
            }
        }

        unsafe {
            let _ = libc::ioctl(self.file.as_raw_fd(), FBIOPAN_DISPLAY as _, &self.vinfo);
        }
    }
}

impl Drop for Framebuffer {
    fn drop(&mut self) {
        if self.use_mmap && !self.map.is_null() && self.map_len > 0 {
            unsafe {
                libc::munmap(self.map as *mut libc::c_void, self.map_len);
            }
        }
    }
}
