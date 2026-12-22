//! Consulta opt-in à Central de Notificações. O conteúdo da mensagem depende de autorização adicional na ilha.
use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus as Access};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};
use windows_future::IAsyncOperation;

type ToastKey = (u32, i64);

struct Toast {
    key: ToastKey,
    app: String,
    preview: Option<String>,
}

#[derive(Clone, Copy)]
enum Status {
    Idle,
    Asking,
    Allowed,
    Unavailable,
    Denied,
}

struct Listener {
    status: Status,
    access: Option<IAsyncOperation<Access>>,
    pending: Option<Receiver<Result<Vec<Toast>, Status>>>,
    next: Option<Instant>,
    seen: Option<HashSet<ToastKey>>,
}

impl Listener {
    fn reset_polling(&mut self) {
        self.pending = None;
        self.seen = None;
        self.next = None;
    }
}

thread_local! {
    static LISTENER: RefCell<Listener> = const { RefCell::new(Listener {
        status: Status::Idle, access: None, pending: None, next: None, seen: None,
    }) };
}

pub(crate) fn disable() {
    crate::config::set_island_app_notices(false);
    LISTENER.with_borrow_mut(|s| {
        if let Some(access) = s.access.take() { let _ = access.Cancel(); }
        s.status = Status::Idle;
        s.reset_polling();
    });
    crate::island_alerts::remove_app_notices();
}

/// Suspende a leitura sem mudar o consentimento ou as preferências do usuário.
pub(crate) fn suspend() {
    LISTENER.with_borrow_mut(Listener::reset_polling);
}

pub(crate) fn request() {
    let operation = UserNotificationListener::Current().and_then(|listener| listener.RequestAccessAsync());
    LISTENER.with_borrow_mut(|s| match operation {
        Ok(operation) => {
            s.status = Status::Asking;
            s.access = Some(operation);
        }
        Err(_) => s.status = Status::Unavailable,
    });
}

pub(crate) fn asking() -> bool {
    LISTENER.with_borrow(|s| matches!(s.status, Status::Asking))
}

pub(crate) fn label() -> &'static str {
    LISTENER.with_borrow(|s| match s.status {
        Status::Idle if crate::config::island_app_notices() => "Verificando permissão do Windows…",
        Status::Idle => "Desativado",
        Status::Asking => "Aguardando autorização do Windows…",
        Status::Allowed => "Conectado à Central de Notificações",
        Status::Denied => "Acesso negado pelo Windows. Revise a permissão nas Configurações do Windows.",
        Status::Unavailable => "O acesso às notificações está indisponível nesta sessão do Windows.",
    })
}

fn read_toasts(known: Option<&HashSet<ToastKey>>, preview_enabled: bool) -> Result<Vec<Toast>, Status> {
    crate::bluetooth::mta();
    let listener = UserNotificationListener::Current().map_err(|_| Status::Unavailable)?;
    if listener.GetAccessStatus().map_err(|_| Status::Unavailable)? != Access::Allowed {
        return Err(Status::Denied);
    }
    let toasts = listener.GetNotificationsAsync(NotificationKinds::Toast)
        .and_then(|operation| operation.join()).map_err(|_| Status::Unavailable)?;
    let mut rows: Vec<_> = toasts.into_iter().filter_map(|toast| {
        let key = (toast.Id().ok()?, toast.CreationTime().ok()?.UniversalTime);
        let app = toast.AppInfo().and_then(|a| a.DisplayInfo()).and_then(|info| info.DisplayName())
            .map(|name| name.to_string().chars().filter(|c| !c.is_control()).take(72).collect())
            .unwrap_or_default();
        let preview = if preview_enabled && known.is_some_and(|seen| !seen.contains(&key)) {
            (|| {
                let template = KnownNotificationBindings::ToastGeneric().ok()?;
                let text = toast.Notification().ok()?.Visual().ok()?.GetBinding(&template).ok()?.GetTextElements().ok()?;
                let display = text.into_iter().take(3).filter_map(|line| line.Text().ok())
                    .map(|line| line.to_string()).collect::<Vec<_>>().join(" ");
                let text: String = display.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(140).collect();
                (!text.is_empty()).then_some(text)
            })()
        } else { None };
        Some(Toast { key, app, preview })
    }).collect();
    rows.sort_by_key(|row| row.key.1);
    if rows.len() > 256 { rows.drain(..rows.len() - 256); }
    Ok(rows)
}

