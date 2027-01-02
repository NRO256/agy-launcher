use super::types::{DWORD, GUID, HANDLE, LRESULT, UINT, WPARAM};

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

pub(crate) const FOS_NOCHANGEDIR: DWORD = 0x0000_0008;
pub(crate) const FOS_PICKFOLDERS: DWORD = 0x0000_0020;
pub(crate) const FOS_FORCEFILESYSTEM: DWORD = 0x0000_0040;
pub(crate) const FOS_PATHMUSTEXIST: DWORD = 0x0000_0800;
pub(crate) const SIGDN_FILESYSPATH: DWORD = 0x8005_8000;
pub(crate) const HRESULT_CANCELLED: i32 = 0x8007_04C7_u32 as i32;

// Window styles
pub(crate) const WS_OVERLAPPED: DWORD = 0x0000_0000;
pub(crate) const WS_POPUP: DWORD = 0x8000_0000;
pub(crate) const WS_CAPTION: DWORD = 0x00C0_0000;
pub(crate) const WS_SYSMENU: DWORD = 0x0008_0000;
pub(crate) const WS_THICKFRAME: DWORD = 0x0004_0000;
pub(crate) const WS_MINIMIZEBOX: DWORD = 0x0002_0000;
pub(crate) const WS_MAXIMIZEBOX: DWORD = 0x0001_0000;
pub(crate) const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
pub(crate) const WS_CLIPSIBLINGS: DWORD = 0x0400_0000;
pub(crate) const WS_CHILD: DWORD = 0x4000_0000;
pub(crate) const WS_VISIBLE: DWORD = 0x1000_0000;
pub(crate) const WS_TABSTOP: DWORD = 0x0001_0000;
pub(crate) const WS_GROUP: DWORD = 0x0002_0000;
pub(crate) const WS_VSCROLL: DWORD = 0x0020_0000;
pub(crate) const WS_HSCROLL: DWORD = 0x0010_0000;
pub(crate) const WS_BORDER: DWORD = 0x0080_0000;
pub(crate) const WS_EX_DLGMODALFRAME: DWORD = 0x0000_0001;
pub(crate) const WS_EX_TRANSPARENT: DWORD = 0x0000_0020;

pub(crate) const CW_USEDEFAULT: i32 = 0x8000_0000_u32 as i32;
pub(crate) const SW_HIDE: i32 = 0;
pub(crate) const SW_SHOWNORMAL: i32 = 1;
pub(crate) const SW_SHOWMINIMIZED: i32 = 2;
pub(crate) const SW_SHOWMAXIMIZED: i32 = 3;
pub(crate) const SW_SHOW: i32 = 5;
pub(crate) const SW_RESTORE: i32 = 9;
pub(crate) const WPF_RESTORETOMAXIMIZED: UINT = 0x0002;
pub(crate) const HWND_BOTTOM: isize = 1;
pub(crate) const SWP_NOSIZE: UINT = 0x0001;
pub(crate) const SWP_NOMOVE: UINT = 0x0002;
pub(crate) const SWP_NOACTIVATE: UINT = 0x0010;
pub(crate) const SWP_FRAMECHANGED: UINT = 0x0020;

// Menu
pub(crate) const MF_STRING: UINT = 0x0000;
pub(crate) const MF_GRAYED: UINT = 0x0001;
pub(crate) const MF_POPUP: UINT = 0x0010;
pub(crate) const MF_SEPARATOR: UINT = 0x0800;
pub(crate) const TPM_LEFTALIGN: UINT = 0x0000;
pub(crate) const TPM_TOPALIGN: UINT = 0x0000;
pub(crate) const TPM_RIGHTBUTTON: UINT = 0x0002;
pub(crate) const TPM_NONOTIFY: UINT = 0x0080;
pub(crate) const TPM_RETURNCMD: UINT = 0x0100;
pub(crate) const IDM_HELP_PORTAL: usize = 40001;
pub(crate) const IDM_HELP_RELEASES: usize = 40002;
pub(crate) const IDM_HELP_ABOUT: usize = 40003;
pub(crate) const GWL_STYLE: i32 = -16;
pub(crate) const GWLP_USERDATA: i32 = -21;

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

