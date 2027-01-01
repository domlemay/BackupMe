//! Soutien financier : le paiement se fait chez Stripe, dans une fenêtre à part.
//!
//! Cette fenêtre montre un site externe. Elle n'a donc aucun droit sur
//! l'application : `capabilities/default.json` ne nomme que « main », et Tauri
//! refuse toute commande venue d'une adresse externe.

use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use serde::Deserialize;
use tauri::webview::NewWindowResponse;
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_opener::OpenerExt;

const WINDOW: &str = "support";
const HOST: &str = "buy.stripe.com";
/// Lien public : il ne contient aucun secret.
const PAYMENT: &str = "https://buy.stripe.com/28E7sN8eKgEt0oagC8eEo00";
/// Page du dépôt : elle peut changer sans nouvelle version de l'application.
const OTHER: &str = "https://github.com/domlemay/BackupMe/blob/main/docs/soutenir.md";

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupportPage {
    Payment,
    Other,
}

/// Montre une page de soutien dans le navigateur. La fenêtre ne choisit pas l'adresse.
#[tauri::command]
pub fn open_support(app: AppHandle, page: SupportPage) -> bool {
    let address = match page {
        SupportPage::Payment => PAYMENT,
        SupportPage::Other => OTHER,
    };
    app.opener().open_url(address, None::<&str>).is_ok()
}

/// Ouvre le paiement dans sa fenêtre. Rend `false` si Stripe ne répond pas.
///
/// Asynchrone : sous Windows, créer une fenêtre dans une commande ordinaire
/// bloquerait l'application.
#[tauri::command]
pub async fn open_payment(app: AppHandle, title: String) -> bool {
    if let Some(w) = app.get_webview_window(WINDOW) {
        let _ = w.unminimize();
        return w.set_focus().is_ok();
    }
    // Sans réseau, la fenêtre resterait blanche sous macOS et Linux.
    let answers = tauri::async_runtime::spawn_blocking(reachable).await;
    if !answers.unwrap_or(false) {
        return false;
    }
    let Ok(address) = PAYMENT.parse::<Url>() else {
        return false;
    };
    let browser = app.clone();
    let made = WebviewWindowBuilder::new(&app, WINDOW, WebviewUrl::External(address))
        .title(title)
        .inner_size(520.0, 760.0)
        .min_inner_size(380.0, 480.0)
        .center()
        // Ni témoin ni carte enregistrée une fois la fenêtre fermée.
        .incognito(true)
        .on_navigation(allowed)
        // Conditions et confidentialité de Stripe : dans le navigateur.
        .on_new_window(move |url, _| {
            if url.scheme() == "https" {
                let _ = browser.opener().open_url(url.as_str(), None::<&str>);
            }
            NewWindowResponse::Deny
        })
        .on_download(|_, _| false)
        .initialization_script("setInterval(()=>{document.title='VU '+Date.now()+' '+location.host+' | '+(document.body?document.body.innerText.replace(/\\s+/g,' ').slice(0,500):'')+' | champs '+document.querySelectorAll('input').length+' cadres '+document.querySelectorAll('iframe').length+' fond '+innerWidth+'x'+innerHeight},4000)")
        .on_document_title_changed(|_, t| eprintln!("TITRE {t}"))
        .build();
    if let Err(e) = &made {
        eprintln!("Fenêtre de paiement : {e}");
    }
    made.is_ok()
}

fn reachable() -> bool {
    (HOST, 443).to_socket_addrs().is_ok_and(|mut all| {
        all.any(|a| TcpStream::connect_timeout(&a, Duration::from_secs(5)).is_ok())
    })
}

/// La vérification d'une carte passe par le site de sa banque, impossible à
/// prévoir : tout site chiffré est permis, mais ni fichier ni adresse de l'application.
fn allowed(url: &Url) -> bool {
    eprintln!("VERS {}", url.as_str().chars().take(70).collect::<String>());
    match url.scheme() {
        "https" => !url
            .host_str()
            .is_some_and(|h| h == "localhost" || h.ends_with(".localhost")),
        // Cadres vides que Stripe remplit lui-même.
        "about" => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn goes(address: &str) -> bool {
        allowed(&address.parse().unwrap())
    }

    #[test]
    fn the_payment_link_is_the_real_one() {
        let url: Url = PAYMENT.parse().unwrap();
        assert_eq!(url.scheme(), "https");
        assert_eq!(url.host_str(), Some(HOST));
        let id = url.path().trim_start_matches('/');
        // Un lien d'essai de Stripe commence par « test_ » et n'encaisse rien.
        assert!(id.len() > 10 && id.chars().all(|c| c.is_ascii_alphanumeric()));
    }

    #[test]
    fn the_payment_window_stays_on_encrypted_sites() {
        assert!(goes(PAYMENT));
        assert!(goes("https://acs.une-banque.example/3ds"));
        assert!(goes("about:blank"));
        for refused in [
            "http://buy.stripe.com/a",
            "file:///etc/passwd",
            "tauri://localhost/",
            "http://tauri.localhost/",
            "https://tauri.localhost/",
            "http://ipc.localhost/open_vault",
            "javascript:alert(1)",
        ] {
            assert!(!goes(refused), "{refused}");
        }
    }
}
