use super::*;
pub(super) fn settings_path() -> Result<PathBuf> {
    Ok(dirs::config_dir()
        .context("Could not locate the settings directory")?
        .join("koin")
        .join("database.json"))
}

pub(super) fn save_database_path(settings: &Path, path: &Path) -> Result<()> {
    let parent = settings.parent().context("Invalid settings path")?;
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(&mut file, path)?;
    file.as_file().sync_all()?;
    file.persist(settings)?;
    Ok(())
}
