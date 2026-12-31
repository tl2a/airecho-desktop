//! Downloads the latest croc release for this platform into AirEcho's own data folder.
//!
//! Source: <https://github.com/schollz/croc/releases/latest>, which redirects to the newest
//! release's tag. That redirect is used instead of GitHub's API, which allows only 60
//! requests per hour per IP address. Each release has one archive per platform and a
//! `croc_<tag>_checksums.txt` (SHA-256).
//!
//! The new croc is written next to its final place, run once (`croc --version`) and only
//! then renamed, so an interrupted or broken download is never mistaken for an installed croc.

use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    time::Duration,
};

use sha2::{Digest, Sha256};
use ureq::ResponseExt;
use ureq::tls::{RootCerts, TlsConfig};

const RELEASES_URL: &str = "https://github.com/schollz/croc/releases";
/// croc 11.7 archives are ~13 MB and the program ~25 MB; anything far larger is not croc.
const MAX_ARCHIVE_BYTES: u64 = 100 * 1024 * 1024;
const MAX_PROGRAM_BYTES: u64 = 200 * 1024 * 1024;

pub const EXECUTABLE: &str = if cfg!(windows) { "croc.exe" } else { "croc" };

/// Folder for the croc AirEcho downloads, e.g. `~/.local/share/in.tl2a.airEcho/bin`.
pub fn managed_dir() -> Option<PathBuf> {
    Some(dirs_next::data_local_dir()?.join(crate::APP_ID).join("bin"))
}

/// The croc AirEcho downloaded, if there is one. It is always preferred over an installed croc.
pub fn managed_croc() -> Option<PathBuf> {
    managed_dir().map(|dir| dir.join(EXECUTABLE)).filter(|croc| croc.is_file())
}

/// Download, verify and install croc. Blocking — run it off the GTK thread.
/// `on_progress` gets the downloaded fraction (0.0–1.0). Errors are shown to the user.
pub fn install(on_progress: impl Fn(f64)) -> Result<PathBuf, String> {
    let dir = managed_dir().ok_or("Your user data folder could not be found.")?;
    install_into(&dir, on_progress)
}

#[derive(Debug, PartialEq)]
pub enum Update {
    /// The downloaded croc already is the latest version.
    AlreadyLatest(String),
    Updated(String),
}

/// Replace the downloaded croc if its version isn't the latest one. Blocking, like
/// [`install`]. A croc that is running keeps running; the next run uses the new one. If
/// anything fails, the old croc stays.
pub fn update(on_progress: impl Fn(f64)) -> Result<Update, String> {
    let dir = managed_dir().ok_or("Your user data folder could not be found.")?;
    update_in(&dir, on_progress)
}

fn update_in(dir: &Path, on_progress: impl Fn(f64)) -> Result<Update, String> {
    let agent = http_agent();
    let tag = latest_tag(&agent)?;
    let latest = tag.trim_start_matches('v').to_owned();
    // A croc that doesn't run any more has no version and is replaced
    if version(&dir.join(EXECUTABLE)).is_ok_and(|installed| installed == latest) {
        return Ok(Update::AlreadyLatest(latest));
    }
    install_release(&agent, &tag, dir, on_progress)?;
    Ok(Update::Updated(latest))
}

fn install_into(dir: &Path, on_progress: impl Fn(f64)) -> Result<PathBuf, String> {
    let agent = http_agent();
    let tag = latest_tag(&agent)?;
    install_release(&agent, &tag, dir, on_progress)
}

fn install_release(
    agent: &ureq::Agent,
    tag: &str,
    dir: &Path,
    on_progress: impl Fn(f64),
) -> Result<PathBuf, String> {
    let platform = platform_suffix(std::env::consts::OS, std::env::consts::ARCH)
        .ok_or("croc has no ready-made download for this type of computer.")?;
    let archive_name = format!("croc_{tag}_{platform}");
    let base = format!("{RELEASES_URL}/download/{tag}");
    println!("[croc-install] downloading {archive_name}");

    let checksums = agent
        .get(format!("{base}/croc_{tag}_checksums.txt"))
        .call()
        .and_then(|mut response| response.body_mut().read_to_string())
        .map_err(download_error)?;
    let expected = find_checksum(&checksums, &archive_name)
        .ok_or_else(|| format!("croc {tag} has no checksum for {archive_name}."))?;

    let archive = download(agent, &format!("{base}/{archive_name}"), on_progress)?;
    if !sha256_hex(&archive).eq_ignore_ascii_case(expected) {
        return Err("The download was damaged (its checksum doesn\u{2019}t match).".into());
    }

    let program = if archive_name.ends_with(".zip") {
        extract_zip(&archive)
    } else {
        extract_tar_gz(&archive)
    }
    .map_err(|err| format!("The croc download couldn\u{2019}t be unpacked: {err}"))?;

    let installed = install_program(dir, &program)?;
    println!("[croc-install] installed croc {tag} in {}", dir.display());
    Ok(installed)
}

