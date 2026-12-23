use crate::controls::ControlHandle;
use super::base_helper::{from_utf16, get_system_error, to_utf16};
use winapi::shared::windef::HWND;
use winapi::um::winuser::{CF_BITMAP, CF_TEXT, CF_UNICODETEXT};
use winapi::um::winnt::HANDLE;
use winapi::ctypes::c_void;
use crate::NwgError;
use std::{mem, ptr, thread, time::Duration};


/// Another application can have the clipboard open, usually for a few milliseconds
const OPEN_ATTEMPTS: u32 = 10;
const OPEN_RETRY_DELAY: Duration = Duration::from_millis(10);


#[derive(Copy, Clone)]
pub enum ClipboardFormat {
    /// ANSI text. You probably want to use `UnicodeText`.
    Text,

    /// UnicodeText. Equivalent to a OsString
    UnicodeText,

    /// A bitmap file
    Bitmap,

    /// Global clipboard format to share data between applications
    /// The format name comparison is case-insensitive.
    Global(&'static str)
}


impl ClipboardFormat {

    fn into_raw(&self) -> u32 {
        use ClipboardFormat::*;
        use winapi::um::winuser::RegisterClipboardFormatW;

        match self {
            Text => CF_TEXT,
            UnicodeText => CF_UNICODETEXT,
            Bitmap => CF_BITMAP,
            Global(v) => unsafe {
                let v = to_utf16(v);
                RegisterClipboardFormatW(v.as_ptr())
            }
        }
    }

}

/// Wrapper over a clipboard global allocation handle.
/// This value should be released with `release` or dropped before closing the clipboard.
pub struct ClipboardData {
    handle: HANDLE,
    data: *const c_void
}

impl ClipboardData {
    pub unsafe fn cast<D: Copy>(&self) -> *const D { self.data as *const D }

    /// Size of the data in bytes. It can be larger than the size requested by the application that set the data.
    pub fn len(&self) -> usize { unsafe { ::winapi::um::winbase::GlobalSize(self.handle) as usize } }

    pub fn release(self) { /* See drop implementation */ }
}

impl Drop for ClipboardData {
    fn drop(&mut self) {
        unsafe { ::winapi::um::winbase::GlobalUnlock(self.handle); }
    }
}


/**
A global object that wraps the system clipboard. It can be used to set or get the system cliboard content.

It's important to keep in mind that there is no way to validate data sent through the clipboard API, as such this wrapper
is still mostly unsafe and you must validate the data when reading.

Note that NWG clipboard is intentionally keeps things simple and close to the metal. If you want to more robust API, then I recommend you look into https://github.com/DoumanAsh/clipboard-win

Requires the feature "clipboard"

Writing / Reading text

```rust
use native_windows_gui as nwg;

fn clipboard_text(window: &nwg::Window) {
    nwg::Clipboard::set_data_text(window, "Hello!");

    let text = nwg::Clipboard::data_text(window);
    assert!(text.is_some());
    assert!(&text.unwrap() == &"Hello!");
}
```


Writing / Reading custom data

```rust
use native_windows_gui as nwg;

#[repr(C)]
#[derive(Clone, Copy)]
struct Hello {
    foo: usize,
    bar: [u16; 3]
}

fn write_custom_data(window: &nwg::Window) {
    let data = Hello {
        foo: 6529,
        bar: [0, 100, 20]
    };

    nwg::Clipboard::open(window);
    nwg::Clipboard::empty();
    unsafe {
        nwg::Clipboard::set_data(
            nwg::ClipboardFormat::Global("Hello"),
            &data as *const Hello,
            1
        );
    }

    nwg::Clipboard::close();
}

fn read_custom_data(window: &nwg::Window) -> Option<Hello> {
    unsafe {
        nwg::Clipboard::open(window);
        let data = nwg::Clipboard::data(nwg::ClipboardFormat::Global("Hello"));
        nwg::Clipboard::close();
        data
    }
}

fn read_custom_data_handle(window: &nwg::Window) -> Option<Hello> {
    unsafe {
        nwg::Clipboard::open(window);
        let handle = nwg::Clipboard::data_handle(nwg::ClipboardFormat::Global("Hello"));
        let data = match handle {
            Some(h) => {
                let data_ptr: *const Hello = h.cast();
                let data = *data_ptr;
                h.release();
                Some(data)
            },
            None => None
        };

        nwg::Clipboard::close();
        data
    }
}

```
*/
pub struct Clipboard;

impl Clipboard {

