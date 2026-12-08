//! The AppImage's own menu entry: copy it somewhere stable, draw the launcher, and remove exactly
//! those files. A `.deb`/`.rpm` install needs none of this; the package does it.

use crate::update::PackageKind;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct MenuInstall {
    pub menu_entry: bool,
    pub image_path: Option<String>,
    pub desktop_file: Option<String>,
}

/// The installed AppImage, its desktop entry and its icon, under the user's home.
pub fn paths(home: &Path) -> (PathBuf, PathBuf, PathBuf) {
    (
        home.join(".local/bin/thermal-printer.AppImage"),
        home.join(".local/share/applications/io.vhidvz.thermalprinter.desktop"),
        home.join(".local/share/icons/hicolor/128x128/apps/io.vhidvz.thermalprinter.png"),
    )
}

pub fn desktop_entry(image: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Thermal Printer\n\
         Comment=Print a page's receipt on a thermal printer\nExec=\"{}\"\n\
         Icon=io.vhidvz.thermalprinter\nStartupWMClass=thermal-printer-app\n\
         Terminal=false\nCategories=Office;Utility;\n",
        image.display()
    )
}

pub fn status(home: &Path) -> MenuInstall {
    let (image, desktop, _) = paths(home);
    MenuInstall {
        menu_entry: image.exists() && desktop.exists(),
        image_path: image.exists().then(|| image.display().to_string()),
        desktop_file: desktop.exists().then(|| desktop.display().to_string()),
    }
}

/// Only an AppImage can be copied to the menu by the app itself.
pub fn guard(kind: PackageKind) -> Result<(), String> {
    if kind == PackageKind::AppImage {
        Ok(())
    } else {
        Err("the menu entry is available for the AppImage build only".to_string())
    }
}

/// Copies the running AppImage to a stable path, writes the launcher and the icon.
pub fn apply(home: &Path, running_image: &Path) -> Result<MenuInstall, String> {
    let (image, desktop, icon) = paths(home);
    for path in [&image, &desktop, &icon] {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
    }
    // Copy through a temporary file and rename it into place. Writing straight to `image` truncates
    // it before reading, which empties the installed AppImage when the app was started from it.
    let same_file = std::fs::canonicalize(running_image)
        .ok()
        .zip(std::fs::canonicalize(&image).ok())
        .is_some_and(|(running, installed)| running == installed);
    if !same_file {
        let staging = image.with_extension("AppImage.new");
        std::fs::copy(running_image, &staging).map_err(|e| {
            let _ = std::fs::remove_file(&staging);
            format!("{}: {e}", staging.display())
        })?;
        std::fs::rename(&staging, &image).map_err(|e| {
            let _ = std::fs::remove_file(&staging);
            format!("{}: {e}", image.display())
        })?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&image, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("{}: {e}", image.display()))?;
    }
    std::fs::write(&desktop, desktop_entry(&image))
        .map_err(|e| format!("{}: {e}", desktop.display()))?;
    std::fs::write(&icon, include_bytes!("../../icons/128x128.png"))
        .map_err(|e| format!("{}: {e}", icon.display()))?;
    Ok(status(home))
}

/// Rewrites an already-installed launcher, so an upgrade picks up a changed entry and icon
/// without asking the person to remove and re-add it. A machine without a menu entry is left alone.
pub fn refresh(home: &Path) {
    let (image, desktop, icon) = paths(home);
    if !image.exists() || !desktop.exists() {
        return;
    }
    if let Some(parent) = icon.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(&desktop, desktop_entry(&image));
    let _ = std::fs::write(&icon, include_bytes!("../../icons/128x128.png"));
}

/// Deletes exactly the copy, the launcher and the icon.
pub fn remove(home: &Path) -> Result<MenuInstall, String> {
    let (image, desktop, icon) = paths(home);
    for path in [image, desktop, icon] {
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    Ok(status(home))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn appimage(dir: &std::path::Path) -> std::path::PathBuf {
        let image = dir.join("downloaded.Thermal Printer.AppImage");
        std::fs::write(&image, b"the appimage").unwrap();
        image
    }

    #[test]
    fn install_writes_the_copy_the_desktop_entry_and_the_icon() {
        let home = tempfile::tempdir().unwrap();
        let image = appimage(home.path());
        let state = apply(home.path(), &image).unwrap();
        assert!(state.menu_entry);
        let (installed, desktop, icon) = paths(home.path());
        assert_eq!(std::fs::read(&installed).unwrap(), b"the appimage");
        assert!(std::fs::metadata(&installed).unwrap().permissions().mode() & 0o111 != 0);
        let entry = std::fs::read_to_string(&desktop).unwrap();
        assert!(entry.contains(&format!("Exec=\"{}\"", installed.display())));
        assert!(entry.contains("StartupWMClass=thermal-printer-app"));
        assert!(icon.exists());
    }

    #[test]
    fn apply_does_not_truncate_an_image_that_is_already_installed() {
        let home = tempfile::tempdir().unwrap();
        let (installed, _, _) = paths(home.path());
        std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
        std::fs::write(&installed, b"the appimage").unwrap();
        apply(home.path(), &installed).unwrap();
        assert_eq!(std::fs::read(&installed).unwrap(), b"the appimage");
    }

    #[test]
    fn refresh_rewrites_an_installed_entry() {
        let home = tempfile::tempdir().unwrap();
        let image = appimage(home.path());
        apply(home.path(), &image).unwrap();
        let (installed, desktop, _) = paths(home.path());
        std::fs::write(&desktop, b"stale").unwrap();
        refresh(home.path());
        let entry = std::fs::read_to_string(&desktop).unwrap();
        assert!(entry.contains("StartupWMClass=thermal-printer-app"));
        assert!(entry.contains(&format!("Exec=\"{}\"", installed.display())));
    }

    #[test]
    fn refresh_leaves_a_machine_without_a_menu_entry_alone() {
        let home = tempfile::tempdir().unwrap();
        refresh(home.path());
        let (_, desktop, icon) = paths(home.path());
        assert!(!desktop.exists());
        assert!(!icon.exists());
    }

    #[test]
    fn remove_deletes_exactly_those_three_files() {
        let home = tempfile::tempdir().unwrap();
        let image = appimage(home.path());
        apply(home.path(), &image).unwrap();
        let unrelated = home.path().join(".local/share/applications/keep.desktop");
        std::fs::write(&unrelated, b"keep me").unwrap();
        let state = remove(home.path()).unwrap();
        assert!(!state.menu_entry);
        let (installed, desktop, icon) = paths(home.path());
        for path in [installed, desktop, icon] {
            assert!(!path.exists(), "{} still exists", path.display());
        }
        assert!(unrelated.exists());
    }

    #[test]
    fn install_is_refused_when_not_an_appimage() {
        assert!(guard(crate::update::PackageKind::LinuxPackage).is_err());
        assert!(guard(crate::update::PackageKind::AppImage).is_ok());
    }

    #[test]
    fn status_is_false_on_a_clean_home() {
        let home = tempfile::tempdir().unwrap();
        assert!(!status(home.path()).menu_entry);
    }
}
