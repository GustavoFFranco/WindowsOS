//! Envio manual para uma seção local do NoteCraft. A CLI é escolhida nas
//! configurações deste computador e nunca é carregada de um backup portátil.
use std::cell::{Cell, RefCell};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};
use windows::Win32::System::SystemInformation::GetLocalTime;

type Status = Result<(), &'static str>;
const FILE: &str = "notecraft.json";
const UNAVAILABLE: &str = "Confira a instalação do NoteCraft e a seção escolhida em Geral.";
const UNSAVED: &str = "Não foi possível preencher a nova página. A nota continua no WindowsOS.";

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Link {
    pub cli: Option<PathBuf>,
    pub section: Option<PathBuf>,
}

pub(crate) fn load() -> Link {
    crate::profile_data::read_data(FILE)
}

fn valid_cli(cli: &Path) -> bool {
    cli.is_absolute()
        && cli.file_name().is_some_and(|n| n.eq_ignore_ascii_case("notecraft-cli.exe"))
        && cli.is_file()
        && cli.with_file_name("notecraft.exe").is_file()
}

fn is_node(path: &Path, kind: &str) -> bool {
    let meta = path.join("_node.toml");
    if !meta.metadata().is_ok_and(|m| m.len() < 64 * 1024) {
        return false;
    }
    let expected = format!("kind = \"{kind}\"");
    std::fs::read_to_string(meta).is_ok_and(|s| s.lines().any(|line| line.trim() == expected))
}

fn root(section: &Path) -> Option<&Path> {
    if !section.is_absolute() || !is_node(section, "section") {
        return None;
    }
    section.ancestors().skip(1).find(|path| is_node(path, "notebook"))?.parent()
}

pub(crate) fn configure(cli: Option<PathBuf>, section: Option<PathBuf>) -> Status {
    let mut link = load();
    if let Some(path) = cli {
        if !valid_cli(&path) {
            return Err("Escolha notecraft-cli.exe na pasta de instalação do NoteCraft.");
        }
        link.cli = Some(path);
    } else if let Some(path) = section {
        if root(&path).is_none() {
            return Err("Escolha a pasta de uma seção dentro de um caderno do NoteCraft.");
        }
        link.section = Some(path);
    } else {
        link = Link::default();
    }
    crate::profile_data::write_data(FILE, &link).map_err(|_| "Não foi possível salvar o vínculo.")?;
    MESSAGE.set(None);
    Ok(())
}

thread_local! {
    static JOB: RefCell<Option<Receiver<Status>>> = const { RefCell::new(None) };
    static MESSAGE: Cell<Option<&'static str>> = const { Cell::new(None) };
}

pub(crate) fn message() -> Option<&'static str> {
    MESSAGE.get()
}

pub(crate) fn send(note: String) {
    if JOB.with_borrow(Option::is_some) {
        return;
    }
    if note.trim().is_empty() {
        MESSAGE.set(Some("Digite uma anotação antes de enviar."));
        return;
    }
    let link = load();
    if link.cli.is_none() || link.section.is_none() {
        MESSAGE.set(Some("Em Configurações › Geral, escolha o NoteCraft e uma seção."));
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    if std::thread::Builder::new()
        .name("notecraft".into())
        .spawn(move || {
            let _ = tx.send(export(&link, &note));
        })
        .is_ok()
    {
        JOB.replace(Some(rx));
        MESSAGE.set(Some("Enviando ao NoteCraft…"));
    } else {
        MESSAGE.set(Some(UNAVAILABLE));
    }
}

pub(crate) fn tick() -> bool {
    JOB.with_borrow_mut(|job| {
        let Some(rx) = job else { return false };
        let status = match rx.try_recv() {
            Ok(Ok(())) => "Página criada no NoteCraft.",
            Ok(Err(text)) => text,
            Err(TryRecvError::Disconnected) => UNSAVED,
            Err(TryRecvError::Empty) => return false,
        };
        MESSAGE.set(Some(status));
        *job = None;
        true
    })
}

fn run(cli: &Path, root: &Path, args: &[&str]) -> Option<String> {
    let work = crate::apps::config_path().with_file_name("notecraft-work");
    std::fs::create_dir_all(&work).ok()?;
    let mut child = Command::new(cli)
        .current_dir(work)
        .arg("--notebooks")
        .arg(root)
        .arg("run")
        .args(args)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(30)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let output = child.wait_with_output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim().to_owned())
}

fn export(link: &Link, note: &str) -> Status {
    let cli = link.cli.as_deref().filter(|p| valid_cli(p)).ok_or(UNAVAILABLE)?;
    let section = link.section.as_deref().ok_or(UNAVAILABLE)?;
    let root = root(section).ok_or(UNAVAILABLE)?;
    let now = unsafe { GetLocalTime() };
    let title = format!(
        "Estudo {:04}-{:02}-{:02} {:02}h{:02}m{:02}s",
        now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond
    );
    let before = std::fs::read_dir(section)
        .map_err(|_| UNAVAILABLE)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| UNAVAILABLE)?;
    let page = run(
        cli,
        root,
        &[
            "node.create",
            &format!("parent={}", section.display()),
            "kind=page",
            &format!("title={title}"),
            "format=cmgfm",
        ],
    )
    .ok_or(UNAVAILABLE)?;
    let path = Path::new(&page);
    if path.parent() != Some(section)
        || before.iter().any(|p| p.as_os_str().eq_ignore_ascii_case(path.as_os_str()))
        || !path.symlink_metadata().is_ok_and(|m| m.is_dir())
    {
        return Err(UNSAVED);
    }
    // A CLI inicializa a página com uma data. A gravação condicional protege
    // qualquer edição concorrente, inclusive quando o NoteCraft está aberto.
    let index = std::fs::read_to_string(path.join("index.md")).map_err(|_| UNSAVED)?;
    let (meta, body) = index.split_once("\n---\n\n").ok_or(UNSAVED)?;
    if !meta.lines().any(|line| line == format!("title: \"{title}\"")) {
        return Err(UNSAVED);
    }
    run(
        cli,
        root,
        &[
            "page.save",
            &format!("path={page}"),
            &format!("expected_body={body}"),
            &format!("body={body}\n{note}"),
            "author=WindowsOS",
        ],
    )
    .ok_or(UNSAVED)?;
    Ok(())
}