pub(crate) const ES_MULTILINE: DWORD = 0x0004;
pub(crate) const ES_AUTOVSCROLL: DWORD = 0x0040;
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
pub(crate) const EN_CHANGE: u16 = 0x0300;
pub(crate) const BN_CLICKED: u16 = 0;

// Messages
pub(crate) const WM_CREATE: UINT = 0x0001;
pub(crate) const WM_DESTROY: UINT = 0x0002;
pub(crate) const WM_SIZE: UINT = 0x0005;
pub(crate) const WM_SETFOCUS: UINT = 0x0007;
pub(crate) const WM_KILLFOCUS: UINT = 0x0008;
pub(crate) const WM_SETREDRAW: UINT = 0x000B;
pub(crate) const WM_SETTEXT: UINT = 0x000C;
pub(crate) const WM_GETTEXT: UINT = 0x000D;
pub(crate) const WM_GETTEXTLENGTH: UINT = 0x000E;
pub(crate) const WM_PAINT: UINT = 0x000F;
pub(crate) const WM_CLOSE: UINT = 0x0010;
pub(crate) const WM_ERASEBKGND: UINT = 0x0014;
pub(crate) const WM_SYSCOLORCHANGE: UINT = 0x0015;
pub(crate) const WM_SETTINGCHANGE: UINT = 0x001A;
pub(crate) const WM_GETMINMAXINFO: UINT = 0x0024;
pub(crate) const WM_SETFONT: UINT = 0x0030;
pub(crate) const WM_GETFONT: UINT = 0x0031;
pub(crate) const WM_COPYDATA: UINT = 0x004A;
pub(crate) const WM_NOTIFY: UINT = 0x004E;
pub(crate) const WM_CONTEXTMENU: UINT = 0x007B;
pub(crate) const WM_SETICON: UINT = 0x0080;
pub(crate) const WM_NCDESTROY: UINT = 0x0082;
pub(crate) const WM_KEYDOWN: UINT = 0x0100;
pub(crate) const WM_CHAR: UINT = 0x0102;
pub(crate) const WM_SYSKEYDOWN: UINT = 0x0104;
pub(crate) const WM_SYSKEYUP: UINT = 0x0105;
pub(crate) const WM_SYSCHAR: UINT = 0x0106;
pub(crate) const WM_COMMAND: UINT = 0x0111;
pub(crate) const WM_TIMER: UINT = 0x0113;
pub(crate) const WM_QUERYUISTATE: UINT = 0x0129;
pub(crate) const UISF_HIDEACCEL: usize = 0x0002;
pub(crate) const WM_CTLCOLOREDIT: UINT = 0x0133;
pub(crate) const WM_CTLCOLORLISTBOX: UINT = 0x0134;
pub(crate) const WM_CTLCOLORBTN: UINT = 0x0135;
pub(crate) const WM_CTLCOLORSTATIC: UINT = 0x0138;
pub(crate) const WM_DPICHANGED: UINT = 0x02E0;
pub(crate) const WM_DROPFILES: UINT = 0x0233;
pub(crate) const WM_APP: UINT = 0x8000;
pub(crate) const DM_GETDEFID: UINT = 0x0400;
pub(crate) const DC_HASDEFID: LRESULT = 0x534B;
pub(crate) const SMTO_ABORTIFHUNG: UINT = 0x0002;

pub(crate) const SIZE_MINIMIZED: WPARAM = 1;

pub(crate) const VK_TAB: usize = 0x09;
pub(crate) const VK_RETURN: usize = 0x0D;
pub(crate) const VK_SHIFT: i32 = 0x10;
pub(crate) const VK_CONTROL: i32 = 0x11;
pub(crate) const VK_MENU: i32 = 0x12;
pub(crate) const VK_ESCAPE: usize = 0x1B;
pub(crate) const VK_A: usize = 0x41;
pub(crate) const VK_F5: usize = 0x74;
pub(crate) const VK_F10: usize = 0x79;

