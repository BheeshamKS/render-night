// Render Night - File Dialog Service Abstraction & Fallback Chain
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt::Debug;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// Trait abstracting OS file dialog operations for testability
pub trait FileDialogService: Send + Sync + Debug {
    fn pick_blend_files(&self) -> Option<Vec<PathBuf>>;
    fn pick_blender_executable(&self) -> Option<PathBuf>;
    /// Native folder picker for an output directory. There is no in-app
    /// replacement: when no backend works this returns None and the caller
    /// shows the install command.
    fn pick_output_folder(&self) -> Option<PathBuf>;

    /// Native folder picker for a Quick Grade frame sequence.
    fn pick_grade_sequence_folder(&self) -> Option<PathBuf> {
        None
    }

    /// Native file picker for a `.lcpreset` / `.rngrade` preset import.
    fn pick_preset_file(&self) -> Option<PathBuf> {
        None
    }

    /// Native save dialog for exporting the current grade as `.lcpreset`.
    fn save_preset_file(&self, _default_name: &str) -> Option<PathBuf> {
        None
    }
    /// Native folder picker for a rendered frame sequence (Sequence Player).
    /// Same fallback chain as `pick_output_folder`.
    fn pick_frame_folder(&self) -> Option<PathBuf>;
    /// Native folder picker for an input sequence folder (converter).
    fn pick_input_folder(&self) -> Option<PathBuf>;
}

/// True in `--automation` runs, where a picker is never shown.
fn automation_mode() -> bool {
    std::env::var("RN_AUTOMATION").is_ok() || std::env::args().any(|a| a == "--automation")
}

/// Quiet-mode rule 2: automated runs pick files through `RN_TEST_FILES`
/// (a path list) instead of opening a native dialog. Only honored in
/// automation or test mode, never in a normal user run.
fn test_files_override() -> Option<Vec<PathBuf>> {
    if !(automation_mode() || crate::guards::test_mode_enabled()) {
        return None;
    }
    let raw = std::env::var("RN_TEST_FILES").ok()?;
    let files: Vec<PathBuf> = std::env::split_paths(&raw)
        .filter(|p| !p.as_os_str().is_empty())
        .collect();
    if files.is_empty() {
        None
    } else {
        Some(files)
    }
}

fn test_folder_override() -> Option<PathBuf> {
    if !(automation_mode() || crate::guards::test_mode_enabled()) {
        return None;
    }
    let dir = std::env::var("RN_TEST_FOLDER").ok()?;
    if dir.is_empty() {
        None
    } else {
        Some(PathBuf::from(dir))
    }
}

/// Real native dialog implementation using `rfd` with CLI fallback chain (zenity / kdialog)
#[derive(Debug, Default)]
pub struct NativeFileDialog;

impl FileDialogService for NativeFileDialog {
    fn pick_blend_files(&self) -> Option<Vec<PathBuf>> {
        if let Some(files) = test_files_override() {
            crate::trace_event!(
                "FILE_PICKER",
                "RN_TEST_FILES override returned {} file(s)",
                files.len()
            );
            return Some(files);
        }
        crate::trace_event!(
            "FILE_PICKER",
            "trying tier 1: rfd::FileDialog (native/portal)"
        );
        // Try 1: rfd
        if let Some(files) = rfd::FileDialog::new()
            .add_filter("Blender File (*.blend)", &["blend"])
            .pick_files()
        {
            crate::trace_event!(
                "FILE_PICKER",
                "tier 1 (rfd) succeeded with {} files",
                files.len()
            );
            return Some(files);
        }

        // Try 2: zenity (Linux / Unix)
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            crate::trace_event!("FILE_PICKER", "trying tier 2a: zenity CLI picker");
            if let Some(files) = pick_files_with_zenity("Blender files (*.blend) | *.blend") {
                crate::trace_event!(
                    "FILE_PICKER",
                    "tier 2a (zenity) succeeded with {} files",
                    files.len()
                );
                return Some(files);
            }

            crate::trace_event!("FILE_PICKER", "trying tier 2b: kdialog CLI picker");
            if let Some(files) = pick_files_with_kdialog("*.blend|Blender files (*.blend)") {
                crate::trace_event!(
                    "FILE_PICKER",
                    "tier 2b (kdialog) succeeded with {} files",
                    files.len()
                );
                return Some(files);
            }
        }

