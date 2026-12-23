/*!
Access to the window subclassing functions of `comctl32.dll`.

Version 5.82 of the library exports these functions by ordinal only, version 6 also by name. An executable that imports them
by name does not even start when the older version is loaded (`STATUS_ENTRYPOINT_NOT_FOUND`), and which of the two ways is
used depends on the import libraries of the other crates in the program. The ordinals are the same in both versions, so the
functions are looked up at runtime.
*/
use winapi::shared::minwindef::{BOOL, UINT, WPARAM, LPARAM, LRESULT, FARPROC};
use winapi::shared::windef::HWND;
use winapi::shared::basetsd::{DWORD_PTR, UINT_PTR};
use winapi::um::commctrl::SUBCLASSPROC;
use super::base_helper::to_utf16;
use std::sync::OnceLock;
use std::mem;

type SetWindowSubclassFn = unsafe extern "system" fn(HWND, SUBCLASSPROC, UINT_PTR, DWORD_PTR) -> BOOL;
type GetWindowSubclassFn = unsafe extern "system" fn(HWND, SUBCLASSPROC, UINT_PTR, *mut DWORD_PTR) -> BOOL;
type RemoveWindowSubclassFn = unsafe extern "system" fn(HWND, SUBCLASSPROC, UINT_PTR) -> BOOL;
type DefSubclassProcFn = unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT;

struct SubclassApi {
    set: SetWindowSubclassFn,
    get: GetWindowSubclassFn,
    remove: RemoveWindowSubclassFn,
    def_proc: DefSubclassProcFn,
}

fn api() -> &'static SubclassApi {
    use winapi::um::libloaderapi::{LoadLibraryW, GetProcAddress};

    static API: OnceLock<SubclassApi> = OnceLock::new();

    API.get_or_init(|| unsafe {
        let name = to_utf16("comctl32.dll");
        let module = LoadLibraryW(name.as_ptr());
        assert!(!module.is_null(), "comctl32.dll could not be loaded");

        let load = |ordinal: usize| -> FARPROC {
            let function = GetProcAddress(module, ordinal as *const _);
            assert!(!function.is_null(), "comctl32.dll does not export the function #{}", ordinal);
            function
        };

        SubclassApi {
            set: mem::transmute::<FARPROC, SetWindowSubclassFn>(load(410)),
            get: mem::transmute::<FARPROC, GetWindowSubclassFn>(load(411)),
            remove: mem::transmute::<FARPROC, RemoveWindowSubclassFn>(load(412)),
            def_proc: mem::transmute::<FARPROC, DefSubclassProcFn>(load(413)),
        }
    })
}

pub unsafe fn set_window_subclass(hwnd: HWND, proc: SUBCLASSPROC, id: UINT_PTR, data: DWORD_PTR) -> bool {
    (api().set)(hwnd, proc, id, data) != 0
}

/// Returns the data of the subclass or `None` if the window does not have it (or does not exist anymore)
pub unsafe fn get_window_subclass(hwnd: HWND, proc: SUBCLASSPROC, id: UINT_PTR) -> Option<DWORD_PTR> {
    let mut data: DWORD_PTR = 0;
    match (api().get)(hwnd, proc, id, &mut data) {
        0 => None,
        _ => Some(data)
    }
}

pub unsafe fn remove_window_subclass(hwnd: HWND, proc: SUBCLASSPROC, id: UINT_PTR) -> bool {
    (api().remove)(hwnd, proc, id) != 0
}

pub unsafe fn def_subclass_proc(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT {
    (api().def_proc)(hwnd, msg, w, l)
}
