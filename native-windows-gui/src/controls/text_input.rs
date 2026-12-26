use winapi::shared::{
    windef::{HBRUSH, HDC, HWND, POINT, RECT},
    minwindef::{UINT, WPARAM, LPARAM}
};
use winapi::um::{
    winuser::{WS_VISIBLE, WS_DISABLED, ES_NUMBER, ES_LEFT, ES_CENTER, ES_RIGHT, WS_TABSTOP, ES_AUTOHSCROLL},
    wingdi::DeleteObject,
};
use crate::win32::window_helper as wh; 
use crate::win32::high_dpi;
use crate::win32::base_helper::{check_hwnd, from_utf16, to_utf16};
use crate::{Font, NwgError, HTextAlign, RawEventHandler};
use super::{ControlBase, ControlHandle};
use std::cell::RefCell;
use std::ops::Range;
use std::{char, mem};

const NOT_BOUND: &'static str = "TextInput is not yet bound to a winapi object";
const BAD_HANDLE: &'static str = "INTERNAL ERROR: TextInput handle is not HWND!";


bitflags! {
    /**
        The text input flags

        * VISIBLE:     The text input is immediatly visible after creation
        * DISABLED:    The text input cannot be interacted with by the user. It also has a grayed out look.
        * NUMBER:      The text input only accepts number
        * AUTO_SCROLL: The text input automatically scrolls text to the right by 10 characters when the user types a character 
                       at the end of the line. When the user presses the ENTER key, the control scrolls all text back to position zero.
        * TAB_STOP:    The text input can be selected using tab navigation
    */
    pub struct TextInputFlags: u32 {
        const VISIBLE = WS_VISIBLE;
        const DISABLED = WS_DISABLED;
        const NUMBER = ES_NUMBER;
        const AUTO_SCROLL = ES_AUTOHSCROLL;
        const TAB_STOP = WS_TABSTOP;
    }
}

/** 
An edit control is a rectangular control window to permit the user to enter and edit text by typing on the keyboard
This control only allow a single line input. For block of text, use `TextBox`.
Winapi documentation: https://docs.microsoft.com/en-us/windows/win32/controls/about-edit-controls#text-and-input-styles

TextInput is not behind any features.

**Builder parameters:**
  * `parent`:           **Required.** The text input parent container.
  * `text`:             The text input text.
  * `size`:             The text input size.
  * `position`:         The text input position.
  * `flags`:            A combination of the TextInputFlags values.
  * `ex_flags`:         A combination of win32 window extended flags. Unlike `flags`, ex_flags must be used straight from winapi
  * `font`:             The font used for the text input text
  * `limit`:            The maximum number of character that can be inserted in the control
  * `readonly`:         If the text input should allow user input or not
  * `password`:         The password character. If set to None, the textinput is a regular control.
  * `align`:            The alignment of the text in the text input
  * `background_color`: The color of the textinput top and bottom padding. This is not the white background under the text.
  * `focus`:            The control receive focus after being created

**Control events:**
  * `OnTextInput`: When a TextInput value is changed
  * `MousePress(_)`: Generic mouse press events on the button
  * `OnMouseMove`: Generic mouse mouse event
  * `OnMouseWheel`: Generic mouse wheel event

```rust
use native_windows_gui as nwg;
fn build_box(tbox: &mut nwg::TextInput, window: &nwg::Window, font: &nwg::Font) {
    nwg::TextInput::builder()
        .text("Hello")
        .font(Some(font))
        .parent(window)
        .build(tbox);
}
```
*/
#[derive(Default)]
pub struct TextInput {
    pub handle: ControlHandle,
    background_brush: Option<HBRUSH>,
    handler0: RefCell<Option<RawEventHandler>>,
}

impl TextInput {

    pub fn builder<'a>() -> TextInputBuilder<'a> {
        TextInputBuilder {
            text: "",
            placeholder_text: None,
            size: (100, 25),
            position: (0, 0),
            flags: None,
            ex_flags: 0,
            limit: 0,
            password: None,
            align: HTextAlign::Left,
            readonly: false,
            focus: false,
            font: None,
            parent: None,
            background_color: None,
        }
    }

    /// Return the font of the control
    pub fn font(&self) -> Option<Font> {
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        let font_handle = wh::get_window_font(handle);
        if font_handle.is_null() {
            None
        } else {
            Some(Font { handle: font_handle, owned: false })
        }
    }

