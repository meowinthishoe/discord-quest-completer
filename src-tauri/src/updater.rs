//! Checks this app's GitHub releases and replaces the app's files with a newer version.
//!
//! The repository can be private, in which case the user has to provide a token that can read it.
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::io::{Cursor, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_http::reqwest::{header, Client, Response, StatusCode};
use zip::ZipArchive;

const REPOSITORY: &str = "meowinthishoe/discord-quest-completer";
const APP_EXECUTABLE: &str = "discord-quest-completer.exe";
const ASSET_PREFIX: &str = "discord-quest-completer-win32-x64-";
/// Holds the new and the replaced files while updating, next to the app so they can be moved
const UPDATE_FOLDER: &str = ".update";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    body: Option<String>,
    assets: Vec<Asset>,
}

#[derive(Deserialize, Clone)]
struct Asset {
    name: String,
    url: String,
    digest: Option<String>,
}

#[derive(Serialize, Debug)]
pub struct Update {
    version: String,
    notes: String,
}

fn token_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new("discord-quest-completer", "github-update-token")
        .map_err(|e| format!("Failed to access the credential store: {}", e))
}

fn read_token() -> Result<Option<String>, String> {
    match token_entry()?.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!("Failed to read the saved token: {}", e)),
    }
}

#[tauri::command(rename_all = "snake_case")]
pub fn has_update_token() -> Result<bool, String> {
    Ok(read_token()?.is_some())
}

#[tauri::command(rename_all = "snake_case")]
pub fn save_update_token(token: &str) -> Result<(), String> {
    let token = token.trim();
    if token.is_empty() || !token.chars().all(|c| c.is_ascii_graphic()) {
        return Err("This doesn't look like a GitHub token".to_string());
    }
    token_entry()?
        .set_password(token)
        .map_err(|e| format!("Failed to save the token: {}", e))
}

#[tauri::command(rename_all = "snake_case")]
pub fn remove_update_token() -> Result<(), String> {
    match token_entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Failed to remove the token: {}", e)),
    }
}

async fn github_get(
    url: &str,
    accept: &str,
    token: Option<&str>,
    timeout: Duration,
) -> Result<Response, String> {
    // The token is not passed on when GitHub redirects a download to another host
    let mut request = Client::builder()
        .timeout(timeout)
        .build()
        .map_err(|e| e.to_string())?
        .get(url)
        .header(header::USER_AGENT, "discord-quest-completer")
        .header(header::ACCEPT, accept);
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let response = request
        .send()
        .await
        .map_err(|e| format!("Could not reach GitHub: {}", e))?;

    match response.status() {
        status if status.is_success() => Ok(response),
        StatusCode::UNAUTHORIZED => Err(
            "GitHub rejected the token. It may have expired, create a new one and save it here."
                .to_string(),
        ),
        StatusCode::NOT_FOUND if token.is_none() => {
            Err("The releases are private. Save a GitHub token first.".to_string())
        }
        StatusCode::NOT_FOUND => Err(format!(
            "The token has no access to {}. It needs the Contents: Read-only permission.",
            REPOSITORY
        )),
        status => Err(format!("GitHub returned an error: {}", status)),
    }
}

/// Finds the newest published release that is newer than the current version and has a download.
fn newest_update(releases: Vec<Release>, current: &Version) -> Option<(Version, Release, Asset)> {
    releases
        .into_iter()
        .filter(|release| !release.draft)
        .filter_map(|release| {
            let version = Version::parse(release.tag_name.trim_start_matches('v')).ok()?;
            let asset = release
                .assets
                .iter()
                .find(|asset| asset.name.starts_with(ASSET_PREFIX) && asset.name.ends_with(".zip"))?
                .clone();
            Some((version, release, asset))
        })
        .filter(|(version, ..)| version > current)
        .max_by(|(a, ..), (b, ..)| a.cmp(b))
}

