//! Pet window: sizing around the sprite, click-through for transparent pixels,
//! peek-a-boo, and the secondary windows (settings, detached chat).

use crate::state::{AppState, state};
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder,
};

pub const PET: &str = "pet";
pub const SETTINGS: &str = "settings";

/// Chat box mode: Hina perches on top of a messenger-style box (default size).
const CHAT_W: f64 = 380.0;
const CHAT_H: f64 = 660.0;
const CHAT_MIN: (f64, f64) = (300.0, 460.0);

/// Space above the sprite for the speech bubble / cards.
const HEADROOM: f64 = 240.0;

/// Logical window size for a sprite height.
pub fn layout(size: u32) -> (f64, f64) {
    let s = size as f64;
    ((s * 0.95).max(380.0), s + HEADROOM)
}

pub fn pet(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(PET)
}

/// Geometry last requested by `apply_size`. Window size and position reported by the
/// toolkit only update once the window manager confirms a change, so during a quick
/// series of resizes (mouse wheel) they lag behind and the anchor would drift.
type Geometry = (PhysicalPosition<i32>, PhysicalSize<u32>, Instant);
static LAST_GEOMETRY: Mutex<Option<Geometry>> = Mutex::new(None);

/// Requests within this window build on the last requested geometry instead of the reported one.
const GEOMETRY_TRUST: Duration = Duration::from_millis(1500);

/// Forget the remembered geometry (the window was moved some other way).
pub fn forget_geometry() {
    *LAST_GEOMETRY.lock().unwrap() = None;
}

/// Resize the pet window keeping Hina's feet (bottom-centre) where they are.
pub fn apply_size(win: &WebviewWindow, size: u32, keep_anchor: bool) -> tauri::Result<()> {
    let scale = win.scale_factor()?;
    let (lw, lh) = layout(size);
    let new = LogicalSize::new(lw, lh).to_physical::<u32>(scale);
    let mut last = LAST_GEOMETRY.lock().unwrap();
    if keep_anchor {
        let (pos, old) = match *last {
            Some((p, s, at)) if at.elapsed() < GEOMETRY_TRUST => (p, s),
            _ => (win.outer_position()?, win.outer_size()?),
        };
        let cx = pos.x + old.width as i32 / 2;
        let bottom = pos.y + old.height as i32;
        let next = PhysicalPosition::new(cx - new.width as i32 / 2, bottom - new.height as i32);
        move_resize(win, next, new, scale, false)?;
        *last = Some((next, new, Instant::now()));
    } else {
        win.set_size(PhysicalSize::new(new.width, new.height))?;
        *last = None;
    }
    Ok(())
}

/// Counts `move_resize` calls, so only the last one of a series locks the size again.
#[cfg(target_os = "linux")]
static RESIZE_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Move and resize together, so the window never shows the new size at the old place.
/// `resizable` is whether the user may resize it by its edges afterwards (chat box only).
#[cfg(target_os = "linux")]
fn move_resize(
    win: &WebviewWindow,
    pos: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    scale: f64,
    resizable: bool,
) -> tauri::Result<()> {
    // A GTK window that isn't resizable tells the window manager its size is fixed, so a
    // new size and position arrive as separate steps (Hina jumps, or the old frame crops
    // her). Unlock it, move and resize in one request, then lock it again.
    let l = |v: f64| (v / scale).round() as i32;
    let (x, y, w, h) = (l(pos.x as f64), l(pos.y as f64), l(size.width as f64), l(size.height as f64));
    let generation = RESIZE_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let handle = win.clone();
    win.run_on_main_thread(move || {
        use gtk::prelude::*;
        let Ok(gw) = handle.gtk_window() else { return };
        gw.set_resizable(true);
        // A GTK window that isn't resizable falls back to its size request (or its default
        // size) once locked, so the request must be the new size: otherwise a small window
        // (the hide icon) springs back to a bigger one. A resizable window has none.
        if resizable {
            gw.set_size_request(-1, -1);
        } else {
            gw.set_size_request(w, h);
        }
        if let Some(gdk) = gw.window() {
            gdk.move_resize(x, y, w, h);
        }
        gw.resize(w, h); // keep GTK's own idea of the size in step
        if !resizable {
            // Lock once the resizing has stopped (a turning mouse wheel resizes many times),
            // and only if the chat box, which wants edge resizing, wasn't opened meanwhile.
            gtk::glib::timeout_add_local_once(Duration::from_millis(600), move || {
                if RESIZE_GENERATION.load(Ordering::SeqCst) == generation
                    && !state(handle.app_handle()).chat_open.load(Ordering::SeqCst)
                {
                    gw.set_resizable(false);
                }
            });
        }
    })
}