/// The end of croc's archive names for a platform (`std::env::consts` values).
fn platform_suffix(os: &str, arch: &str) -> Option<&'static str> {
    Some(match (os, arch) {
        ("macos", "aarch64") => "macOS-ARM64.tar.gz",
        ("macos", "x86_64") => "macOS-64bit.tar.gz",
        ("linux", "aarch64") => "Linux-ARM64.tar.gz",
        ("linux", "x86_64") => "Linux-64bit.tar.gz",
        ("windows", "aarch64") => "Windows-ARM64.zip",
        ("windows", "x86_64") => "Windows-64bit.zip",
        _ => return None,
    })
}

fn http_agent() -> ureq::Agent {
    // The system's certificate store, so company networks with their own CA work too
    // `ring` is only deprecated for lacking post-quantum key exchange; this is a public file
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(provider))
        .build();
    ureq::Agent::config_builder()
        .https_only(true)
        .tls_config(tls)
        .user_agent("AirEcho")
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        // No limit on the whole download (slow connections), only on it standing still
        .timeout_per_read(Some(Duration::from_secs(30)))
        .build()
        .into()
}

fn latest_tag(agent: &ureq::Agent) -> Result<String, String> {
    let response =
        agent.head(format!("{RELEASES_URL}/latest")).call().map_err(download_error)?;
    tag_from_path(response.get_uri().path())
        .map(str::to_owned)
        .ok_or_else(|| "The latest croc version could not be determined.".into())
}

/// `/schollz/croc/releases/tag/v11.7.5` → `v11.7.5`
fn tag_from_path(path: &str) -> Option<&str> {
    let (_, tag) = path.split_once("/releases/tag/")?;
    let safe = tag.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    (tag.starts_with('v') && safe).then_some(tag)
}

/// The hash for `file` in `sha256sum` output (`<hash>  <file>` per line).
fn find_checksum<'a>(checksums: &'a str, file: &str) -> Option<&'a str> {
    checksums.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        let hash = fields.next()?;
        (fields.next()?.trim_start_matches('*') == file && hash.len() == 64).then_some(hash)
    })
}

fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn download(
    agent: &ureq::Agent,
    url: &str,
    on_progress: impl Fn(f64),
) -> Result<Vec<u8>, String> {
    let mut response = agent.get(url).call().map_err(download_error)?;
    let total = response.body().content_length();
    let mut reader = response.body_mut().with_config().limit(MAX_ARCHIVE_BYTES).reader();
    let mut data = Vec::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut last_percent = 0;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|err| format!("The download was interrupted ({err})."))?;
        if read == 0 {
            return Ok(data);
        }
        data.extend_from_slice(&buffer[..read]);
        if let Some(total) = total.filter(|total| *total > 0) {
            let percent = data.len() as u64 * 100 / total;
            if percent != last_percent {
                last_percent = percent;
                on_progress(percent as f64 / 100.0);
            }
        }
    }
}

fn download_error(err: ureq::Error) -> String {
    match err {
        ureq::Error::StatusCode(code) => {
            format!("GitHub answered with an error (HTTP {code}). Try again later.")
        }
        err => format!("GitHub couldn\u{2019}t be reached. Check your internet connection. ({err})"),
    }
}

/// Only the croc program itself is taken out of an archive; nothing else is written to disk.
fn extract_tar_gz(archive: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for entry in tar.entries()? {
        let entry = entry?;
        if entry.header().entry_type().is_file() && entry.path()?.as_ref() == Path::new("croc") {
            return read_program(entry);
        }
    }
    Err(std::io::Error::new(std::io::ErrorKind::NotFound, "croc is not in the archive"))
}

