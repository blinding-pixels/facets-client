#[cfg(unix)]
mod unix {
    use std::{
        fs::{DirBuilder, File, OpenOptions, Permissions},
        os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
        path::Path,
    };

    pub(super) fn directory_builder() -> DirBuilder {
        let mut builder = DirBuilder::new();
        builder.mode(0o700);
        builder
    }

    pub(super) fn file_options() -> OpenOptions {
        let mut options = OpenOptions::new();
        options.mode(0o600);
        options
    }

    pub(super) fn restrict_directory_to_owner(path: &Path) -> std::io::Result<()> {
        std::fs::set_permissions(path, Permissions::from_mode(0o700))
    }

    pub(super) fn restrict_file_to_owner(file: &File) -> std::io::Result<()> {
        file.set_permissions(Permissions::from_mode(0o600))
    }

    pub(super) fn sync_directory(path: &Path) -> std::io::Result<()> {
        File::open(path)?.sync_all()
    }
}
#[cfg(windows)]
mod windows {
    use std::{
        fs::{DirBuilder, File, OpenOptions},
        path::Path,
    };

    pub(super) fn directory_builder() -> DirBuilder {
        DirBuilder::new()
    }

    pub(super) fn file_options() -> OpenOptions {
        OpenOptions::new()
    }

    pub(super) fn restrict_directory_to_owner(_path: &Path) -> std::io::Result<()> {
        Ok(())
    }

    pub(super) fn restrict_file_to_owner(_file: &File) -> std::io::Result<()> {
        Ok(())
    }

    pub(super) fn sync_directory(_path: &Path) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(unix)]
use self::unix as owner_only;
#[cfg(windows)]
use self::windows as owner_only;

use std::{fs::File, path::Path};

pub fn create_private_directory(path: &Path) -> std::io::Result<()> {
    owner_only::directory_builder().create(path)
}

pub fn ensure_private_directory(path: &Path) -> std::io::Result<()> {
    owner_only::directory_builder()
        .recursive(true)
        .create(path)?;
    if !std::fs::symlink_metadata(path)?.file_type().is_dir() {
        return Err(std::io::Error::from(std::io::ErrorKind::AlreadyExists));
    }
    owner_only::restrict_directory_to_owner(path)
}

pub fn create_private_file(path: &Path) -> std::io::Result<File> {
    let mut options = owner_only::file_options();
    options.read(true).write(true).create_new(true);
    options.open(path)
}

pub fn append_private_file(path: &Path) -> std::io::Result<File> {
    let mut options = owner_only::file_options();
    options.create(true).append(true);
    let file = options.open(path)?;
    owner_only::restrict_file_to_owner(&file)?;
    Ok(file)
}

pub fn sync_directory(path: &Path) -> std::io::Result<()> {
    owner_only::sync_directory(path)
}
