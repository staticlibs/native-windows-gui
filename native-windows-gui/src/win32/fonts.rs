/*!
Decides when a font can be deleted.

A window does not own the font it draws its text with, so deleting the font too early changes the text to the system font.
Dropping a `Font` right after it was passed to a control is common and always worked, because fonts were never deleted.
So NWG remembers which window uses which font, and deletes a dropped font once its last window is gone.
*/
use winapi::shared::windef::{HFONT, HWND};
use std::collections::HashMap;
use std::sync::Mutex;

struct FontUsage {
    /// The font of each window. Destroyed windows are removed from time to time.
    windows: Option<HashMap<usize, usize>>,

    /// Number of windows that triggers the next cleanup
    cleanup_at: usize,

    /// Fonts that were still in use when their owner was dropped
    orphans: Vec<usize>
}

const MIN_CLEANUP: usize = 128;

static USAGE: Mutex<FontUsage> = Mutex::new(FontUsage { windows: None, cleanup_at: MIN_CLEANUP, orphans: Vec::new() });

impl FontUsage {

    fn cleanup(&mut self) {
        use winapi::um::winuser::IsWindow;

        let windows = self.windows.get_or_insert_with(HashMap::new);
        windows.retain(|&hwnd, _| unsafe { IsWindow(hwnd as HWND) != 0 });
        self.cleanup_at = (windows.len() * 2).max(MIN_CLEANUP);

        self.orphans.retain(|&font| {
            let used = windows.values().any(|&f| f == font);
            if !used {
                super::resources_helper::destroy_obj(font as _);
            }
            used
        });
    }

}

/// Must be called every time NWG changes the font of a window
pub fn font_assigned(hwnd: HWND, font: HFONT) {
    let mut usage = USAGE.lock().unwrap_or_else(|e| e.into_inner());

    let windows = usage.windows.get_or_insert_with(HashMap::new);
    if font.is_null() {
        windows.remove(&(hwnd as usize));
    } else {
        windows.insert(hwnd as usize, font as usize);
    }

    if windows.len() > usage.cleanup_at {
        usage.cleanup();
    }
}

/// Delete the font, now or when the last window that uses it is gone
pub fn font_dropped(font: HFONT) {
    let mut usage = USAGE.lock().unwrap_or_else(|e| e.into_inner());
    usage.orphans.push(font as usize);
    usage.cleanup();
}
