use crate::ocr;
use crate::state::{Roi, SharedState};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc::Sender;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, IsIconic,
    IsWindowVisible,
};
use windows_capture::capture::{Context, GraphicsCaptureApiHandler};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};

const CAPTURE_INTERVAL: Duration = Duration::from_millis(100); // ~10 FPS
const PIXEL_DIFF_THRESHOLD: f64 = 4.5; // Mean abs diff per channel (0..255)

pub struct CaptureFlags {
    pub state: Arc<SharedState>,
    pub tx: Sender<String>,
}

pub struct SubtitleCaptureHandler {
    state: Arc<SharedState>,
    tx: Sender<String>,
    last_tick: Instant,
    prev_crop: Vec<u8>,
    pending_crop: Option<(Vec<u8>, u32, u32, Instant)>,
    last_stable_crop: Vec<u8>,
}

impl GraphicsCaptureApiHandler for SubtitleCaptureHandler {
    type Flags = CaptureFlags;
    type Error = Box<dyn std::error::Error + Send + Sync>;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        Ok(Self {
            state: ctx.flags.state,
            tx: ctx.flags.tx,
            last_tick: Instant::now() - CAPTURE_INTERVAL,
            prev_crop: Vec::new(),
            pending_crop: None,
            last_stable_crop: Vec::new(),
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        _capture_control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        if !self.state.is_running() || self.last_tick.elapsed() < CAPTURE_INTERVAL {
            return Ok(());
        }
        self.last_tick = Instant::now();

        let (roi, source_lang, stability_ms, target_window) = {
            let cfg = self.state.config.lock().unwrap();
            (
                cfg.roi,
                cfg.source_lang.clone(),
                cfg.stability_ms.max(80),
                cfg.target_window.clone(),
            )
        };

        // If locked to a specific game window, drop all frames when user Alt-Tabs away
        if !target_window.trim().is_empty() && !is_target_window_active(&target_window) {
            self.prev_crop.clear();
            self.pending_crop = None;
            return Ok(());
        }

        let Some(roi) = roi else {
            return Ok(());
        };

        let mut buffer = frame.buffer()?;
        let frame_w = buffer.width();
        let frame_h = buffer.height();
        let raw = buffer.as_raw_buffer();

        let Some((cropped, cw, ch)) = crop_rgba(raw, frame_w, frame_h, roi) else {
            return Ok(());
        };

        // Trigger immediately on first frame / resume, or when pixels change
        if self.prev_crop.is_empty()
            || (self.prev_crop.len() == cropped.len()
                && mean_abs_diff(&self.prev_crop, &cropped) > PIXEL_DIFF_THRESHOLD)
        {
            self.pending_crop = Some((cropped.clone(), cw, ch, Instant::now()));
            self.prev_crop = cropped;
            return Ok(());
        }

        self.prev_crop = cropped.clone();

        // Wait until frame stays stable for stability_ms (handles Ren'Py typewriter effect)
        if let Some((stable_buf, sw, sh, changed_at)) = &self.pending_crop {
            if changed_at.elapsed() >= Duration::from_millis(stability_ms) {
                let buf = stable_buf.clone();
                let w = *sw;
                let h = *sh;
                self.pending_crop = None;

                if self.last_stable_crop.len() == buf.len()
                    && mean_abs_diff(&self.last_stable_crop, &buf) < PIXEL_DIFF_THRESHOLD
                {
                    return Ok(());
                }
                self.last_stable_crop = buf.clone();

                if let Ok(text) = ocr::recognize_rgba(&buf, w, h, &source_lang) {
                    if !text.is_empty() {
                        // Drop Over Queue: never block capture thread
                        let _ = self.tx.try_send(text);
                    }
                }
            }
        }

        Ok(())
    }
}

pub fn list_visible_windows() -> Vec<String> {
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        if IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool() {
            let len = GetWindowTextLengthW(hwnd);
            if len > 0 {
                let mut buf = vec![0u16; (len + 1) as usize];
                let copied = GetWindowTextW(hwnd, &mut buf);
                if copied > 0 {
                    let title = String::from_utf16_lossy(&buf[..copied as usize]);
                    let trimmed = title.trim();
                    if !trimmed.is_empty()
                        && trimmed != "WaveTranslate"
                        && !trimmed.starts_with("WaveTranslate")
                        && trimmed != "Subtitle Overlay"
                        && trimmed != "Program Manager"
                    {
                        let list = &mut *(lparam.0 as *mut Vec<String>);
                        if !list.iter().any(|t| t == trimmed) {
                            list.push(trimmed.to_string());
                        }
                    }
                }
            }
        }
        BOOL(1)
    }

    let mut titles: Vec<String> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut titles as *mut Vec<String> as isize));
    }
    titles.sort();
    titles
}

fn is_target_window_active(target: &str) -> bool {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() || IsIconic(hwnd).as_bool() {
            return false;
        }
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return false;
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, &mut buf);
        if copied <= 0 {
            return false;
        }
        let title = String::from_utf16_lossy(&buf[..copied as usize]);
        let title_lower = title.trim().to_lowercase();
        let target_lower = target.trim().to_lowercase();
        title_lower == target_lower || title_lower.contains(&target_lower)
    }
}

pub fn spawn_capture_thread(state: Arc<SharedState>, tx: Sender<String>) {
    std::thread::spawn(move || {
        let Ok(primary_monitor) = Monitor::primary() else {
            eprintln!("Failed to find primary monitor");
            return;
        };

        let settings = Settings::new(
            primary_monitor,
            CursorCaptureSettings::WithoutCursor,
            DrawBorderSettings::WithoutBorder,
            SecondaryWindowSettings::Default,
            MinimumUpdateIntervalSettings::Custom(CAPTURE_INTERVAL),
            DirtyRegionSettings::Default,
            ColorFormat::Rgba8,
            CaptureFlags { state, tx },
        );

        if let Err(err) = SubtitleCaptureHandler::start(settings) {
            eprintln!("Capture loop exited with error: {err}");
        }
    });
}

fn crop_rgba(src: &[u8], src_w: u32, src_h: u32, roi: Roi) -> Option<(Vec<u8>, u32, u32)> {
    if roi.x >= src_w || roi.y >= src_h || roi.width == 0 || roi.height == 0 {
        return None;
    }
    let cw = roi.width.min(src_w - roi.x);
    let ch = roi.height.min(src_h - roi.y);
    let stride = (src_w * 4) as usize;
    let row_bytes = (cw * 4) as usize;

    let mut out = Vec::with_capacity(row_bytes * ch as usize);
    for row in 0..ch {
        let start = ((roi.y + row) as usize) * stride + (roi.x as usize) * 4;
        let end = start + row_bytes;
        if end > src.len() {
            return None;
        }
        out.extend_from_slice(&src[start..end]);
    }
    Some((out, cw, ch))
}

fn mean_abs_diff(a: &[u8], b: &[u8]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return 255.0;
    }
    // Sample every 4th byte (skip alpha) with step 2 pixels for speed
    let mut sum: u64 = 0;
    let mut count: u64 = 0;
    let mut i = 0;
    while i + 3 < a.len() {
        sum += a[i].abs_diff(b[i]) as u64;
        sum += a[i + 1].abs_diff(b[i + 1]) as u64;
        sum += a[i + 2].abs_diff(b[i + 2]) as u64;
        count += 3;
        i += 8;
    }
    if count == 0 {
        0.0
    } else {
        sum as f64 / count as f64
    }
}
