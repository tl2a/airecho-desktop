use std::{
    fs, io,
    path::{Path, PathBuf},
};

use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_INSUFFICIENT_BUFFER, ERROR_PATH_NOT_FOUND},
    Storage::Packaging::Appx::GetCurrentPackagePath,
    System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegOpenKeyExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_CREATE_SUB_KEY, KEY_READ, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE,
        REG_SZ,
    },
    UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST},
};

const VERB_KEY: &str = r"Software\Classes\AllFilesystemObjects\shell\AirEcho.Send";
const COMMAND_KEY: &str = r"Software\Classes\AllFilesystemObjects\shell\AirEcho.Send\command";
const ALIAS_NAME: &str = "AirEcho.Send.exe";
const ICON_RELATIVE_PATH: &str = r"Assets\Square44x44Logo.png";
const LEGACY_HELPER_NAME: &str = "windows-msix-send.ps1";

pub fn is_available() -> io::Result<bool> {
    super::windows_bundle::current_package_family_name()
        .map(|package_family_name| package_family_name.is_some())
        .map_err(win32_error)
}

pub fn is_enabled() -> io::Result<bool> {
    let path: Vec<u16> = VERB_KEY.encode_utf16().chain(Some(0)).collect();
    let mut key: HKEY = std::ptr::null_mut();
    let result = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_READ, &mut key) };
    if result == 0 {
        unsafe { RegCloseKey(key) };
        Ok(true)
    } else if result == ERROR_FILE_NOT_FOUND || result == ERROR_PATH_NOT_FOUND {
        Ok(false)
    } else {
        Err(win32_error(result))
    }
}

pub fn set_enabled(enabled: bool) -> io::Result<()> {
    if !enabled {
        remove_registration()?;
        refresh_shell();
        remove_legacy_helper()?;
        return remove_icon();
    }

    if !is_available()? {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "File Explorer integration is only available in the Microsoft Store package",
        ));
    }

    let alias = local_app_data()?
        .join("Microsoft")
        .join("WindowsApps")
        .join(ALIAS_NAME);
    if !alias.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "AirEcho's app execution alias is unavailable. Enable AirEcho.Send.exe under Settings > Apps > Advanced app settings > App execution aliases, then try again.",
        ));
    }

    let package_root = current_package_path()?;
    let png = fs::read(package_root.join(ICON_RELATIVE_PATH))?;
    let icon = png_to_ico(&png)?;
    let icon_path = support_directory()?.join("AirEcho.ico");
    fs::create_dir_all(icon_path.parent().expect("icon path has parent"))?;
    fs::write(&icon_path, icon)?;

    let result = register_verb(&alias, &icon_path);
    if let Err(error) = result {
        let _ = remove_registration();
        let _ = remove_icon();
        refresh_shell();
        return Err(error);
    }
    refresh_shell();
    if let Err(error) = remove_legacy_helper() {
        eprintln!("[windows] failed to remove the previous context-menu helper: {error}");
    }
    Ok(())
}

fn refresh_shell() {
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as i32,
            SHCNF_IDLIST,
            std::ptr::null(),
            std::ptr::null(),
        );
    }
}

fn register_verb(alias: &Path, icon: &Path) -> io::Result<()> {
    set_registry_string(VERB_KEY, None, "Send with AirEcho")?;
    set_registry_string(VERB_KEY, Some("Icon"), &icon.to_string_lossy())?;
    set_registry_string(VERB_KEY, Some("MultiSelectModel"), "Document")?;
    set_registry_string(
        COMMAND_KEY,
        None,
        &format!("{} \"%1\"", quote_windows_path(alias)),
    )
}

fn remove_registration() -> io::Result<()> {
    let path: Vec<u16> = VERB_KEY.encode_utf16().chain(Some(0)).collect();
    let result = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, path.as_ptr()) };
    if result == 0 || result == ERROR_FILE_NOT_FOUND || result == ERROR_PATH_NOT_FOUND {
        Ok(())
    } else {
        Err(win32_error(result))
    }
}