// System / Accessibility / Theme
pub(crate) const SPI_GETHIGHCONTRAST: UINT = 0x0042;
pub(crate) const SPI_SETHIGHCONTRAST: UINT = 0x0043;
pub(crate) const HCF_HIGHCONTRASTON: DWORD = 0x0000_0001;
pub(crate) const MONITOR_DEFAULTTONEAREST: DWORD = 0x0000_0002;
pub(crate) const TRANSPARENT: i32 = 1;
pub(crate) const RDW_INVALIDATE: UINT = 0x0001;
pub(crate) const RDW_ERASE: UINT = 0x0004;
pub(crate) const RDW_ALLCHILDREN: UINT = 0x0080;
pub(crate) const RDW_UPDATENOW: UINT = 0x0100;

// MessageBox
pub(crate) const MB_OK: UINT = 0x0000_0000;
pub(crate) const MB_YESNO: UINT = 0x0000_0004;
pub(crate) const MB_ICONERROR: UINT = 0x0000_0010;
pub(crate) const MB_ICONWARNING: UINT = 0x0000_0030;
pub(crate) const MB_DEFBUTTON2: UINT = 0x0000_0100;
pub(crate) const IDYES: i32 = 6;
pub(crate) const IDOK: usize = 1;
pub(crate) const IDCANCEL: usize = 2;

// Colors / Cursors / Icons / DWM / Registry
pub(crate) const COLOR_BTNFACE: i32 = 15;
pub(crate) const IDC_ARROW: usize = 32512;
pub(crate) const IDI_APPLICATION: usize = 32512;
pub(crate) const ICON_SMALL: WPARAM = 0;
pub(crate) const ICON_BIG: WPARAM = 1;
pub(crate) const IMAGE_ICON: UINT = 1;
pub(crate) const LR_DEFAULTCOLOR: UINT = 0x0000;
pub(crate) const SM_CXICON: i32 = 11;
pub(crate) const SM_CYICON: i32 = 12;
pub(crate) const SM_CXSMICON: i32 = 49;
pub(crate) const SM_CYSMICON: i32 = 50;
pub(crate) const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
pub(crate) const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
pub(crate) const DWMWCP_ROUND: i32 = 2;
pub(crate) const HKEY_CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
pub(crate) const RRF_RT_REG_DWORD: DWORD = 0x0000_0010;
pub(crate) const DT_LEFT: UINT = 0x0000;
pub(crate) const DT_CENTER: UINT = 0x0001;
pub(crate) const DT_VCENTER: UINT = 0x0004;
pub(crate) const DT_WORDBREAK: UINT = 0x0010;
pub(crate) const DT_SINGLELINE: UINT = 0x0020;
pub(crate) const DT_CALCRECT: UINT = 0x0400;
pub(crate) const DT_NOPREFIX: UINT = 0x0800;
pub(crate) const DT_END_ELLIPSIS: UINT = 0x0000_8000;
pub(crate) const DT_HIDEPREFIX: UINT = 0x0010_0000;
pub(crate) const PS_SOLID: i32 = 0;

// Clipboard
pub(crate) const GMEM_MOVEABLE: UINT = 0x0002;
pub(crate) const CF_UNICODETEXT: UINT = 13;

// DPI
pub(crate) const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

// Common Controls
pub(crate) const ICC_LISTVIEW_CLASSES: DWORD = 0x0000_0001;
pub(crate) const ICC_TAB_CLASSES: DWORD = 0x0000_0008;
pub(crate) const ICC_STANDARD_CLASSES: DWORD = 0x0000_4000;

// Tab Control
pub(crate) const TCS_TABS: DWORD = 0x0000;
pub(crate) const TCIF_TEXT: UINT = 0x0001;
pub(crate) const TCM_GETITEMCOUNT: UINT = 0x1304;
pub(crate) const TCM_GETITEMRECT: UINT = 0x130A;
pub(crate) const TCM_GETCURSEL: UINT = 0x130B;
pub(crate) const TCM_SETCURSEL: UINT = 0x130C;
pub(crate) const TCM_ADJUSTRECT: UINT = 0x1328;
pub(crate) const TCM_GETITEMW: UINT = 0x133C;
pub(crate) const TCM_INSERTITEMW: UINT = 0x133E;
pub(crate) const TCN_SELCHANGE: UINT = (-551i32) as UINT;