        crate::trace_event!(
            "FILE_PICKER",
            "all native/CLI file pickers returned None or unavailable"
        );
        None
    }

    fn pick_blender_executable(&self) -> Option<PathBuf> {
        crate::trace_event!(
            "FILE_PICKER",
            "trying tier 1: rfd::FileDialog to locate blender executable"
        );
        #[cfg(target_os = "windows")]
        let dialog = rfd::FileDialog::new().add_filter("Blender Executable (*.exe)", &["exe"]);
        #[cfg(not(target_os = "windows"))]
        let dialog = rfd::FileDialog::new();

        if let Some(exe) = dialog.pick_file() {
            crate::trace_event!(
                "FILE_PICKER",
                "tier 1 (rfd) succeeded with executable: {:?}",
                exe
            );
            return Some(exe);
        }

        #[cfg(all(unix, not(target_os = "macos")))]
        {
            crate::trace_event!(
                "FILE_PICKER",
                "trying tier 2a: zenity CLI to locate blender"
            );
            if let Some(exe) = pick_single_file_with_zenity("Locate Blender Executable") {
                crate::trace_event!(
                    "FILE_PICKER",
                    "tier 2a (zenity) succeeded with executable: {:?}",
                    exe
                );
                return Some(exe);
            }

            crate::trace_event!(
                "FILE_PICKER",
                "trying tier 2b: kdialog CLI to locate blender"
            );
            if let Some(exe) = pick_single_file_with_kdialog("Locate Blender Executable") {
                crate::trace_event!(
                    "FILE_PICKER",
                    "tier 2b (kdialog) succeeded with executable: {:?}",
                    exe
                );
                return Some(exe);
            }
        }

        crate::trace_event!(
            "FILE_PICKER",
            "all native/CLI pickers for blender executable returned None"
        );
        None
    }

    fn pick_grade_sequence_folder(&self) -> Option<PathBuf> {
        if automation_mode() {
            for key in ["RN_TEST_GRADE_DIR", "RN_TEST_FOLDER"] {
                if let Ok(dir) = std::env::var(key) {
                    if !dir.is_empty() {
                        return Some(PathBuf::from(dir));
                    }
                }
            }
        }
        crate::trace_event!("FILE_PICKER", "trying rfd folder dialog for grade sequence");
        rfd::FileDialog::new()
            .set_title("Open frame sequence folder")
            .pick_folder()
    }

    fn pick_preset_file(&self) -> Option<PathBuf> {
        self.pick_preset_import_path()
    }

    fn save_preset_file(&self, default_name: &str) -> Option<PathBuf> {
        self.save_preset_export_path(default_name)
    }

    fn pick_output_folder(&self) -> Option<PathBuf> {
        pick_native_folder("Choose output folder")
    }

    fn pick_frame_folder(&self) -> Option<PathBuf> {
        pick_native_folder("Choose frames folder")
    }

    fn pick_input_folder(&self) -> Option<PathBuf> {
        // RN_TEST_FILES names the input (a sequence folder, or a file inside
        // it); RN_TEST_FOLDER stays the output/frames folder picker.
        if let Some(files) = test_files_override() {
            if let Some(first) = files.first() {
                if first.is_dir() {
                    return Some(first.clone());
                }
                if let Some(parent) = first.parent() {
                    if !parent.as_os_str().is_empty() {
                        return Some(parent.to_path_buf());
                    }
                }
            }
        }
        pick_native_folder("Choose input frames folder")
    }
}

/// Automation/test override for folder pickers: `RN_TEST_FOLDER`, else the
/// parent of the first `RN_TEST_FILES` entry (or that entry if it is a dir).
fn folder_override() -> Option<PathBuf> {
    if let Some(dir) = test_folder_override() {
        return Some(dir);
    }
    if !(automation_mode() || crate::guards::test_mode_enabled()) {
        return None;
    }
    let raw = std::env::var("RN_TEST_FILES").ok()?;
    let first = raw.split(':').find(|s| !s.is_empty())?;
    let p = PathBuf::from(first);
    if p.is_dir() {
        return Some(p);
    }
    p.parent()
        .filter(|parent| parent.is_dir())
        .map(|p| p.to_path_buf())
}

/// Native folder picker chain: automation override -> rfd -> zenity -> kdialog.
fn pick_native_folder(title: &str) -> Option<PathBuf> {
    if let Some(dir) = folder_override() {
        crate::trace_event!(
            "FILE_PICKER",
            "folder override returned '{}'",
            dir.display()
        );
        return Some(dir);
    }
    crate::trace_event!("FILE_PICKER", "trying tier 1: rfd folder dialog ({title})");
    if let Some(dir) = rfd::FileDialog::new().set_title(title).pick_folder() {
        return Some(dir);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        crate::trace_event!("FILE_PICKER", "trying tier 2a: zenity folder picker");
        let mut cmd = std::process::Command::new("zenity");
        sanitize_child_env(&mut cmd);
        cmd.arg("--file-selection")
            .arg("--directory")
            .arg(format!("--title={title}"));
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !text.is_empty() {
                    return Some(PathBuf::from(text));
                }
            }
        }
        crate::trace_event!("FILE_PICKER", "trying tier 2b: kdialog folder picker");
        let mut cmd = std::process::Command::new("kdialog");
        sanitize_child_env(&mut cmd);
        cmd.arg("--getexistingdirectory")
            .arg(".")
            .arg("--title")
            .arg(title);
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !text.is_empty() {
                    return Some(PathBuf::from(text));
                }
            }
        }
    }
    crate::trace_event!("FILE_PICKER", "no native folder picker backend available");
    None
}

