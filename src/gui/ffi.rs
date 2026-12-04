#![allow(clippy::upper_case_acronyms)]
#![allow(non_snake_case)]

use std::ptr::null_mut;

pub(crate) type HWND = isize;
pub(crate) type HINSTANCE = isize;
pub(crate) type HFONT = isize;
pub(crate) type HICON = isize;
pub(crate) type HCURSOR = isize;
pub(crate) type HBRUSH = isize;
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

pub(crate) const CLSID_FILE_OPEN_DIALOG: GUID = GUID {
    data1: 0xDC1C_5A9C,
    data2: 0xE88A,
    data3: 0x4dde,
    data4: [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7],
};

pub(crate) const IID_IFILE_OPEN_DIALOG: GUID = GUID {
    data1: 0xd57c_7288,
    data2: 0xd4ad,
    data3: 0x4768,
    data4: [0xbe, 0x02, 0x9d, 0x96, 0x95, 0x32, 0xd9, 0x60],
};

pub(crate) const IID_ISHELL_ITEM: GUID = GUID {
    data1: 0x4382_6D1E,
    data2: 0xE718,
    data3: 0x42EE,
    data4: [0xBC, 0x55, 0xA1, 0xE2, 0x61, 0xC3, 0x7B, 0xFE],
};

pub(crate) const CLSCTX_INPROC_SERVER: DWORD = 1;
pub(crate) const COINIT_APARTMENTTHREADED: DWORD = 0x2;
pub(crate) const RPC_E_CHANGED_MODE: i32 = 0x8001_0106_u32 as i32;

pub(crate) const FOS_PICKFOLDERS: DWORD = 0x0000_0020;
pub(crate) const FOS_FORCEFILESYSTEM: DWORD = 0x0000_0040;
pub(crate) const FOS_PATHMUSTEXIST: DWORD = 0x0000_0800;
pub(crate) const SIGDN_FILESYSPATH: DWORD = 0x8005_8000;
pub(crate) const HRESULT_CANCELLED: i32 = 0x8007_04C7_u32 as i32;

// Window styles
pub(crate) const WS_OVERLAPPED: DWORD = 0x0000_0000;
pub(crate) const WS_CAPTION: DWORD = 0x00C0_0000;
pub(crate) const WS_SYSMENU: DWORD = 0x0008_0000;
pub(crate) const WS_THICKFRAME: DWORD = 0x0004_0000;
pub(crate) const WS_MINIMIZEBOX: DWORD = 0x0002_0000;
pub(crate) const WS_MAXIMIZEBOX: DWORD = 0x0001_0000;
pub(crate) const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
pub(crate) const WS_CHILD: DWORD = 0x4000_0000;
pub(crate) const WS_VISIBLE: DWORD = 0x1000_0000;
pub(crate) const WS_TABSTOP: DWORD = 0x0001_0000;
pub(crate) const WS_GROUP: DWORD = 0x0002_0000;
pub(crate) const WS_VSCROLL: DWORD = 0x0020_0000;
pub(crate) const WS_BORDER: DWORD = 0x0080_0000;

pub(crate) const CW_USEDEFAULT: i32 = 0x8000_0000_u32 as i32;
pub(crate) const SW_SHOW: i32 = 5;
pub(crate) const SW_RESTORE: i32 = 9;

// Control styles
pub(crate) const SS_LEFT: DWORD = 0x0000;
pub(crate) const SS_CENTERIMAGE: DWORD = 0x0200;

pub(crate) const BS_PUSHBUTTON: DWORD = 0x0000;
pub(crate) const BS_DEFPUSHBUTTON: DWORD = 0x0001;
pub(crate) const BS_AUTOCHECKBOX: DWORD = 0x0003;
pub(crate) const BS_GROUPBOX: DWORD = 0x0007;

pub(crate) const BM_GETCHECK: UINT = 0x00F0;
pub(crate) const BM_SETCHECK: UINT = 0x00F1;
pub(crate) const BST_UNCHECKED: WPARAM = 0;
pub(crate) const BST_CHECKED: WPARAM = 1;

pub(crate) const ES_AUTOHSCROLL: DWORD = 0x0080;
pub(crate) const ES_READONLY: DWORD = 0x0800;
pub(crate) const EM_SETSEL: UINT = 0x00B1;
pub(crate) const EM_SETLIMITTEXT: UINT = 0x00C5;
pub(crate) const EM_SETCUEBANNER: UINT = 0x1501;