fn set_registry_string(key_path: &str, value_name: Option<&str>, value: &str) -> io::Result<()> {
    let key_path: Vec<u16> = key_path.encode_utf16().chain(Some(0)).collect();
    let mut key: HKEY = std::ptr::null_mut();
    let result = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            key_path.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE | KEY_CREATE_SUB_KEY,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        )
    };
    if result != 0 {
        return Err(win32_error(result));
    }

    let value_name_wide =
        value_name.map(|name| name.encode_utf16().chain(Some(0)).collect::<Vec<_>>());
    let value_name = value_name_wide
        .as_ref()
        .map_or(std::ptr::null(), |name| name.as_ptr());
    let value: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
    let byte_length = u32::try_from(value.len() * std::mem::size_of::<u16>())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "registry value is too long"));
    let result = match byte_length {
        Ok(byte_length) => unsafe {
            RegSetValueExW(
                key,
                value_name,
                0,
                REG_SZ,
                value.as_ptr().cast(),
                byte_length,
            )
        },
        Err(error) => {
            unsafe { RegCloseKey(key) };
            return Err(error);
        }
    };
    unsafe { RegCloseKey(key) };
    if result == 0 {
        Ok(())
    } else {
        Err(win32_error(result))
    }
}

fn current_package_path() -> io::Result<PathBuf> {
    let mut length = 0;
    let result = unsafe { GetCurrentPackagePath(&mut length, std::ptr::null_mut()) };
    if result != ERROR_INSUFFICIENT_BUFFER {
        return Err(win32_error(result));
    }

    let mut buffer = vec![0u16; length as usize];
    let result = unsafe { GetCurrentPackagePath(&mut length, buffer.as_mut_ptr()) };
    if result != 0 {
        return Err(win32_error(result));
    }

    let length = buffer
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(buffer.len());
    String::from_utf16(&buffer[..length])
        .map(PathBuf::from)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn support_directory() -> io::Result<PathBuf> {
    Ok(local_app_data()?.join("AirEcho"))
}

fn local_app_data() -> io::Result<PathBuf> {
    dirs_next::data_local_dir()
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Local AppData is unavailable"))
}

fn remove_icon() -> io::Result<()> {
    let icon = support_directory()?.join("AirEcho.ico");
    match fs::remove_file(icon) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let directory = support_directory()?;
    match fs::remove_dir(directory) {
        Ok(()) => {}
        Err(error)
            if error.kind() == io::ErrorKind::NotFound
                || error.kind() == io::ErrorKind::DirectoryNotEmpty => {}
        Err(error) => return Err(error),
    }
    Ok(())
}

fn remove_legacy_helper() -> io::Result<()> {
    let helper = support_directory()?.join(LEGACY_HELPER_NAME);
    match fs::remove_file(helper) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    Ok(())
}

fn quote_windows_path(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

fn png_to_ico(png: &[u8]) -> io::Result<Vec<u8>> {
    if png.len() < 24 || png[..8] != [137, 80, 78, 71, 13, 10, 26, 10] {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the packaged File Explorer icon is not a valid PNG",
        ));
    }
    let width = u32::from_be_bytes(png[16..20].try_into().expect("PNG header length checked"));
    let height = u32::from_be_bytes(png[20..24].try_into().expect("PNG header length checked"));
    if width == 0 || width > 256 || height == 0 || height > 256 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the packaged File Explorer icon has unsupported dimensions",
        ));
    }
    let image_size = u32::try_from(png.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "the icon image is too large"))?;

    let mut ico = Vec::with_capacity(22 + png.len());
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.push(if width == 256 { 0 } else { width as u8 });
    ico.push(if height == 256 { 0 } else { height as u8 });
    ico.extend_from_slice(&[0, 0]);
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&32u16.to_le_bytes());
    ico.extend_from_slice(&image_size.to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    ico.extend_from_slice(png);
    Ok(ico)
}

fn win32_error(error: u32) -> io::Error {
    io::Error::from_raw_os_error(error as i32)
}

#[cfg(test)]
mod tests {
    use super::{png_to_ico, quote_windows_path};
    use std::path::Path;

    #[test]
    fn wraps_packaged_png_as_a_windows_icon() {
        let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
        png.extend_from_slice(&[0; 8]);
        png.extend_from_slice(&44u32.to_be_bytes());
        png.extend_from_slice(&44u32.to_be_bytes());

        let ico = png_to_ico(&png).unwrap();
        assert_eq!(&ico[..6], &[0, 0, 1, 0, 1, 0]);
        assert_eq!(&ico[6..8], &[44, 44]);
        assert_eq!(
            u32::from_le_bytes(ico[14..18].try_into().unwrap()),
            png.len() as u32
        );
        assert_eq!(&ico[22..], png);
    }

    #[test]
    fn quotes_alias_path_for_the_shell_command() {
        assert_eq!(
            quote_windows_path(Path::new(
                r"C:\Users\Example User\WindowsApps\AirEcho.Send.exe"
            )),
            r#""C:\Users\Example User\WindowsApps\AirEcho.Send.exe""#
        );
    }

    #[test]
    fn rejects_non_png_icon_data() {
        assert!(png_to_ico(b"not a png").is_err());
    }
}