    /// Set the font of the control
    pub fn set_font(&self, font: Option<&Font>) {
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        unsafe { wh::set_window_font(handle, font.map(|f| f.handle), true); }
    }

    /// Return the password character displayed by the text input. If the input is not a password, return None.
    pub fn password_char(&self) -> Option<char> {
        use winapi::um::winuser::EM_GETPASSWORDCHAR;

        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);

        let raw_char = wh::send_message(handle, EM_GETPASSWORDCHAR as u32, 0, 0) as u32;
        match raw_char {
            0 => None,
            v => char::from_u32(v)
        }
    }

    /// Set or Remove the password character displayed by the text input.
    /// If the input is not a password all character are re-rendered with the new character
    pub fn set_password_char(&self, c: Option<char>) {
        use winapi::um::winuser::{InvalidateRect, EM_SETPASSWORDCHAR};

        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        wh::send_message(handle, EM_SETPASSWORDCHAR as u32, c.map(|c| c as usize).unwrap_or(0), 0);

        // The control needs to be manually refreshed
        unsafe { InvalidateRect(handle, ::std::ptr::null(), 1); }
    }

    /// Return the number of maximum character allowed in this text input
    pub fn limit(&self) -> u32 {
        use winapi::um::winuser::EM_GETLIMITTEXT;

        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        wh::send_message(handle, EM_GETLIMITTEXT as u32, 0, 0) as u32
    }

    /// Set the number of maximum character allowed in this text input
    /// If `limit` is 0, the text length is set to 0x7FFFFFFE characters 
    pub fn set_limit(&self, limit: usize) {
        use winapi::um::winuser::EM_SETLIMITTEXT;

        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        wh::send_message(handle, EM_SETLIMITTEXT as u32, limit, 0);
    }

    /// Check if the content of the text input was modified after it's creation
    pub fn modified(&self) -> bool {
        use winapi::um::winuser::EM_GETMODIFY;

        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        wh::send_message(handle, EM_GETMODIFY as u32, 0, 0) != 0
    }

    /// Manually set modified flag of the text input
    pub fn set_modified(&self, e: bool) {
        use winapi::um::winuser::EM_SETMODIFY;
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        wh::send_message(handle, EM_SETMODIFY as u32, e as usize, 0);
    }

    /// Undo the last action by the user in the control
    pub fn undo(&self) {
        use winapi::um::winuser::EM_UNDO;

        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        wh::send_message(handle, EM_UNDO as u32, 0, 0);
    }

    /// Return the selected range of characters by the user in the text input
    pub fn selection(&self) -> Range<u32> {
        use winapi::um::winuser::EM_GETSEL;

        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);

        let mut start = 0u32;
        let mut end = 0u32;
        let ptr1 = &mut start as *mut u32;
        let ptr2 = &mut end as *mut u32;
        wh::send_message(handle, EM_GETSEL as UINT, ptr1 as WPARAM, ptr2 as LPARAM);

        start..end
    }

    /// Return the selected range of characters by the user in the text input
    pub fn set_selection(&self, r: Range<u32>) {
        use winapi::um::winuser::EM_SETSEL;

        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        wh::send_message(handle, EM_SETSEL as u32, r.start as usize, r.end as isize);
    }

    /// Return the length of the user input in the control. This is better than `input.text().len()` as it
    /// does not allocate a string in memory
    pub fn len(&self) -> u32 {
        use winapi::um::winuser::EM_LINELENGTH;
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        wh::send_message(handle, EM_LINELENGTH as u32, 0, 0) as u32
    }

    /// Return true if the TextInput value cannot be edited. Retrurn false otherwise.
    /// A user can still copy text from a readonly TextEdit (unlike disabled)
    pub fn readonly(&self) -> bool {
        use winapi::um::winuser::ES_READONLY;
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        wh::get_style(handle) & ES_READONLY == ES_READONLY
    }

    /// Set the readonly flag of the text input
    /// A user can still copy text from a readonly TextEdit (unlike disabled)
    pub fn set_readonly(&self, r: bool) {
        use winapi::um::winuser::EM_SETREADONLY;
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        wh::send_message(handle, EM_SETREADONLY as u32, r as WPARAM, 0);
    }

    /// Return true if the control currently has the keyboard focus
    pub fn focus(&self) -> bool {
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        unsafe { wh::get_focus(handle) }
    }

    /// Set the keyboard focus on the button
    pub fn set_focus(&self) {
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        unsafe { wh::set_focus(handle); }
    }

    /// Return true if the control user can interact with the control, return false otherwise
    pub fn enabled(&self) -> bool {
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        unsafe { wh::get_window_enabled(handle) }
    }

    /// Enable or disable the control
    pub fn set_enabled(&self, v: bool) {
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        unsafe { wh::set_window_enabled(handle, v) }
    }

    /// Return true if the control is visible to the user. Will return true even if the 
    /// control is outside of the parent client view (ex: at the position (10000, 10000))
    pub fn visible(&self) -> bool {
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        unsafe { wh::get_window_visibility(handle) }
    }

    /// Show or hide the control to the user
    pub fn set_visible(&self, v: bool) {
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        unsafe { wh::set_window_visibility(handle, v) }
    }

    /// Return the size of the button in the parent window
    pub fn size(&self) -> (u32, u32) {
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        // The client area is smaller than the control, see `hook_non_client_size`
        unsafe {
            let mut window: RECT = mem::zeroed();
            winapi::um::winuser::GetWindowRect(handle, &mut window);
            let (width, height) = high_dpi::physical_to_logical(window.right - window.left, window.bottom - window.top);
            (width as u32, height as u32)
        }
    }

    /// Set the size of the button in the parent window
    pub fn set_size(&self, x: u32, y: u32) {
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        unsafe { wh::set_window_size(handle, x, y, false) }
    }

    /// Return the position of the button in the parent window
    pub fn position(&self) -> (i32, i32) {
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        unsafe { wh::get_window_position(handle) }
    }

    /// Set the position of the button in the parent window
    pub fn set_position(&self, x: i32, y: i32) {
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        unsafe { wh::set_window_position(handle, x, y) }
    }

    /// Return the text displayed in the TextInput
    pub fn text(&self) -> String { 
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        unsafe { wh::get_window_text(handle) }
    }

    /// Set the text displayed in the TextInput
    pub fn set_text<'a>(&self, v: &'a str) {
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        unsafe { wh::set_window_text(handle, v) }
    }

    /// Return the placeholder text displayed in the TextInput
    /// when it is empty and does not have focus. The returned string has at most `text_length` characters.
    pub fn placeholder_text<'a>(&self, text_length: usize) -> String { 
        use winapi::shared::ntdef::WCHAR;
        use winapi::um::commctrl::EM_GETCUEBANNER;

        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        let mut placeholder_text: Vec<WCHAR> = vec![0; text_length + 1]; // +1 for the terminating null character
        wh::send_message(handle, EM_GETCUEBANNER, placeholder_text.as_mut_ptr() as WPARAM, placeholder_text.len() as LPARAM);
        from_utf16(&placeholder_text)
    }

    /// Set the placeholder text displayed in the TextInput
    /// when it is empty and does not have focus
    pub fn set_placeholder_text<'a>(&self, v: Option<&'a str>) {
        use winapi::um::commctrl::EM_SETCUEBANNER;
    
        let handle = check_hwnd(&self.handle, NOT_BOUND, BAD_HANDLE);
        let placeholder_text = v.unwrap_or("");
        let text = to_utf16(placeholder_text);
        wh::send_message(handle, EM_SETCUEBANNER, 0, text.as_ptr() as LPARAM);
    }

    /// Winapi class name used during control creation
    pub fn class_name(&self) -> &'static str {
        "EDIT"
    }

    /// Winapi base flags used during window creation
    pub fn flags(&self) -> u32 {
        ::winapi::um::winuser::WS_VISIBLE
    }

    /// Winapi flags required by the control
    pub fn forced_flags(&self) -> u32 {
        use winapi::um::winuser::{WS_BORDER, WS_CHILD};
        
        WS_BORDER | WS_TABSTOP | ES_AUTOHSCROLL | WS_CHILD
    }

    /**
        Center the text vertically. The edit control always draws it at the top of the client area, so the area is made
        only as high as the text needs and is put into the middle of the control.

        The control draws a flat border at the edges of its client area. The top and bottom lines of it are erased, and
        are painted at the edges of the control together with the margins.
    */
    fn hook_non_client_size(&mut self, bg: Option<[u8; 3]>) {
        use crate::bind_raw_event_handler_inner;
        use crate::win32::subclass::def_subclass_proc;
        use winapi::um::winuser::{WM_NCCALCSIZE, WM_NCHITTEST, WM_NCPAINT, WM_PAINT, WM_PRINT, WM_PRINTCLIENT, WM_ENABLE, WM_SETFONT};
        use winapi::um::winuser::{EM_SETREADONLY, HTNOWHERE, HTBORDER, HTCLIENT, PRF_NONCLIENT, RDW_FRAME, RDW_INVALIDATE};
        use winapi::um::winuser::{SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOMOVE, SWP_NOZORDER, SWP_NOACTIVATE, SWP_FRAMECHANGED};
        use winapi::um::winuser::{GetDC, GetWindowDC, ReleaseDC, RedrawWindow, SetWindowPos};
        use winapi::um::wingdi::{CreateSolidBrush, RGB};
        use std::ptr;

        const SET_READONLY: UINT = EM_SETREADONLY as UINT;

        if self.handle.blank() { panic!("{}", NOT_BOUND); }
        self.handle.hwnd().expect(BAD_HANDLE);

        let brush = bg.map(|c| unsafe { CreateSolidBrush(RGB(c[0], c[1], c[2])) });
        self.background_brush = brush;

        let handler = bind_raw_event_handler_inner(&self.handle, 0, move |hwnd, msg, w, l| unsafe {
            match msg {
                WM_NCCALCSIZE => {
                    let result = def_subclass_proc(hwnd, msg, w, l);

                    // The first member of NCCALCSIZE_PARAMS is the same rectangle
                    let client = &mut *(l as *mut RECT);
                    let margin = (client.bottom - client.top - text_height(hwnd)) / 2 - padding(hwnd);
                    if margin > 0 {
                        client.top += margin;
                        client.bottom -= margin;
                    }

                    Some(result)
                },
                WM_NCHITTEST => {
                    // The margins can be clicked like the rest of the control
                    match def_subclass_proc(hwnd, msg, w, l) {
                        HTNOWHERE | HTBORDER => Some(HTCLIENT),
                        result => Some(result)
                    }
                },
                WM_NCPAINT => {
                    let result = def_subclass_proc(hwnd, msg, w, l);
                    let dc = GetWindowDC(hwnd);
                    paint_margins(hwnd, dc, brush);
                    ReleaseDC(hwnd, dc);
                    Some(result)
                },
                WM_PAINT => {
                    let result = def_subclass_proc(hwnd, msg, w, l);
                    let dc = GetDC(hwnd);
                    erase_inner_lines(hwnd, dc, brush);
                    ReleaseDC(hwnd, dc);
                    Some(result)
                },
                WM_PRINT => {
                    let result = def_subclass_proc(hwnd, msg, w, l);
                    if (l as UINT) & (PRF_NONCLIENT as UINT) != 0 {
                        paint_margins(hwnd, w as HDC, brush);
                    }
                    Some(result)
                },
                WM_PRINTCLIENT => {
                    let result = def_subclass_proc(hwnd, msg, w, l);
                    erase_inner_lines(hwnd, w as HDC, brush);
                    Some(result)
                },
                WM_SETFONT => {
                    let result = def_subclass_proc(hwnd, msg, w, l);
                    let flags = SWP_NOOWNERZORDER | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE | SWP_FRAMECHANGED;
                    SetWindowPos(hwnd, ptr::null_mut(), 0, 0, 0, 0, flags);
                    Some(result)
                },
                WM_ENABLE | SET_READONLY => {
                    // The color of the background is changed
                    let result = def_subclass_proc(hwnd, msg, w, l);
                    RedrawWindow(hwnd, ptr::null(), ptr::null_mut(), RDW_FRAME | RDW_INVALIDATE);
                    Some(result)
                },
                _ => None
            }
        });

        *self.handler0.borrow_mut() = Some(handler.unwrap());
    }

}

