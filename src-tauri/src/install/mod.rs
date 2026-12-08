//! The AppImage's own menu entry: copy it somewhere stable, draw the launcher, and remove exactly
//! those files. A `.deb`/`.rpm` install needs none of this; the package does it.

use crate::update::PackageKind;
use semver::Version;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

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

/// The version the installed copy holds, recorded beside it when this app wrote that copy.
/// A copy installed by hand has no record, and its age decides instead.
pub fn version_path(home: &Path) -> PathBuf {
    let (image, _, _) = paths(home);
    image.with_extension("AppImage.version")
}

pub fn installed_version(home: &Path) -> Option<Version> {
    let text = std::fs::read_to_string(version_path(home)).ok()?;
    Version::parse(text.trim()).ok()
}

/// Writes the record through a staging file: a half-written record would read as "no record",
/// which falls back to the file's age and is the weaker answer.
fn note_version(home: &Path, version: &Version) {
    let path = version_path(home);
    let staging = PathBuf::from(format!("{}.new", path.display()));
    let written = std::fs::write(&staging, format!("{version}\n"))
        .and_then(|()| std::fs::rename(&staging, &path));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&staging);
        tracing::warn!("the installed version could not be recorded: {e}");
    }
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

/// Copies the running AppImage to a stable path, writes the launcher and the icon, and records
/// the version it wrote, so a later download can tell whether it is newer.
pub fn apply(home: &Path, running_image: &Path, version: &Version) -> Result<MenuInstall, String> {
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
    write_icon(&icon).map_err(|e| format!("{}: {e}", icon.display()))?;
    note_version(home, version);
    Ok(status(home))
}

/// What `adopt` did with a copy that was started from outside the installed path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Adoption {
    /// The installed copy already is this build, no copy exists, or this one is not newer.
    None,
    /// The installed copy now holds this build; `from` is what it replaced, when that is known.
    Updated { from: Option<Version>, to: Version },
}

/// A person who downloads an AppImage and runs it expects that copy to become the one the app
/// starts from; otherwise the download is a window that opens once and never comes back. When the
/// installed copy is older, replace it in place — the download is already here, and a second
/// download of the same file is exactly what nobody wants.
///
/// The running old process keeps the file it mapped, so replacing the file under it is safe; the
/// previous image is kept beside the new one.
pub fn adopt(home: &Path, running_image: &Path, running: &Version) -> Result<Adoption, String> {
    let (image, _, _) = paths(home);
    if !image.exists() {
        // Nothing is installed yet; there is nothing to keep in step with.
        return Ok(Adoption::None);
    }
    let same_copy = std::fs::canonicalize(running_image)
        .ok()
        .zip(std::fs::canonicalize(&image).ok())
        .is_some_and(|(running, installed)| running == installed);
    if same_copy {
        // The installed file is this build — true after an in-app update, and true of an install
        // made before versions were recorded. Record it here, so the next download is compared
        // against the version that is actually installed instead of the file's age.
        note_version(home, running);
        return Ok(Adoption::None);
    }
    let installed = installed_version(home);
    let newer = match &installed {
        // A recorded version decides. A build older than the installed one is left alone: a
        // person re-running last month's download must not downgrade the app.
        Some(version) => running > version,
        // An install made before versions were recorded has no marker. A normal download is
        // newer on disk than the copy it was installed from, so the file's own age decides.
        None => not_older_than(running_image, &image),
    };
    if !newer {
        return Ok(Adoption::None);
    }

    let previous = crate::update::previous_path(&image);
    if let Err(e) = std::fs::copy(&image, &previous) {
        tracing::warn!("the installed copy could not be kept: {e}");
    }
    // Write through a staging file and rename it into place: an interrupted copy must never be
    // the installed AppImage, and the rename is what swaps the two files atomically. The staging
    // name carries the process id, so two copies started at once — a double click — never write
    // into each other's file.
    let staging = image.with_extension(format!("AppImage.{}.new", std::process::id()));
    std::fs::copy(running_image, &staging).map_err(|e| {
        let _ = std::fs::remove_file(&staging);
        format!("{}: {e}", staging.display())
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(e) = std::fs::set_permissions(&staging, std::fs::Permissions::from_mode(0o755)) {
            let _ = std::fs::remove_file(&staging);
            return Err(format!("{}: {e}", staging.display()));
        }
    }
    std::fs::rename(&staging, &image).map_err(|e| {
        let _ = std::fs::remove_file(&staging);
        format!("{}: {e}", image.display())
    })?;
    note_version(home, running);
    refresh(home);
    Ok(Adoption::Updated {
        from: installed,
        to: running.clone(),
    })
}

/// Whether `running` was written at least as recently as `installed` — the fallback order for an
/// install that carries no recorded version.
fn not_older_than(running: &Path, installed: &Path) -> bool {
    let written = |path: &Path| std::fs::metadata(path).and_then(|m| m.modified()).ok();
    match (written(running), written(installed)) {
        (Some(running), Some(installed)) => running >= installed,
        // Without a timestamp to compare, the copy the person chose to run wins.
        _ => true,
    }
}

/// Rewrites an already-installed launcher, so an upgrade picks up a changed entry and icon
/// without asking the person to remove and re-add it. A machine without a menu entry is left alone.
pub fn refresh(home: &Path) {
    let (image, desktop, icon) = paths(home);
    if !image.exists() || !desktop.exists() {
        return;
    }
    let _ = std::fs::write(&desktop, desktop_entry(&image));
    let _ = write_icon(&icon);
}

/// Writes the menu icon, then makes the icon theme see it.
fn write_icon(icon: &Path) -> std::io::Result<()> {
    if let Some(parent) = icon.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(icon, include_bytes!("../../icons/128x128.png"))?;
    rebuild_icon_cache(icon);
    Ok(())
}

/// GTK answers an icon lookup from `<theme>/icon-theme.cache` and trusts it over the files on
/// disk, so a cache built before this icon existed leaves the menu entry blank: the icon is
/// written, the entry names it, and the lookup still finds nothing. Rebuild the cache here.
/// When the tool is absent or refuses, drop the cache instead — GTK then reads the files, and
/// `hicolor` merges with the system theme by name, so the icon is found either way.
fn rebuild_icon_cache(icon: &Path) {
    rebuild_icon_cache_with(icon, "gtk-update-icon-cache");
}

/// The `tool` is a parameter so the fallback can be tested on a machine that has the tool.
fn rebuild_icon_cache_with(icon: &Path, tool: &str) {
    let Some(theme) = icon.parent().and_then(Path::parent).and_then(Path::parent) else {
        return;
    };
    let rebuilt = Command::new(tool)
        .arg("-f")
        .arg("-t")
        .arg(theme)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if rebuilt {
        return;
    }
    let cache = theme.join("icon-theme.cache");
    if let Err(e) = std::fs::remove_file(&cache) {
        if e.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!("{}: {e}", cache.display());
        }
    }
}

