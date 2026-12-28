use std::path::PathBuf;

use crate::Win32Error;

/// Active Windows File Explorer / Desktop selection context under the cursor.
#[derive(Debug, Clone, Default)]
pub struct ExplorerContext {
    pub is_explorer_or_desktop: bool,
    pub selected_files: Vec<PathBuf>,
}

#[cfg(windows)]
mod imp {
    use std::path::PathBuf;

    use windows::core::{Interface, VARIANT};
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, POINT, TRUE};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IServiceProvider,
        CLSCTX_ALL, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        IFolderView, IShellBrowser, IShellItemArray, IShellWindows, IWebBrowserApp, ShellWindows,
        CSIDL_DESKTOP, SID_STopLevelBrowser, SIGDN_FILESYSPATH, SVGIO_SELECTION, SWC_DESKTOP,
        SWFO_NEEDDISPATCH,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumChildWindows, GetAncestor, GetClassNameW, IsWindowVisible, WindowFromPoint, GA_ROOT,
    };

    use super::ExplorerContext;
    use crate::Win32Error;

    struct ComGuard;

    impl Drop for ComGuard {
        fn drop(&mut self) {
            unsafe {
                CoUninitialize();
            }
        }
    }

    fn get_window_class(hwnd: HWND) -> String {
        let mut buf = [0u16; 256];
        let len = unsafe { GetClassNameW(hwnd, &mut buf) };
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }

    /// Find the active tab child HWND (`ShellTabWindowClass`) inside a Windows 11 tabbed Explorer window.
    fn find_active_explorer_tab(root_hwnd: HWND) -> Option<HWND> {
        unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            if IsWindowVisible(hwnd).as_bool() {
                let class_name = get_window_class(hwnd);
                if class_name == "ShellTabWindowClass" {
                    let out = &mut *(lparam.0 as *mut Option<HWND>);
                    *out = Some(hwnd);
                    return BOOL(0);
                }
            }
            TRUE
        }

        let mut active_tab: Option<HWND> = None;
        unsafe {
            let _ = EnumChildWindows(
                root_hwnd,
                Some(enum_proc),
                LPARAM(&mut active_tab as *mut Option<HWND> as isize),
            );
        }
        active_tab
    }

    unsafe fn extract_selected_files_from_browser(
        browser: &IShellBrowser,
    ) -> Result<Vec<PathBuf>, Win32Error> {
        let shell_view = browser
            .QueryActiveShellView()
            .map_err(|e| Win32Error::ShellQueryFailed(e.to_string()))?;

        let folder_view: IFolderView = shell_view
            .cast()
            .map_err(|e| Win32Error::ShellQueryFailed(e.to_string()))?;

        let items: IShellItemArray = match folder_view.Items(SVGIO_SELECTION) {
            Ok(arr) => arr,
            Err(_) => return Ok(Vec::new()),
        };

        let count = items.GetCount().unwrap_or(0);
        let mut paths = Vec::with_capacity(count as usize);

        for i in 0..count {
            let Ok(item) = items.GetItemAt(i) else {
                continue;
            };
            let Ok(raw_path) = item.GetDisplayName(SIGDN_FILESYSPATH) else {
                continue;
            };

            if !raw_path.is_null() {
                if let Ok(path_str) = raw_path.to_string() {
                    let pb = PathBuf::from(path_str);
                    if pb.is_file() || pb.is_dir() {
                        paths.push(pb);
                    }
                }
                CoTaskMemFree(Some(raw_path.0 as *const _));
            }
        }

        Ok(paths)
    }

    pub fn get_selected_explorer_files(
        cursor_x: i32,
        cursor_y: i32,
    ) -> Result<ExplorerContext, Win32Error> {
        unsafe {
            let point_hwnd = WindowFromPoint(POINT {
                x: cursor_x,
                y: cursor_y,
            });
            if point_hwnd.0.is_null() {
                return Ok(ExplorerContext::default());
            }

            let root_hwnd = GetAncestor(point_hwnd, GA_ROOT);
            let target_hwnd = if root_hwnd.0.is_null() {
                point_hwnd
            } else {
                root_hwnd
            };
            let class_name = get_window_class(target_hwnd);

            let is_desktop = matches!(class_name.as_str(), "Progman" | "WorkerW");
            let is_explorer = matches!(class_name.as_str(), "CabinetWClass" | "ExploreWClass");

            if !is_desktop && !is_explorer {
                return Ok(ExplorerContext::default());
            }

            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let _com_guard = if hr.is_ok() { Some(ComGuard) } else { None };

            let shell_windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)
                .map_err(|e| Win32Error::ShellQueryFailed(e.to_string()))?;

            if is_desktop {
                let loc = VARIANT::from(CSIDL_DESKTOP as i32);
                let empty = VARIANT::default();
                let mut desktop_hwnd = 0i32;

                let dispatch = shell_windows
                    .FindWindowSW(
                        &loc,
                        &empty,
                        SWC_DESKTOP,
                        &mut desktop_hwnd,
                        SWFO_NEEDDISPATCH,
                    )
                    .map_err(|e| Win32Error::ShellQueryFailed(e.to_string()))?;

                let sp: IServiceProvider = dispatch
                    .cast()
                    .map_err(|e| Win32Error::ShellQueryFailed(e.to_string()))?;
                let browser: IShellBrowser = sp
                    .QueryService(&SID_STopLevelBrowser)
                    .map_err(|e| Win32Error::ShellQueryFailed(e.to_string()))?;

                let files = extract_selected_files_from_browser(&browser)?;
                return Ok(ExplorerContext {
                    is_explorer_or_desktop: true,
                    selected_files: files,
                });
            }

            // File Explorer window (supports both classic and Windows 11 tabbed Explorer).
            let active_tab_hwnd = find_active_explorer_tab(target_hwnd);
            let count = shell_windows.Count().unwrap_or(0);
            let mut fallback_files: Option<Vec<PathBuf>> = None;

            for i in 0..count {
                let idx = VARIANT::from(i);
                let Ok(dispatch) = shell_windows.Item(&idx) else {
                    continue;
                };
                let Ok(wb) = dispatch.cast::<IWebBrowserApp>() else {
                    continue;
                };
                let Ok(wb_hwnd) = wb.HWND() else {
                    continue;
                };

                if wb_hwnd.0 != target_hwnd.0 as isize {
                    continue;
                }

                let Ok(sp) = wb.cast::<IServiceProvider>() else {
                    continue;
                };
                let Ok(browser) = sp.QueryService::<IShellBrowser>(&SID_STopLevelBrowser) else {
                    continue;
                };

                // If Windows 11 tabbed Explorer has an active tab HWND, match it precisely.
                if let Some(expected_tab) = active_tab_hwnd {
                    if let Ok(tab_hwnd) = browser.GetWindow() {
                        if tab_hwnd == expected_tab {
                            let files = extract_selected_files_from_browser(&browser)?;
                            return Ok(ExplorerContext {
                                is_explorer_or_desktop: true,
                                selected_files: files,
                            });
                        }
                    }
                }

                if fallback_files.is_none() {
                    if let Ok(files) = extract_selected_files_from_browser(&browser) {
                        fallback_files = Some(files);
                    }
                }
            }

            Ok(ExplorerContext {
                is_explorer_or_desktop: true,
                selected_files: fallback_files.unwrap_or_default(),
            })
        }
    }
}

/// Inspect the window under `(cursor_x, cursor_y)` and return selected file paths if in File Explorer or Desktop.
pub fn get_selected_explorer_files(
    cursor_x: i32,
    cursor_y: i32,
) -> Result<ExplorerContext, Win32Error> {
    #[cfg(windows)]
    {
        imp::get_selected_explorer_files(cursor_x, cursor_y)
    }

    #[cfg(not(windows))]
    {
        let _ = (cursor_x, cursor_y);
        Err(Win32Error::UnsupportedPlatform)
    }
}