fn extract_zip(archive: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive))?;
    read_program(zip.by_name("croc.exe")?)
}

fn read_program(reader: impl Read) -> std::io::Result<Vec<u8>> {
    let mut program = Vec::new();
    reader.take(MAX_PROGRAM_BYTES + 1).read_to_end(&mut program)?;
    if program.len() as u64 > MAX_PROGRAM_BYTES {
        return Err(std::io::Error::other("the croc program is unexpectedly large"));
    }
    Ok(program)
}

fn install_program(dir: &Path, program: &[u8]) -> Result<PathBuf, String> {
    let target = dir.join(EXECUTABLE);
    let staged = dir.join(format!("new-{EXECUTABLE}"));
    write_executable(dir, &staged, program)
        .map_err(|err| format!("croc couldn\u{2019}t be saved in {}: {err}", dir.display()))?;
    let result = version(&staged).and_then(|_| {
        // Windows doesn't let a running program be replaced, only moved aside
        fs::rename(&staged, &target)
            .or_else(|_| replace_by_moving_aside(dir, &staged, &target))
            .map_err(|err| format!("croc couldn\u{2019}t be saved in {}: {err}", dir.display()))
    });
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result.map(|()| target)
}

fn replace_by_moving_aside(dir: &Path, staged: &Path, target: &Path) -> std::io::Result<()> {
    remove_replaced(dir);
    let old = replaced_path(dir);
    fs::rename(target, &old)?;
    if let Err(err) = fs::rename(staged, target) {
        let _ = fs::rename(&old, target);
        return Err(err);
    }
    remove_replaced(dir);
    Ok(())
}

fn replaced_path(dir: &Path) -> PathBuf {
    dir.join(format!("old-{EXECUTABLE}"))
}

/// Delete a croc that was moved aside by an update (Windows: fails while it still runs, so
/// this is tried again on the next start and update).
pub fn remove_replaced(dir: &Path) {
    let _ = fs::remove_file(replaced_path(dir));
}

fn write_executable(dir: &Path, path: &Path, program: &[u8]) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let _ = fs::remove_file(path); // left over from an interrupted setup
    let mut file = fs::File::create(path)?;
    file.write_all(program)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o755))?;
    }
    file.sync_all()
}

/// Runs `croc --version`, e.g. `11.7.5`. For a new download this also catches a program this
/// system can't or won't run (wrong CPU, blocked by policy, …).
pub fn version(croc: &Path) -> Result<String, String> {
    let mut command = Command::new(croc);
    command.arg("--version").env("CROC_NO_UPDATE_CHECK", "1").stdin(Stdio::null());
    crate::process::hide_console(&mut command);
    let output = command
        .output()
        .map_err(|err| format!("The downloaded croc can\u{2019}t run on this computer: {err}"))?;
    parse_version(&String::from_utf8_lossy(&output.stdout))
        .filter(|_| output.status.success())
        .map(str::to_owned)
        .ok_or_else(|| {
            format!("The downloaded croc doesn\u{2019}t work on this computer ({}).", output.status)
        })
}