#[cfg(not(target_os = "linux"))]
fn move_resize(
    win: &WebviewWindow,
    pos: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    _scale: f64,
    resizable: bool,
) -> tauri::Result<()> {
    win.set_resizable(resizable)?;
    win.set_size(size)?;
    win.set_position(pos)
}

/// Initial placement: saved position if still on a monitor, else bottom-right of the primary.
pub fn place_initially(app: &AppHandle, win: &WebviewWindow) -> tauri::Result<()> {
    let s = state(app).settings();
    apply_size(win, s.size, false)?;
    let size = win.outer_size()?;
    let monitors = win.available_monitors()?;
    if let Some((x, y)) = s.position {
        let visible = monitors.iter().any(|m| {
            let (mp, ms) = (m.position(), m.size());
            x + 50 >= mp.x && x + 50 < mp.x + ms.width as i32 && y + 50 >= mp.y && y + 50 < mp.y + ms.height as i32
        });
        if visible {
            return win.set_position(PhysicalPosition::new(x, y));
        }
    }
    if let Some(m) = win.primary_monitor()? {
        let wa = m.work_area();
        win.set_position(PhysicalPosition::new(
            wa.position.x + wa.size.width as i32 - size.width as i32 - 40,
            wa.position.y + wa.size.height as i32 - size.height as i32,
        ))?;
    }
    Ok(())
}

/// Poll the cursor and let clicks through wherever the pet window has no UI.
/// (Linux/X11 has no per-pixel hit testing for transparent windows.)
pub fn spawn_click_through(app: AppHandle) {
    std::thread::spawn(move || {
        let mut ignoring: Option<bool> = None;
        // Whether the cursor is over the hide-mode icon, as last told to the pet window.
        let mut icon_hover: Option<bool> = None;
        let mut tick: u32 = 0;
        loop {
            std::thread::sleep(Duration::from_millis(40));
            tick = tick.wrapping_add(1);
            let Some(win) = pet(&app) else { continue };
            if !win.is_visible().unwrap_or(false) {
                continue;
            }
            // Some window managers drop "above" after focus or workspace changes: re-assert it.
            if tick.is_multiple_of(50) {
                let _ = win.set_always_on_top(true);
            }
            // Never let clicks through mid-drag, or the release would be lost.
            if app.state::<AppState>().dragging.load(Ordering::SeqCst) {
                if ignoring != Some(false) && win.set_ignore_cursor_events(false).is_ok() {
                    ignoring = Some(false);
                }
                continue;
            }
            let (Ok(cursor), Ok(pos), Ok(scale)) = (app.cursor_position(), win.outer_position(), win.scale_factor())
            else {
                continue;
            };
            let lx = (cursor.x - pos.x as f64) / scale;
            let ly = (cursor.y - pos.y as f64) / scale;
            let hit = app
                .state::<AppState>()
                .hit_rects
                .lock()
                .unwrap()
                .iter()
                .any(|[x, y, w, h]| lx >= *x && lx <= x + w && ly >= *y && ly <= y + h);
            // The pet window shows the icon fully opaque under the cursor. CSS :hover can't be used:
            // WebKitGTK misses the pointer leaving after a native menu grabbed it (right-click →
            // Settings), so the icon stayed opaque and the opacity setting seemed to do nothing.
            let over_icon = hit && app.state::<AppState>().peeking.load(Ordering::SeqCst);
            if icon_hover != Some(over_icon) && win.emit("pet://icon-hover", over_icon).is_ok() {
                icon_hover = Some(over_icon);
            }
            let want_ignore = !hit;
            if ignoring != Some(want_ignore) && win.set_ignore_cursor_events(want_ignore).is_ok() {
                ignoring = Some(want_ignore);
            }
        }
    });
}

/// Gap between the hide-mode icon and the screen edge (logical px).
const HIDE_MARGIN: f64 = 12.0;

/// Top-left corner for a `w`×`h` window in a corner of the work area.
pub fn corner_position(corner: &str, area: (i32, i32, u32, u32), w: u32, h: u32, margin: i32) -> (i32, i32) {
    let (ax, ay, aw, ah) = area;
    let left = ax + margin;
    let right = ax + aw as i32 - w as i32 - margin;
    let top = ay + margin;
    let bottom = ay + ah as i32 - h as i32 - margin;
    match corner {
        "top-left" => (left, top),
        "top-right" => (right, top),
        "bottom-left" => (left, bottom),
        _ => (right, bottom),
    }
}

