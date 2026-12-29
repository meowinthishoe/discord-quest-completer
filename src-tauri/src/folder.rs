//! Decides where a game's executable goes: a new folder managed by this app,
//! or an existing folder of the user that gets renamed.
use serde::Serialize;
use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};

fn is_plain(component: Component) -> bool {
    matches!(component, Component::Normal(_))
}

/// Resolves the folder of a game, rejecting paths that would leave the folder they start from.
/// That is `games/<app_id>` next to this app unless `base_folder` is given.
pub fn game_folder_path(
    path: &str,
    executable_name: &str,
    app_id: i64,
    base_folder: Option<PathBuf>,
) -> Result<PathBuf, String> {
    if !Path::new(path).components().all(is_plain) {
        return Err(format!("Invalid game folder: {}", path));
    }
    let mut name = Path::new(executable_name).components();
    if !(name.next().is_some_and(is_plain) && name.next().is_none()) {
        return Err(format!("Invalid executable name: {}", executable_name));
    }
    if let Some(base_folder) = base_folder {
        return Ok(base_folder.join(path));
    }

    // Must be in the same directory as this app to avoid permission issues
    let app_path = env::current_exe().map_err(|e| format!("Failed to locate the app: {}", e))?;
    let app_dir = app_path.parent().unwrap_or_else(|| Path::new(""));

    Ok(app_dir.join("games").join(app_id.to_string()).join(path))
}

/// Whether both paths exist and lead to the same file or folder.
pub fn is_same_file(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

fn has_same_content(a: &Path, b: &Path) -> bool {
    let size = |path: &Path| fs::metadata(path).map(|m| m.len()).ok();
    size(a) == size(b) && matches!((fs::read(a), fs::read(b)), (Ok(a), Ok(b)) if a == b)
}

#[derive(Serialize, Debug, PartialEq)]
pub struct FolderRename {
    /// The folder as it is now
    from: PathBuf,
    /// The folder after renaming, equal to `from` if the name already fits
    to: PathBuf,
    /// Folder that the path of the game is relative to
    base_folder: PathBuf,
    /// Whether an executable with other content has to be replaced
    replaces_executable: bool,
}

/// Works out how `folder` must be renamed so it becomes the first folder of the game's path,
/// without changing anything yet.
#[tauri::command(rename_all = "snake_case")]
pub fn plan_folder_rename(
    folder: PathBuf,
    path: &str,
    executable_name: &str,
    program_path: Option<PathBuf>,
) -> Result<FolderRename, String> {
    // Validates the path and name
    game_folder_path(path, executable_name, 0, Some(folder.clone()))?;

    if !folder.is_dir() {
        return Err(format!("Folder not found: {}", folder.display()));
    }

    let mut inner = Path::new(path).components();
    let (to, base_folder) = match inner.next() {
        Some(name) => {
            let parent = folder
                .parent()
                .ok_or_else(|| format!("{} can't be renamed", folder.display()))?;
            (parent.join(name), parent.to_path_buf())
        }
        // The game only needs the executable, any folder will do
        None => (folder.clone(), folder.clone()),
    };

    if to != folder && to.exists() && !is_same_file(&to, &folder) {
        return Err(format!(
            "There is already another folder named {}",
            to.display()
        ));
    }

    let executable = folder.join(inner.as_path()).join(executable_name);
    let replaces_executable = executable.exists()
        && !program_path.is_some_and(|program| has_same_content(&program, &executable));

    Ok(FolderRename {
        from: folder,
        to,
        base_folder,
        replaces_executable,
    })
}

#[tauri::command(rename_all = "snake_case")]
pub fn rename_folder(
    folder: PathBuf,
    path: &str,
    executable_name: &str,
) -> Result<FolderRename, String> {
    let plan = plan_folder_rename(folder, path, executable_name, None)?;
    if plan.from != plan.to {
        fs::rename(&plan.from, &plan.to).map_err(|e| {
            format!(
                "Failed to rename {}. Close any program running from it and try again. ({})",
                plan.from.display(),
                e
            )
        })?;
    }
    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_folder(name: &str) -> PathBuf {
        let folder = env::temp_dir().join(format!("dqc-test-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn accepts_relative_game_paths() {
        let folder = game_folder_path("Foo/Binaries/Win64", "foo.exe", 42, None).unwrap();
        assert!(folder.ends_with("games/42/Foo/Binaries/Win64"));
        assert!(game_folder_path("", "foo.exe", 42, None).is_ok());

        let folder = game_folder_path("Foo/Win64", "foo.exe", 42, Some("/base".into())).unwrap();
        assert_eq!(folder, Path::new("/base/Foo/Win64"));
    }

    #[test]
    fn rejects_paths_outside_the_game_folder() {
        for (path, name) in [
            ("../..", "foo.exe"),
            ("foo/../../..", "foo.exe"),
            ("/tmp", "foo.exe"),
            ("foo", "../foo.exe"),
            ("foo", "bar/foo.exe"),
            ("foo", ""),
        ] {
            for base in [None, Some(PathBuf::from("/base"))] {
                assert!(
                    game_folder_path(path, name, 42, base).is_err(),
                    "{path} {name}"
                );
            }
        }
    }

    #[test]
    fn renames_folder_and_keeps_its_files() {
        let base = temp_folder("rename");
        let old = base.join("Old Game");
        fs::create_dir(&old).unwrap();
        fs::write(old.join("save.txt"), "keep").unwrap();

        let plan = plan_folder_rename(old.clone(), "New/Win64", "new.exe", None).unwrap();
        assert_eq!(plan.to, base.join("New"));
        assert_eq!(plan.base_folder, base);
        assert!(!plan.replaces_executable);
        assert!(old.exists(), "planning must not change anything");

        rename_folder(old.clone(), "New/Win64", "new.exe").unwrap();
        assert!(!old.exists());
        assert_eq!(
            fs::read_to_string(base.join("New/save.txt")).unwrap(),
            "keep"
        );

        // Playing again needs no rename
        let again = rename_folder(base.join("New"), "New/Win64", "new.exe").unwrap();
        assert_eq!(again.from, again.to);
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn never_renames_over_another_folder() {
        let base = temp_folder("conflict");
        fs::create_dir(base.join("Old")).unwrap();
        fs::create_dir(base.join("New")).unwrap();
        assert!(rename_folder(base.join("Old"), "New", "new.exe").is_err());
        assert!(base.join("Old").exists());
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn reports_an_executable_that_would_be_replaced() {
        let base = temp_folder("replace");
        let old = base.join("Old");
        fs::create_dir(&old).unwrap();
        fs::write(old.join("new.exe"), "game").unwrap();
        fs::write(base.join("same.exe"), "game").unwrap();
        fs::write(base.join("other.exe"), "else").unwrap();

        let replaces = |program: Option<&str>| {
            let program = program.map(|name| base.join(name));
            plan_folder_rename(old.clone(), "New", "new.exe", program)
                .unwrap()
                .replaces_executable
        };
        assert!(replaces(None));
        assert!(replaces(Some("other.exe")));
        assert!(!replaces(Some("same.exe")));
        fs::remove_dir_all(base).unwrap();
    }
}
