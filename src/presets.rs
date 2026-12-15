use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

use crate::pinyin_util::to_pinyin_keys;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexedPreset {
    pub id: String,
    pub name: String,
    pub category: String,
    pub file_path: String,
    /// "user" | "custom" | "builtin"
    pub source: String,
    pub pinyin_full: String,
    pub pinyin_initials: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CurrentAePresetDirs {
    pub user_presets_dir: Option<PathBuf>,
    pub builtin_presets_dir: Option<PathBuf>,
}

/// Returns the user's Windows Documents directory (respecting folder redirection / OneDrive),
/// falling back to `%USERPROFILE%\Documents`.
#[cfg(windows)]
fn get_windows_documents_dir() -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::ptr::null_mut;
    use windows_sys::Win32::UI::Shell::SHGetFolderPathW;

    const CSIDL_PERSONAL: i32 = 0x0005;
    let mut buf = [0u16; 512];
    let hr = unsafe { SHGetFolderPathW(null_mut(), CSIDL_PERSONAL, null_mut(), 0, buf.as_mut_ptr()) };
    if hr == 0 {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        if len > 0 {
            let p = PathBuf::from(OsString::from_wide(&buf[..len]));
            if p.exists() {
                return Some(p);
            }
        }
    }
    std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Documents"))
}

#[cfg(not(windows))]
fn get_windows_documents_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Documents"))
}

fn extract_four_digit_year(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    if bytes.len() < 4 {
        return None;
    }
    for i in 0..=bytes.len() - 4 {
        if bytes[i..i + 4].iter().all(|b| b.is_ascii_digit()) {
            let prev_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
            let next_ok = i + 4 == bytes.len() || !bytes[i + 4].is_ascii_digit();
            if prev_ok && next_ok {
                if let Ok(year_str) = std::str::from_utf8(&bytes[i..i + 4]) {
                    if let Ok(y) = year_str.parse::<u32>() {
                        if (2014..=2099).contains(&y) {
                            return Some(year_str.to_string());
                        }
                    }
                }
            }
        }
    }
    None
}

fn derive_docs_version_folder_name(ae_root_folder_name: &str) -> Option<String> {
    let trimmed = ae_root_folder_name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.contains("after effects") && !lower.contains("ae") {
        return None;
    }
    // Standard Adobe naming: "Adobe After Effects 2027" -> "After Effects 2027"
    if lower.starts_with("adobe ") {
        let stripped = trimmed[6..].trim();
        if !stripped.is_empty() {
            return Some(stripped.to_string());
        }
    }
    if lower.starts_with("after effects") {
        return Some(trimmed.to_string());
    }
    if lower.contains("beta") {
        return Some("After Effects (Beta)".to_string());
    }
    if let Some(year) = extract_four_digit_year(trimmed) {
        return Some(format!("After Effects {}", year));
    }
    None
}

fn find_matching_user_presets_dir(docs_adobe: &Path, ae_root_folder_name: &str) -> Option<PathBuf> {
    let target_name = derive_docs_version_folder_name(ae_root_folder_name)?;

    // 1. Direct match: Documents\Adobe\<After Effects 2027>\User Presets
    let direct = docs_adobe.join(&target_name).join("User Presets");
    if direct.is_dir() {
        return Some(direct);
    }

    // 2. Case-insensitive folder name match inside Documents\Adobe
    if let Ok(entries) = fs::read_dir(docs_adobe) {
        let target_lower = target_name.to_ascii_lowercase();
        for entry in entries.filter_map(|e| e.ok()) {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                if name.to_ascii_lowercase() == target_lower {
                    let up = p.join("User Presets");
                    if up.is_dir() {
                        return Some(up);
                    }
                }
            }
        }
    }

    // 3. Fallback when install directory had extra suffix (e.g. "Adobe After Effects 2027 Portable"):
    //    match ONLY the exact same 4-digit year ("After Effects 2027\User Presets"), never other years.
    if let Some(year) = extract_four_digit_year(ae_root_folder_name) {
        let by_year = docs_adobe
            .join(format!("After Effects {}", year))
            .join("User Presets");
        if by_year.is_dir() {
            return Some(by_year);
        }
    }

    None
}