    /**
        Fill the clipboard with the selected text.
        The data use the `ClipboardFormat::UnicodeText` format.

        This is a high level function that handles `open` and `close`.
        Does nothing if the clipboard is in use by another application. Use `try_set_data_text` to get the error.
    */
    pub fn set_data_text<'a, C: Into<ControlHandle>>(handle: C, text: &'a str) {
        let _ = Clipboard::try_set_data_text(handle, text);
    }

    /**
        Same as `set_data_text`, but returns an error if the text was not copied.
    */
    pub fn try_set_data_text<'a, C: Into<ControlHandle>>(handle: C, text: &'a str) -> Result<(), NwgError> {
        let text = to_utf16(text);

        Clipboard::try_open(handle)?;
        Clipboard::empty();
        let result = unsafe { set_raw_data(CF_UNICODETEXT, text.as_ptr(), text.len()) };
        Clipboard::close();

        result
    }

    /**
        Return the current text value in the clipboard (if there is one).
        This function will return the text if the clipboard has either the `UnicodeText` format or the `Text` format.

        If the clipboard does not have a text format, if it is in use by another application or if the text is not valid, this function will return `None`.
    */
    pub fn data_text<C: Into<ControlHandle>>(handle: C) -> Option<String> {
        use ClipboardFormat::*;

        Clipboard::try_open(handle).ok()?;

        // The formats can be listed and still fail to load, because their owner creates the data on demand
        let data = unsafe {
            if Clipboard::has_format(UnicodeText) {
                Clipboard::data_handle(UnicodeText).and_then(|handle| from_wide_ptr(handle.cast(), handle.len()))
            } else if Clipboard::has_format(Text) {
                Clipboard::data_handle(Text).and_then(|handle| from_ptr(handle.cast(), handle.len()))
            } else {
                None
            }
        };

        Clipboard::close();

        data
    }

    /**
        Remove the current data in the clipboard
    */
    pub fn clear() {
        if open_clipboard(ptr::null_mut()).is_ok() {
            Clipboard::empty();
            Clipboard::close();
        }
    }

    /**
        Opens the clipboard for examination and prevents other applications from modifying the clipboard content.
        Another call to `close` should be made as soon as the application is done with the clipboard.

        Parameters:
            handle: A window control that will be identified as the current "owner" of the clipboard

        This function will panic if the control is not HWND based.
        It does not report if the clipboard is in use by another application, use `try_open` for that.
    */
    pub fn open<C: Into<ControlHandle>>(handle: C) {
        let _ = Clipboard::try_open(handle);
    }

    /**
        Same as `open`, but returns an error if the clipboard could not be opened. In this case `close` must not be called.
        If another application has the clipboard open, this function tries again for about 100 milliseconds.
    */
    pub fn try_open<C: Into<ControlHandle>>(handle: C) -> Result<(), NwgError> {
        open_clipboard(handle.into().hwnd().expect("Control should be a window"))
    }

    /**
        Places data on the clipboard in a specified clipboard format.

        This method is unsafe because there is no way to ensure that data is valid.
        If possible, it is recommended to use a higher level function such as `set_data_text` instead.

        If the data will be used across applications, make sure that D has `repr(C)` for compatibility.

        The clipboard must be open when calling this function.

        * Note 1: `data` is copied into a global system allocation. It's ok to discard the data as soon as this function returns.
        * Note 2: When copying text, the null byte must be included.
    */
    pub unsafe fn set_data<D: Copy>(fmt: ClipboardFormat, data: *const D, count: usize) {
        let _ = set_raw_data(fmt.into_raw(), data, count);
    }

    /**
        Check if the selected format is available in the clipboard.
    */
    pub fn has_format(fmt: ClipboardFormat) -> bool {
        use winapi::um::winuser::IsClipboardFormatAvailable;

        let selected_format = fmt.into_raw();
        unsafe { IsClipboardFormatAvailable(selected_format) != 0 }
    }

    /**
        Get the handle to the clipboard data and copy it's data into a new value of type `D`.
        This function is very unsafe because it assumes that the handle points to the correct type.

        The clipboard must be open when calling this function.

        If no data is found with the selected clipboard format, or if it is smaller than `D`, `None` is returned.
    */
    pub unsafe fn data<D: Copy>(fmt: ClipboardFormat) -> Option<D> {
        let handle = Clipboard::data_handle(fmt)?;
        if handle.len() < mem::size_of::<D>() {
            return None;
        }

        Some(ptr::read_unaligned(handle.cast()))
    }

    /**
        Gets the data handle of the clipboard, lock the memory and return it in a `ClipboardData` wrapper.
        The returned data is read-only. The application should copy the data and release the handle as soon as possible.

        The clipboard must be open when calling this function.

        If no data is found with the selected clipboard format, `None` is returned.
    */
    pub unsafe fn data_handle(fmt: ClipboardFormat) -> Option<ClipboardData> {
        use winapi::um::winuser::GetClipboardData;
        use winapi::um::winbase::GlobalLock;

        let fmt = fmt.into_raw();
        let handle = GetClipboardData(fmt);
        if handle.is_null() {
            return None;
        }

        let data = GlobalLock(handle);
        match data.is_null() {
            true => None,
            false => Some(ClipboardData { handle, data })
        }
    }

    /**
        A window can place more than one clipboard object on the clipboard, each representing the same information in a different clipboard format.
        Retrieves the number of different data formats currently on the clipboard.
    */
    pub fn count_clipboard_formats() -> u32 {
        use winapi::um::winuser::CountClipboardFormats;
        unsafe { CountClipboardFormats() as u32 }
    }

    /**
        Empty the clipboard data.
        This is a low-level function and `open` must have been called first.
        To only clear the clipboard data use `clear`
    */
    pub fn empty() {
        use winapi::um::winuser::EmptyClipboard;
        unsafe { EmptyClipboard(); }
    }

    /**
        Close the clipboard after it was opened with the `open` function.
    */
    pub fn close() {
        use winapi::um::winuser::CloseClipboard;
        unsafe { CloseClipboard(); }
    }

    /**
        Return the handle of the window that owns the clipboard
    */
    pub fn owner() -> ControlHandle {
        let handle = unsafe { ::winapi::um::winuser::GetClipboardOwner() };
        ControlHandle::Hwnd(handle)
    }

    /// Old name of `owner`
    pub fn ownder() -> ControlHandle {
        Clipboard::owner()
    }

}