pub(crate) const CBS_DROPDOWN: DWORD = 0x0002;
pub(crate) const CBS_DROPDOWNLIST: DWORD = 0x0003;
pub(crate) const CBS_AUTOHSCROLL: DWORD = 0x0040;

pub(crate) const CB_RESETCONTENT: UINT = 0x014B;
pub(crate) const CB_ADDSTRING: UINT = 0x0143;
pub(crate) const CB_GETLBTEXT: UINT = 0x0148;
pub(crate) const CB_GETLBTEXTLEN: UINT = 0x0149;
pub(crate) const CB_SETCURSEL: UINT = 0x014E;
pub(crate) const CB_GETCURSEL: UINT = 0x0147;
pub(crate) const CB_SHOWDROPDOWN: UINT = 0x014F;
pub(crate) const CB_GETDROPPEDSTATE: UINT = 0x0157;
pub(crate) const CB_ERR: isize = -1;

pub(crate) const CBN_SELCHANGE: u16 = 1;
pub(crate) const CBN_EDITCHANGE: u16 = 5;
pub(crate) const CBN_CLOSEUP: u16 = 8;
pub(crate) const CBN_SELENDCANCEL: u16 = 10;
pub(crate) const BN_CLICKED: u16 = 0;

// Messages
pub(crate) const WM_CREATE: UINT = 0x0001;
pub(crate) const WM_DESTROY: UINT = 0x0002;
pub(crate) const WM_SIZE: UINT = 0x0005;
pub(crate) const WM_SETTEXT: UINT = 0x000C;
pub(crate) const WM_GETTEXT: UINT = 0x000D;
pub(crate) const WM_GETTEXTLENGTH: UINT = 0x000E;
pub(crate) const WM_CLOSE: UINT = 0x0010;
pub(crate) const WM_GETMINMAXINFO: UINT = 0x0024;
pub(crate) const WM_SETFONT: UINT = 0x0030;
pub(crate) const WM_COPYDATA: UINT = 0x004A;
pub(crate) const WM_KEYDOWN: UINT = 0x0100;
pub(crate) const WM_COMMAND: UINT = 0x0111;
pub(crate) const WM_CTLCOLORSTATIC: UINT = 0x0138;
pub(crate) const WM_DPICHANGED: UINT = 0x02E0;
pub(crate) const WM_DROPFILES: UINT = 0x0233;
pub(crate) const WM_APP: UINT = 0x8000;
pub(crate) const DM_GETDEFID: UINT = 0x0400;
pub(crate) const DC_HASDEFID: LRESULT = 0x534B;
pub(crate) const SMTO_ABORTIFHUNG: UINT = 0x0002;

pub(crate) const SIZE_MINIMIZED: WPARAM = 1;

pub(crate) const VK_RETURN: usize = 0x0D;
pub(crate) const VK_SHIFT: i32 = 0x10;
pub(crate) const VK_CONTROL: i32 = 0x11;
pub(crate) const VK_MENU: i32 = 0x12;
pub(crate) const VK_ESCAPE: usize = 0x1B;
pub(crate) const VK_A: usize = 0x41;
pub(crate) const VK_F5: usize = 0x74;

// System / Accessibility / Theme
pub(crate) const SPI_GETHIGHCONTRAST: UINT = 0x0042;
pub(crate) const HCF_HIGHCONTRASTON: DWORD = 0x0000_0001;
pub(crate) const MONITOR_DEFAULTTONEAREST: DWORD = 0x0000_0002;
pub(crate) const TRANSPARENT: i32 = 1;

// MessageBox
pub(crate) const MB_OK: UINT = 0x0000_0000;
pub(crate) const MB_YESNO: UINT = 0x0000_0004;
pub(crate) const MB_ICONERROR: UINT = 0x0000_0010;
pub(crate) const MB_ICONWARNING: UINT = 0x0000_0030;
pub(crate) const MB_DEFBUTTON2: UINT = 0x0000_0100;
pub(crate) const IDYES: i32 = 6;

// Colors / Cursors / Icons
pub(crate) const COLOR_BTNFACE: i32 = 15;
pub(crate) const IDC_ARROW: usize = 32512;
pub(crate) const IDI_APPLICATION: usize = 32512;

// Clipboard
pub(crate) const GMEM_MOVEABLE: UINT = 0x0002;
pub(crate) const CF_UNICODETEXT: UINT = 13;

// DPI
pub(crate) const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

// Common Controls
pub(crate) const ICC_STANDARD_CLASSES: DWORD = 0x0000_4000;