async fn find_update(
    api: &str,
    token: Option<&str>,
    current: &Version,
) -> Result<Option<(Version, Release, Asset)>, String> {
    let answer = github_get(
        &format!("{}/repos/{}/releases?per_page=30", api, REPOSITORY),
        "application/vnd.github+json",
        token,
        Duration::from_secs(30),
    )
    .await?
    .bytes()
    .await
    .map_err(|e| format!("Could not reach GitHub: {}", e))?;
    let releases = serde_json::from_slice(&answer)
        .map_err(|e| format!("Unexpected answer from GitHub: {}", e))?;
    Ok(newest_update(releases, current))
}

async fn download(asset: &Asset, token: Option<&str>) -> Result<Vec<u8>, String> {
    let bytes = github_get(
        &asset.url,
        "application/octet-stream",
        token,
        Duration::from_secs(15 * 60),
    )
    .await?
    .bytes()
    .await
    .map_err(|e| format!("The download was interrupted: {}", e))?;

    if let Some(expected) = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
    {
        let actual = format!("{:x}", Sha256::digest(&bytes));
        if !actual.eq_ignore_ascii_case(expected) {
            return Err("The download is damaged, please try again.".to_string());
        }
    }
    Ok(bytes.into())
}

/// Extracts the folder that holds the app's executable and returns the extracted paths,
/// relative to `target`. The executable gets the name the running app has.
fn extract(archive: &[u8], target: &Path, executable: &Path) -> Result<Vec<PathBuf>, String> {
    let mut zip = ZipArchive::new(Cursor::new(archive))
        .map_err(|e| format!("The download is not a valid zip file: {}", e))?;
    let root = zip
        .file_names()
        .map(Path::new)
        .find(|path| path.file_name().is_some_and(|name| name == APP_EXECUTABLE))
        .and_then(Path::parent)
        .ok_or("The download doesn't contain the app")?
        .to_path_buf();

    let mut files = Vec::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).map_err(|e| e.to_string())?;
        // Skips entries that would end up outside the target
        let Some(path) = entry.enclosed_name().filter(|_| entry.is_file()) else {
            continue;
        };
        let Ok(path) = path.strip_prefix(&root) else {
            continue;
        };
        let path = if path == Path::new(APP_EXECUTABLE) {
            executable.to_path_buf()
        } else {
            path.to_path_buf()
        };

        let destination = target.join(&path);
        let mut write = || -> std::io::Result<()> {
            fs::create_dir_all(destination.parent().unwrap_or(target))?;
            std::io::copy(&mut entry, &mut fs::File::create(&destination)?)?;
            Ok(())
        };
        write().map_err(|e| format!("Failed to extract {}: {}", path.display(), e))?;
        files.push(path);
    }
    Ok(files)
}

/// Moves the new files into place. Running programs can't be overwritten on Windows but they can
/// be moved, so the current files are moved away first. Restores them if anything fails.
fn replace_files(files: &[PathBuf], new: &Path, old: &Path, app: &Path) -> std::io::Result<()> {
    fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::rename(from, to)
    }

    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let result = files.iter().try_for_each(|file| {
        let current = app.join(file);
        let backup = old.join(file);
        match move_file(&current, &backup) {
            Ok(()) => moved.push((current.clone(), backup)),
            // New in this version
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        let source = new.join(file);
        move_file(&source, &current)?;
        moved.push((source, current));
        Ok(())
    });

    if result.is_err() {
        for (original, moved_to) in moved.iter().rev() {
            if let Err(e) = fs::rename(moved_to, original) {
                eprintln!("Failed to restore {}: {}", original.display(), e);
            }
        }
    }
    result
}

fn install(archive: &[u8], app: &Path, executable: &Path) -> Result<(), String> {
    let folder = app.join(UPDATE_FOLDER);
    let install = || {
        if folder.exists() {
            fs::remove_dir_all(&folder).map_err(|e| e.to_string())?;
        }
        let new = folder.join("new");
        let files = extract(archive, &new, executable)?;
        replace_files(&files, &new, &folder.join("old"), app).map_err(|e| e.to_string())
    };
    install().map_err(|e| {
        format!(
            "Failed to install the update, the current version was kept. ({})",
            e
        )
    })
}

