mod grid_layout;

#[cfg(feature = "flexbox")]
mod flexbox_layout;

#[cfg(feature = "dynamic_layout")]
mod dyn_layout;

pub use self::grid_layout::{GridLayout, GridLayoutInner, GridLayoutBuilder, GridLayoutItem};

#[cfg(feature = "flexbox")]
pub use self::flexbox_layout::{FlexboxLayout, FlexboxLayoutBuilder, FlexboxLayoutItem, FlexboxLayoutChild, FlexboxLayoutChildrenMut, FlexboxLayoutChildren};

#[cfg(feature = "dynamic_layout")]
pub use self::dyn_layout::{DynLayout, DynLayoutInner, DynLayoutBuilder, DynLayoutItem };

use crate::controls::ControlHandle;
use crate::win32::window::{RawEventHandler, bind_raw_event_handler_inner};
use crate::win32::window_helper as wh;
use winapi::shared::windef::HWND;
use std::ptr;

/// Computed position of a control, in logical pixels
struct ControlPosition {
    control: HWND,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

/**
    Move the controls and order them for the tab navigation.

    Moving a control calls its event handlers and they may use the layout. So the layouts compute all the positions first,
    and must not be borrowed when this function is called.
*/
fn apply_positions(positions: &[ControlPosition]) {
    // Moves everything at once to prevent rendering artefacts.
    // This fails if the layout is too large, if a control was destroyed or if the controls do not have the same parent
    if apply_positions_deferred(positions).is_ok() {
        return;
    }

    let mut last_handle = None;
    for p in positions {
        unsafe {
            wh::set_window_position(p.control, p.x, p.y);
            wh::set_window_size(p.control, p.width as u32, p.height as u32, false);
            wh::set_window_after(p.control, last_handle);
        }
        last_handle = Some(p.control);
    }
}

fn apply_positions_deferred(positions: &[ControlPosition]) -> Result<(), &'static str> {
    let mut positioner = wh::DeferredWindowPositioner::new(positions.len() as i32)?;
    let mut last_handle = ptr::null_mut();
    for p in positions {
        positioner.defer_pos(p.control, last_handle, p.x, p.y, p.width, p.height)?;
        last_handle = p.control;
    }

    positioner.end();

    Ok(())
}

/**
    Call `resize` with the new logical size of the window every time it changes.
    More than one layout can be bound to the same window.
*/
fn bind_layout<F>(base: HWND, resize: F) -> RawEventHandler
    where F: Fn(u32, u32) -> () + 'static
{
    use winapi::um::winuser::WM_SIZE;
    use winapi::shared::minwindef::{HIWORD, LOWORD};
    use std::sync::atomic::{AtomicUsize, Ordering};

    // Ids up to 0xFFFF are reserved by NWG. The lower ones are used by the controls.
    const FIRST_ID: usize = 0x9000;
    const ID_COUNT: usize = 0x7000;
    static LAYOUT_ID: AtomicUsize = AtomicUsize::new(0);

    let base_handle = ControlHandle::Hwnd(base);
    let handler_id = loop {
        let id = FIRST_ID + LAYOUT_ID.fetch_add(1, Ordering::SeqCst) % ID_COUNT;
        if !crate::win32::window::has_raw_handler(&base_handle, id) {
            break id;
        }
    };

    let cb = move |_h, msg, _w, l| {
        if msg == WM_SIZE {
            let size = l as u32;
            let (width, height) = (LOWORD(size) as i32, HIWORD(size) as i32);
            let (w, h) = unsafe { crate::win32::high_dpi::physical_to_logical(width, height) };
            resize(w as u32, h as u32);
        }
        None
    };

    bind_raw_event_handler_inner(&base_handle, handler_id, cb).expect("The id of the layout handler was just checked")
}