// Font
pub(crate) const FW_NORMAL: i32 = 400;
pub(crate) const DEFAULT_CHARSET: u8 = 1;
pub(crate) const OUT_DEFAULT_PRECIS: u8 = 0;
pub(crate) const CLIP_DEFAULT_PRECIS: u8 = 0;
pub(crate) const CLEARTYPE_QUALITY: u8 = 5;
pub(crate) const DEFAULT_PITCH: u8 = 0;

// Process / Mutex / Job Object
pub(crate) const CREATE_NO_WINDOW: DWORD = 0x0800_0000;
pub(crate) const CREATE_NEW_CONSOLE: DWORD = 0x0000_0010;
pub(crate) const CREATE_SUSPENDED: DWORD = 0x0000_0004;
pub(crate) const ERROR_ALREADY_EXISTS: DWORD = 183;
pub(crate) const WAIT_OBJECT_0: DWORD = 0;
pub(crate) const WAIT_ABANDONED: DWORD = 0x0000_0080;
pub(crate) const WAIT_TIMEOUT: DWORD = 0x0000_0102;
pub(crate) const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;
pub(crate) const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: DWORD = 0x0000_2000;
pub(crate) const TH32CS_SNAPTHREAD: DWORD = 0x0000_0004;
pub(crate) const THREAD_SUSPEND_RESUME: DWORD = 0x0002;
pub(crate) const INVALID_HANDLE_VALUE: HANDLE = -1isize;
pub(crate) const LOAD_LIBRARY_SEARCH_SYSTEM32: DWORD = 0x0000_0800;
pub(crate) const FILE_ATTRIBUTE_REPARSE_POINT: DWORD = 0x0000_0400;
pub(crate) const INVALID_FILE_ATTRIBUTES: DWORD = u32::MAX;
pub(crate) const FILE_FLAG_OPEN_REPARSE_POINT: DWORD = 0x0020_0000;
pub(crate) const CP_ACP: UINT = 0;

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