/// Helper function to sanitize environment before spawning desktop CLI file dialogs
#[allow(dead_code)]
fn sanitize_child_env(cmd: &mut std::process::Command) {
    cmd.env_remove("APPDIR");
    cmd.env_remove("APPIMAGE");
    cmd.env_remove("PYTHONHOME");
    cmd.env_remove("PYTHONPATH");
    cmd.env_remove("GIO_MODULE_DIR");
    if std::env::var("APPIMAGE").is_ok() {
        cmd.env_remove("LD_LIBRARY_PATH");
    }
}

/// Fallback file picker using `zenity`
#[allow(dead_code)]
pub fn pick_files_with_zenity(filter_pattern: &str) -> Option<Vec<PathBuf>> {
    let mut cmd = std::process::Command::new("zenity");
    sanitize_child_env(&mut cmd);
    cmd.arg("--file-selection")
        .arg("--multiple")
        .arg("--separator=|")
        .arg(format!("--file-filter={}", filter_pattern));

    let output = cmd.output().ok()?;
    if output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout);
        let paths: Vec<PathBuf> = text
            .trim()
            .split('|')
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect();
        if !paths.is_empty() {
            return Some(paths);
        }
    }
    None
}

/// Fallback single file picker using `zenity`
#[allow(dead_code)]
pub fn pick_single_file_with_zenity(title: &str) -> Option<PathBuf> {
    let mut cmd = std::process::Command::new("zenity");
    sanitize_child_env(&mut cmd);
    cmd.arg("--file-selection")
        .arg(format!("--title={}", title));

    let output = cmd.output().ok()?;
    if output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout);
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    None
}

/// Fallback file picker using `kdialog`
#[allow(dead_code)]
pub fn pick_files_with_kdialog(filter_pattern: &str) -> Option<Vec<PathBuf>> {
    let mut cmd = std::process::Command::new("kdialog");
    sanitize_child_env(&mut cmd);
    cmd.arg("--getopenfilename")
        .arg(".")
        .arg(filter_pattern)
        .arg("--multiple")
        .arg("--separate-output");

    let output = cmd.output().ok()?;
    if output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout);
        let paths: Vec<PathBuf> = text
            .lines()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect();
        if !paths.is_empty() {
            return Some(paths);
        }
    }
    None
}

/// Fallback single file picker using `kdialog`
#[allow(dead_code)]
pub fn pick_single_file_with_kdialog(title: &str) -> Option<PathBuf> {
    let mut cmd = std::process::Command::new("kdialog");
    sanitize_child_env(&mut cmd);
    cmd.arg("--getopenfilename")
        .arg(".")
        .arg(format!("--title={}", title));

    let output = cmd.output().ok()?;
    if output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout);
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }
    None
}

/// Mock dialog implementation for headless and automated unit/integration tests
#[derive(Debug, Default)]
pub struct MockFileDialog {
    pub blend_files_queue: Mutex<Vec<Vec<PathBuf>>>,
    pub blender_executable: Mutex<Option<PathBuf>>,
    pub output_folder: Mutex<Option<PathBuf>>,
    pub grade_folder: Mutex<Option<PathBuf>>,
    pub preset_import: Mutex<Option<PathBuf>>,
    pub preset_export: Mutex<Option<PathBuf>>,
    pub input_folder: Mutex<Option<PathBuf>>,
    pub pick_blend_called: Mutex<usize>,
    pub pick_blender_called: Mutex<usize>,
    pub pick_folder_called: Mutex<usize>,
    pub frame_folder: Mutex<Option<PathBuf>>,
    pub pick_frame_folder_called: Mutex<usize>,
    pub pick_input_calls: Mutex<usize>,
}

impl NativeFileDialog {
    fn pick_preset_import_path(&self) -> Option<PathBuf> {
        if automation_mode() {
            if let Ok(p) = std::env::var("RN_TEST_PRESET_IMPORT") {
                if !p.is_empty() {
                    return Some(PathBuf::from(p));
                }
            }
        }
        rfd::FileDialog::new()
            .set_title("Import LightCraft preset")
            .add_filter("LightCraft preset (*.lcpreset)", &["lcpreset"])
            .add_filter("Render Night grade (*.rngrade)", &["rngrade"])
            .add_filter("JSON", &["json"])
            .pick_file()
    }