/// Hide mode: shrink the pet window to a small icon in the chosen corner.
pub fn enter_peek(app: &AppHandle) -> tauri::Result<()> {
    let st = state(app);
    let Some(win) = pet(app) else { return Ok(()) };
    if st.chat_open.load(Ordering::SeqCst) {
        set_chat_open(app, false)?;
    }
    if st.peeking.swap(true, Ordering::SeqCst) {
        return place_hide_icon(app);
    }
    let pos = win.outer_position()?;
    *st.pre_peek.lock().unwrap() = Some((pos.x, pos.y));
    remember_hidden(app, true);
    let _ = app.emit("pet://peek", true);
    place_hide_icon(app)
}

/// Size and place the hide-mode icon from the settings (also after they change).
pub fn place_hide_icon(app: &AppHandle) -> tauri::Result<()> {
    let st = state(app);
    let Some(win) = pet(app) else { return Ok(()) };
    if !st.peeking.load(Ordering::SeqCst) {
        return Ok(());
    }
    let s = st.settings();
    let scale = win.scale_factor()?;
    forget_geometry();
    let _ = win.set_min_size(None::<LogicalSize<f64>>);
    let side = LogicalSize::new(s.hide_icon_size as f64, s.hide_icon_size as f64).to_physical::<u32>(scale);
    let mut pos = win.outer_position()?;
    if let Some(m) = win.current_monitor()? {
        let wa = m.work_area();
        let area = (wa.position.x, wa.position.y, wa.size.width, wa.size.height);
        let (x, y) = corner_position(&s.hide_corner, area, side.width, side.height, (HIDE_MARGIN * scale).round() as i32);
        pos = PhysicalPosition::new(x, y);
    }
    // A plain set_size is ignored while the window isn't resizable (GTK).
    move_resize(&win, pos, side, scale, false)
}

pub fn exit_peek(app: &AppHandle) -> tauri::Result<()> {
    let st = state(app);
    // Coming out on purpose: an open chat no longer goes back to the icon when closed.
    *st.chat_from_peek.lock().unwrap() = None;
    if !st.peeking.swap(false, Ordering::SeqCst) {
        return Ok(());
    }
    if let Some(win) = pet(app) {
        let scale = win.scale_factor()?;
        let (lw, lh) = layout(st.settings().size);
        let size = LogicalSize::new(lw, lh).to_physical::<u32>(scale);
        let pos = match st.pre_peek.lock().unwrap().take() {
            Some((x, y)) => PhysicalPosition::new(x, y),
            None => win.outer_position()?,
        };
        move_resize(&win, pos, size, scale, false)?;
        // The window manager reports the new geometry later; remember it for set_chat_open.
        *LAST_GEOMETRY.lock().unwrap() = Some((pos, size, Instant::now()));
    }
    remember_hidden(app, false);
    let _ = app.emit("pet://peek", false);
    Ok(())
}

/// Save whether Hina is hiding, so she starts the same way next time.
fn remember_hidden(app: &AppHandle, on: bool) {
    let st = state(app);
    if st.settings().hidden != on {
        let _ = st.update_settings(app, |s| {
            s.hidden = on;
            Ok(())
        });
    }
}

pub fn show_pet(app: &AppHandle) {
    if let Some(w) = pet(app) {
        let _ = w.unminimize();
    }
    if let Some(w) = pet(app) {
        let _ = w.show();
        let _ = w.set_always_on_top(true);
    }
    let _ = exit_peek(app);
}

pub fn open_settings(app: &AppHandle, tab: Option<&str>) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window(SETTINGS) {
        if let Some(tab) = tab {
            let _ = w.emit("settings://tab", tab);
        }
        w.show()?;
        return w.set_focus();
    }
    let url = format!("index.html#{}", tab.unwrap_or("general"));
    WebviewWindowBuilder::new(app, SETTINGS, WebviewUrl::App(url.into()))
        .title("Hina — Settings")
        .inner_size(760.0, 600.0)
        .min_inner_size(560.0, 420.0)
        // Its own blue title bar and rounded corners (drawn by the page).
        .decorations(false)
        .transparent(true)
        .build()?;
    Ok(())
}

