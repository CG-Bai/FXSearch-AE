#![windows_subsystem = "windows"]

mod ae_detect;

use std::cell::RefCell;
use std::ffi::OsString;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GdiFlush,
    InvalidateRect, LineTo, MoveToEx, Polygon, RoundRect, SelectObject, SetBkMode, SetTextColor,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DEFAULT_PITCH, DIB_RGB_COLORS, DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, FF_DONTCARE, HDC, HFONT,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::Shell::{
    SHBrowseForFolderW, SHGetPathFromIDListW, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetMessageW,
    GetSystemMetrics, LoadCursorW, LoadIconW, PostQuitMessage, RegisterClassExW, SendMessageW,
    SetCursor, SetWindowPos, ShowWindow, TranslateMessage, CS_HREDRAW, CS_VREDRAW, ICON_BIG,
    ICON_SMALL, IDC_ARROW, IDC_HAND, MINMAXINFO, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE,
    SWP_NOZORDER, SW_SHOW, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_GETMINMAXINFO,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_SETICON, WM_SIZE,
    WNDCLASSEXW, WS_CAPTION, WS_CLIPCHILDREN, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_OVERLAPPED,
    WS_SYSMENU, WS_THICKFRAME,
};

use ae_detect::{
    build_installation_entry, detect_ae_installations, install_to, is_after_effects_running,
    refresh_installation_status, uninstall_from, AeInstallation, InstallStatus, APP_VERSION,
    PLUGIN_FOLDER_NAME, SCRIPT_PANEL_FILE_NAME,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;

const EMBEDDED_AEX: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../target/release/fx_search.dll"
));
const EMBEDDED_JSX: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../src/FXSearch.jsx"
));

const CLIENT_W: i32 = 660;
const CLIENT_H: i32 = 520;
const MIN_CLIENT_W: i32 = 560;
const MIN_CLIENT_H: i32 = 410;

const WINDOW_STYLE: u32 =
    WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_THICKFRAME
        | WS_CLIPCHILDREN;

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

const COL_BG_SHELL: COLORREF = rgb(22, 25, 32);
const COL_BG_TOPBAR: COLORREF = rgb(15, 18, 24);
const COL_BG_CARD: COLORREF = rgb(28, 32, 42);
const COL_BG_INSET: COLORREF = rgb(17, 20, 27);
const COL_BG_ROW: COLORREF = rgb(26, 30, 39);
const COL_BG_ROW_HOV: COLORREF = rgb(34, 40, 52);
const COL_BG_ROW_SEL: COLORREF = rgb(23, 46, 66);
const COL_BG_ROW_SEL_HOV: COLORREF = rgb(28, 56, 80);
const COL_BG_FOOTER: COLORREF = rgb(15, 17, 23);

const COL_BORDER_SUBTLE: COLORREF = rgb(44, 50, 64);
const COL_BORDER_HOVER: COLORREF = rgb(78, 92, 118);
const COL_BORDER_CYAN: COLORREF = rgb(44, 134, 186);

const COL_TEXT_MAIN: COLORREF = rgb(242, 246, 252);
const COL_TEXT_SUB: COLORREF = rgb(164, 174, 194);
const COL_TEXT_DIM: COLORREF = rgb(108, 118, 138);

const COL_CYAN: COLORREF = rgb(56, 189, 248);
const COL_CYAN_BTN: COLORREF = rgb(14, 146, 212);
const COL_CYAN_BTN_HOV: COLORREF = rgb(32, 168, 234);
const COL_CYAN_BADGE_BG: COLORREF = rgb(18, 48, 68);

const COL_GREEN: COLORREF = rgb(52, 211, 153);
const COL_GREEN_BG: COLORREF = rgb(18, 54, 44);
const COL_GREEN_BORDER: COLORREF = rgb(36, 116, 88);

const COL_AMBER: COLORREF = rgb(251, 191, 36);
const COL_AMBER_BG: COLORREF = rgb(58, 44, 16);
const COL_AMBER_BORDER: COLORREF = rgb(138, 102, 28);

const COL_VIOLET: COLORREF = rgb(196, 181, 253);
const COL_VIOLET_BG: COLORREF = rgb(46, 34, 76);
const COL_VIOLET_BORDER: COLORREF = rgb(110, 84, 178);

const COL_RED: COLORREF = rgb(252, 165, 165);
const COL_RED_BG: COLORREF = rgb(66, 26, 32);
const COL_RED_BORDER: COLORREF = rgb(148, 56, 66);