/// Resolves preset directories strictly for the currently running After Effects executable.
/// Never scans presets belonging to other installed AE versions.
pub fn resolve_current_ae_preset_dirs(
    exe_path: &Path,
    docs_adobe: Option<&Path>,
) -> CurrentAePresetDirs {
    let mut out = CurrentAePresetDirs::default();

    let Some(support_files_dir) = exe_path.parent() else {
        return out;
    };

    // 1. Built-in presets of THIS exact running After Effects instance: <Support Files>\Presets
    let builtin_dir = support_files_dir.join("Presets");
    if builtin_dir.is_dir() {
        out.builtin_presets_dir = Some(builtin_dir);
    }

    // 2. User Presets of THIS exact running After Effects version only:
    //    <Documents>\Adobe\After Effects <CurrentVersion>\User Presets
    if let Some(docs_root) = docs_adobe {
        // Usually exe_path = ...\Adobe After Effects 2027\Support Files\AfterFX.exe
        // so ae_root = support_files_dir.parent().
        let ae_root_name = support_files_dir
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .or_else(|| support_files_dir.file_name().and_then(|n| n.to_str()));

        if let Some(root_name) = ae_root_name {
            out.user_presets_dir = find_matching_user_presets_dir(docs_root, root_name);
        }
    }

    out
}

fn get_active_ae_preset_dirs() -> CurrentAePresetDirs {
    let Ok(exe_path) = std::env::current_exe() else {
        return CurrentAePresetDirs::default();
    };
    let docs_adobe = get_windows_documents_dir().map(|d| d.join("Adobe"));
    resolve_current_ae_preset_dirs(&exe_path, docs_adobe.as_deref())
}

fn scan_ffx_dir(
    root: &Path,
    source_tag: &str,
    seen_paths: &mut HashSet<String>,
    out: &mut Vec<IndexedPreset>,
) {
    if !root.exists() {
        return;
    }

    for entry in WalkDir::new(root)
        .follow_links(false)
        .max_depth(5)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_ffx = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|s| s.eq_ignore_ascii_case("ffx"))
            .unwrap_or(false);
        if !is_ffx {
            continue;
        }

        let full_path_str = path.to_string_lossy().replace('\\', "/");
        let norm_key = full_path_str.to_lowercase();
        if !seen_paths.insert(norm_key) {
            continue;
        }

        let name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Preset")
            .to_string();

        let category = path
            .parent()
            .and_then(|p| p.strip_prefix(root).ok())
            .map(|rel| {
                let rel_s = rel.to_string_lossy().replace('\\', " / ");
                if rel_s.is_empty() {
                    if source_tag == "user" {
                        "User Presets".to_string()
                    } else {
                        "Presets".to_string()
                    }
                } else {
                    rel_s
                }
            })
            .unwrap_or_else(|| "Presets".to_string());

        let combined = format!("{} {}", name, category);
        let (py_full, py_init) = to_pinyin_keys(&combined);

        out.push(IndexedPreset {
            id: format!("ffx:{}", full_path_str),
            name,
            category,
            file_path: full_path_str,
            source: source_tag.to_string(),
            pinyin_full: py_full,
            pinyin_initials: py_init,
        });
    }
}

fn mix_dir_tree_stamp(root: &Path, max_depth: usize, hash: &mut u64) {
    if !root.is_dir() {
        return;
    }
    for entry in WalkDir::new(root)
        .follow_links(false)
        .max_depth(max_depth)
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_dir() {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            if let Ok(m) = meta.modified() {
                let secs = m.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                *hash ^= secs;
                *hash = hash.wrapping_mul(1099511628211);
            }
        }
    }
}

/// Fast directory modification fingerprint across ONLY the current AE version's preset folders
/// and user-configured custom preset folders so newly saved `.ffx` presets are detected automatically.
pub fn compute_presets_dir_stamp(custom_dirs: &[String]) -> u64 {
    let mut hash: u64 = 14695981039346656037;

    for dir_str in custom_dirs {
        let t = dir_str.trim();
        if !t.is_empty() {
            mix_dir_tree_stamp(Path::new(t), 2, &mut hash);
        }
    }

    let active_dirs = get_active_ae_preset_dirs();
    if let Some(ref up) = active_dirs.user_presets_dir {
        mix_dir_tree_stamp(up, 3, &mut hash);
    }
    if let Some(ref bp) = active_dirs.builtin_presets_dir {
        mix_dir_tree_stamp(bp, 1, &mut hash);
    }

    hash
}

/// Scans presets strictly for the provided `CurrentAePresetDirs` plus user `custom_dirs`.
pub fn scan_presets_for_dirs(
    active_dirs: &CurrentAePresetDirs,
    custom_dirs: &[String],
) -> Vec<IndexedPreset> {
    let mut results = Vec::new();
    let mut seen_paths = HashSet::new();

    // 1. Custom user-configured directories (highest priority)
    for dir_str in custom_dirs {
        let trimmed = dir_str.trim();
        if !trimmed.is_empty() {
            scan_ffx_dir(Path::new(trimmed), "custom", &mut seen_paths, &mut results);
        }
    }

    // 2. Current AE version's User Presets ONLY (never scans older/other AE versions)
    if let Some(ref user_dir) = active_dirs.user_presets_dir {
        scan_ffx_dir(user_dir, "user", &mut seen_paths, &mut results);
    }

    // 3. Current AE version's Built-in Presets ONLY (<Current AE>\Support Files\Presets)
    if let Some(ref builtin_dir) = active_dirs.builtin_presets_dir {
        scan_ffx_dir(builtin_dir, "builtin", &mut seen_paths, &mut results);
    }

    results
}

