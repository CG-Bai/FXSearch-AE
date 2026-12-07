use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE,
    KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_EXPAND_SZ, REG_SZ,
};

pub const PLUGIN_FOLDER_NAME: &str = "FXLab";
pub const PLUGIN_FILE_NAME: &str = "FXSearch.aex";
pub const SCRIPT_PANEL_FILE_NAME: &str = "FXSearch.jsx";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

const DRIVE_FIXED: u32 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallStatus {
    NotInstalled,
    UpToDate,
    Outdated,
    LegacyInstalled,
}

#[derive(Debug, Clone)]
pub struct AeInstallation {
    pub display_name: String,
    pub version_sort_key: u32,
    #[allow(dead_code)]
    pub root_dir: PathBuf,
    pub plugins_dir: PathBuf,
    pub target_dir: PathBuf,
    pub target_file: PathBuf,
    pub script_panel_file: Option<PathBuf>,
    pub status: InstallStatus,
    pub selected: bool,
    pub is_custom: bool,
}

#[derive(Debug, Clone)]
pub struct InstallOutcome {
    pub migrated_legacy: bool,
}

fn to_wide(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

fn path_to_wide(p: &Path) -> Vec<u16> {
    let mut v: Vec<u16> = p.as_os_str().encode_wide().collect();
    v.push(0);
    v
}

fn wide_buf_to_string(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    OsString::from_wide(&buf[..len])
        .to_string_lossy()
        .into_owned()
}

fn normalize_path_key(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\");
    s.trim_end_matches('\\').to_lowercase()
}

fn extract_sort_key(name: &str) -> u32 {
    let mut best_year = 0u32;
    let mut cur = 0u32;
    for ch in name.chars() {
        if let Some(d) = ch.to_digit(10) {
            cur = cur.saturating_mul(10).saturating_add(d);
            if (2014..=2099).contains(&cur) {
                best_year = best_year.max(cur * 100);
            }
        } else {
            if (10..=99).contains(&cur) && best_year == 0 {
                best_year = best_year.max(cur * 100);
            }
            cur = 0;
        }
    }
    if (10..=99).contains(&cur) && best_year == 0 {
        best_year = cur * 100;
    }
    best_year
}

fn read_reg_string(hkey: HKEY, value_name: &str) -> Option<String> {
    let val_w = to_wide(value_name);
    let mut reg_type: u32 = 0;
    let mut byte_len: u32 = 0;
    let status = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            null_mut(),
            &mut reg_type,
            null_mut(),
            &mut byte_len,
        )
    };
    if status != ERROR_SUCCESS || byte_len == 0 {
        return None;
    }
    if reg_type != REG_SZ && reg_type != REG_EXPAND_SZ {
        return None;
    }

    let u16_len = ((byte_len as usize) + 1) / 2 + 1;
    let mut buf = vec![0u16; u16_len];
    let mut actual_bytes = (u16_len * 2) as u32;
    let status2 = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            null_mut(),
            &mut reg_type,
            buf.as_mut_ptr() as *mut u8,
            &mut actual_bytes,
        )
    };
    if status2 != ERROR_SUCCESS {
        return None;
    }
    let s = wide_buf_to_string(&buf).trim().trim_matches('"').to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn scan_reg_adobe_after_effects(sam_flag: u32, out: &mut Vec<(PathBuf, Option<String>)>) {
    let root_path = to_wide(r"SOFTWARE\Adobe\After Effects");
    let mut hroot: HKEY = null_mut();
    let res = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            root_path.as_ptr(),
            0,
            KEY_READ | sam_flag,
            &mut hroot,
        )
    };
    if res != ERROR_SUCCESS || hroot.is_null() {
        return;
    }

    let mut idx = 0u32;
    loop {
        let mut name_buf = [0u16; 256];
        let mut name_len = name_buf.len() as u32;
        let enum_res = unsafe {
            RegEnumKeyExW(
                hroot,
                idx,
                name_buf.as_mut_ptr(),
                &mut name_len,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        if enum_res != ERROR_SUCCESS {
            break;
        }
        idx += 1;

        let sub_name = wide_buf_to_string(&name_buf[..name_len as usize]);
        let sub_w = to_wide(&sub_name);
        let mut hsub: HKEY = null_mut();
        let open_res = unsafe {
            RegOpenKeyExW(hroot, sub_w.as_ptr(), 0, KEY_READ | sam_flag, &mut hsub)
        };
        if open_res == ERROR_SUCCESS && !hsub.is_null() {
            if let Some(install_path) = read_reg_string(hsub, "InstallPath") {
                out.push((PathBuf::from(install_path), Some(sub_name)));
            }
            unsafe {
                RegCloseKey(hsub);
            }
        }
    }

    unsafe {
        RegCloseKey(hroot);
    }
}

fn scan_reg_uninstall(sam_flag: u32, out: &mut Vec<(PathBuf, Option<String>)>) {
    let root_path = to_wide(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall");
    let mut hroot: HKEY = null_mut();
    let res = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            root_path.as_ptr(),
            0,
            KEY_READ | sam_flag,
            &mut hroot,
        )
    };
    if res != ERROR_SUCCESS || hroot.is_null() {
        return;
    }

    let mut idx = 0u32;
    loop {
        let mut name_buf = [0u16; 256];
        let mut name_len = name_buf.len() as u32;
        let enum_res = unsafe {
            RegEnumKeyExW(
                hroot,
                idx,
                name_buf.as_mut_ptr(),
                &mut name_len,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        if enum_res != ERROR_SUCCESS {
            break;
        }
        idx += 1;

        let sub_name = wide_buf_to_string(&name_buf[..name_len as usize]);
        let sub_w = to_wide(&sub_name);
        let mut hsub: HKEY = null_mut();
        let open_res = unsafe {
            RegOpenKeyExW(hroot, sub_w.as_ptr(), 0, KEY_READ | sam_flag, &mut hsub)
        };
        if open_res == ERROR_SUCCESS && !hsub.is_null() {
            if let Some(disp) = read_reg_string(hsub, "DisplayName") {
                if disp.to_lowercase().contains("after effects") {
                    if let Some(loc) = read_reg_string(hsub, "InstallLocation") {
                        out.push((PathBuf::from(loc), Some(disp)));
                    }
                }
            }
            unsafe {
                RegCloseKey(hsub);
            }
        }
    }

    unsafe {
        RegCloseKey(hroot);
    }
}

fn scan_fixed_drives(out: &mut Vec<(PathBuf, Option<String>)>) {
    let mask = unsafe { GetLogicalDrives() };
    for bit in 0..26u32 {
        if (mask & (1 << bit)) == 0 {
            continue;
        }
        let letter = (b'A' + bit as u8) as char;
        let root_str = format!("{}:\\", letter);
        let root_w = path_to_wide(Path::new(&root_str));
        let dtype = unsafe { GetDriveTypeW(root_w.as_ptr()) };
        if dtype != DRIVE_FIXED {
            continue;
        }

        let candidates = [
            PathBuf::from(&root_str).join("Program Files").join("Adobe"),
            PathBuf::from(&root_str).join("Adobe"),
            PathBuf::from(&root_str)
                .join("Program Files (x86)")
                .join("Adobe"),
        ];

        for base in &candidates {
            if let Ok(entries) = fs::read_dir(base) {
                for entry in entries.filter_map(|e| e.ok()) {
                    let p = entry.path();
                    if !p.is_dir() {
                        continue;
                    }
                    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                        let lower = name.to_lowercase();
                        if lower.contains("after effects") {
                            out.push((p, None));
                        }
                    }
                }
            }
        }
    }
}

/// Normalizes an AE root, Support Files, or Plug-ins directory into `(root_dir, plugins_dir)`.
pub fn resolve_ae_paths(input: &Path, allow_any_dir: bool) -> Option<(PathBuf, PathBuf)> {
    let trimmed = input
        .to_string_lossy()
        .trim()
        .trim_end_matches(['\\', '/'])
        .to_string();
    if trimmed.is_empty() {
        return None;
    }
    let p = PathBuf::from(&trimmed);
    if !p.exists() || !p.is_dir() {
        return None;
    }

    let last_lower = p
        .file_name()
        .and_then(|n| n.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    // Case 1: Pointed directly at "Plug-ins"
    if last_lower == "plug-ins" {
        let root = p
            .parent()
            .and_then(|par| {
                let par_name = par
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| s.to_lowercase())
                    .unwrap_or_default();
                if par_name == "support files" {
                    par.parent().map(|gp| gp.to_path_buf())
                } else {
                    Some(par.to_path_buf())
                }
            })
            .unwrap_or_else(|| p.clone());
        return Some((root, p));
    }

    // Case 2: Pointed at "Support Files"
    if last_lower == "support files" {
        let plugins = p.join("Plug-ins");
        if plugins.exists() || p.join("AfterFX.exe").exists() || allow_any_dir {
            let root = p
                .parent()
                .map(|par| par.to_path_buf())
                .unwrap_or_else(|| p.clone());
            return Some((root, plugins));
        }
    }

    // Case 3: Pointed at AE root (e.g. "Adobe After Effects 2027")
    let sf = p.join("Support Files");
    let sf_plugins = sf.join("Plug-ins");
    if sf_plugins.exists() || sf.join("AfterFX.exe").exists() {
        return Some((p, sf_plugins));
    }

    // Case 4: Direct child Plug-ins
    let direct_plugins = p.join("Plug-ins");
    if direct_plugins.exists() {
        return Some((p, direct_plugins));
    }

    // Case 5: Custom manual folder (treat chosen folder as the Plug-ins target)
    if allow_any_dir {
        return Some((p.clone(), p));
    }

    None
}

/// Resolves `<Support Files>\Scripts\ScriptUI Panels\FXSearch.jsx` when `plugins_dir` belongs to an AE Support Files tree.
pub fn resolve_script_panel_path(root_dir: &Path, plugins_dir: &Path) -> Option<PathBuf> {
    if let Some(parent) = plugins_dir.parent() {
        let par_name = parent
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();
        if par_name == "support files" || parent.join("Scripts").exists() || parent.join("AfterFX.exe").exists() {
            return Some(
                parent
                    .join("Scripts")
                    .join("ScriptUI Panels")
                    .join(SCRIPT_PANEL_FILE_NAME),
            );
        }
    }
    let sf = root_dir.join("Support Files");
    if sf.exists() {
        return Some(
            sf.join("Scripts")
                .join("ScriptUI Panels")
                .join(SCRIPT_PANEL_FILE_NAME),
        );
    }
    None
}

pub fn evaluate_status(
    plugins_dir: &Path,
    script_panel_file: Option<&Path>,
    payload_aex: &[u8],
    payload_jsx: &[u8],
) -> InstallStatus {
    let target_file = plugins_dir.join(PLUGIN_FOLDER_NAME).join(PLUGIN_FILE_NAME);

    if target_file.exists() {
        let aex_ok = fs::read(&target_file)
            .map(|existing| existing == payload_aex)
            .unwrap_or(false);
        let jsx_ok = match script_panel_file {
            Some(jsx_path) => fs::read(jsx_path)
                .map(|existing| existing == payload_jsx)
                .unwrap_or(false),
            None => true,
        };
        if aex_ok && jsx_ok {
            return InstallStatus::UpToDate;
        }
        return InstallStatus::Outdated;
    }

    let legacy1 = plugins_dir.join("FXSearch").join(PLUGIN_FILE_NAME);
    let legacy2 = plugins_dir.join(PLUGIN_FILE_NAME);
    if legacy1.exists() || legacy2.exists() {
        return InstallStatus::LegacyInstalled;
    }

    InstallStatus::NotInstalled
}

pub fn build_installation_entry(
    raw_path: &Path,
    hint: Option<&str>,
    payload_aex: &[u8],
    payload_jsx: &[u8],
    is_custom: bool,
) -> Option<AeInstallation> {
    let (root_dir, plugins_dir) = resolve_ae_paths(raw_path, is_custom)?;

    let folder_label = root_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Adobe After Effects")
        .to_string();

    let display_name = if folder_label.to_lowercase().contains("after effects") {
        folder_label
    } else if let Some(h) = hint {
        if h.to_lowercase().contains("after effects") {
            h.to_string()
        } else {
            format!("Adobe After Effects ({})", h)
        }
    } else if is_custom {
        format!("Custom · {}", folder_label)
    } else {
        folder_label
    };

    let version_sort_key = extract_sort_key(&display_name);
    let target_dir = plugins_dir.join(PLUGIN_FOLDER_NAME);
    let target_file = target_dir.join(PLUGIN_FILE_NAME);
    let script_panel_file = resolve_script_panel_path(&root_dir, &plugins_dir);
    let status = evaluate_status(
        &plugins_dir,
        script_panel_file.as_deref(),
        payload_aex,
        payload_jsx,
    );

    Some(AeInstallation {
        display_name,
        version_sort_key,
        root_dir,
        plugins_dir,
        target_dir,
        target_file,
        script_panel_file,
        status,
        selected: true,
        is_custom,
    })
}

pub fn detect_ae_installations(payload_aex: &[u8], payload_jsx: &[u8]) -> Vec<AeInstallation> {
    let mut raw_candidates: Vec<(PathBuf, Option<String>)> = Vec::new();

    scan_reg_adobe_after_effects(KEY_WOW64_64KEY, &mut raw_candidates);
    scan_reg_adobe_after_effects(KEY_WOW64_32KEY, &mut raw_candidates);
    scan_reg_uninstall(KEY_WOW64_64KEY, &mut raw_candidates);
    scan_reg_uninstall(KEY_WOW64_32KEY, &mut raw_candidates);
    scan_fixed_drives(&mut raw_candidates);

    let mut seen = HashSet::new();
    let mut results = Vec::new();

    for (path, hint) in raw_candidates {
        if let Some(entry) =
            build_installation_entry(&path, hint.as_deref(), payload_aex, payload_jsx, false)
        {
            let key = normalize_path_key(&entry.plugins_dir);
            if seen.insert(key) {
                results.push(entry);
            }
        }
    }

    results.sort_by(|a, b| {
        b.version_sort_key
            .cmp(&a.version_sort_key)
            .then_with(|| b.display_name.cmp(&a.display_name))
    });

    results
}

pub fn refresh_installation_status(
    inst: &mut AeInstallation,
    payload_aex: &[u8],
    payload_jsx: &[u8],
) {
    inst.status = evaluate_status(
        &inst.plugins_dir,
        inst.script_panel_file.as_deref(),
        payload_aex,
        payload_jsx,
    );
}

pub fn is_after_effects_running() -> bool {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return false;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut running = false;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let exe = wide_buf_to_string(&entry.szExeFile);
                if exe.eq_ignore_ascii_case("AfterFX.exe") {
                    running = true;
                    break;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
        running
    }
}

fn remove_legacy_copies(plugins_dir: &Path) -> bool {
    let mut migrated = false;
    let legacy_dir = plugins_dir.join("FXSearch");
    let legacy_in_dir = legacy_dir.join(PLUGIN_FILE_NAME);
    if legacy_in_dir.exists() && fs::remove_file(&legacy_in_dir).is_ok() {
        migrated = true;
        if let Ok(mut rd) = fs::read_dir(&legacy_dir) {
            if rd.next().is_none() {
                let _ = fs::remove_dir(&legacy_dir);
            }
        }
    }
    let legacy_root = plugins_dir.join(PLUGIN_FILE_NAME);
    if legacy_root.exists() && fs::remove_file(&legacy_root).is_ok() {
        migrated = true;
    }
    migrated
}

pub fn install_to(
    inst: &AeInstallation,
    payload_aex: &[u8],
    payload_jsx: &[u8],
    is_en: bool,
) -> Result<InstallOutcome, String> {
    if let Err(e) = fs::create_dir_all(&inst.target_dir) {
        return Err(format_io_err(&e, &inst.display_name, is_en));
    }

    if let Err(e) = fs::write(&inst.target_file, payload_aex) {
        return Err(format_io_err(&e, &inst.display_name, is_en));
    }

    let meta = fs::metadata(&inst.target_file)
        .map_err(|e| format_io_err(&e, &inst.display_name, is_en))?;
    if meta.len() as usize != payload_aex.len() {
        return Err(if is_en {
            format!("{}: Written plugin file size mismatch", inst.display_name)
        } else {
            format!("{}: 写入插件文件大小校验不一致", inst.display_name)
        });
    }

    // Install Window -> FXSearch.jsx ScriptUI Panel launcher
    if let Some(ref jsx_path) = inst.script_panel_file {
        if let Some(parent) = jsx_path.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                return Err(format_io_err(&e, &inst.display_name, is_en));
            }
        }
        if let Err(e) = fs::write(jsx_path, payload_jsx) {
            return Err(format_io_err(&e, &inst.display_name, is_en));
        }
    }

    let migrated_legacy = remove_legacy_copies(&inst.plugins_dir);
    Ok(InstallOutcome { migrated_legacy })
}