fn open_clipboard(owner: HWND) -> Result<(), NwgError> {
    use winapi::um::winuser::OpenClipboard;

    for attempt in 0..OPEN_ATTEMPTS {
        if attempt > 0 {
            thread::sleep(OPEN_RETRY_DELAY);
        }

        if unsafe { OpenClipboard(owner) } != 0 {
            return Ok(());
        }
    }

    let (code, message) = unsafe { get_system_error() };
    Err(NwgError::resource_create(format!("Failed to open the clipboard: {} ({})", message.trim_end(), code)))
}

/// Copy the data in a new global allocation and give it to the clipboard
unsafe fn set_raw_data<D: Copy>(fmt: u32, data: *const D, count: usize) -> Result<(), NwgError> {
    use winapi::um::winuser::SetClipboardData;
    use winapi::um::winbase::{GlobalAlloc, GlobalLock, GlobalFree, GlobalUnlock, GMEM_MOVEABLE};

    let alloc = GlobalAlloc(GMEM_MOVEABLE, mem::size_of::<D>() * count);
    if alloc.is_null() {
        return Err(NwgError::resource_create("Failed to allocate the clipboard data"));
    }

    let locked = GlobalLock(alloc) as *mut D;
    if !locked.is_null() {
        ptr::copy_nonoverlapping(data, locked, count);
        GlobalUnlock(alloc);

        // The clipboard owns the memory if this succeeds
        if !SetClipboardData(fmt, alloc as HANDLE).is_null() {
            return Ok(());
        }
    }

    let (code, message) = get_system_error();
    GlobalFree(alloc);
    Err(NwgError::resource_create(format!("Failed to set the clipboard data: {} ({})", message.trim_end(), code)))
}

/// Read a text that ends at the first null character or at the end of the data
unsafe fn from_wide_ptr(ptr: *const u16, size: usize) -> Option<String> {
    let array: &[u16] = std::slice::from_raw_parts(ptr, size / mem::size_of::<u16>());
    Some(from_utf16(array))
}

unsafe fn from_ptr(ptr: *const u8, size: usize) -> Option<String> {
    let array: &[u8] = std::slice::from_raw_parts(ptr, size);
    let length = array.iter().position(|&c| c == 0).unwrap_or(size);

    std::str::from_utf8(&array[..length])
        .map(|s| s.into())
        .ok()
}