/// Discover presets strictly for the currently running After Effects version + user custom dirs.
pub fn scan_all_presets(custom_dirs: &[String]) -> Vec<IndexedPreset> {
    let active_dirs = get_active_ae_preset_dirs();
    scan_presets_for_dirs(&active_dirs, custom_dirs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_only_scans_active_ae_version_presets_without_cross_version_duplicates() {
        let tmp = std::env::temp_dir().join("fxsearch_test_version_scoped_presets");
        let _ = fs::remove_dir_all(&tmp);

        // Simulate two installed AE versions on a custom drive/path: AE 2026 and AE 2027
        let ae2026_sf = tmp.join("Adobe After Effects 2026").join("Support Files");
        let ae2027_sf = tmp.join("Adobe After Effects 2027").join("Support Files");
        let ae2026_exe = ae2026_sf.join("AfterFX.exe");
        let ae2027_exe = ae2027_sf.join("AfterFX.exe");

        let ae2026_builtin = ae2026_sf.join("Presets").join("Text");
        let ae2027_builtin = ae2027_sf.join("Presets").join("Text");
        fs::create_dir_all(&ae2026_builtin).unwrap();
        fs::create_dir_all(&ae2027_builtin).unwrap();
        fs::write(&ae2026_exe, b"exe").unwrap();
        fs::write(&ae2027_exe, b"exe").unwrap();
        fs::write(ae2026_builtin.join("OldBuiltin2026.ffx"), b"ffx").unwrap();
        fs::write(ae2027_builtin.join("NewBuiltin2027.ffx"), b"ffx").unwrap();

        // Simulate Documents\Adobe with User Presets for BOTH 2026 and 2027 containing identical "Gilding.ffx"
        let docs_adobe = tmp.join("Documents").join("Adobe");
        let user_2026 = docs_adobe
            .join("After Effects 2026")
            .join("User Presets")
            .join("Effects");
        let user_2027 = docs_adobe
            .join("After Effects 2027")
            .join("User Presets")
            .join("Effects");
        fs::create_dir_all(&user_2026).unwrap();
        fs::create_dir_all(&user_2027).unwrap();
        fs::write(user_2026.join("Gilding.ffx"), b"ffx2026").unwrap();
        fs::write(user_2026.join("OnlyIn2026.ffx"), b"ffx2026").unwrap();
        fs::write(user_2027.join("Gilding.ffx"), b"ffx2027").unwrap();

        // Case 1: Running inside AE 2027 -> MUST ONLY load AE 2027 user & built-in presets!
        let dirs_2027 = resolve_current_ae_preset_dirs(&ae2027_exe, Some(&docs_adobe));
        let presets_2027 = scan_presets_for_dirs(&dirs_2027, &[]);
        let names_2027: Vec<&str> = presets_2027.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names_2027.iter().filter(|&&n| n == "Gilding").count(),
            1,
            "Gilding must appear only once in AE 2027"
        );
        assert!(
            presets_2027
                .iter()
                .find(|p| p.name == "Gilding")
                .unwrap()
                .file_path
                .contains("After Effects 2027"),
            "Gilding must come from After Effects 2027"
        );
        assert!(!names_2027.contains(&"OnlyIn2026"));
        assert!(names_2027.contains(&"NewBuiltin2027"));
        assert!(!names_2027.contains(&"OldBuiltin2026"));

        // Case 2: Running inside AE 2026 -> MUST ONLY load AE 2026 user & built-in presets!
        let dirs_2026 = resolve_current_ae_preset_dirs(&ae2026_exe, Some(&docs_adobe));
        let presets_2026 = scan_presets_for_dirs(&dirs_2026, &[]);
        let names_2026: Vec<&str> = presets_2026.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names_2026.iter().filter(|&&n| n == "Gilding").count(), 1);
        assert!(
            presets_2026
                .iter()
                .find(|p| p.name == "Gilding")
                .unwrap()
                .file_path
                .contains("After Effects 2026")
        );
        assert!(names_2026.contains(&"OnlyIn2026"));
        assert!(names_2026.contains(&"OldBuiltin2026"));
        assert!(!names_2026.contains(&"NewBuiltin2027"));

        let _ = fs::remove_dir_all(&tmp);
    }
}
