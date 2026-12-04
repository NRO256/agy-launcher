mod constants;
mod funcs;
mod types;

pub(crate) use constants::*;
pub(crate) use funcs::*;
pub(crate) use types::*;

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
        assert_eq!(size_of::<NMHDR>(), 24);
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