#[link(name = "user32")]
unsafe extern "system" {
    pub(crate) fn RegisterClassExW(lpWndClass: *const WNDCLASSEXW) -> u16;
    pub(crate) fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: DWORD,
        x: i32,
        y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut std::ffi::c_void,
    ) -> HWND;
    pub(crate) fn DefWindowProcW(hwnd: HWND, msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub(crate) fn ShowWindow(hwnd: HWND, nCmdShow: i32) -> BOOL;
    pub(crate) fn UpdateWindow(hwnd: HWND) -> BOOL;
    pub(crate) fn DestroyWindow(hwnd: HWND) -> BOOL;
    pub(crate) fn IsWindow(hwnd: HWND) -> BOOL;
    pub(crate) fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> HWND;
    pub(crate) fn SetForegroundWindow(hwnd: HWND) -> BOOL;
    pub(crate) fn IsIconic(hwnd: HWND) -> BOOL;
    pub(crate) fn GetMessageW(
        lpMsg: *mut MSG,
        hWnd: HWND,
        wMsgFilterMin: UINT,
        wMsgFilterMax: UINT,
    ) -> BOOL;
    pub(crate) fn IsDialogMessageW(hDlg: HWND, lpMsg: *mut MSG) -> BOOL;
    pub(crate) fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    pub(crate) fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    pub(crate) fn PostQuitMessage(nExitCode: i32);
    pub(crate) fn PostMessageW(hwnd: HWND, msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    pub(crate) fn SendMessageW(hwnd: HWND, msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub(crate) fn SendMessageTimeoutW(
        hwnd: HWND,
        msg: UINT,
        wParam: WPARAM,
        lParam: LPARAM,
        fuFlags: UINT,
        uTimeout: UINT,
        lpdwResult: *mut usize,
    ) -> LRESULT;
    pub(crate) fn MoveWindow(
        hwnd: HWND,
        x: i32,
        y: i32,
        nWidth: i32,
        nHeight: i32,
        bRepaint: BOOL,
    ) -> BOOL;
    pub(crate) fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    pub(crate) fn SetFocus(hwnd: HWND) -> HWND;
    pub(crate) fn GetFocus() -> HWND;
    pub(crate) fn GetKeyState(nVirtKey: i32) -> i16;
    pub(crate) fn InvalidateRect(hwnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    pub(crate) fn GetComboBoxInfo(hwndCombo: HWND, pcbi: *mut COMBOBOXINFO) -> BOOL;
    pub(crate) fn MessageBoxW(
        hwnd: HWND,
        lpText: *const u16,
        lpCaption: *const u16,
        uType: UINT,
    ) -> i32;
    pub(crate) fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    pub(crate) fn LoadIconW(hInstance: HINSTANCE, lpIconName: *const u16) -> HICON;
    pub(crate) fn DestroyIcon(hIcon: HICON) -> BOOL;
    pub(crate) fn GetSysColorBrush(nIndex: i32) -> HBRUSH;
    pub(crate) fn GetDC(hWnd: HWND) -> HDC;
    pub(crate) fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
    pub(crate) fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    pub(crate) fn MonitorFromPoint(pt: POINT, dwFlags: DWORD) -> HMONITOR;
    pub(crate) fn GetMonitorInfoW(hMonitor: HMONITOR, lpmi: *mut MONITORINFO) -> BOOL;
    pub(crate) fn SystemParametersInfoW(
        uiAction: UINT,
        uiParam: UINT,
        pvParam: *mut std::ffi::c_void,
        fWinIni: UINT,
    ) -> BOOL;
    pub(crate) fn GetDpiForWindow(hwnd: HWND) -> UINT;
    pub(crate) fn GetDpiForSystem() -> UINT;
    pub(crate) fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
    pub(crate) fn AdjustWindowRectExForDpi(
        lpRect: *mut RECT,
        dwStyle: DWORD,
        bMenu: BOOL,
        dwExStyle: DWORD,
        dpi: UINT,
    ) -> BOOL;
    pub(crate) fn OpenClipboard(hWndNewOwner: HWND) -> BOOL;
    pub(crate) fn CloseClipboard() -> BOOL;
    pub(crate) fn EmptyClipboard() -> BOOL;
    pub(crate) fn SetClipboardData(uFormat: UINT, hMem: HANDLE) -> HANDLE;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub(crate) fn SetDefaultDllDirectories(DirectoryFlags: DWORD) -> BOOL;
    pub(crate) fn GetFileAttributesW(lpFileName: *const u16) -> DWORD;
    pub(crate) fn MultiByteToWideChar(
        CodePage: UINT,
        dwFlags: DWORD,
        lpMultiByteStr: *const u8,
        cbMultiByte: i32,
        lpWideCharStr: *mut u16,
        cchWideChar: i32,
    ) -> i32;
    pub(crate) fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
    pub(crate) fn GetSystemDirectoryW(lpBuffer: *mut u16, uSize: UINT) -> UINT;
    pub(crate) fn CloseHandle(hObject: HANDLE) -> BOOL;
    pub(crate) fn GetLastError() -> DWORD;
    pub(crate) fn GlobalAlloc(uFlags: UINT, dwBytes: usize) -> HANDLE;
    pub(crate) fn GlobalLock(hMem: HANDLE) -> *mut std::ffi::c_void;
    pub(crate) fn GlobalUnlock(hMem: HANDLE) -> BOOL;
    pub(crate) fn GlobalFree(hMem: HANDLE) -> HANDLE;
    pub(crate) fn MoveFileExW(
        lpExistingFileName: *const u16,
        lpNewFileName: *const u16,
        dwFlags: DWORD,
    ) -> BOOL;
    pub(crate) fn CreateMutexW(
        lpMutexAttributes: *mut std::ffi::c_void,
        bInitialOwner: BOOL,
        lpName: *const u16,
    ) -> HANDLE;
    pub(crate) fn ReleaseMutex(hMutex: HANDLE) -> BOOL;
    pub(crate) fn WaitForSingleObject(hHandle: HANDLE, dwMilliseconds: DWORD) -> DWORD;
    pub(crate) fn CreateJobObjectW(
        lpJobAttributes: *mut std::ffi::c_void,
        lpName: *const u16,
    ) -> HANDLE;
    pub(crate) fn SetInformationJobObject(
        hJob: HANDLE,
        JobObjectInformationClass: i32,
        lpJobObjectInformation: *const std::ffi::c_void,
        cbJobObjectInformationLength: DWORD,
    ) -> BOOL;
    pub(crate) fn AssignProcessToJobObject(hJob: HANDLE, hProcess: HANDLE) -> BOOL;
    pub(crate) fn CreateToolhelp32Snapshot(dwFlags: DWORD, th32ProcessID: DWORD) -> HANDLE;
    pub(crate) fn Thread32First(hSnapshot: HANDLE, lpte: *mut THREADENTRY32) -> BOOL;
    pub(crate) fn Thread32Next(hSnapshot: HANDLE, lpte: *mut THREADENTRY32) -> BOOL;
    pub(crate) fn OpenThread(
        dwDesiredAccess: DWORD,
        bInheritHandle: BOOL,
        dwThreadId: DWORD,
    ) -> HANDLE;
    pub(crate) fn ResumeThread(hThread: HANDLE) -> DWORD;
    pub(crate) fn SystemTimeToTzSpecificLocalTime(
        lpTimeZoneInformation: *const std::ffi::c_void,
        lpUniversalTime: *const SYSTEMTIME,
        lpLocalTime: *mut SYSTEMTIME,
    ) -> BOOL;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    pub(crate) fn CreateFontIndirectW(lplf: *const LOGFONTW) -> HFONT;
    pub(crate) fn EnumFontFamiliesExW(
        hdc: HDC,
        lpLogfont: *const LOGFONTW,
        lpProc: unsafe extern "system" fn(
            *const LOGFONTW,
            *const std::ffi::c_void,
            DWORD,
            LPARAM,
        ) -> i32,
        lParam: LPARAM,
        dwFlags: DWORD,
    ) -> i32;
    pub(crate) fn CreateSolidBrush(color: DWORD) -> HBRUSH;
    pub(crate) fn SetTextColor(hdc: HDC, color: DWORD) -> DWORD;
    pub(crate) fn SetBkColor(hdc: HDC, color: DWORD) -> DWORD;
    pub(crate) fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    pub(crate) fn DeleteObject(ho: HANDLE) -> BOOL;
}

#[link(name = "comctl32")]
unsafe extern "system" {
    pub(crate) fn InitCommonControlsEx(picce: *const INITCOMMONCONTROLSEX) -> BOOL;
}

#[link(name = "ole32")]
unsafe extern "system" {
    pub(crate) fn CoInitializeEx(pvReserved: *mut std::ffi::c_void, dwCoInit: DWORD) -> i32;
    pub(crate) fn CoUninitialize();
    pub(crate) fn CoCreateInstance(
        rclsid: *const GUID,
        pUnkOuter: *mut std::ffi::c_void,
        dwClsContext: DWORD,
        riid: *const GUID,
        ppv: *mut *mut std::ffi::c_void,
    ) -> i32;
    pub(crate) fn CoTaskMemFree(pv: *mut std::ffi::c_void);
}

#[link(name = "shell32")]
unsafe extern "system" {
    pub(crate) fn DragAcceptFiles(hWnd: HWND, fAccept: BOOL);
    pub(crate) fn DragQueryFileW(hDrop: usize, iFile: UINT, lpszFile: *mut u16, cch: UINT) -> UINT;
    pub(crate) fn DragFinish(hDrop: usize);
    pub(crate) fn ExtractIconExW(
        lpszFile: *const u16,
        nIconIndex: i32,
        phiconLarge: *mut HICON,
        phiconSmall: *mut HICON,
        nIcons: UINT,
    ) -> UINT;
    pub(crate) fn SHCreateItemFromParsingName(
        pszPath: *const u16,
        pbc: *mut std::ffi::c_void,
        riid: *const GUID,
        ppv: *mut *mut std::ffi::c_void,
    ) -> i32;
}

#[cfg(all(test, target_pointer_width = "64"))]
mod tests {
    use super::*;
    use std::mem::{align_of, size_of};

    #[test]
    fn test_win32_ffi_struct_layouts_x64() {
        assert_eq!(size_of::<POINT>(), 8);
        assert_eq!(size_of::<RECT>(), 16);
        assert_eq!(size_of::<SYSTEMTIME>(), 16);
        assert_eq!(size_of::<COPYDATASTRUCT>(), 24);
        assert_eq!(size_of::<MINMAXINFO>(), 40);
        assert_eq!(size_of::<MONITORINFO>(), 40);
        assert_eq!(size_of::<WNDCLASSEXW>(), 80);
        assert_eq!(size_of::<INITCOMMONCONTROLSEX>(), 8);
        assert_eq!(size_of::<JOBOBJECT_BASIC_LIMIT_INFORMATION>(), 64);
        assert_eq!(size_of::<IO_COUNTERS>(), 48);
        assert_eq!(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>(), 144);
        assert_eq!(size_of::<THREADENTRY32>(), 28);
        assert_eq!(size_of::<COMBOBOXINFO>(), 64);
        assert_eq!(size_of::<LOGFONTW>(), 92);

        assert_eq!(align_of::<COPYDATASTRUCT>(), 8);
        assert_eq!(align_of::<WNDCLASSEXW>(), 8);
        assert_eq!(align_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>(), 8);
        assert_eq!(align_of::<COMBOBOXINFO>(), 8);
    }
}
