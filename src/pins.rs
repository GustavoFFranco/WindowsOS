//! Atalhos que sobrevivem a atualizações. Nunca procurar um exe só pelo nome
//! em outras unidades ou entre instalações de fornecedores diferentes.
use std::path::{Path, PathBuf};

fn version(dir: &str) -> Option<Vec<u32>> {
    let parts = dir.strip_prefix("app-")?.split('.')
        .map(|n| n.parse().ok()).collect::<Option<Vec<u32>>>()?;
    (2..=4).contains(&parts.len()).then_some(parts)
}

fn versioned_root(path: &Path) -> Option<&Path> {
    if !path.is_absolute() || !path.extension()?.eq_ignore_ascii_case("exe") { return None; }
    let dir = path.parent()?;
    version(dir.file_name()?.to_str()?)?;
    let root = dir.parent()?;
    root.file_name()?.eq_ignore_ascii_case(path.file_stem()?).then_some(root)
}

fn steam_client(path: &Path) -> Option<PathBuf> {
    if !path.file_name()?.eq_ignore_ascii_case("steamwebhelper.exe") { return None; }
    let arch = path.parent()?;
    if !["cef.win64", "cef.win7", "cef.win32"].iter().any(|s| arch.file_name().is_some_and(|f| f.eq_ignore_ascii_case(s))) {
        return None;
    }
    let cef = arch.parent()?;
    let bin = cef.parent()?;
    if !cef.file_name()?.eq_ignore_ascii_case("cef") || !bin.file_name()?.eq_ignore_ascii_case("bin") { return None; }
    Some(bin.parent()?.join("steam.exe"))
}

// O Shell pode entregar o caminho longo de um .lnk e a variável TEMP (ou o
// atalho fixado) usar o formato 8.3. Evite consultar o disco nos demais casos.
fn long_name(path: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::GetLongPathNameW;
    if !path.contains('~') || path.as_bytes().get(1) != Some(&b':') || !Path::new(path).is_absolute() {
        return None;
    }
    let mut buf = [0u16; 1024];
    let len = unsafe { GetLongPathNameW(&windows::core::HSTRING::from(path), Some(&mut buf)) } as usize;
    if len == 0 || len >= buf.len() { return None; }
    String::from_utf16(&buf[..len]).ok()
}

pub(crate) fn key(path: &str) -> String {
    let lower = path.replace('/', "\\").to_lowercase();
    if lower.contains("\\app-") {
        let p = Path::new(&lower);
        if let Some(root) = versioned_root(p) {
            // A versão antiga pode já ter sido excluída. A pasta base continua
            // existindo e permite resolver o caminho curto da instalação.
            let expanded = root.to_str().and_then(long_name);
            let root = expanded.as_deref().map(Path::new).unwrap_or(root);
            return root.join(p.file_name().unwrap()).to_string_lossy().to_lowercase();
        }
    }
    long_name(path).map(|s| s.to_lowercase()).unwrap_or(lower)
}

pub(crate) fn resolve(source: &str) -> Option<String> {
    let path = Path::new(source);
    if let Some(steam) = steam_client(path).filter(|p| p.is_file()) {
        return steam.to_str().map(String::from);
    }
    let root = versioned_root(path)?;
    // Pastas app-x.y.z no padrão Squirrel (Discord, por exemplo).
    if !root.join("Update.exe").is_file() { return None; }
    let file = path.file_name()?;
    // O próprio atalho do Discord aponta para o iniciador estável nesta pasta.
    let stable = root.join(file);
    if stable.symlink_metadata().is_ok_and(|m| m.is_file()) {
        return stable.into_os_string().into_string().ok();
    }
    std::fs::read_dir(root).ok()?.flatten().filter_map(|entry| {
        let v = version(entry.file_name().to_str()?)?;
        if !entry.file_type().ok()?.is_dir() { return None; }
        let exe = entry.path().join(file);
        if !exe.symlink_metadata().ok()?.is_file() { return None; }
        Some((v, exe))
    }).max_by(|a,b| a.0.cmp(&b.0)).and_then(|(_, p)| p.into_os_string().into_string().ok())
}

pub(crate) fn client_for_window(path: String) -> String {
    if Path::new(&path).file_name().is_some_and(|s| s.eq_ignore_ascii_case("steamwebhelper.exe")) {
        resolve(&path).unwrap_or(path)
    } else { path }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_helper_is_not_a_general_exe_alias() {
        assert_eq!(steam_client(Path::new(r"C:\Games\Steam\bin\cef\cef.win64\steamwebhelper.exe")),
            Some(PathBuf::from(r"C:\Games\Steam\steam.exe")));
        assert!(steam_client(Path::new(r"C:\Games\steamwebhelper.exe")).is_none());
        assert_ne!(key(r"D:\Studio\app-1.0\other.exe"), key(r"D:\Studio\app-1.1\other.exe"));
        assert_ne!(key(r"D:\Studio\app-1.0\Studio.exe"), key(r"C:\Studio\app-1.0\Studio.exe"));
    }

    #[test]
    fn update_finds_latest_complete_installation_only() {
        let root = std::env::temp_dir().join(format!("dock-versions-{}", std::process::id())).join("Discord");
        std::fs::create_dir_all(&root).unwrap();
        for v in ["1.0.9", "1.0.10", "beta"] {
            let dir = root.join(format!("app-{v}"));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("Discord.exe"), []).unwrap();
        }
        std::fs::create_dir_all(root.join("app-1.0.11")).unwrap();
        let old = root.join(r"app-1.0.8\Discord.exe");
        let new = root.join(r"app-1.0.10\Discord.exe");
        assert!(resolve(old.to_str().unwrap()).is_none());
        std::fs::write(root.join("Update.exe"), []).unwrap();
        assert_eq!(resolve(old.to_str().unwrap()).as_deref(), new.to_str());
        assert_eq!(key(old.to_str().unwrap()), key(new.to_str().unwrap()));
        let stable = root.join("Discord.exe");
        std::fs::write(&stable, []).unwrap();
        assert_eq!(resolve(old.to_str().unwrap()).as_deref(), stable.to_str());
        assert_eq!(key(new.to_str().unwrap()), key(stable.to_str().unwrap()));
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }
}