// ListView
pub(crate) const LVS_REPORT: DWORD = 0x0001;
pub(crate) const LVS_SINGLESEL: DWORD = 0x0004;
pub(crate) const LVS_SHOWSELALWAYS: DWORD = 0x0008;
pub(crate) const LVS_EX_FULLROWSELECT: DWORD = 0x0000_0020;
pub(crate) const LVS_EX_DOUBLEBUFFER: DWORD = 0x0001_0000;
pub(crate) const LVCF_FMT: UINT = 0x0001;
pub(crate) const LVCF_WIDTH: UINT = 0x0002;
pub(crate) const LVCF_TEXT: UINT = 0x0004;
pub(crate) const LVCF_SUBITEM: UINT = 0x0008;
pub(crate) const LVCFMT_LEFT: i32 = 0x0000;
pub(crate) const LVIF_TEXT: UINT = 0x0001;
pub(crate) const LVIF_STATE: UINT = 0x0008;
pub(crate) const LVIS_FOCUSED: UINT = 0x0001;
pub(crate) const LVIS_SELECTED: UINT = 0x0002;
pub(crate) const LVNI_SELECTED: WPARAM = 0x0002;
pub(crate) const LVIR_BOUNDS: i32 = 0;
pub(crate) const LVM_SETBKCOLOR: UINT = 0x1001;
pub(crate) const LVM_DELETEALLITEMS: UINT = 0x1009;
pub(crate) const LVM_GETNEXTITEM: UINT = 0x100C;
pub(crate) const LVM_GETITEMRECT: UINT = 0x100E;
pub(crate) const LVM_ENSUREVISIBLE: UINT = 0x1013;
pub(crate) const LVM_SETCOLUMNWIDTH: UINT = 0x101E;
pub(crate) const LVM_GETHEADER: UINT = 0x101F;
pub(crate) const LVM_SETTEXTCOLOR: UINT = 0x1024;
pub(crate) const LVM_SETTEXTBKCOLOR: UINT = 0x1026;
pub(crate) const LVM_SETITEMSTATE: UINT = 0x102B;
pub(crate) const LVM_SETEXTENDEDLISTVIEWSTYLE: UINT = 0x1036;
pub(crate) const LVM_INSERTITEMW: UINT = 0x104D;
pub(crate) const LVM_GETCOLUMNW: UINT = 0x105F;
pub(crate) const LVM_INSERTCOLUMNW: UINT = 0x1061;
pub(crate) const LVM_SETITEMTEXTW: UINT = 0x1074;
pub(crate) const NM_DBLCLK: UINT = (-3i32) as UINT;
pub(crate) const NM_RETURN: UINT = (-4i32) as UINT;
pub(crate) const NM_CUSTOMDRAW: UINT = (-12i32) as UINT;
pub(crate) const LVN_ITEMCHANGED: UINT = (-101i32) as UINT;
pub(crate) const CDDS_PREPAINT: DWORD = 0x0000_0001;
pub(crate) const CDDS_POSTPAINT: DWORD = 0x0000_0002;
pub(crate) const CDDS_ITEMPREPAINT: DWORD = 0x0001_0001;
pub(crate) const CDRF_DODEFAULT: LRESULT = 0x0000_0000;
pub(crate) const CDRF_NEWFONT: LRESULT = 0x0000_0002;
pub(crate) const CDRF_SKIPDEFAULT: LRESULT = 0x0000_0004;
pub(crate) const CDRF_NOTIFYPOSTPAINT: LRESULT = 0x0000_0010;
pub(crate) const CDRF_NOTIFYITEMDRAW: LRESULT = 0x0000_0020;

// Font
pub(crate) const FW_NORMAL: i32 = 400;
pub(crate) const FW_SEMIBOLD: i32 = 600;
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
pub(crate) const CP_ACP: UINT = 0;
