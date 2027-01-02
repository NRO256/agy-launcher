#![allow(clippy::upper_case_acronyms)]
#![allow(non_snake_case)]

use std::ptr::null_mut;

pub(crate) type HWND = isize;
pub(crate) type HINSTANCE = isize;
pub(crate) type HFONT = isize;
pub(crate) type HICON = isize;
pub(crate) type HCURSOR = isize;
pub(crate) type HBRUSH = isize;
pub(crate) type HPEN = isize;
pub(crate) type HMENU = isize;
pub(crate) type HDC = isize;
pub(crate) type HMONITOR = isize;
pub(crate) type WPARAM = usize;
pub(crate) type LPARAM = isize;
pub(crate) type LRESULT = isize;
pub(crate) type BOOL = i32;
pub(crate) type UINT = u32;
pub(crate) type DWORD = u32;
pub(crate) type HANDLE = isize;

#[repr(C)]
pub(crate) struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct MINMAXINFO {
    pub ptReserved: POINT,
    pub ptMaxSize: POINT,
    pub ptMaxPosition: POINT,
    pub ptMinTrackSize: POINT,
    pub ptMaxTrackSize: POINT,
}

#[repr(C)]
pub(crate) struct COPYDATASTRUCT {
    pub dwData: usize,
    pub cbData: DWORD,
    pub lpData: *mut std::ffi::c_void,
}

#[repr(C)]
pub(crate) struct HIGHCONTRASTW {
    pub cbSize: UINT,
    pub dwFlags: DWORD,
    pub lpszDefaultScheme: *mut u16,
}

impl Default for HIGHCONTRASTW {
    fn default() -> Self {
        Self {
            cbSize: std::mem::size_of::<Self>() as UINT,
            dwFlags: 0,
            lpszDefaultScheme: null_mut(),
        }
    }
}

#[repr(C)]
pub(crate) struct MONITORINFO {
    pub cbSize: DWORD,
    pub rcMonitor: RECT,
    pub rcWork: RECT,
    pub dwFlags: DWORD,
}

impl Default for MONITORINFO {
    fn default() -> Self {
        Self {
            cbSize: std::mem::size_of::<Self>() as DWORD,
            rcMonitor: RECT::default(),
            rcWork: RECT::default(),
            dwFlags: 0,
        }
    }
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
}

#[repr(C)]
pub(crate) struct WNDCLASSEXW {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpfnWndProc: Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: HICON,
}

impl Default for WNDCLASSEXW {
    fn default() -> Self {
        Self {
            cbSize: std::mem::size_of::<Self>() as UINT,
            style: 0,
            lpfnWndProc: None,
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: 0,
            hIcon: 0,
            hCursor: 0,
            hbrBackground: 0,
            lpszMenuName: null_mut(),
            lpszClassName: null_mut(),
            hIconSm: 0,
        }
    }
}

#[repr(C)]
pub(crate) struct INITCOMMONCONTROLSEX {
    pub dwSize: DWORD,
    pub dwICC: DWORD,
}

#[repr(C)]
pub(crate) struct NMHDR {
    pub hwndFrom: HWND,
    pub idFrom: usize,
    pub code: UINT,
}

#[repr(C)]
pub(crate) struct TCITEMW {
    pub mask: UINT,
    pub dwState: DWORD,
    pub dwStateMask: DWORD,
    pub pszText: *mut u16,
    pub cchTextMax: i32,
    pub iImage: i32,
    pub lParam: LPARAM,
}

impl Default for TCITEMW {
    fn default() -> Self {
        Self {
            mask: 0,
            dwState: 0,
            dwStateMask: 0,
            pszText: null_mut(),
            cchTextMax: 0,
            iImage: 0,
            lParam: 0,
        }
    }
}