/// Deletes exactly the copy, the launcher, the icon and the recorded version, and keeps the icon
/// cache from naming them.
pub fn remove(home: &Path) -> Result<MenuInstall, String> {
    let (image, desktop, icon) = paths(home);
    let version = version_path(home);
    for path in [&image, &desktop, &icon, &version] {
        if path.exists() {
            std::fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    // The cache still names the icon this call deleted, so a lookup would answer with a path that
    // is gone. Rebuild it the way an install does, so the theme keeps telling the truth.
    rebuild_icon_cache(&icon);
    Ok(status(home))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    fn appimage(dir: &std::path::Path) -> std::path::PathBuf {
        let image = dir.join("downloaded.Thermal Printer.AppImage");
        std::fs::write(&image, b"the appimage").unwrap();
        image
    }

    /// A machine that already has a copy installed, with its launcher and recorded version.
    fn installed_copy(home: &std::path::Path, bytes: &[u8], version: &str) {
        let (installed, desktop, _) = paths(home);
        std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
        std::fs::write(&installed, bytes).unwrap();
        std::fs::create_dir_all(desktop.parent().unwrap()).unwrap();
        std::fs::write(&desktop, b"stale").unwrap();
        if !version.is_empty() {
            std::fs::write(version_path(home), format!("{version}\n")).unwrap();
        }
    }

    /// A copy the person downloaded and ran, outside the installed path.
    fn download(home: &std::path::Path, bytes: &[u8]) -> std::path::PathBuf {
        let path = home.join("Downloads/Thermal.Printer_amd64.AppImage");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn written_at(path: &std::path::Path, at: std::time::SystemTime) {
        let file = std::fs::File::options().write(true).open(path).unwrap();
        file.set_times(std::fs::FileTimes::new().set_modified(at))
            .unwrap();
    }

    #[test]
    fn install_writes_the_copy_the_desktop_entry_and_the_icon() {
        let home = tempfile::tempdir().unwrap();
        let image = appimage(home.path());
        let state = apply(home.path(), &image, &v("1.0.1")).unwrap();
        assert!(state.menu_entry);
        let (installed, desktop, icon) = paths(home.path());
        assert_eq!(std::fs::read(&installed).unwrap(), b"the appimage");
        assert_eq!(installed_version(home.path()), Some(v("1.0.1")));
        assert!(std::fs::metadata(&installed).unwrap().permissions().mode() & 0o111 != 0);
        let entry = std::fs::read_to_string(&desktop).unwrap();
        assert!(entry.contains(&format!("Exec=\"{}\"", installed.display())));
        assert!(entry.contains("StartupWMClass=thermal-printer-app"));
        assert!(icon.exists());
    }

    /// GTK answers an icon lookup from `icon-theme.cache` and trusts it over the files on disk, so
    /// a cache built before this icon existed leaves the menu entry blank after every install.
    #[test]
    fn install_replaces_an_icon_cache_built_before_the_icon() {
        let home = tempfile::tempdir().unwrap();
        let (_, _, icon) = paths(home.path());
        let theme = icon.parent().unwrap().parent().unwrap().parent().unwrap();
        std::fs::create_dir_all(theme).unwrap();
        let cache = theme.join("icon-theme.cache");
        std::fs::write(&cache, b"built before the icon").unwrap();

        let image = appimage(home.path());
        apply(home.path(), &image, &v("1.0.1")).unwrap();

        match std::fs::read(&cache) {
            Ok(bytes) => assert!(
                String::from_utf8_lossy(&bytes).contains("io.vhidvz.thermalprinter"),
                "the rebuilt icon cache still does not list the icon"
            ),
            // Dropping the cache is the other repair: GTK then reads the files themselves.
            Err(e) => assert_eq!(e.kind(), std::io::ErrorKind::NotFound),
        }
    }

    /// The fallback when the tool is missing must still make the icon visible: with no cache to
    /// trust, GTK reads the files, and the icon is one of them.
    #[test]
    fn a_missing_icon_cache_tool_drops_the_stale_cache() {
        let home = tempfile::tempdir().unwrap();
        let (_, _, icon) = paths(home.path());
        let theme = icon.parent().unwrap().parent().unwrap().parent().unwrap();
        std::fs::create_dir_all(theme).unwrap();
        let cache = theme.join("icon-theme.cache");
        std::fs::write(&cache, b"built before the icon").unwrap();

        rebuild_icon_cache_with(&icon, "gtk-update-icon-cache-that-is-not-installed");

        assert!(!cache.exists(), "the stale cache outlived a missing tool");
    }

    #[test]
    fn apply_does_not_truncate_an_image_that_is_already_installed() {
        let home = tempfile::tempdir().unwrap();
        let (installed, _, _) = paths(home.path());
        std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
        std::fs::write(&installed, b"the appimage").unwrap();
        apply(home.path(), &installed, &v("1.0.1")).unwrap();
        assert_eq!(std::fs::read(&installed).unwrap(), b"the appimage");
    }

    #[test]
    fn refresh_rewrites_an_installed_entry() {
        let home = tempfile::tempdir().unwrap();
        let image = appimage(home.path());
        apply(home.path(), &image, &v("1.0.1")).unwrap();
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
    fn remove_deletes_exactly_the_installed_files() {
        let home = tempfile::tempdir().unwrap();
        let image = appimage(home.path());
        apply(home.path(), &image, &v("1.0.1")).unwrap();
        let unrelated = home.path().join(".local/share/applications/keep.desktop");
        std::fs::write(&unrelated, b"keep me").unwrap();
        let state = remove(home.path()).unwrap();
        assert!(!state.menu_entry);
        let (installed, desktop, icon) = paths(home.path());
        for path in [installed, desktop, icon, version_path(home.path())] {
            assert!(!path.exists(), "{} still exists", path.display());
        }
        assert!(unrelated.exists());
    }

    /// The cache must not keep naming an icon whose file `remove` deleted: a lookup would answer
    /// with a path that is no longer there.
    #[test]
    fn remove_leaves_no_icon_in_the_cache() {
        let home = tempfile::tempdir().unwrap();
        let image = appimage(home.path());
        apply(home.path(), &image, &v("1.0.1")).unwrap();
        let (_, _, icon) = paths(home.path());
        let cache = icon
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("icon-theme.cache");
        // The cache an install leaves on a machine that has the tool. Seeding it keeps the test
        // discriminating where the tool is missing, since then the install writes no cache at all.
        std::fs::write(&cache, b"io.vhidvz.thermalprinter").unwrap();

        remove(home.path()).unwrap();

        match std::fs::read(&cache) {
            Ok(bytes) => assert!(
                !String::from_utf8_lossy(&bytes).contains("io.vhidvz.thermalprinter"),
                "the cache still names the removed icon"
            ),
            Err(e) => assert_eq!(e.kind(), std::io::ErrorKind::NotFound),
        }
    }

    #[test]
    fn a_newer_download_becomes_the_installed_copy() {
        let home = tempfile::tempdir().unwrap();
        installed_copy(home.path(), b"1.0.0", "1.0.0");
        let running = download(home.path(), b"1.0.1");

        let outcome = adopt(home.path(), &running, &v("1.0.1")).unwrap();

        assert_eq!(
            outcome,
            Adoption::Updated {
                from: Some(v("1.0.0")),
                to: v("1.0.1")
            }
        );
        let (installed, desktop, _) = paths(home.path());
        assert_eq!(std::fs::read(&installed).unwrap(), b"1.0.1");
        assert_eq!(
            std::fs::read(crate::update::previous_path(&installed)).unwrap(),
            b"1.0.0",
            "the copy it replaced stays beside it"
        );
        assert_eq!(
            std::fs::metadata(&installed).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert_eq!(installed_version(home.path()), Some(v("1.0.1")));
        let entry = std::fs::read_to_string(&desktop).unwrap();
        assert!(entry.contains(&format!("Exec=\"{}\"", installed.display())));
    }

    #[test]
    fn the_installed_copy_records_its_version_when_it_runs() {
        let home = tempfile::tempdir().unwrap();
        // An install made before versions were recorded beside the copy.
        installed_copy(home.path(), b"the installed image", "");
        let (installed, _, _) = paths(home.path());
        assert_eq!(installed_version(home.path()), None);

        adopt(home.path(), &installed, &v("1.0.1")).unwrap();

        assert_eq!(installed_version(home.path()), Some(v("1.0.1")));
        assert_eq!(
            std::fs::read(&installed).unwrap(),
            b"the installed image",
            "recording the version never rewrites the copy"
        );
    }

    #[test]
    fn an_older_download_never_downgrades_the_installed_copy() {
        let home = tempfile::tempdir().unwrap();
        installed_copy(home.path(), b"1.0.1", "1.0.1");
        let running = download(home.path(), b"1.0.0");

        let outcome = adopt(home.path(), &running, &v("1.0.0")).unwrap();

        assert_eq!(outcome, Adoption::None);
        let (installed, _, _) = paths(home.path());
        assert_eq!(std::fs::read(&installed).unwrap(), b"1.0.1");
        assert_eq!(installed_version(home.path()), Some(v("1.0.1")));
    }

    #[test]
    fn the_installed_copy_is_never_copied_onto_itself() {
        let home = tempfile::tempdir().unwrap();
        installed_copy(home.path(), b"1.0.1", "1.0.1");
        let (installed, _, _) = paths(home.path());

        assert_eq!(
            adopt(home.path(), &installed, &v("1.0.1")).unwrap(),
            Adoption::None
        );
        assert!(!crate::update::previous_path(&installed).exists());
    }

    #[test]
    fn a_machine_with_nothing_installed_is_left_alone() {
        let home = tempfile::tempdir().unwrap();
        let running = download(home.path(), b"1.0.1");

        assert_eq!(
            adopt(home.path(), &running, &v("1.0.1")).unwrap(),
            Adoption::None
        );
        let (installed, _, _) = paths(home.path());
        assert!(!installed.exists());
    }

    #[test]
    fn without_a_recorded_version_a_download_made_later_is_adopted() {
        let home = tempfile::tempdir().unwrap();
        installed_copy(home.path(), b"installed by hand", "");
        let running = download(home.path(), b"downloaded after");
        let (installed, _, _) = paths(home.path());
        written_at(
            &installed,
            std::time::SystemTime::now() - std::time::Duration::from_secs(3600),
        );

        let outcome = adopt(home.path(), &running, &v("1.0.1")).unwrap();

        assert_eq!(
            outcome,
            Adoption::Updated {
                from: None,
                to: v("1.0.1")
            }
        );
        assert_eq!(std::fs::read(&installed).unwrap(), b"downloaded after");
    }

    #[test]
    fn without_a_recorded_version_a_download_older_than_the_install_is_left_alone() {
        let home = tempfile::tempdir().unwrap();
        installed_copy(home.path(), b"installed by hand", "");
        let running = download(home.path(), b"an old download");
        let (installed, _, _) = paths(home.path());
        written_at(
            &running,
            std::time::SystemTime::now() - std::time::Duration::from_secs(3600),
        );
        written_at(&installed, std::time::SystemTime::now());

        assert_eq!(
            adopt(home.path(), &running, &v("1.0.1")).unwrap(),
            Adoption::None
        );
        assert_eq!(std::fs::read(&installed).unwrap(), b"installed by hand");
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