/// `croc version 11.7.5` → `11.7.5`
fn parse_version(output: &str) -> Option<&str> {
    let version = output.split_once("croc version ")?.1.split_whitespace().next()?;
    Some(version.trim_start_matches('v'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_tag_from_the_redirect() {
        assert_eq!(tag_from_path("/schollz/croc/releases/tag/v11.7.5"), Some("v11.7.5"));
        assert_eq!(tag_from_path("/schollz/croc/releases"), None);
        assert_eq!(tag_from_path("/schollz/croc/releases/tag/v1/../../x"), None);
        assert_eq!(tag_from_path("/schollz/croc/releases/tag/"), None);
    }

    #[test]
    fn finds_the_checksum_of_exactly_this_file() {
        let (a, b) = ("a".repeat(64), "b".repeat(64));
        let list = format!("{a}  croc_v1_Linux-ARM.tar.gz\n{b}  croc_v1_Linux-ARM64.tar.gz\n");
        assert_eq!(find_checksum(&list, "croc_v1_Linux-ARM64.tar.gz"), Some(b.as_str()));
        assert_eq!(find_checksum(&list, "croc_v1_Linux-64bit.tar.gz"), None);
        assert_eq!(find_checksum("short  croc.zip", "croc.zip"), None);
    }

    #[test]
    fn every_released_platform_has_a_download() {
        for os in ["macos", "linux", "windows"] {
            for arch in ["x86_64", "aarch64"] {
                assert!(platform_suffix(os, arch).is_some(), "{os} {arch}");
            }
        }
        assert_eq!(platform_suffix("linux", "s390x"), None);
    }

    #[test]
    fn extracts_only_croc_from_tar_gz() {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        for (name, data) in [("croc-update", "updater"), ("croc", "program")] {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            tar.append_data(&mut header, name, data.as_bytes()).unwrap();
        }
        let archive = tar.into_inner().unwrap().finish().unwrap();
        assert_eq!(extract_tar_gz(&archive).unwrap(), b"program");
        assert!(extract_tar_gz(b"not an archive").is_err());
    }

    #[test]
    fn extracts_only_croc_from_zip() {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in [("croc-update.exe", "updater"), ("croc.exe", "program")] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(data.as_bytes()).unwrap();
        }
        let archive = zip.finish().unwrap().into_inner();
        assert_eq!(extract_zip(&archive).unwrap(), b"program");
        assert!(extract_zip(b"not an archive").is_err());
    }

    #[test]
    fn a_program_that_does_not_run_is_not_installed() {
        let dir = std::env::temp_dir().join(format!("airecho-test-install-{}", std::process::id()));
        let result = install_program(&dir, b"not a program");
        let left_behind = fs::read_dir(&dir).unwrap().count();
        fs::remove_dir_all(&dir).unwrap();
        assert!(result.is_err());
        assert_eq!(left_behind, 0);
    }

    #[test]
    fn reads_the_version() {
        assert_eq!(parse_version("croc version 11.7.5\n"), Some("11.7.5"));
        assert_eq!(parse_version("croc version v11.7.5"), Some("11.7.5"));
        assert_eq!(parse_version("something else"), None);
        assert_eq!(parse_version("croc version "), None);
    }

    #[test]
    fn moving_aside_replaces_croc_or_keeps_the_old_one() {
        let dir = std::env::temp_dir().join(format!("airecho-test-aside-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (target, staged) = (dir.join(EXECUTABLE), dir.join("new"));
        fs::write(&target, "old").unwrap();
        fs::write(&staged, "new").unwrap();
        let replaced = replace_by_moving_aside(&dir, &staged, &target);
        let after_success = fs::read_to_string(&target);
        // `staged` is gone now, so the second attempt fails half-way
        let failed = replace_by_moving_aside(&dir, &staged, &target);
        let after_failure = fs::read_to_string(&target);
        let files = fs::read_dir(&dir).unwrap().count();
        fs::remove_dir_all(&dir).unwrap();
        assert!(replaced.is_ok() && failed.is_err());
        assert_eq!(after_success.unwrap(), "new");
        assert_eq!(after_failure.unwrap(), "new");
        assert_eq!(files, 1);
    }

    /// Replaces a croc that doesn't work, then finds nothing to do (network needed).
    #[test]
    #[ignore]
    fn updates_only_when_needed() {
        let dir = std::env::temp_dir().join(format!("airecho-test-update-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(EXECUTABLE), "broken").unwrap();
        let first = update_in(&dir, |_| {});
        let installed = version(&dir.join(EXECUTABLE));
        let second = update_in(&dir, |_| panic!("downloaded again"));
        let _ = fs::remove_dir_all(&dir);
        let installed = installed.unwrap();
        assert_eq!(first.unwrap(), Update::Updated(installed.clone()));
        assert_eq!(second.unwrap(), Update::AlreadyLatest(installed));
    }

    /// Downloads the real latest release (network needed).
    #[test]
    #[ignore]
    fn installs_the_latest_release() {
        let dir = std::env::temp_dir().join(format!("airecho-test-latest-{}", std::process::id()));
        let progress = std::cell::Cell::new(0.0);
        let result = install_into(&dir, |fraction| {
            assert!(fraction >= progress.get());
            progress.set(fraction);
        });
        let names: Vec<_> = fs::read_dir(&dir)
            .map(|entries| entries.flatten().map(|e| e.file_name()).collect())
            .unwrap_or_default();
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(result.unwrap(), dir.join(EXECUTABLE));
        assert_eq!(names, [EXECUTABLE]);
        assert_eq!(progress.get(), 1.0);
    }
}