const COL_BTN_SEC: COLORREF = rgb(32, 37, 48);
const COL_BTN_SEC_HOV: COLORREF = rgb(42, 49, 64);
const COL_BTN_DIS_BG: COLORREF = rgb(28, 31, 40);
const COL_BTN_DIS_TEXT: COLORREF = rgb(88, 96, 114);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HitTarget {
    None,
    LangToggle,
    ToggleSelectAll,
    AddCustomDir,
    Rescan,
    Row(usize),
    UninstallBtn,
    CloseBtn,
    InstallBtn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BannerKind {
    Info,
    Warn,
    Success,
    Error,
}

struct AppState {
    hwnd: HWND,
    dpi: i32,
    is_en: bool,
    ae_running: bool,
    installations: Vec<AeInstallation>,
    scroll_offset: usize,
    visible_rows: usize,
    hovered: HitTarget,
    pressed: HitTarget,
    tracking_mouse: bool,
    status_banner: Option<(BannerKind, String)>,
}

impl AppState {
    fn new() -> Self {
        let installations = detect_ae_installations(EMBEDDED_AEX, EMBEDDED_JSX);
        let ae_running = is_after_effects_running();
        Self {
            hwnd: null_mut(),
            dpi: 96,
            is_en: false,
            ae_running,
            installations,
            scroll_offset: 0,
            visible_rows: 4,
            hovered: HitTarget::None,
            pressed: HitTarget::None,
            tracking_mouse: false,
            status_banner: None,
        }
    }

    fn s(&self, px: i32) -> i32 {
        (px * self.dpi + 48) / 96
    }

    fn selected_count(&self) -> usize {
        self.installations.iter().filter(|i| i.selected).count()
    }

    fn selected_installed_count(&self) -> usize {
        self.installations
            .iter()
            .filter(|i| i.selected && i.status != InstallStatus::NotInstalled)
            .count()
    }

    fn all_selected_up_to_date(&self) -> bool {
        let sel = self.selected_count();
        sel > 0
            && self
                .installations
                .iter()
                .filter(|i| i.selected)
                .all(|i| i.status == InstallStatus::UpToDate)
    }

    fn max_scroll_for(&self, vis_rows: usize) -> usize {
        self.installations.len().saturating_sub(vis_rows.max(1))
    }

    fn clamp_scroll(&mut self) {
        let max_s = self.max_scroll_for(self.visible_rows);
        if self.scroll_offset > max_s {
            self.scroll_offset = max_s;
        }
    }

    fn rescan(&mut self) {
        let custom_entries: Vec<AeInstallation> = self
            .installations
            .iter()
            .filter(|i| i.is_custom)
            .cloned()
            .collect();

        let mut detected = detect_ae_installations(EMBEDDED_AEX, EMBEDDED_JSX);
        for mut c in custom_entries {
            let exists = detected.iter().any(|d| {
                d.plugins_dir
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&c.plugins_dir.to_string_lossy())
            });
            if !exists {
                refresh_installation_status(&mut c, EMBEDDED_AEX, EMBEDDED_JSX);
                detected.push(c);
            }
        }
        self.installations = detected;
        self.ae_running = is_after_effects_running();
        self.clamp_scroll();
        self.status_banner = Some((
            BannerKind::Info,
            if self.is_en {
                format!(
                    "Scan complete: found {} After Effects installation(s).",
                    self.installations.len()
                )
            } else {
                format!(
                    "重新扫描完成：共识别到 {} 个 After Effects 安装路径。",
                    self.installations.len()
                )
            },
        ));
    }

    fn apply_custom_folder(&mut self, chosen: PathBuf) {
        if let Some(entry) =
            build_installation_entry(&chosen, None, EMBEDDED_AEX, EMBEDDED_JSX, true)
        {
            let dup_idx = self.installations.iter().position(|d| {
                d.plugins_dir
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&entry.plugins_dir.to_string_lossy())
            });
            if let Some(idx) = dup_idx {
                self.installations[idx].selected = true;
                refresh_installation_status(
                    &mut self.installations[idx],
                    EMBEDDED_AEX,
                    EMBEDDED_JSX,
                );
                self.status_banner = Some((
                    BannerKind::Info,
                    if self.is_en {
                        format!("Path already in list and selected: {}", entry.display_name)
                    } else {
                        format!("该路径已在列表中并已勾选：{}", entry.display_name)
                    },
                ));
            } else {
                let label = entry.display_name.clone();
                self.installations.push(entry);
                self.scroll_offset = self.max_scroll_for(self.visible_rows);
                self.status_banner = Some((
                    BannerKind::Success,
                    if self.is_en {
                        format!("Added custom target: {}", label)
                    } else {
                        format!("已添加自定义目录：{}", label)
                    },
                ));
            }
        }
    }

    fn run_install(&mut self) {
        self.ae_running = is_after_effects_running();
        let mut ok_count = 0usize;
        let mut migrated_count = 0usize;
        let mut errors: Vec<String> = Vec::new();

        for inst in &mut self.installations {
            if !inst.selected {
                continue;
            }
            match install_to(inst, EMBEDDED_AEX, EMBEDDED_JSX, self.is_en) {
                Ok(outcome) => {
                    ok_count += 1;
                    if outcome.migrated_legacy {
                        migrated_count += 1;
                    }
                    refresh_installation_status(inst, EMBEDDED_AEX, EMBEDDED_JSX);
                }
                Err(msg) => {
                    errors.push(msg);
                    refresh_installation_status(inst, EMBEDDED_AEX, EMBEDDED_JSX);
                }
            }
        }

        if errors.is_empty() && ok_count > 0 {
            let msg = if self.is_en {
                if migrated_count > 0 {
                    format!(
                        "Installed FXSearch v{} to {} version(s) (migrated {} legacy path) + Window menu launcher. Restart AE!",
                        APP_VERSION, ok_count, migrated_count
                    )
                } else {
                    format!(
                        "Installed FXSearch v{} to {} version(s) (Plug-ins\\{} + Window\\{}). Restart AE to use!",
                        APP_VERSION, ok_count, PLUGIN_FOLDER_NAME, SCRIPT_PANEL_FILE_NAME
                    )
                }
            } else if migrated_count > 0 {
                format!(
                    "已成功安装 FXSearch v{} 至 {} 个版本（已清理 {} 个旧目录），并注册「窗口 → {}」菜单入口。重启 AE 生效！",
                    APP_VERSION, ok_count, migrated_count, SCRIPT_PANEL_FILE_NAME
                )
            } else {
                format!(
                    "安装成功！已安装至 {} 个版本（Plug-ins\\{} 及「窗口 → {}」入口），重启 AE 即可生效！",
                    ok_count, PLUGIN_FOLDER_NAME, SCRIPT_PANEL_FILE_NAME
                )
            };
            self.status_banner = Some((BannerKind::Success, msg));
        } else if !errors.is_empty() {
            let prefix = if ok_count > 0 {
                if self.is_en {
                    format!("Installed {}, failed {}: ", ok_count, errors.len())
                } else {
                    format!("成功 {} 个，失败 {} 个：", ok_count, errors.len())
                }
            } else {
                String::new()
            };
            self.status_banner = Some((BannerKind::Error, format!("{}{}", prefix, errors[0])));
        }
    }

    fn run_uninstall(&mut self) {
        self.ae_running = is_after_effects_running();
        let mut removed_count = 0usize;
        let mut errors: Vec<String> = Vec::new();

        for inst in &mut self.installations {
            if !inst.selected || inst.status == InstallStatus::NotInstalled {
                continue;
            }
            match uninstall_from(inst, self.is_en) {
                Ok(removed) => {
                    if removed {
                        removed_count += 1;
                    }
                    refresh_installation_status(inst, EMBEDDED_AEX, EMBEDDED_JSX);
                }
                Err(msg) => {
                    errors.push(msg);
                    refresh_installation_status(inst, EMBEDDED_AEX, EMBEDDED_JSX);
                }
            }
        }

        if errors.is_empty() && removed_count > 0 {
            self.status_banner = Some((
                BannerKind::Info,
                if self.is_en {
                    format!("Uninstalled FXSearch from {} version(s).", removed_count)
                } else {
                    format!("已从 {} 个 AE 版本中彻底卸载 FXSearch。", removed_count)
                },
            ));
        } else if !errors.is_empty() {
            self.status_banner = Some((BannerKind::Error, errors[0].clone()));
        }
    }
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn to_wide(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

fn pt_in_rect(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn mk_rect(l: i32, t: i32, r: i32, b: i32) -> RECT {
    RECT {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}

struct Layout {
    lang_btn: RECT,
    select_all_btn: RECT,
    custom_btn: RECT,
    rescan_btn: RECT,
    list_box: RECT,
    visible_rows: usize,
    row_rects: Vec<(usize, RECT)>,
    banner_rect: RECT,
    footer_rect: RECT,
    uninstall_btn: RECT,
    close_btn: RECT,
    install_btn: RECT,
}

fn compute_layout(st: &AppState, cw: i32, ch: i32) -> Layout {
    let pad = st.s(20);
    let topbar_h = st.s(76);

    let lang_w = st.s(74);
    let lang_h = st.s(28);
    let lang_btn = mk_rect(
        cw - pad - lang_w,
        (topbar_h - lang_h) / 2,
        cw - pad,
        (topbar_h + lang_h) / 2,
    );

    let tb_top = topbar_h + st.s(14);
    let tb_h = st.s(28);
    let rescan_w = st.s(86);
    let custom_w = st.s(118);
    let sel_w = st.s(82);
    let gap = st.s(8);

    let rescan_btn = mk_rect(cw - pad - rescan_w, tb_top, cw - pad, tb_top + tb_h);
    let custom_btn = mk_rect(
        rescan_btn.left - gap - custom_w,
        tb_top,
        rescan_btn.left - gap,
        tb_top + tb_h,
    );
    let select_all_btn = mk_rect(
        custom_btn.left - gap - sel_w,
        tb_top,
        custom_btn.left - gap,
        tb_top + tb_h,
    );

    let list_top = tb_top + tb_h + st.s(10);
    let footer_h = st.s(66);
    let banner_h = st.s(48);
    let footer_rect = mk_rect(0, ch - footer_h, cw, ch);
    let banner_rect = mk_rect(
        pad,
        footer_rect.top - st.s(12) - banner_h,
        cw - pad,
        footer_rect.top - st.s(12),
    );
    let list_box = mk_rect(pad, list_top, cw - pad, (banner_rect.top - st.s(12)).max(list_top + st.s(68)));

    let inner_pad = st.s(6);
    let row_gap = st.s(4);
    let avail_h = (list_box.bottom - list_box.top - inner_pad * 2).max(st.s(54));
    let target_row_h = st.s(54);
    let visible_rows = (((avail_h + row_gap) / (target_row_h + row_gap)).max(1)) as usize;
    let row_h = ((avail_h - row_gap * ((visible_rows as i32) - 1)) / (visible_rows as i32))
        .min(st.s(64))
        .max(st.s(46));

    let has_scroll = st.installations.len() > visible_rows;
    let scroll_reserve = if has_scroll { st.s(12) } else { 0 };
    let clamped_scroll = st.scroll_offset.min(st.max_scroll_for(visible_rows));

    let mut row_rects = Vec::new();
    let end = (clamped_scroll + visible_rows).min(st.installations.len());
    for (slot, idx) in (clamped_scroll..end).enumerate() {
        let rt = list_box.top + inner_pad + (slot as i32) * (row_h + row_gap);
        row_rects.push((
            idx,
            mk_rect(
                list_box.left + inner_pad,
                rt,
                list_box.right - inner_pad - scroll_reserve,
                rt + row_h,
            ),
        ));
    }

    let btn_h = st.s(36);
    let btn_y = footer_rect.top + (footer_h - btn_h) / 2;
    let uninst_w = st.s(112);
    let uninstall_btn = mk_rect(pad, btn_y, pad + uninst_w, btn_y + btn_h);

    let install_w = st.s(164);
    let close_w = st.s(82);
    let install_btn = mk_rect(cw - pad - install_w, btn_y, cw - pad, btn_y + btn_h);
    let close_btn = mk_rect(
        install_btn.left - st.s(10) - close_w,
        btn_y,
        install_btn.left - st.s(10),
        btn_y + btn_h,
    );

    Layout {
        lang_btn,
        select_all_btn,
        custom_btn,
        rescan_btn,
        list_box,
        visible_rows,
        row_rects,
        banner_rect,
        footer_rect,
        uninstall_btn,
        close_btn,
        install_btn,
    }
}

fn hit_test(st: &AppState, cw: i32, ch: i32, x: i32, y: i32) -> HitTarget {
    let lay = compute_layout(st, cw, ch);
    if pt_in_rect(&lay.lang_btn, x, y) {
        return HitTarget::LangToggle;
    }
    if pt_in_rect(&lay.select_all_btn, x, y) && !st.installations.is_empty() {
        return HitTarget::ToggleSelectAll;
    }
    if pt_in_rect(&lay.custom_btn, x, y) {
        return HitTarget::AddCustomDir;
    }
    if pt_in_rect(&lay.rescan_btn, x, y) {
        return HitTarget::Rescan;
    }
    for (idx, r) in &lay.row_rects {
        if pt_in_rect(r, x, y) {
            return HitTarget::Row(*idx);
        }
    }
    if pt_in_rect(&lay.uninstall_btn, x, y) && st.selected_installed_count() > 0 {
        return HitTarget::UninstallBtn;
    }
    if pt_in_rect(&lay.close_btn, x, y) {
        return HitTarget::CloseBtn;
    }
    if pt_in_rect(&lay.install_btn, x, y) && st.selected_count() > 0 {
        return HitTarget::InstallBtn;
    }
    HitTarget::None
}

unsafe fn make_font(height: i32, weight: i32, face: &str) -> HFONT {
    let face_w = to_wide(face);
    let mut name = [0u16; 32];
    let n = face_w.len().min(31);
    name[..n].copy_from_slice(&face_w[..n]);
    CreateFontW(
        -height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        (DEFAULT_PITCH | FF_DONTCARE) as u32,
        name.as_ptr(),
    )
}

unsafe fn measure_text_width(hdc: HDC, text: &str, font: HFONT) -> i32 {
    let w = to_wide(text);
    let mut rc = mk_rect(0, 0, 0, 0);
    let old_f = SelectObject(hdc, font);
    DrawTextW(
        hdc,
        w.as_ptr(),
        (w.len() - 1) as i32,
        &mut rc,
        DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
    );
    SelectObject(hdc, old_f);
    rc.right - rc.left
}

unsafe fn fill_solid(hdc: HDC, r: &RECT, col: COLORREF) {
    let br = CreateSolidBrush(col);
    FillRect(hdc, r, br);
    DeleteObject(br);
}

unsafe fn draw_round_box(hdc: HDC, r: &RECT, fill: COLORREF, border: COLORREF, radius: i32) {
    let br = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_br = SelectObject(hdc, br);
    let old_pen = SelectObject(hdc, pen);
    RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(br);
    DeleteObject(pen);
}

unsafe fn draw_text(hdc: HDC, text: &str, r: &RECT, col: COLORREF, font: HFONT, flags: u32) {
    let mut rc = *r;
    let w = to_wide(text);
    let old_f = SelectObject(hdc, font);
    SetTextColor(hdc, col);
    SetBkMode(hdc, TRANSPARENT as i32);
    DrawTextW(hdc, w.as_ptr(), (w.len() - 1) as i32, &mut rc, flags | DT_NOPREFIX);
    SelectObject(hdc, old_f);
}

unsafe fn draw_lightning_badge(hdc: HDC, r: &RECT, radius: i32) {
    draw_round_box(hdc, r, COL_CYAN_BADGE_BG, COL_BORDER_CYAN, radius);
    let w = (r.right - r.left) as f32;
    let h = (r.bottom - r.top) as f32;
    let pts = [
        POINT {
            x: r.left + (w * 0.58) as i32,
            y: r.top + (h * 0.16) as i32,
        },
        POINT {
            x: r.left + (w * 0.27) as i32,
            y: r.top + (h * 0.55) as i32,
        },
        POINT {
            x: r.left + (w * 0.49) as i32,
            y: r.top + (h * 0.55) as i32,
        },
        POINT {
            x: r.left + (w * 0.42) as i32,
            y: r.top + (h * 0.84) as i32,
        },
        POINT {
            x: r.left + (w * 0.73) as i32,
            y: r.top + (h * 0.44) as i32,
        },
        POINT {
            x: r.left + (w * 0.51) as i32,
            y: r.top + (h * 0.44) as i32,
        },
    ];
    let br = CreateSolidBrush(COL_CYAN);
    let pen = CreatePen(PS_SOLID, 1, COL_CYAN);
    let old_br = SelectObject(hdc, br);
    let old_pen = SelectObject(hdc, pen);
    Polygon(hdc, pts.as_ptr(), pts.len() as i32);
    SelectObject(hdc, old_br);
    SelectObject(hdc, old_pen);
    DeleteObject(br);
    DeleteObject(pen);
}

unsafe fn draw_checkbox(hdc: HDC, r: &RECT, checked: bool, scale: i32) {
    if checked {
        draw_round_box(hdc, r, COL_CYAN_BTN, COL_CYAN, (scale * 5) / 10);
        let pen = CreatePen(PS_SOLID, (scale * 2 / 10).max(2), rgb(255, 255, 255));
        let old_pen = SelectObject(hdc, pen);
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        MoveToEx(hdc, r.left + w * 24 / 100, r.top + h * 52 / 100, null_mut());
        LineTo(hdc, r.left + w * 44 / 100, r.top + h * 72 / 100);
        LineTo(hdc, r.left + w * 78 / 100, r.top + h * 30 / 100);
        SelectObject(hdc, old_pen);
        DeleteObject(pen);
    } else {
        draw_round_box(hdc, r, COL_BG_INSET, COL_BORDER_HOVER, (scale * 5) / 10);
    }
}

unsafe fn paint_window(hwnd: HWND, st: &mut AppState) {
    let mut ps: PAINTSTRUCT = zeroed();
    let hdc_win = BeginPaint(hwnd, &mut ps);
    let mut rc: RECT = zeroed();
    GetClientRect(hwnd, &mut rc);
    let cw = (rc.right - rc.left).max(1);
    let ch = (rc.bottom - rc.top).max(1);

    let mem_dc = CreateCompatibleDC(hdc_win);
    let mut bmi: BITMAPINFO = zeroed();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = cw;
    bmi.bmiHeader.biHeight = -ch;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let mut bits = null_mut();
    let hbmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    let old_bmp = SelectObject(mem_dc, hbmp);

    let f_title = make_font(st.s(19), 700, "Microsoft YaHei UI");
    let f_bold = make_font(st.s(13), 600, "Microsoft YaHei UI");
    let f_med = make_font(st.s(13), 400, "Microsoft YaHei UI");
    let f_small = make_font(st.s(12), 400, "Microsoft YaHei UI");
    let f_badge = make_font(st.s(11), 600, "Microsoft YaHei UI");

    fill_solid(mem_dc, &rc, COL_BG_SHELL);

    let lay = compute_layout(st, cw, ch);
    st.visible_rows = lay.visible_rows;
    st.clamp_scroll();

    let pad = st.s(20);
    let topbar_h = st.s(76);

    // 1. Top Header Bar
    let topbar = mk_rect(0, 0, cw, topbar_h);
    fill_solid(mem_dc, &topbar, COL_BG_TOPBAR);
    let sep_top = mk_rect(0, topbar_h - 1, cw, topbar_h);
    fill_solid(mem_dc, &sep_top, COL_BORDER_SUBTLE);

    let badge_sz = st.s(42);
    let badge_r = mk_rect(
        pad,
        (topbar_h - badge_sz) / 2,
        pad + badge_sz,
        (topbar_h + badge_sz) / 2,
    );
    draw_lightning_badge(mem_dc, &badge_r, st.s(10));

    let tx = badge_r.right + st.s(14);
    let title_str = if st.is_en {
        "FXSearch Installer"
    } else {
        "FXSearch 安装程序"
    };
    let measured_title_w = measure_text_width(mem_dc, title_str, f_title);
    let title_r = mk_rect(tx, st.s(14), tx + measured_title_w + st.s(6), st.s(40));
    draw_text(
        mem_dc,
        title_str,
        &title_r,
        COL_TEXT_MAIN,
        f_title,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );

    // Version pill positioned dynamically after measured title text (zero overlap at any DPI!)
    let ver_text = format!("v{}", APP_VERSION);
    let ver_w = (measure_text_width(mem_dc, &ver_text, f_badge) + st.s(18)).max(st.s(48));
    let ver_x = tx + measured_title_w + st.s(12);
    let ver_pill = mk_rect(ver_x, st.s(17), ver_x + ver_w, st.s(37));
    if ver_pill.right + st.s(8) < lay.lang_btn.left {
        draw_round_box(mem_dc, &ver_pill, COL_CYAN_BADGE_BG, COL_BORDER_CYAN, st.s(8));
        draw_text(
            mem_dc,
            &ver_text,
            &ver_pill,
            COL_CYAN,
            f_badge,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let brand_w = (measure_text_width(mem_dc, PLUGIN_FOLDER_NAME, f_badge) + st.s(18)).max(st.s(48));
        let brand_pill = mk_rect(
            ver_pill.right + st.s(6),
            st.s(17),
            ver_pill.right + st.s(6) + brand_w,
            st.s(37),
        );
        if brand_pill.right + st.s(8) < lay.lang_btn.left {
            draw_round_box(mem_dc, &brand_pill, COL_VIOLET_BG, COL_VIOLET_BORDER, st.s(8));
            draw_text(
                mem_dc,
                PLUGIN_FOLDER_NAME,
                &brand_pill,
                COL_VIOLET,
                f_badge,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
        }
    }

    let sub_str = if st.is_en {
        "Native After Effects Search & Used Effects Locator · by FXLab"
    } else {
        "After Effects 原生双语拼音搜索与全工程效果定位插件 · FXLab 出品"
    };
    let sub_r = mk_rect(tx, st.s(43), lay.lang_btn.left - st.s(12), st.s(63));
    draw_text(
        mem_dc,
        sub_str,
        &sub_r,
        COL_TEXT_SUB,
        f_small,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    // Language toggle button
    let lang_hov = st.hovered == HitTarget::LangToggle;
    draw_round_box(
        mem_dc,
        &lay.lang_btn,
        if lang_hov { COL_BTN_SEC_HOV } else { COL_BTN_SEC },
        if lang_hov { COL_BORDER_HOVER } else { COL_BORDER_SUBTLE },
        st.s(7),
    );
    draw_text(
        mem_dc,
        if st.is_en { "中文" } else { "English" },
        &lay.lang_btn,
        COL_TEXT_MAIN,
        f_small,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // 2. Toolbar row
    let sec_txt = if st.is_en {
        format!("Detected After Effects ({})", st.installations.len())
    } else {
        format!("已识别 After Effects 版本 ({})", st.installations.len())
    };
    let sec_r = mk_rect(
        pad,
        lay.rescan_btn.top,
        lay.select_all_btn.left - st.s(8),
        lay.rescan_btn.bottom,
    );
    draw_text(
        mem_dc,
        &sec_txt,
        &sec_r,
        COL_TEXT_MAIN,
        f_bold,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    // Select All button
    let has_items = !st.installations.is_empty();
    let all_sel = has_items && st.selected_count() == st.installations.len();
    let sel_hov = st.hovered == HitTarget::ToggleSelectAll && has_items;
    draw_round_box(
        mem_dc,
        &lay.select_all_btn,
        if !has_items {
            COL_BTN_DIS_BG
        } else if sel_hov {
            COL_BTN_SEC_HOV
        } else {
            COL_BTN_SEC
        },
        if sel_hov { COL_BORDER_HOVER } else { COL_BORDER_SUBTLE },
        st.s(6),
    );
    draw_text(
        mem_dc,
        if st.is_en {
            if all_sel { "Deselect" } else { "Select All" }
        } else if all_sel {
            "取消全选"
        } else {
            "全选"
        },
        &lay.select_all_btn,
        if has_items { COL_TEXT_MAIN } else { COL_BTN_DIS_TEXT },
        f_small,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // Custom path button
    let cust_hov = st.hovered == HitTarget::AddCustomDir;
    draw_round_box(
        mem_dc,
        &lay.custom_btn,
        if cust_hov { COL_BTN_SEC_HOV } else { COL_BTN_SEC },
        if cust_hov { COL_BORDER_CYAN } else { COL_BORDER_SUBTLE },
        st.s(6),
    );
    draw_text(
        mem_dc,
        if st.is_en { "+ Custom Path" } else { "+ 自定义目录" },
        &lay.custom_btn,
        COL_CYAN,
        f_small,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // Rescan button
    let rescan_hov = st.hovered == HitTarget::Rescan;
    draw_round_box(
        mem_dc,
        &lay.rescan_btn,
        if rescan_hov { COL_BTN_SEC_HOV } else { COL_BTN_SEC },
        if rescan_hov { COL_BORDER_HOVER } else { COL_BORDER_SUBTLE },
        st.s(6),
    );
    draw_text(
        mem_dc,
        if st.is_en { "Rescan" } else { "重新扫描" },
        &lay.rescan_btn,
        COL_TEXT_MAIN,
        f_small,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // 4. AE Installations List Container
    draw_round_box(mem_dc, &lay.list_box, COL_BG_INSET, COL_BORDER_SUBTLE, st.s(9));

    if st.installations.is_empty() {
        let empty_msg = if st.is_en {
            "No After Effects installation detected automatically.\nClick \"+ Custom Path\" above to select your AE or Plug-ins folder."
        } else {
            "未自动检测到本机的 After Effects 安装目录。\n请点击上方「+ 自定义目录」手动选择你的 AE 目录或 Plug-ins 文件夹。"
        };
        let er = mk_rect(
            lay.list_box.left + st.s(24),
            lay.list_box.top + (lay.list_box.bottom - lay.list_box.top) / 2 - st.s(24),
            lay.list_box.right - st.s(24),
            lay.list_box.bottom - st.s(12),
        );
        draw_text(mem_dc, empty_msg, &er, COL_TEXT_SUB, f_med, DT_CENTER | DT_WORDBREAK);
    } else {
        for (idx, row_r) in &lay.row_rects {
            let inst = &st.installations[*idx];
            let is_hov = st.hovered == HitTarget::Row(*idx);
            let bg = match (inst.selected, is_hov) {
                (true, true) => COL_BG_ROW_SEL_HOV,
                (true, false) => COL_BG_ROW_SEL,
                (false, true) => COL_BG_ROW_HOV,
                (false, false) => COL_BG_ROW,
            };
            let bdr = if inst.selected {
                COL_BORDER_CYAN
            } else if is_hov {
                COL_BORDER_HOVER
            } else {
                COL_BORDER_SUBTLE
            };
            draw_round_box(mem_dc, row_r, bg, bdr, st.s(7));

            // Checkbox
            let cb_sz = st.s(18);
            let cb_x = row_r.left + st.s(12);
            let cb_y = (row_r.top + row_r.bottom - cb_sz) / 2;
            let cb_r = mk_rect(cb_x, cb_y, cb_x + cb_sz, cb_y + cb_sz);
            draw_checkbox(mem_dc, &cb_r, inst.selected, (st.dpi * 10) / 96);

            // Right status badge
            let (st_txt, st_fg, st_bg, st_bdr) = match inst.status {
                InstallStatus::NotInstalled => (
                    if st.is_en { "Not Installed" } else { "未安装" },
                    COL_TEXT_SUB,
                    COL_BG_CARD,
                    COL_BORDER_SUBTLE,
                ),
                InstallStatus::UpToDate => (
                    if st.is_en { "Installed" } else { "已是最新" },
                    COL_GREEN,
                    COL_GREEN_BG,
                    COL_GREEN_BORDER,
                ),
                InstallStatus::Outdated => (
                    if st.is_en { "Update Ready" } else { "可更新" },
                    COL_CYAN,
                    COL_CYAN_BADGE_BG,
                    COL_BORDER_CYAN,
                ),
                InstallStatus::LegacyInstalled => (
                    if st.is_en { "Migrate -> FXLab" } else { "旧目录待迁移" },
                    COL_VIOLET,
                    COL_VIOLET_BG,
                    COL_VIOLET_BORDER,
                ),
            };
            let st_w = if st.is_en { st.s(104) } else { st.s(92) };
            let st_h = st.s(24);
            let st_r = mk_rect(
                row_r.right - st.s(12) - st_w,
                (row_r.top + row_r.bottom - st_h) / 2,
                row_r.right - st.s(12),
                (row_r.top + row_r.bottom + st_h) / 2,
            );
            draw_round_box(mem_dc, &st_r, st_bg, st_bdr, st.s(6));
            draw_text(
                mem_dc,
                st_txt,
                &st_r,
                st_fg,
                f_badge,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            // Clean AE version name & target path (no FXConsole suffix!)
            let text_l = cb_r.right + st.s(12);
            let text_r = st_r.left - st.s(10);
            let mid_y = (row_r.top + row_r.bottom) / 2;
            let name_r = mk_rect(text_l, row_r.top + st.s(5), text_r, mid_y + st.s(1));
            draw_text(
                mem_dc,
                &inst.display_name,
                &name_r,
                COL_TEXT_MAIN,
                f_bold,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );

            let path_r = mk_rect(text_l, mid_y, text_r, row_r.bottom - st.s(5));
            let path_txt = inst.target_dir.to_string_lossy();
            draw_text(
                mem_dc,
                &path_txt,
                &path_r,
                COL_TEXT_DIM,
                f_small,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
        }

        // Scrollbar when items exceed visible rows
        if st.installations.len() > lay.visible_rows {
            let track_x = lay.list_box.right - st.s(9);
            let track_top = lay.list_box.top + st.s(8);
            let track_bot = lay.list_box.bottom - st.s(8);
            let track_h = (track_bot - track_top).max(1);
            let thumb_h = ((track_h * lay.visible_rows as i32) / st.installations.len() as i32)
                .max(st.s(24));
            let max_s = st.max_scroll_for(lay.visible_rows).max(1);
            let thumb_y =
                track_top + ((track_h - thumb_h) * st.scroll_offset as i32) / max_s as i32;
            let thumb_r = mk_rect(track_x, thumb_y, track_x + st.s(4), thumb_y + thumb_h);
            draw_round_box(mem_dc, &thumb_r, rgb(86, 98, 122), rgb(86, 98, 122), st.s(2));
        }
    }

    // 5. Status / Notice Banner
    let (b_kind, b_msg) = if let Some((k, ref m)) = st.status_banner {
        (k, m.clone())
    } else if st.ae_running {
        (
            BannerKind::Warn,
            if st.is_en {
                "After Effects is currently running. Please close AE before installing, then relaunch AE afterwards.".to_string()
            } else {
                "检测到 After Effects 正在运行：建议先关闭 AE 再安装（避免文件占用），安装完成后重启 AE 生效。".to_string()
            },
        )
    } else {
        (
            BannerKind::Info,
            if st.is_en {
                format!(
                    "Ready to install FXSearch v{} to Plug-ins\\{} and register Window → {} menu launcher.",
                    APP_VERSION, PLUGIN_FOLDER_NAME, SCRIPT_PANEL_FILE_NAME
                )
            } else {
                format!(
                    "准备就绪：将自动部署至 Plug-ins\\{}，并在 AE「窗口 (Window)」菜单底部添加 {} 快捷入口。",
                    PLUGIN_FOLDER_NAME, SCRIPT_PANEL_FILE_NAME
                )
            },
        )
    };

    let (b_bg, b_bdr, b_fg) = match b_kind {
        BannerKind::Info => (COL_BG_CARD, COL_BORDER_SUBTLE, COL_TEXT_SUB),
        BannerKind::Warn => (COL_AMBER_BG, COL_AMBER_BORDER, COL_AMBER),
        BannerKind::Success => (COL_GREEN_BG, COL_GREEN_BORDER, COL_GREEN),
        BannerKind::Error => (COL_RED_BG, COL_RED_BORDER, COL_RED),
    };
    draw_round_box(mem_dc, &lay.banner_rect, b_bg, b_bdr, st.s(8));
    let b_txt_r = mk_rect(
        lay.banner_rect.left + st.s(12),
        lay.banner_rect.top + st.s(6),
        lay.banner_rect.right - st.s(12),
        lay.banner_rect.bottom - st.s(6),
    );
    draw_text(mem_dc, &b_msg, &b_txt_r, b_fg, f_small, DT_LEFT | DT_WORDBREAK);

    // 6. Bottom Footer Bar
    fill_solid(mem_dc, &lay.footer_rect, COL_BG_FOOTER);
    let sep_bot = mk_rect(0, lay.footer_rect.top, cw, lay.footer_rect.top + 1);
    fill_solid(mem_dc, &sep_bot, COL_BORDER_SUBTLE);

    // Uninstall button
    let can_uninst = st.selected_installed_count() > 0;
    let uninst_hov = st.hovered == HitTarget::UninstallBtn && can_uninst;
    draw_round_box(
        mem_dc,
        &lay.uninstall_btn,
        if !can_uninst {
            COL_BTN_DIS_BG
        } else if uninst_hov {
            COL_RED_BG
        } else {
            COL_BTN_SEC
        },
        if !can_uninst {
            COL_BORDER_SUBTLE
        } else if uninst_hov {
            COL_RED_BORDER
        } else {
            COL_BORDER_SUBTLE
        },
        st.s(8),
    );
    draw_text(
        mem_dc,
        if st.is_en { "Uninstall" } else { "卸载所选" },
        &lay.uninstall_btn,
        if !can_uninst {
            COL_BTN_DIS_TEXT
        } else if uninst_hov {
            COL_RED
        } else {
            COL_TEXT_SUB
        },
        f_med,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // Close button
    let close_hov = st.hovered == HitTarget::CloseBtn;
    draw_round_box(
        mem_dc,
        &lay.close_btn,
        if close_hov { COL_BTN_SEC_HOV } else { COL_BTN_SEC },
        if close_hov { COL_BORDER_HOVER } else { COL_BORDER_SUBTLE },
        st.s(8),
    );
    draw_text(
        mem_dc,
        if st.is_en { "Close" } else { "关闭" },
        &lay.close_btn,
        COL_TEXT_MAIN,
        f_med,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    // Primary Install button
    let sel_cnt = st.selected_count();
    let can_inst = sel_cnt > 0;
    let inst_hov = st.hovered == HitTarget::InstallBtn && can_inst;
    draw_round_box(
        mem_dc,
        &lay.install_btn,
        if !can_inst {
            COL_BTN_DIS_BG
        } else if inst_hov {
            COL_CYAN_BTN_HOV
        } else {
            COL_CYAN_BTN
        },
        if !can_inst { COL_BORDER_SUBTLE } else { COL_CYAN },
        st.s(8),
    );
    let inst_label = if !can_inst {
        if st.is_en {
            "Select AE Version".to_string()
        } else {
            "请先勾选 AE 版本".to_string()
        }
    } else if st.all_selected_up_to_date() {
        if st.is_en {
            format!("Reinstall ({})", sel_cnt)
        } else {
            format!("重新安装 ({})", sel_cnt)
        }
    } else if st.is_en {
        format!("Install Now ({})", sel_cnt)
    } else {
        format!("一键安装 ({})", sel_cnt)
    };
    draw_text(
        mem_dc,
        &inst_label,
        &lay.install_btn,
        if can_inst { rgb(255, 255, 255) } else { COL_BTN_DIS_TEXT },
        f_bold,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );

    GdiFlush();
    BitBlt(hdc_win, 0, 0, cw, ch, mem_dc, 0, 0, SRCCOPY);

    DeleteObject(f_title);
    DeleteObject(f_bold);
    DeleteObject(f_med);
    DeleteObject(f_small);
    DeleteObject(f_badge);
    SelectObject(mem_dc, old_bmp);
    DeleteObject(hbmp);
    DeleteDC(mem_dc);
    EndPaint(hwnd, &ps);
}

fn browse_for_folder(owner: HWND, title: &str) -> Option<PathBuf> {
    unsafe {
        let title_w = to_wide(title);
        let mut bi: BROWSEINFOW = zeroed();
        bi.hwndOwner = owner;
        bi.lpszTitle = title_w.as_ptr();
        bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
        let pidl = SHBrowseForFolderW(&mut bi);
        if pidl.is_null() {
            return None;
        }
        let mut path_buf = [0u16; 1024];
        let ok = SHGetPathFromIDListW(pidl, path_buf.as_mut_ptr());
        CoTaskMemFree(pidl as *const _);
        if ok == 0 {
            return None;
        }
        let len = path_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(path_buf.len());
        let os = OsString::from_wide(&path_buf[..len]);
        Some(PathBuf::from(os))
    }
}

fn loword(val: isize) -> i32 {
    (val as u32 & 0xFFFF) as i16 as i32
}

fn hiword(val: isize) -> i32 {
    ((val as u32 >> 16) & 0xFFFF) as i16 as i32
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_GETMINMAXINFO => {
            if lparam != 0 {
                let mmi = &mut *(lparam as *mut MINMAXINFO);
                let dpi = STATE
                    .with(|cell| cell.try_borrow().ok().and_then(|b| b.as_ref().map(|s| s.dpi)))
                    .unwrap_or(96)
                    .max(96);
                let mut min_rc = mk_rect(
                    0,
                    0,
                    (MIN_CLIENT_W * dpi + 48) / 96,
                    (MIN_CLIENT_H * dpi + 48) / 96,
                );
                AdjustWindowRectExForDpi(&mut min_rc, WINDOW_STYLE, 0, 0, dpi as u32);
                mmi.ptMinTrackSize.x = min_rc.right - min_rc.left;
                mmi.ptMinTrackSize.y = min_rc.bottom - min_rc.top;
            }
            0
        }
        WM_SIZE => {
            STATE.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut st) = *b {
                        let mut rc: RECT = zeroed();
                        GetClientRect(hwnd, &mut rc);
                        let cw = (rc.right - rc.left).max(1);
                        let ch = (rc.bottom - rc.top).max(1);
                        let lay = compute_layout(st, cw, ch);
                        st.visible_rows = lay.visible_rows;
                        st.clamp_scroll();
                    }
                }
            });
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_DPICHANGED => {
            let new_dpi = ((wparam & 0xFFFF) as i32).max(96);
            STATE.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut st) = *b {
                        st.dpi = new_dpi;
                    }
                }
            });
            if lparam != 0 {
                let suggested = *(lparam as *const RECT);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_PAINT => {
            STATE.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut st) = *b {
                        paint_window(hwnd, st);
                    }
                }
            });
            0
        }
        WM_MOUSEMOVE => {
            let x = loword(lparam);
            let y = hiword(lparam);
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            let cw = rc.right - rc.left;
            let ch = rc.bottom - rc.top;

            let (changed, is_pointer) = STATE.with(|cell| {
                if let Ok(mut borrow) = cell.try_borrow_mut() {
                    if let Some(ref mut st) = *borrow {
                        if !st.tracking_mouse {
                            let mut tme = TRACKMOUSEEVENT {
                                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                                dwFlags: TME_LEAVE,
                                hwndTrack: hwnd,
                                dwHoverTime: 0,
                            };
                            TrackMouseEvent(&mut tme);
                            st.tracking_mouse = true;
                        }
                        let hit = hit_test(st, cw, ch, x, y);
                        let changed = hit != st.hovered;
                        st.hovered = hit;
                        return (changed, hit != HitTarget::None);
                    }
                }
                (false, false)
            });

            let cur = LoadCursorW(null_mut(), if is_pointer { IDC_HAND } else { IDC_ARROW });
            SetCursor(cur);
            if changed {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_MOUSELEAVE => {
            STATE.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut st) = *b {
                        st.tracking_mouse = false;
                        st.hovered = HitTarget::None;
                        st.pressed = HitTarget::None;
                    }
                }
            });
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16;
            let changed = STATE.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut st) = *b {
                        let old = st.scroll_offset;
                        let max_s = st.max_scroll_for(st.visible_rows);
                        if delta < 0 {
                            st.scroll_offset = (st.scroll_offset + 1).min(max_s);
                        } else if delta > 0 {
                            st.scroll_offset = st.scroll_offset.saturating_sub(1);
                        }
                        return st.scroll_offset != old;
                    }
                }
                false
            });
            if changed {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let x = loword(lparam);
            let y = hiword(lparam);
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            let cw = rc.right - rc.left;
            let ch = rc.bottom - rc.top;

            STATE.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut st) = *b {
                        st.pressed = hit_test(st, cw, ch, x, y);
                    }
                }
            });
            0
        }
        WM_LBUTTONUP => {
            let x = loword(lparam);
            let y = hiword(lparam);
            let mut rc: RECT = zeroed();
            GetClientRect(hwnd, &mut rc);
            let cw = rc.right - rc.left;
            let ch = rc.bottom - rc.top;

            let mut should_close = false;
            let mut open_folder_dialog: Option<(HWND, bool)> = None;

            STATE.with(|cell| {
                if let Ok(mut b) = cell.try_borrow_mut() {
                    if let Some(ref mut st) = *b {
                        let hit = hit_test(st, cw, ch, x, y);
                        let pressed = st.pressed;
                        st.pressed = HitTarget::None;
                        if hit != HitTarget::None && hit == pressed {
                            match hit {
                                HitTarget::LangToggle => {
                                    st.is_en = !st.is_en;
                                    st.status_banner = None;
                                }
                                HitTarget::ToggleSelectAll => {
                                    let all_sel = st.selected_count() == st.installations.len();
                                    for inst in &mut st.installations {
                                        inst.selected = !all_sel;
                                    }
                                }
                                HitTarget::AddCustomDir => {
                                    // Defer modal dialog until RefCell borrow is released!
                                    open_folder_dialog = Some((st.hwnd, st.is_en));
                                }
                                HitTarget::Rescan => {
                                    st.rescan();
                                }
                                HitTarget::Row(idx) => {
                                    if let Some(inst) = st.installations.get_mut(idx) {
                                        inst.selected = !inst.selected;
                                    }
                                }
                                HitTarget::UninstallBtn => {
                                    st.run_uninstall();
                                }
                                HitTarget::InstallBtn => {
                                    st.run_install();
                                }
                                HitTarget::CloseBtn => {
                                    should_close = true;
                                }
                                HitTarget::None => {}
                            }
                        }
                    }
                }
            });

            // Safely open modal folder picker OUTSIDE STATE.borrow_mut() so nested WM_PAINT never panics
            if let Some((owner_hwnd, is_en)) = open_folder_dialog {
                let title = if is_en {
                    "Select Adobe After Effects folder (or its Plug-ins folder)"
                } else {
                    "选择 Adobe After Effects 安装目录（或其 Plug-ins 文件夹）"
                };
                if let Some(chosen) = browse_for_folder(owner_hwnd, title) {
                    STATE.with(|cell| {
                        if let Ok(mut b) = cell.try_borrow_mut() {
                            if let Some(ref mut st) = *b {
                                st.apply_custom_folder(chosen);
                            }
                        }
                    });
                }
            }

            if should_close {
                DestroyWindow(hwnd);
            } else {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);

        let hinstance = GetModuleHandleW(null());
        let class_name = to_wide("FXLab_FXSearch_Installer_Wnd");
        let hicon = LoadIconW(hinstance, 1usize as *const u16);

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: hicon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: hicon,
        };
        RegisterClassExW(&wc);

        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let title = to_wide(&format!("FXSearch Installer v{} · FXLab", APP_VERSION));

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WINDOW_STYLE,
            (screen_w - CLIENT_W) / 2,
            (screen_h - CLIENT_H) / 2,
            CLIENT_W,
            CLIENT_H,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );

        if hwnd.is_null() {
            CoUninitialize();
            return;
        }

        let dark_mode: i32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_mode as *const i32 as *const _,
            size_of::<i32>() as u32,
        );

        if !hicon.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, hicon as isize);
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, hicon as isize);
        }

        let dpi = (GetDpiForWindow(hwnd) as i32).max(96);
        let mut init_rc = mk_rect(0, 0, (CLIENT_W * dpi + 48) / 96, (CLIENT_H * dpi + 48) / 96);
        AdjustWindowRectExForDpi(&mut init_rc, WINDOW_STYLE, 0, 0, dpi as u32);
        let win_w = init_rc.right - init_rc.left;
        let win_h = init_rc.bottom - init_rc.top;
        let pos_x = ((screen_w - win_w) / 2).max(0);
        let pos_y = ((screen_h - win_h) / 2).max(0);

        let mut st = AppState::new();
        st.hwnd = hwnd;
        st.dpi = dpi;
        STATE.with(|cell| {
            *cell.borrow_mut() = Some(st);
        });

        SetWindowPos(hwnd, null_mut(), pos_x, pos_y, win_w, win_h, 0);
        ShowWindow(hwnd, SW_SHOW);
        InvalidateRect(hwnd, null(), 0);

        let mut msg: windows_sys::Win32::UI::WindowsAndMessaging::MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        CoUninitialize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn test_embedded_payloads_valid() {
        assert!(EMBEDDED_AEX.len() > 64_000, "Embedded FXSearch.aex should be a real compiled binary");
        assert_eq!(&EMBEDDED_AEX[0..2], b"MZ", "Embedded FXSearch.aex must have valid PE MZ header");
        assert!(EMBEDDED_JSX.len() > 200, "Embedded FXSearch.jsx should be non-empty");
    }

    #[test]
    fn test_install_plugin_and_scriptui_panel_and_uninstall() {
        let tmp = std::env::temp_dir().join("fxsearch_installer_test_ae_v2");
        let _ = std::fs::remove_dir_all(&tmp);
        let sf = tmp.join("Adobe After Effects 2027").join("Support Files");
        let plugins = sf.join("Plug-ins");
        let _ = std::fs::create_dir_all(&plugins);

        let mut inst = ae_detect::build_installation_entry(
            &tmp.join("Adobe After Effects 2027"),
            None,
            EMBEDDED_AEX,
            EMBEDDED_JSX,
            false,
        )
        .unwrap();

        assert_eq!(inst.target_file, plugins.join("FXLab").join("FXSearch.aex"));
        let expected_jsx = sf.join("Scripts").join("ScriptUI Panels").join("FXSearch.jsx");
        assert_eq!(inst.script_panel_file.as_deref(), Some(expected_jsx.as_path()));
        assert_eq!(inst.status, InstallStatus::NotInstalled);

        // Create legacy copy to verify automatic migration
        let legacy_file = plugins.join("FXSearch").join("FXSearch.aex");
        let _ = std::fs::create_dir_all(legacy_file.parent().unwrap());
        let _ = std::fs::write(&legacy_file, b"old-legacy");
        ae_detect::refresh_installation_status(&mut inst, EMBEDDED_AEX, EMBEDDED_JSX);
        assert_eq!(inst.status, InstallStatus::LegacyInstalled);

        // Install both .aex and Window -> FXSearch.jsx
        let out = ae_detect::install_to(&inst, EMBEDDED_AEX, EMBEDDED_JSX, false).unwrap();
        assert!(out.migrated_legacy);
        assert!(inst.target_file.exists());
        assert!(expected_jsx.exists());
        assert!(!legacy_file.exists());
        ae_detect::refresh_installation_status(&mut inst, EMBEDDED_AEX, EMBEDDED_JSX);
        assert_eq!(inst.status, InstallStatus::UpToDate);

        // Uninstall removes both .aex (and empty FXLab dir) and FXSearch.jsx
        let removed = ae_detect::uninstall_from(&inst, false).unwrap();
        assert!(removed);
        assert!(!inst.target_file.exists());
        assert!(!expected_jsx.exists());
        assert!(!Path::new(&plugins.join("FXLab")).exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