/// Switch the pet window between pet mode and chat-box mode, keeping the
/// bottom-centre in place and the window inside the monitor's work area.
pub fn set_chat_open(app: &AppHandle, open: bool) -> tauri::Result<()> {
    let st = state(app);
    let Some(win) = pet(app) else { return Ok(()) };
    // Opened from the hide icon: the box appears next to the icon, not where she stood before.
    let mut icon = None;
    if open && st.peeking.load(Ordering::SeqCst) {
        let before = *st.pre_peek.lock().unwrap();
        icon = win.outer_position().ok().zip(win.outer_size().ok());
        *st.icon_pos.lock().unwrap() = icon.map(|(p, _)| (p.x, p.y));
        let _ = exit_peek(app);
        *st.chat_from_peek.lock().unwrap() = Some(before);
    }
    if !open && st.chat_open.load(Ordering::SeqCst) {
        let from_peek = st.chat_from_peek.lock().unwrap().take();
        if let Some(before) = from_peek {
            // Opened from the hide icon: shrink straight back to the icon.
            st.chat_open.store(false, Ordering::SeqCst);
            let _ = win.set_min_size(None::<LogicalSize<f64>>);
            let _ = app.emit("pet://chat-open", false);
            enter_peek(app)?;
            *st.pre_peek.lock().unwrap() = before;
            // Back where the icon was (she may have been dragged out of her corner).
            if let Some((x, y)) = st.icon_pos.lock().unwrap().take() {
                let _ = win.set_position(PhysicalPosition::new(x, y));
            }
            return Ok(());
        }
    }
    st.chat_open.store(open, Ordering::SeqCst);
    let scale = win.scale_factor()?;
    let s = st.settings();
    let (lw, lh) = if open { s.chat_size.unwrap_or((CHAT_W, CHAT_H)) } else { layout(s.size) };
    let _ = win.set_min_size(open.then(|| LogicalSize::new(CHAT_MIN.0, CHAT_MIN.1)));
    let new = LogicalSize::new(lw, lh).to_physical::<u32>(scale);
    let (pos, old) = match (icon, *LAST_GEOMETRY.lock().unwrap()) {
        (Some(icon), _) => icon,
        (None, Some((p, s, at))) if at.elapsed() < GEOMETRY_TRUST => (p, s),
        _ => (win.outer_position()?, win.outer_size()?),
    };
    let cx = pos.x + old.width as i32 / 2;
    let bottom = pos.y + old.height as i32;
    let mut x = cx - new.width as i32 / 2;
    let mut y = bottom - new.height as i32;
    if let Some(m) = win.current_monitor()? {
        let wa = m.work_area();
        x = x.clamp(wa.position.x, wa.position.x + (wa.size.width as i32 - new.width as i32).max(0));
        y = y.clamp(wa.position.y, wa.position.y + (wa.size.height as i32 - new.height as i32).max(0));
    }
    // Only the chat box can be resized (by its edges).
    move_resize(&win, PhysicalPosition::new(x, y), new, scale, open)?;
    forget_geometry();
    if open {
        let _ = win.set_focus();
    }
    let _ = app.emit("pet://chat-open", open);
    Ok(())
}

/// Move the pet window with the cursor until `drag_end`. Done here rather than
/// with the window manager's drag, which on X11 can swallow the button release
/// and make the next drag stutter.
pub fn drag_start(app: &AppHandle) {
    let st = state(app);
    if st.dragging.swap(true, Ordering::SeqCst) {
        return;
    }
    forget_geometry();
    let app = app.clone();
    std::thread::spawn(move || {
        let st = app.state::<AppState>();
        let (Some(win), Ok(cursor)) = (pet(&app), app.cursor_position()) else {
            st.dragging.store(false, Ordering::SeqCst);
            return;
        };
        let Ok(start) = win.outer_position() else {
            st.dragging.store(false, Ordering::SeqCst);
            return;
        };
        let started = std::time::Instant::now();
        let mut last = (start.x, start.y);
        while st.dragging.load(Ordering::SeqCst) && started.elapsed() < Duration::from_secs(120) {
            if let Ok(c) = app.cursor_position() {
                let next = (start.x + (c.x - cursor.x).round() as i32, start.y + (c.y - cursor.y).round() as i32);
                if next != last && win.set_position(PhysicalPosition::new(next.0, next.1)).is_ok() {
                    last = next;
                }
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        st.dragging.store(false, Ordering::SeqCst);
    });
}

pub fn drag_end(app: &AppHandle) {
    state(app).dragging.store(false, Ordering::SeqCst);
}

#[cfg(test)]
mod hide_tests {
    use super::corner_position;

    #[test]
    fn icon_goes_in_the_chosen_corner() {
        let area = (0, 30, 1920, 1050); // a top panel of 30 px
        assert_eq!(corner_position("bottom-right", area, 64, 64, 12), (1844, 1004));
        assert_eq!(corner_position("top-left", area, 64, 64, 12), (12, 42));
        assert_eq!(corner_position("top-right", area, 64, 64, 12), (1844, 42));
        assert_eq!(corner_position("bottom-left", area, 64, 64, 12), (12, 1004));
        assert_eq!(corner_position("nonsense", area, 64, 64, 12), (1844, 1004));
    }
}
