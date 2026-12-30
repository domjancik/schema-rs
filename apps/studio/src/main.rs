fn main() {
    #[cfg(feature = "dev-reload")]
    if atelier::dev_reload::engine_main() {
        return;
    }
    let arg = std::env::args_os().nth(1);
    if arg.as_deref() == Some(std::ffi::OsStr::new("--version")) {
        let version = env!("CARGO_PKG_VERSION");
        match atelier::CAPTURE_REVISION {
            Some(revision) => println!("Schema Studio {version} capture-preview {revision}"),
            None => println!("Schema Studio {version}"),
        }
        return;
    }
    if arg.as_deref() == Some(std::ffi::OsStr::new("--check-workspace")) {
        if let Err(error) = atelier::check_workspace() {
            eprintln!("Workspace check failed: {error}");
            std::process::exit(1);
        }
        return;
    }
    if arg.as_deref() == Some(std::ffi::OsStr::new("--headless")) {
        atelier::headless();
        return;
    }
    if std::env::var_os("ATELIER_CAPTURE").is_none() && std::env::var_os("trial").is_none() {
        if let Ok(path) = std::env::current_exe() {
            if let Some(dir) = path.parent() {
                let _ = std::env::set_current_dir(dir);
            }
        }
    }
    pollster::block_on(atelier::start())
}