#[repr(C)]
pub(crate) struct LVCOLUMNW {
    pub mask: UINT,
    pub fmt: i32,
    pub cx: i32,
    pub pszText: *mut u16,
    pub cchTextMax: i32,
    pub iSubItem: i32,
    pub iImage: i32,
    pub iOrder: i32,
    pub cxMin: i32,
    pub cxDefault: i32,
    pub cxIdeal: i32,
}

impl Default for LVCOLUMNW {
    fn default() -> Self {
        Self {
            mask: 0,
            fmt: 0,
            cx: 0,
            pszText: null_mut(),
            cchTextMax: 0,
            iSubItem: 0,
            iImage: 0,
            iOrder: 0,
            cxMin: 0,
            cxDefault: 0,
            cxIdeal: 0,
        }
    }
}

#[repr(C)]
pub(crate) struct LVITEMW {
    pub mask: UINT,
    pub iItem: i32,
    pub iSubItem: i32,
    pub state: UINT,
    pub stateMask: UINT,
    pub pszText: *mut u16,
    pub cchTextMax: i32,
    pub iImage: i32,
    pub lParam: LPARAM,
    pub iIndent: i32,
    pub iGroupId: i32,
    pub cColumns: UINT,
    pub puColumns: *mut UINT,
    pub piColFmt: *mut i32,
    pub iGroup: i32,
}

impl Default for LVITEMW {
    fn default() -> Self {
        Self {
            mask: 0,
            iItem: 0,
            iSubItem: 0,
            state: 0,
            stateMask: 0,
            pszText: null_mut(),
            cchTextMax: 0,
            iImage: 0,
            lParam: 0,
            iIndent: 0,
            iGroupId: 0,
            cColumns: 0,
            puColumns: null_mut(),
            piColFmt: null_mut(),
            iGroup: 0,
        }
    }
}

#[repr(C)]
pub(crate) struct NMLISTVIEW {
    pub hdr: NMHDR,
    pub iItem: i32,
    pub iSubItem: i32,
    pub uNewState: UINT,
    pub uOldState: UINT,
    pub uChanged: UINT,
    pub ptAction: POINT,
    pub lParam: LPARAM,
}

#[repr(C)]
pub(crate) struct NMITEMACTIVATE {
    pub hdr: NMHDR,
    pub iItem: i32,
    pub iSubItem: i32,
    pub uNewState: UINT,
    pub uOldState: UINT,
    pub uChanged: UINT,
    pub ptAction: POINT,
    pub lParam: LPARAM,
    pub uKeyFlags: UINT,
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct PAINTSTRUCT {
    pub hdc: HDC,
    pub fErase: BOOL,
    pub rcPaint: RECT,
    pub fRestore: BOOL,
    pub fIncUpdate: BOOL,
    pub rgbReserved: [u8; 32],
}

pub(crate) type SUBCLASSPROC =
    unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM, usize, usize) -> LRESULT;

#[repr(C)]
pub(crate) struct NMCUSTOMDRAW {
    pub hdr: NMHDR,
    pub dwDrawStage: DWORD,
    pub hdc: HDC,
    pub rc: RECT,
    pub dwItemSpec: usize,
    pub uItemState: UINT,
    pub lItemlParam: LPARAM,
}

#[repr(C)]
pub(crate) struct NMLVCUSTOMDRAW {
    pub nmcd: NMCUSTOMDRAW,
    pub clrText: DWORD,
    pub clrTextBk: DWORD,
    pub iSubItem: i32,
    pub dwItemType: DWORD,
    pub clrFace: DWORD,
    pub iIconEffect: i32,
    pub iIconPhase: i32,
    pub iPartId: i32,
    pub iStateId: i32,
    pub rcText: RECT,
    pub uAlign: UINT,
}

#[repr(C)]
pub(crate) struct WINDOWPLACEMENT {
    pub length: UINT,
    pub flags: UINT,
    pub showCmd: UINT,
    pub ptMinPosition: POINT,
    pub ptMaxPosition: POINT,
    pub rcNormalPosition: RECT,
}