    fn save_preset_export_path(&self, default_name: &str) -> Option<PathBuf> {
        if automation_mode() {
            if let Ok(p) = std::env::var("RN_TEST_PRESET_EXPORT") {
                if !p.is_empty() {
                    return Some(PathBuf::from(p));
                }
            }
        }
        rfd::FileDialog::new()
            .set_title("Export LightCraft preset")
            .set_file_name(format!("{default_name}.lcpreset"))
            .add_filter("LightCraft preset (*.lcpreset)", &["lcpreset"])
            .save_file()
    }
}

impl MockFileDialog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_grade_folder(&self, dir: Option<PathBuf>) {
        *self.grade_folder.lock().unwrap() = dir;
    }

    pub fn set_preset_import(&self, path: Option<PathBuf>) {
        *self.preset_import.lock().unwrap() = path;
    }

    pub fn set_preset_export(&self, path: Option<PathBuf>) {
        *self.preset_export.lock().unwrap() = path;
    }

    pub fn with_blend_files(paths: Vec<PathBuf>) -> Self {
        let mock = Self::default();
        mock.blend_files_queue.lock().unwrap().push(paths);
        mock
    }

    pub fn with_blender_exe(exe: PathBuf) -> Self {
        let mock = Self::default();
        *mock.blender_executable.lock().unwrap() = Some(exe);
        mock
    }

    pub fn push_blend_files(&self, paths: Vec<PathBuf>) {
        self.blend_files_queue.lock().unwrap().push(paths);
    }

    pub fn pick_blend_calls(&self) -> usize {
        *self.pick_blend_called.lock().unwrap()
    }

    pub fn pick_blender_calls(&self) -> usize {
        *self.pick_blender_called.lock().unwrap()
    }

    pub fn set_output_folder(&self, dir: Option<PathBuf>) {
        *self.output_folder.lock().unwrap() = dir;
    }

    pub fn set_input_folder(&self, dir: Option<PathBuf>) {
        *self.input_folder.lock().unwrap() = dir;
    }

    pub fn pick_folder_calls(&self) -> usize {
        *self.pick_folder_called.lock().unwrap()
    }

    pub fn set_frame_folder(&self, dir: Option<PathBuf>) {
        *self.frame_folder.lock().unwrap() = dir;
    }

    pub fn pick_frame_folder_calls(&self) -> usize {
        *self.pick_frame_folder_called.lock().unwrap()
    }

    pub fn picker_input_calls(&self) -> usize {
        *self.pick_input_calls.lock().unwrap()
    }
}

impl FileDialogService for MockFileDialog {
    fn pick_blend_files(&self) -> Option<Vec<PathBuf>> {
        let mut count = self.pick_blend_called.lock().unwrap();
        *count += 1;
        let mut queue = self.blend_files_queue.lock().unwrap();
        if !queue.is_empty() {
            Some(queue.remove(0))
        } else {
            None
        }
    }

    fn pick_blender_executable(&self) -> Option<PathBuf> {
        let mut count = self.pick_blender_called.lock().unwrap();
        *count += 1;
        self.blender_executable.lock().unwrap().clone()
    }

    fn pick_output_folder(&self) -> Option<PathBuf> {
        let mut count = self.pick_folder_called.lock().unwrap();
        *count += 1;
        self.output_folder.lock().unwrap().clone()
    }

    fn pick_grade_sequence_folder(&self) -> Option<PathBuf> {
        self.grade_folder
            .lock()
            .unwrap()
            .clone()
            .or_else(|| self.output_folder.lock().unwrap().clone())
    }

    fn pick_preset_file(&self) -> Option<PathBuf> {
        self.preset_import.lock().unwrap().clone()
    }

    fn save_preset_file(&self, _default_name: &str) -> Option<PathBuf> {
        self.preset_export.lock().unwrap().clone()
    }
    fn pick_frame_folder(&self) -> Option<PathBuf> {
        let mut count = self.pick_frame_folder_called.lock().unwrap();
        *count += 1;
        self.frame_folder.lock().unwrap().clone()
    }

    fn pick_input_folder(&self) -> Option<PathBuf> {
        let mut count = self.pick_input_calls.lock().unwrap();
        *count += 1;
        let input = self.input_folder.lock().unwrap().clone();
        input
            .or_else(|| self.frame_folder.lock().unwrap().clone())
            .or_else(|| self.output_folder.lock().unwrap().clone())
    }
}

pub fn default_dialog_service() -> Arc<dyn FileDialogService> {
    Arc::new(NativeFileDialog)
}
