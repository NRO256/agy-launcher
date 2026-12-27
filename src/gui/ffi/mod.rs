mod constants;
mod funcs;
mod types;

pub(crate) use constants::*;
pub(crate) use funcs::*;
pub(crate) use types::*;

#[cfg(all(test, target_pointer_width = "64"))]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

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
        assert_eq!(size_of::<NMHDR>(), 24);
        assert_eq!(size_of::<TCITEMW>(), 40);
        assert_eq!(size_of::<LVCOLUMNW>(), 56);
        assert_eq!(size_of::<LVITEMW>(), 88);
        assert_eq!(size_of::<NMLISTVIEW>(), 64);
        assert_eq!(size_of::<NMITEMACTIVATE>(), 72);
        assert_eq!(size_of::<WINDOWPLACEMENT>(), 44);
        assert_eq!(size_of::<JOBOBJECT_BASIC_LIMIT_INFORMATION>(), 64);
        assert_eq!(size_of::<IO_COUNTERS>(), 48);
        assert_eq!(size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>(), 144);
        assert_eq!(size_of::<THREADENTRY32>(), 28);
        assert_eq!(size_of::<COMBOBOXINFO>(), 64);
        assert_eq!(size_of::<LOGFONTW>(), 92);

        assert_eq!(offset_of!(TCITEMW, pszText), 16);
        assert_eq!(offset_of!(TCITEMW, lParam), 32);
        assert_eq!(offset_of!(LVCOLUMNW, pszText), 16);
        assert_eq!(offset_of!(LVCOLUMNW, iSubItem), 28);
        assert_eq!(offset_of!(LVITEMW, pszText), 24);
        assert_eq!(offset_of!(LVITEMW, lParam), 40);
        assert_eq!(offset_of!(LVITEMW, puColumns), 64);
        assert_eq!(offset_of!(NMLISTVIEW, iItem), 24);
        assert_eq!(offset_of!(NMLISTVIEW, uNewState), 32);
        assert_eq!(offset_of!(NMLISTVIEW, uOldState), 36);
        assert_eq!(offset_of!(NMLISTVIEW, uChanged), 40);
        assert_eq!(offset_of!(NMLISTVIEW, lParam), 56);
        assert_eq!(offset_of!(NMITEMACTIVATE, iItem), 24);
        assert_eq!(offset_of!(NMITEMACTIVATE, lParam), 56);
        assert_eq!(offset_of!(NMITEMACTIVATE, uKeyFlags), 64);
        assert_eq!(offset_of!(WINDOWPLACEMENT, rcNormalPosition), 28);

        assert_eq!(align_of::<COPYDATASTRUCT>(), 8);
        assert_eq!(align_of::<WNDCLASSEXW>(), 8);
        assert_eq!(align_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>(), 8);
        assert_eq!(align_of::<COMBOBOXINFO>(), 8);
        assert_eq!(align_of::<NMLISTVIEW>(), 8);
        assert_eq!(align_of::<NMITEMACTIVATE>(), 8);
    }
}