/// Removes what is left of the previous version after an update.
pub fn clean_up() {
    let Some(folder) = app_location().ok().map(|(app, _)| app.join(UPDATE_FOLDER)) else {
        return;
    };
    if !folder.exists() {
        return;
    }
    std::thread::spawn(move || {
        // The previous version may need a moment to close
        for _ in 0..20 {
            if fs::remove_dir_all(&folder).is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

/// Folder and file name of the running app.
fn app_location() -> Result<(PathBuf, PathBuf), String> {
    let path = env::current_exe().map_err(|e| format!("Failed to locate the app: {}", e))?;
    match (path.parent(), path.file_name()) {
        (Some(folder), Some(name)) => Ok((folder.to_path_buf(), PathBuf::from(name))),
        _ => Err("Failed to locate the app".to_string()),
    }
}

fn api_url() -> String {
    #[cfg(debug_assertions)]
    if let Ok(url) = env::var("DQC_UPDATE_API") {
        return url;
    }
    "https://api.github.com".to_string()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn check_for_update(app: AppHandle) -> Result<Option<Update>, String> {
    let token = read_token()?;
    let current = &app.package_info().version;
    let update = find_update(&api_url(), token.as_deref(), current).await?;
    Ok(update.map(|(version, release, _)| Update {
        version: version.to_string(),
        notes: release.body.unwrap_or_default(),
    }))
}

/// Installs the newest version and restarts the app.
#[tauri::command(rename_all = "snake_case")]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("The app can only update itself on Windows".to_string());
    }
    if crate::is_any_game_running() {
        return Err("Stop the games you are playing first".to_string());
    }

    let token = read_token()?;
    let current = &app.package_info().version;
    let (_, _, asset) = find_update(&api_url(), token.as_deref(), current)
        .await?
        .ok_or("You already have the newest version")?;
    let archive = download(&asset, token.as_deref()).await?;
    let (folder, executable) = app_location()?;
    install(&archive, &folder, &executable)?;
    app.request_restart();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::process::Command;
    use std::sync::{Arc, Mutex};

    fn temp_folder(name: &str) -> PathBuf {
        let folder = env::temp_dir().join(format!("dqc-update-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn archive(files: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn release(tag: &str, draft: bool, asset: &str) -> Release {
        serde_json::from_value(serde_json::json!({
            "tag_name": tag, "draft": draft, "body": null,
            "assets": [{ "name": asset, "url": "", "digest": null }],
        }))
        .unwrap()
    }

    /// Answers every request with the result of `respond`, and records the requests.
    fn serve(
        respond: impl Fn(&str) -> (String, Vec<u8>) + Send + 'static,
    ) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let log = requests.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = Vec::new();
                let mut byte = [0];
                while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                    request.push(byte[0]);
                }
                let request = String::from_utf8(request).unwrap();
                let (head, body) = respond(&request);
                log.lock().unwrap().push(request);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                    head,
                    body.len()
                );
                let _ = stream.write_all(&body);
            }
        });
        (url, requests)
    }

    #[test]
    fn picks_the_newest_published_version() {
        let zip = "discord-quest-completer-win32-x64-1.zip";
        let current = Version::new(26, 12, 29);
        let newest = |releases| newest_update(releases, &current).map(|(v, ..)| v.to_string());

        assert_eq!(
            newest(vec![
                release("v26.12.30", false, zip),
                release("v27.1.2", false, zip),
                release("v26.12.31", false, zip),
                release("v27.2.0", true, zip),
                release("v27.3.0", false, "source.zip"),
                release("2025.09.29", false, zip),
            ])
            .as_deref(),
            Some("27.1.2")
        );
        assert_eq!(newest(vec![release("v26.12.29", false, zip)]), None);
        assert_eq!(newest(vec![]), None);
    }

    #[tokio::test]
    async fn downloads_without_leaking_the_token() {
        let (storage, storage_requests) = serve(|_| ("200 OK".into(), b"content".to_vec()));
        let (api, api_requests) =
            serve(move |_| (format!("302 Found\r\nLocation: {}/file", storage), vec![]));
        let mut asset = Asset {
            name: String::new(),
            url: format!("{}/asset", api),
            digest: Some(format!("sha256:{:x}", Sha256::digest(b"content"))),
        };

        assert_eq!(download(&asset, Some("secret")).await.unwrap(), b"content");
        let sent = |requests: &Arc<Mutex<Vec<String>>>| requests.lock().unwrap()[0].to_lowercase();
        assert!(sent(&api_requests).contains("authorization: bearer secret"));
        assert!(!sent(&storage_requests).contains("secret"));

        asset.digest = Some(format!("sha256:{:x}", Sha256::digest(b"other")));
        assert!(download(&asset, None)
            .await
            .unwrap_err()
            .contains("damaged"));
    }

    #[tokio::test]
    async fn explains_token_problems() {
        for (status, token, message) in [
            ("401 Unauthorized", Some("bad"), "rejected"),
            ("404 Not Found", None, "Save a GitHub token"),
            ("404 Not Found", Some("other"), "no access"),
        ] {
            let (api, _) = serve(move |_| (status.into(), vec![]));
            let result = find_update(&api, token, &Version::new(1, 0, 0)).await;
            let error = result.err().unwrap();
            assert!(error.contains(message), "{error}");
        }
    }

    #[test]
    fn replaces_the_app_while_it_is_running() {
        let app = temp_folder("running");
        let executable = app.join("renamed app.exe");
        fs::copy(env::current_exe().unwrap(), &executable).unwrap();
        fs::create_dir_all(app.join("games/1")).unwrap();
        fs::write(app.join("games/1/game.exe"), "mine").unwrap();
        let mut running = Command::new(&executable)
            .args(["--ignored", "--exact", "updater::tests::keeps_running"])
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert!(running.try_wait().unwrap().is_none());

        let update = archive(&[
            ("build/app/data/src-win.exe", "runner"),
            ("build/app/discord-quest-completer.exe", "new app"),
            ("build/app/../../../escaped.txt", "evil"),
            ("build/other.txt", "not part of the app"),
        ]);
        let result = install(&update, &app, Path::new("renamed app.exe"));
        let still_running = running.try_wait().unwrap().is_none();
        running.kill().unwrap();
        running.wait().unwrap();

        result.unwrap();
        assert!(still_running);
        assert_eq!(fs::read_to_string(&executable).unwrap(), "new app");
        assert_eq!(
            fs::read_to_string(app.join("data/src-win.exe")).unwrap(),
            "runner"
        );
        assert_eq!(
            fs::read_to_string(app.join("games/1/game.exe")).unwrap(),
            "mine"
        );
        assert!(!app.join(APP_EXECUTABLE).exists());
        assert!(!app.join("other.txt").exists());
        assert!(!env::temp_dir().join("escaped.txt").exists());
        fs::remove_dir_all(app).unwrap();
    }

    #[test]
    #[ignore = "started by replaces_the_app_while_it_is_running"]
    fn keeps_running() {
        std::thread::sleep(Duration::from_secs(20));
    }

    #[test]
    fn restores_the_current_version_when_installing_fails() {
        let app = temp_folder("restore");
        fs::write(app.join("app.exe"), "old app").unwrap();
        // The second file is not in the new version, so moving it fails
        let files = [PathBuf::from("app.exe"), PathBuf::from("missing.exe")];
        let (new, old) = (app.join("new"), app.join("old"));
        fs::create_dir(&new).unwrap();
        fs::write(new.join("app.exe"), "new app").unwrap();

        assert!(replace_files(&files, &new, &old, &app).is_err());
        assert_eq!(fs::read_to_string(app.join("app.exe")).unwrap(), "old app");
        fs::remove_dir_all(app).unwrap();
    }

    #[test]
    fn rejects_an_archive_without_the_app() {
        let app = temp_folder("invalid");
        for content in [archive(&[("readme.txt", "")]), b"not a zip".to_vec()] {
            assert!(install(&content, &app, Path::new("app.exe")).is_err());
        }
        fs::remove_dir_all(app).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn keeps_secrets_in_the_credential_manager() {
        let entry = || keyring::Entry::new("discord-quest-completer-test", "test").unwrap();
        entry().set_password("secret").unwrap();
        // Commands run on different threads
        let read = std::thread::spawn(move || entry().get_password().unwrap());
        assert_eq!(read.join().unwrap(), "secret");
        entry().delete_credential().unwrap();
        assert!(matches!(
            entry().get_password(),
            Err(keyring::Error::NoEntry)
        ));
    }
}