pub(crate) fn study(v: &serde_json::Value) -> serde_json::Value {
    use serde_json::json;
    let action = v["action"].as_str().unwrap_or("");
    let result = study_action(action, Path::new(v["path"].as_str().unwrap_or("")), v["name"].as_str().unwrap_or(""));
    let (path, text) = match result {
        Ok(r) => r,
        Err(e) => (String::new(), e),
    };
    json!({"op":"study","action":action,"profile":v["profile"],"text":text,"path":path})
}

fn study_action(action: &str, path: &Path, name: &str) -> Result<(String, &'static str), &'static str> {
    if action == "cli" {
        configure(Some(path.to_owned()), None)?;
        return Ok((String::new(), "NoteCraft vinculado a este computador."));
    }
    let cli = load().cli.filter(|p| valid_cli(p)).ok_or("Use Localizar NoteCraft e escolha notecraft-cli.exe.")?;
    if action == "launch" {
        Command::new(cli.with_file_name("notecraft.exe"))
            .current_dir(cli.parent().unwrap())
            .spawn()
            .map_err(|_| UNAVAILABLE)?;
        return Ok((String::new(), "NoteCraft aberto."));
    }
    if !path.is_absolute() || !path.is_dir() {
        return Err("Escolha uma pasta ou seção válida.");
    }
    if name.trim().is_empty() || name.contains('\0') {
        return Err("Preencha o nome ou a anotação.");
    }
    if action == "page" {
        if name.chars().count() > 1000 {
            return Err("Use até 1.000 caracteres.");
        }
        export(&Link { cli: Some(cli), section: Some(path.to_owned()) }, name)?;
        return Ok((String::new(), "Nova página criada no NoteCraft."));
    }
    if name.chars().count() > 70
        || name.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        || name == "."
        || name == ".."
    {
        return Err("Use um nome de caderno ou seção válido.");
    }
    let (created, kind) = match action {
        "book" if !path.join("_node.toml").exists() => {
            (run(&cli, path, &["notebook.create", &format!("name={name}")]), "notebook")
        }
        "section" if is_node(path, "notebook") => (
            run(
                &cli,
                path.parent().ok_or(UNAVAILABLE)?,
                &["node.create", &format!("parent={}", path.display()), "kind=section", &format!("title={name}")],
            ),
            "section",
        ),
        _ => return Err("Selecione a pasta que contém os cadernos e o destino correto."),
    };
    let created = created.ok_or(UNAVAILABLE)?;
    let child = Path::new(&created);
    if child.parent() != Some(path) || !is_node(child, kind) {
        return Err(UNAVAILABLE);
    }
    Ok((
        created,
        if kind == "section" {
            "Seção criada e selecionada."
        } else {
            "Caderno criado. Escolha ou crie uma seção."
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires NoteCraft and a disposable notebook"]
    fn creates_a_separate_study_page() {
        let cli = PathBuf::from(std::env::var_os("WINDOWSOS_TEST_NOTECRAFT").unwrap());
        let section =
            PathBuf::from(std::env::var_os("APPDATA").unwrap()).join("notecraft-test/windowsos-teste/estudos");
        let books = section.parent().unwrap().parent().unwrap();
        configure(Some(cli.clone()), None).unwrap();
        let (course, _) = study_action("book", books, "História do Brasil").unwrap();
        let (chapter, _) = study_action("section", Path::new(&course), "Revisão").unwrap();
        assert!(study_action("section", Path::new(&course), "../outra").is_err());
        study_action("page", Path::new(&chapter), "Anotação sobre o capítulo 2").unwrap();
        assert!(std::fs::read_dir(&chapter).unwrap().flatten().any(|e| {
            std::fs::read_to_string(e.path().join("index.md")).is_ok_and(|s| s.contains("Anotação sobre o capítulo 2"))
        }));
        let before = std::fs::read_dir(&section).unwrap().count();
        let link = Link { cli: Some(cli), section: Some(section.clone()) };
        for text in ["Teste 1 · ação, letras e números", "Teste 2 · capítulo \"X\" & 3"] {
            export(&link, text).unwrap();
            assert!(
                std::fs::read_dir(&section)
                    .unwrap()
                    .flatten()
                    .any(|e| std::fs::read_to_string(e.path().join("index.md")).is_ok_and(|s| s.contains(text)))
            );
        }
        assert_eq!(std::fs::read_dir(&section).unwrap().count(), before + 2);
    }
}