/// Width of the flat border that the edit control draws in its client area. The control removes `WS_BORDER` from its
/// style in this case. With an extended style like `WS_EX_CLIENTEDGE` the border is outside of the client area.
unsafe fn flat_border(hwnd: HWND) -> i32 {
    use winapi::um::winuser::{GetWindowLongW, GWL_STYLE, WS_BORDER};

    if (GetWindowLongW(hwnd, GWL_STYLE) as u32) & WS_BORDER == 0 { 1 } else { 0 }
}

/// Space between the edge of the client area and the text. The edit control only leaves it if it fits on both sides.
unsafe fn padding(hwnd: HWND) -> i32 {
    flat_border(hwnd) + 1
}

unsafe fn text_height(hwnd: HWND) -> i32 {
    use winapi::um::winuser::{GetDC, ReleaseDC};
    use winapi::um::wingdi::{GetTextMetricsW, SelectObject, TEXTMETRICW};

    let mut metrics: TEXTMETRICW = mem::zeroed();
    let dc = GetDC(hwnd);
    let old = SelectObject(dc, wh::get_window_font(hwnd) as _);
    GetTextMetricsW(dc, &mut metrics);
    SelectObject(dc, old);
    ReleaseDC(hwnd, dc);

    metrics.tmHeight
}