impl Default for WINDOWPLACEMENT {
    fn default() -> Self {
        Self {
            length: std::mem::size_of::<Self>() as UINT,
            flags: 0,
            showCmd: 0,
            ptMinPosition: POINT::default(),
            ptMaxPosition: POINT::default(),
            rcNormalPosition: RECT::default(),
        }
    }
}

#[repr(C)]
pub(crate) struct COMBOBOXINFO {
    pub cbSize: DWORD,
    pub rcItem: RECT,
    pub rcButton: RECT,
    pub stateButton: DWORD,
    pub hwndCombo: HWND,
    pub hwndItem: HWND,
    pub hwndList: HWND,
}

impl Default for COMBOBOXINFO {
    fn default() -> Self {
        Self {
            cbSize: std::mem::size_of::<Self>() as DWORD,
            rcItem: RECT::default(),
            rcButton: RECT::default(),
            stateButton: 0,
            hwndCombo: 0,
            hwndItem: 0,
            hwndList: 0,
        }
    }
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct LOGFONTW {
    pub lfHeight: i32,
    pub lfWidth: i32,
    pub lfEscapement: i32,
    pub lfOrientation: i32,
    pub lfWeight: i32,
    pub lfItalic: u8,
    pub lfUnderline: u8,
    pub lfStrikeOut: u8,
    pub lfCharSet: u8,
    pub lfOutPrecision: u8,
    pub lfClipPrecision: u8,
    pub lfQuality: u8,
    pub lfPitchAndFamily: u8,
    pub lfFaceName: [u16; 32],
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct JOBOBJECT_BASIC_LIMIT_INFORMATION {
    pub PerProcessUserTimeLimit: i64,
    pub PerJobUserTimeLimit: i64,
    pub LimitFlags: DWORD,
    pub MinimumWorkingSetSize: usize,
    pub MaximumWorkingSetSize: usize,
    pub ActiveProcessLimit: DWORD,
    pub Affinity: usize,
    pub PriorityClass: DWORD,
    pub SchedulingClass: DWORD,
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct IO_COUNTERS {
    pub ReadOperationCount: u64,
    pub WriteOperationCount: u64,
    pub OtherOperationCount: u64,
    pub ReadTransferCount: u64,
    pub WriteTransferCount: u64,
    pub OtherTransferCount: u64,
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
    pub BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION,
    pub IoInfo: IO_COUNTERS,
    pub ProcessMemoryLimit: usize,
    pub JobMemoryLimit: usize,
    pub PeakProcessMemoryUsed: usize,
    pub PeakJobMemoryUsed: usize,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct FILETIME {
    pub dwLowDateTime: DWORD,
    pub dwHighDateTime: DWORD,
}

#[repr(C)]
pub(crate) struct WIN32_FIND_DATAW {
    pub dwFileAttributes: DWORD,
    pub ftCreationTime: FILETIME,
    pub ftLastAccessTime: FILETIME,
    pub ftLastWriteTime: FILETIME,
    pub nFileSizeHigh: DWORD,
    pub nFileSizeLow: DWORD,
    pub dwReserved0: DWORD,
    pub dwReserved1: DWORD,
    pub cFileName: [u16; 260],
    pub cAlternateFileName: [u16; 14],
}

impl Default for WIN32_FIND_DATAW {
    fn default() -> Self {
        Self {
            dwFileAttributes: 0,
            ftCreationTime: FILETIME::default(),
            ftLastAccessTime: FILETIME::default(),
            ftLastWriteTime: FILETIME::default(),
            nFileSizeHigh: 0,
            nFileSizeLow: 0,
            dwReserved0: 0,
            dwReserved1: 0,
            cFileName: [0; 260],
            cAlternateFileName: [0; 14],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(crate) struct SYSTEMTIME {
    pub wYear: u16,
    pub wMonth: u16,
    pub wDayOfWeek: u16,
    pub wDay: u16,
    pub wHour: u16,
    pub wMinute: u16,
    pub wSecond: u16,
    pub wMilliseconds: u16,
}

#[repr(C)]
#[derive(Default)]
pub(crate) struct THREADENTRY32 {
    pub dwSize: DWORD,
    pub cntUsage: DWORD,
    pub th32ThreadID: DWORD,
    pub th32OwnerProcessID: DWORD,
    pub tpBasePri: i32,
    pub tpDeltaPri: i32,
    pub dwFlags: DWORD,
}

#[repr(C)]
pub(crate) struct IFileOpenDialog {
    pub lpVtbl: *const IFileOpenDialogVtbl,
}

#[repr(C)]
pub(crate) struct IFileOpenDialogVtbl {
    // IUnknown
    pub QueryInterface: *const std::ffi::c_void,
    pub AddRef: *const std::ffi::c_void,
    pub Release: unsafe extern "system" fn(this: *mut std::ffi::c_void) -> u32,
    // IModalWindow
    pub Show: unsafe extern "system" fn(this: *mut std::ffi::c_void, hwndOwner: HWND) -> i32,
    // IFileDialog
    pub SetFileTypes: *const std::ffi::c_void,
    pub SetFileTypeIndex: *const std::ffi::c_void,
    pub GetFileTypeIndex: *const std::ffi::c_void,
    pub Advise: *const std::ffi::c_void,
    pub Unadvise: *const std::ffi::c_void,
    pub SetOptions: unsafe extern "system" fn(this: *mut std::ffi::c_void, fos: DWORD) -> i32,
    pub GetOptions: unsafe extern "system" fn(this: *mut std::ffi::c_void, pfos: *mut DWORD) -> i32,
    pub SetDefaultFolder: *const std::ffi::c_void,
    pub SetFolder:
        unsafe extern "system" fn(this: *mut std::ffi::c_void, psi: *mut IShellItem) -> i32,
    pub GetFolder: *const std::ffi::c_void,
    pub GetCurrentSelection: *const std::ffi::c_void,
    pub SetFileName: *const std::ffi::c_void,
    pub GetFileName: *const std::ffi::c_void,
    pub SetTitle:
        unsafe extern "system" fn(this: *mut std::ffi::c_void, pszTitle: *const u16) -> i32,
    pub SetOkButtonLabel: *const std::ffi::c_void,
    pub SetFileNameLabel: *const std::ffi::c_void,
    pub GetResult:
        unsafe extern "system" fn(this: *mut std::ffi::c_void, ppsi: *mut *mut IShellItem) -> i32,
    pub AddPlace: *const std::ffi::c_void,
    pub SetDefaultExtension: *const std::ffi::c_void,
    pub Close: *const std::ffi::c_void,
    pub SetClientGuid: *const std::ffi::c_void,
    pub ClearClientData: *const std::ffi::c_void,
    pub SetFilter: *const std::ffi::c_void,
}

#[repr(C)]
pub(crate) struct IShellItem {
    pub lpVtbl: *const IShellItemVtbl,
}

#[repr(C)]
pub(crate) struct IShellItemVtbl {
    pub QueryInterface: *const std::ffi::c_void,
    pub AddRef: *const std::ffi::c_void,
    pub Release: unsafe extern "system" fn(this: *mut std::ffi::c_void) -> u32,
    pub BindToHandler: *const std::ffi::c_void,
    pub GetParent: *const std::ffi::c_void,
    pub GetDisplayName: unsafe extern "system" fn(
        this: *mut std::ffi::c_void,
        sigdnName: DWORD,
        ppszName: *mut *mut u16,
    ) -> i32,
}

#[cfg(test)]
mod tests {
    use super::WIN32_FIND_DATAW;

    #[test]
    fn win32_find_dataw_size_matches_win32_abi() {
        assert_eq!(std::mem::size_of::<WIN32_FIND_DATAW>(), 592);
    }
}