pub fn uninstall_from(inst: &AeInstallation, is_en: bool) -> Result<bool, String> {
    let mut removed_any = false;

    if inst.target_file.exists() {
        fs::remove_file(&inst.target_file)
            .map_err(|e| format_io_err(&e, &inst.display_name, is_en))?;
        removed_any = true;
        if let Ok(mut rd) = fs::read_dir(&inst.target_dir) {
            if rd.next().is_none() {
                let _ = fs::remove_dir(&inst.target_dir);
            }
        }
    }

    if let Some(ref jsx_path) = inst.script_panel_file {
        if jsx_path.exists() {
            fs::remove_file(jsx_path)
                .map_err(|e| format_io_err(&e, &inst.display_name, is_en))?;
            removed_any = true;
        }
    }

    if remove_legacy_copies(&inst.plugins_dir) {
        removed_any = true;
    }

    Ok(removed_any)
}

fn format_io_err(e: &std::io::Error, ae_name: &str, is_en: bool) -> String {
    let raw_code = e.raw_os_error().unwrap_or(0);
    if raw_code == 32 || raw_code == 33 {
        if is_en {
            format!(
                "{}: File is locked by After Effects. Please close AE and retry.",
                ae_name
            )
        } else {
            format!(
                "{}: 插件文件正在被 AE 占用，请先关闭 After Effects 后重试。",
                ae_name
            )
        }
    } else if raw_code == 5 || e.kind() == std::io::ErrorKind::PermissionDenied {
        if is_en {
            format!(
                "{}: Access denied. Close After Effects or run as Administrator.",
                ae_name
            )
        } else {
            format!(
                "{}: 权限不足或文件被占用，请关闭 AE 并以管理员身份运行。",
                ae_name
            )
        }
    } else {
        format!("{}: {}", ae_name, e)
    }
}

#[allow(dead_code)]
fn _keep_null() -> *const u16 {
    null()
}