/// Return the client area relative to the window, and the height of the window
unsafe fn client_area(hwnd: HWND) -> (RECT, i32) {
    use winapi::um::winuser::{ClientToScreen, GetClientRect, GetWindowRect, OffsetRect};

    let mut window: RECT = mem::zeroed();
    let mut client: RECT = mem::zeroed();
    let mut origin = POINT { x: 0, y: 0 };
    GetWindowRect(hwnd, &mut window);
    GetClientRect(hwnd, &mut client);
    ClientToScreen(hwnd, &mut origin);
    OffsetRect(&mut client, origin.x - window.left, origin.y - window.top);

    (client, window.bottom - window.top)
}

/// The brush of the user, or the default one of the edit control
unsafe fn background(hwnd: HWND, brush: Option<HBRUSH>) -> HBRUSH {
    use winapi::um::winuser::{GetSysColorBrush, GetWindowLongW, IsWindowEnabled, COLOR_BTNFACE, COLOR_WINDOW, ES_READONLY, GWL_STYLE};

    brush.unwrap_or_else(|| {
        let readonly = (GetWindowLongW(hwnd, GWL_STYLE) as u32) & ES_READONLY != 0;
        let gray = readonly || IsWindowEnabled(hwnd) == 0;
        GetSysColorBrush(if gray { COLOR_BTNFACE } else { COLOR_WINDOW })
    })
}