pub(crate) fn tick() {
    let (changed, fresh) = LISTENER.with_borrow_mut(|s| {
        let mut changed = false;
        let mut fresh = Vec::new();
        if let Some(operation) = &s.access
            && !matches!(operation.Status(), Ok(windows_future::AsyncStatus::Started))
        {
            let allowed = operation.GetResults().is_ok_and(|access| access == Access::Allowed);
            s.access = None;
            s.status = if allowed { Status::Allowed } else { Status::Denied };
            if allowed { crate::config::set_island_app_notices(true); }
            s.next = None;
            changed = true;
        }

        // Voltar de um jogo, sair do foco ou reativar a ilha cria uma nova linha de base.
        // Não mostre em sequência mensagens que chegaram com a ilha suspensa.
        let enabled = crate::island_alerts::Kind::App.allowed_during_focus(crate::widgets::quiet_level())
            && crate::config::island_app_notices() && crate::config::island_alerts()
            && crate::config::topbar_enabled() && crate::config::module_on(crate::config::Module::Island)
            && !crate::game::active();
        if !enabled {
            s.reset_polling();
            return (changed, fresh);
        }
        if let Some(receiver) = &s.pending {
            match receiver.try_recv() {
                Ok(result) => {
                    s.pending = None;
                    match result {
                        Ok(toasts) => {
                            changed |= !matches!(s.status, Status::Allowed);
                            s.status = Status::Allowed;
                            if let Some(seen) = &s.seen {
                                fresh.extend(toasts.iter().rev().filter(|row| !seen.contains(&row.key)).take(4)
                                    .map(|row| (row.app.clone(), row.preview.clone())));
                            }
                            s.seen = Some(toasts.into_iter().map(|row| row.key).collect());
                        }
                        Err(status) => {
                            changed |= std::mem::discriminant(&s.status) != std::mem::discriminant(&status);
                            s.status = status;
                            s.seen = None;
                            s.next = Some(Instant::now() + Duration::from_secs(30));
                        }
                    }
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    s.pending = None;
                    s.status = Status::Unavailable;
                    changed = true;
                }
            }
        }

        let now = Instant::now();
        if s.pending.is_none() && s.access.is_none() && s.next.is_none_or(|next| now >= next)
        {
            let (send, receive) = std::sync::mpsc::channel();
            s.next = Some(now + Duration::from_secs(4));
            let (known, preview_enabled) = (s.seen.clone(), crate::config::island_app_preview());
            if std::thread::Builder::new().name("windows-notifications".into()).spawn(move || {
                let _ = send.send(read_toasts(known.as_ref(), preview_enabled));
            }).is_ok() {
                s.pending = Some(receive);
            }
        }
        (changed, fresh)
    });
    if changed {
        crate::panel::notify(crate::island_alerts::WM_NOTICE, 0);
    }
    if crate::config::island_app_notices() {
        for (app, preview) in fresh.into_iter().rev() {
            crate::island_alerts::publish(crate::island_alerts::Notice {
                kind: crate::island_alerts::Kind::App,
                title: crate::i18n::tr("Nova notificação"),
                value: app,
                detail: preview.filter(|_| crate::config::island_app_preview()),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn focus_drops_pending_windows_results_without_changing_consent() {
        use super::*;
        let (send, receive) = std::sync::mpsc::channel();
        let mut listener = Listener {
            status: Status::Allowed,
            access: None,
            pending: Some(receive),
            next: Some(Instant::now()),
            seen: Some(HashSet::from([(5, 1)])),
        };
        listener.reset_polling();
        assert!(send.send(Ok(vec![])).is_err());
        assert!(listener.seen.is_none() && listener.next.is_none());
        assert!(matches!(listener.status, Status::Allowed));
    }

    #[test]
    #[ignore = "requires access to Windows runtime"]
    fn probes_windows_access_without_prompting() {
        crate::bluetooth::mta();
        use super::*;
        let listener = UserNotificationListener::Current().expect("Windows notification listener");
        match listener.GetAccessStatus().expect("current notification permission") {
            status if status == Access::Allowed => {
                let toasts = listener.GetNotificationsAsync(NotificationKinds::Toast).unwrap().join();
                assert!(toasts.is_ok(), "Windows granted permission but polling failed");
                println!("Windows allowed reading the notification list.");
            }
            status if status == Access::Unspecified => println!("Windows permission has not been requested."),
            status if status == Access::Denied => println!("Windows does not currently grant notification access."),
            other => panic!("unexpected Windows notification permission {other:?}"),
        }
    }
}
