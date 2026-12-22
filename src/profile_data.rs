//! JSON persistido no perfil do WindowsOS.

use serde::Serialize;
use std::io::{self, Read};

pub(crate) fn read_data<T: serde::de::DeserializeOwned + Default>(name: &str) -> T {
    let path = crate::apps::config_path().with_file_name(name);
    let mut bytes = Vec::new();
    match std::fs::File::open(path).and_then(|file| file.take(1_000_001).read_to_end(&mut bytes)) {
        Ok(n) if n <= 1_000_000 => serde_json::from_slice(&bytes).unwrap_or_default(),
        _ => T::default(),
    }
}

pub(crate) fn write_data<T: Serialize + ?Sized>(name: &str, value: &T) -> io::Result<()> {
    let path = crate::apps::config_path().with_file_name(name);
    if let Some(parent) = path.parent() { std::fs::create_dir_all(parent)?; }
    let tmp = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec(value)?;
    if bytes.len() > 1_000_000 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Dados acima do limite de leitura"));
    }
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(tmp, path)
}