unsafe fn fill(dc: HDC, brush: HBRUSH, left: i32, top: i32, right: i32, bottom: i32) {
    winapi::um::winuser::FillRect(dc, &RECT { left, top, right, bottom }, brush);
}

/// Paint the space above and below the client area, with the flat border. `dc` is the one of the whole window.
unsafe fn paint_margins(hwnd: HWND, dc: HDC, brush: Option<HBRUSH>) {
    use winapi::um::winuser::{GetSysColorBrush, COLOR_WINDOWFRAME};

    let (client, height) = client_area(hwnd);
    // The width of the borders that are outside of the client area, it is the same on all sides
    let edge = client.left;
    let (left, top, right, bottom) = (client.left, edge, client.right, height - edge);
    if client.top <= top {
        return;
    }

    let border = flat_border(hwnd);
    if border > 0 {
        let frame = GetSysColorBrush(COLOR_WINDOWFRAME);
        fill(dc, frame, left, top, right, client.top);
        fill(dc, frame, left, client.bottom, right, bottom);
    }

    let brush = background(hwnd, brush);
    fill(dc, brush, left + border, top + border, right - border, client.top);
    fill(dc, brush, left + border, client.bottom, right - border, bottom - border);
}

/// Erase the lines of the flat border that are not at the edges of the control. `dc` is the one of the client area.
unsafe fn erase_inner_lines(hwnd: HWND, dc: HDC, brush: Option<HBRUSH>) {
    let (client, _) = client_area(hwnd);
    let border = flat_border(hwnd);
    if border == 0 || client.top <= client.left {
        return;
    }

    let (width, height) = (client.right - client.left, client.bottom - client.top);
    let brush = background(hwnd, brush);
    fill(dc, brush, border, 0, width - border, border);
    fill(dc, brush, border, height - border, width - border, height);
}

