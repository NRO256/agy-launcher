#![allow(non_snake_case)]

use super::types::*;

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
    pub(crate) fn EnableWindow(hwnd: HWND, bEnable: BOOL) -> BOOL;
    pub(crate) fn IsWindowEnabled(hwnd: HWND) -> BOOL;
    pub(crate) fn IsWindowVisible(hwnd: HWND) -> BOOL;
    pub(crate) fn IsChild(hWndParent: HWND, hWnd: HWND) -> BOOL;
    pub(crate) fn IsWindow(hwnd: HWND) -> BOOL;
    pub(crate) fn GetLastActivePopup(hWnd: HWND) -> HWND;
    pub(crate) fn GetClassNameW(hWnd: HWND, lpClassName: *mut u16, nMaxCount: i32) -> i32;
    pub(crate) fn SetWindowLongPtrW(hWnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
    pub(crate) fn GetWindowLongPtrW(hWnd: HWND, nIndex: i32) -> isize;
    pub(crate) fn CreateMenu() -> HMENU;
    pub(crate) fn CreatePopupMenu() -> HMENU;
    pub(crate) fn AppendMenuW(
        hMenu: HMENU,
        uFlags: UINT,
        uIDNewItem: usize,
        lpNewItem: *const u16,
    ) -> BOOL;
    pub(crate) fn DestroyMenu(hMenu: HMENU) -> BOOL;
    pub(crate) fn TrackPopupMenu(
        hMenu: HMENU,
        uFlags: UINT,
        x: i32,
        y: i32,
        nReserved: i32,
        hWnd: HWND,
        prcRect: *const RECT,
    ) -> i32;
    pub(crate) fn ClientToScreen(hWnd: HWND, lpPoint: *mut POINT) -> BOOL;
    pub(crate) fn SetTimer(
        hWnd: HWND,
        nIDEvent: usize,
        uElapse: UINT,
        lpTimerFunc: *const std::ffi::c_void,
    ) -> usize;
    pub(crate) fn KillTimer(hWnd: HWND, uIDEvent: usize) -> BOOL;
    pub(crate) fn FillRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    pub(crate) fn FrameRect(hDC: HDC, lprc: *const RECT, hbr: HBRUSH) -> i32;
    pub(crate) fn DrawFocusRect(hDC: HDC, lprc: *const RECT) -> BOOL;
    pub(crate) fn DrawTextW(
        hdc: HDC,
        lpchText: *const u16,
        cchText: i32,
        lprc: *mut RECT,
        format: UINT,
    ) -> i32;
    pub(crate) fn GetWindowPlacement(hWnd: HWND, lpwndpl: *mut WINDOWPLACEMENT) -> BOOL;
    pub(crate) fn MonitorFromRect(lprc: *const RECT, dwFlags: DWORD) -> HMONITOR;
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
    pub(crate) fn GetNextDlgTabItem(hDlg: HWND, hCtl: HWND, bPrevious: BOOL) -> HWND;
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
    pub(crate) fn SetWindowPos(
        hWnd: HWND,
        hWndInsertAfter: HWND,
        X: i32,
        Y: i32,
        cx: i32,
        cy: i32,
        uFlags: UINT,
    ) -> BOOL;
    pub(crate) fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    pub(crate) fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    pub(crate) fn SetFocus(hwnd: HWND) -> HWND;
    pub(crate) fn GetFocus() -> HWND;
    pub(crate) fn GetKeyState(nVirtKey: i32) -> i16;
    pub(crate) fn InvalidateRect(hwnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    pub(crate) fn RedrawWindow(
        hWnd: HWND,
        lprcUpdate: *const RECT,
        hrgnUpdate: HANDLE,
        flags: UINT,
    ) -> BOOL;
    pub(crate) fn GetComboBoxInfo(hwndCombo: HWND, pcbi: *mut COMBOBOXINFO) -> BOOL;
    pub(crate) fn MessageBoxW(
        hwnd: HWND,
        lpText: *const u16,
        lpCaption: *const u16,
        uType: UINT,
    ) -> i32;
    pub(crate) fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    pub(crate) fn LoadIconW(hInstance: HINSTANCE, lpIconName: *const u16) -> HICON;
    pub(crate) fn LoadImageW(
        hInst: HINSTANCE,
        name: *const u16,
        imgType: UINT,
        cx: i32,
        cy: i32,
        fuLoad: UINT,
    ) -> HANDLE;
    pub(crate) fn GetSystemMetricsForDpi(nIndex: i32, dpi: UINT) -> i32;
    pub(crate) fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    pub(crate) fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    pub(crate) fn DestroyIcon(hIcon: HICON) -> BOOL;
    pub(crate) fn GetSysColorBrush(nIndex: i32) -> HBRUSH;
    pub(crate) fn GetDC(hWnd: HWND) -> HDC;
    pub(crate) fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
    pub(crate) fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    pub(crate) fn MonitorFromPoint(pt: POINT, dwFlags: DWORD) -> HMONITOR;
    pub(crate) fn MonitorFromWindow(hwnd: HWND, dwFlags: DWORD) -> HMONITOR;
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
    pub(crate) fn GetSystemDirectoryW(lpBuffer: *mut u16, uSize: UINT) -> UINT;
    pub(crate) fn FindFirstFileW(
        lpFileName: *const u16,
        lpFindFileData: *mut WIN32_FIND_DATAW,
    ) -> HANDLE;
    pub(crate) fn FindClose(hFindFile: HANDLE) -> BOOL;
    pub(crate) fn MultiByteToWideChar(
        CodePage: UINT,
        dwFlags: DWORD,
        lpMultiByteStr: *const u8,
        cbMultiByte: i32,
        lpWideCharStr: *mut u16,
        cchWideChar: i32,
    ) -> i32;
    pub(crate) fn GetModuleHandleW(lpModuleName: *const u16) -> HINSTANCE;
    pub(crate) fn LoadLibraryExW(
        lpLibFileName: *const u16,
        hFile: HANDLE,
        dwFlags: DWORD,
    ) -> HINSTANCE;
    pub(crate) fn GetProcAddress(
        hModule: HINSTANCE,
        lpProcName: *const u8,
    ) -> Option<unsafe extern "system" fn() -> isize>;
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
    pub(crate) fn CreatePen(iStyle: i32, cWidth: i32, color: DWORD) -> HPEN;
    pub(crate) fn SelectObject(hdc: HDC, h: HANDLE) -> HANDLE;
    pub(crate) fn MoveToEx(hdc: HDC, x: i32, y: i32, lppt: *mut POINT) -> BOOL;
    pub(crate) fn LineTo(hdc: HDC, x: i32, y: i32) -> BOOL;
    pub(crate) fn Rectangle(hdc: HDC, left: i32, top: i32, right: i32, bottom: i32) -> BOOL;
    pub(crate) fn SetTextColor(hdc: HDC, color: DWORD) -> DWORD;
    pub(crate) fn SetBkColor(hdc: HDC, color: DWORD) -> DWORD;
    pub(crate) fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    pub(crate) fn DeleteObject(ho: HANDLE) -> BOOL;
}

#[link(name = "comctl32")]
unsafe extern "system" {
    pub(crate) fn InitCommonControlsEx(picce: *const INITCOMMONCONTROLSEX) -> BOOL;
    pub(crate) fn SetWindowSubclass(
        hWnd: HWND,
        pfnSubclass: SUBCLASSPROC,
        uIdSubclass: usize,
        dwRefData: usize,
    ) -> BOOL;
    pub(crate) fn DefSubclassProc(
        hWnd: HWND,
        uMsg: UINT,
        wParam: WPARAM,
        lParam: LPARAM,
    ) -> LRESULT;
    pub(crate) fn RemoveWindowSubclass(
        hWnd: HWND,
        pfnSubclass: SUBCLASSPROC,
        uIdSubclass: usize,
    ) -> BOOL;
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

#[link(name = "oleaut32")]
unsafe extern "system" {
    pub(crate) fn SysAllocString(psz: *const u16) -> *const u16;
    pub(crate) fn SysFreeString(bstrString: *const u16);
}

#[link(name = "shell32")]
unsafe extern "system" {
    pub(crate) fn DragAcceptFiles(hWnd: HWND, fAccept: BOOL);
    pub(crate) fn DragQueryFileW(hDrop: usize, iFile: UINT, lpszFile: *mut u16, cch: UINT) -> UINT;
    pub(crate) fn DragFinish(hDrop: usize);
    pub(crate) fn SHCreateItemFromParsingName(
        pszPath: *const u16,
        pbc: *mut std::ffi::c_void,
        riid: *const GUID,
        ppv: *mut *mut std::ffi::c_void,
    ) -> i32;
    pub(crate) fn ShellExecuteW(
        hwnd: HWND,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> HINSTANCE;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    pub(crate) fn RegGetValueW(
        hkey: isize,
        lpSubKey: *const u16,
        lpValue: *const u16,
        dwFlags: DWORD,
        pdwType: *mut DWORD,
        pvData: *mut std::ffi::c_void,
        pcbData: *mut DWORD,
    ) -> i32;
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    pub(crate) fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *const std::ffi::c_void,
        cbAttribute: DWORD,
    ) -> i32;
}

#[link(name = "uxtheme")]
unsafe extern "system" {
    pub(crate) fn SetWindowTheme(
        hwnd: HWND,
        pszSubAppName: *const u16,
        pszSubIdList: *const u16,
    ) -> i32;
}