impl Drop for TextInput {
    fn drop(&mut self) {
        use crate::unbind_raw_event_handler;
        
        let handler = self.handler0.borrow();
        if let Some(h) = handler.as_ref() {
            drop(unbind_raw_event_handler(h));
        }
        
        if let Some(bg) = self.background_brush {
            unsafe { DeleteObject(bg as _); }
        }
        
        self.handle.destroy();
    }
}

pub struct TextInputBuilder<'a> {
    text: &'a str,
    placeholder_text: Option<&'a str>,
    size: (i32, i32),
    position: (i32, i32),
    flags: Option<TextInputFlags>,
    ex_flags: u32,
    limit: usize,
    password: Option<char>,
    align: HTextAlign,
    readonly: bool,
    font: Option<&'a Font>,
    parent: Option<ControlHandle>,
    background_color: Option<[u8; 3]>,
    focus: bool,
}

impl<'a> TextInputBuilder<'a> {

    pub fn flags(mut self, flags: TextInputFlags) -> TextInputBuilder<'a> {
        self.flags = Some(flags);
        self
    }

    pub fn ex_flags(mut self, flags: u32) -> TextInputBuilder<'a> {
        self.ex_flags = flags;
        self
    }

    pub fn text(mut self, text: &'a str) -> TextInputBuilder<'a> {
        self.text = text;
        self
    }

    pub fn placeholder_text(mut self, placeholder_text: Option<&'a str>) -> TextInputBuilder<'a> {
        self.placeholder_text = placeholder_text;
        self
    }

    pub fn size(mut self, size: (i32, i32)) -> TextInputBuilder<'a> {
        self.size = size;
        self
    }

    pub fn position(mut self, pos: (i32, i32)) -> TextInputBuilder<'a> {
        self.position = pos;
        self
    }

    pub fn limit(mut self, limit: usize) -> TextInputBuilder<'a> {
        self.limit = limit;
        self
    }

    pub fn password(mut self, psw: Option<char>) -> TextInputBuilder<'a> {
        self.password = psw;
        self
    }

    pub fn align(mut self, align: HTextAlign) -> TextInputBuilder<'a> {
        self.align = align;
        self
    }

    pub fn readonly(mut self, read: bool) -> TextInputBuilder<'a> {
        self.readonly = read;
        self
    }

    pub fn font(mut self, font: Option<&'a Font>) -> TextInputBuilder<'a> {
        self.font = font;
        self
    }

    pub fn background_color(mut self, color: Option<[u8;3]>) -> TextInputBuilder<'a> {
        self.background_color = color;
        self
    }

    pub fn focus(mut self, focus: bool) -> TextInputBuilder<'a> {
        self.focus = focus;
        self
    }

    pub fn parent<C: Into<ControlHandle>>(mut self, p: C) -> TextInputBuilder<'a> {
        self.parent = Some(p.into());
        self
    }

    pub fn build(self, out: &mut TextInput) -> Result<(), NwgError> {
        let mut flags = self.flags.map(|f| f.bits()).unwrap_or(out.flags());

        match self.align {
            HTextAlign::Left => flags |= ES_LEFT,
            HTextAlign::Center => flags |= ES_CENTER,
            HTextAlign::Right => {
                flags |= ES_RIGHT;
                flags &= !ES_AUTOHSCROLL;
            },
        }

        let parent = match self.parent {
            Some(p) => Ok(p),
            None => Err(NwgError::no_parent("TextInput"))
        }?;

        *out = Default::default();

        out.handle = ControlBase::build_hwnd()
            .class_name(out.class_name())
            .forced_flags(out.forced_flags())
            .flags(flags)
            .ex_flags(self.ex_flags)
            .size(self.size)
            .position(self.position)
            .text(self.text)
            .parent(Some(parent))
            .build()?;

        out.hook_non_client_size(self.background_color);

        if self.limit > 0 {
            out.set_limit(self.limit);
        }

        if self.password.is_some() {
            out.set_password_char(self.password)
        }

        if self.readonly {
            out.set_readonly(self.readonly);
        }

        if self.focus {
            out.set_focus();
        }

        if self.font.is_some() {
            out.set_font(self.font);
        } else {
            out.set_font(Font::global_default().as_ref());
        }

        if self.placeholder_text.is_some() {
            out.set_placeholder_text(self.placeholder_text);
        }

        Ok(())
    }

}

impl PartialEq for TextInput {
    fn eq(&self, other: &Self) -> bool {
        self.handle == other.handle
    }
}
