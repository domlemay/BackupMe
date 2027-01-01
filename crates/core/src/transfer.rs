//! Export et import des réglages, pour changer d'ordinateur ou réinstaller.
//!
//! Le fichier ne contient aucun secret : chaque coffre redemande son mot de
//! passe une fois. Il peut venir de n'importe où, donc rien n'y est cru : les
//! commandes n'en sortent jamais, et tout arrive suspendu.

use crate::{
    backups::{check_selection, folder_name, same_name, Backup, Backups, Error},
    journal::Action,
    preparation::Preparation,
    settings::Preferences,
};
use serde::{Deserialize, Serialize};

const FORMAT: u32 = 1;
/// Bien plus que de vrais réglages.
pub const MAX_SIZE: u64 = 10_000_000;

#[derive(Serialize, Deserialize)]
struct Exported {
    backupme_settings: u32,
    preferences: Preferences,
    backups: Vec<Backup>,
}

/// Ce que l'import a fait, à montrer à la personne.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Imported {
    pub added: Vec<String>,
    /// Déjà dans la liste, ou du même nom.
    pub known: Vec<String>,
    /// Faites pour un autre système, ou abîmées.
    pub refused: Vec<String>,
    /// Commandes laissées de côté.
    pub commands: usize,
}

fn is_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Garde les choix de la personne, sans l'état de cet ordinateur.
fn choices(mut b: Backup) -> Backup {
    b.runs.clear();
    b.room = None;
    b.checked = None;
    b.check_part = 0;
    b.damaged = false;
    b.tried = None;
    b.unreadable = None;
    b.known_files = None;
    b.suspect = None;
    for c in &mut b.copies {
        c.done = None;
        c.error = None;
    }
    b
}

fn is_sound(b: &Backup) -> bool {
    // Les identifiants deviennent des noms de fichiers.
    is_id(&b.id)
        && b.copies.iter().all(|c| is_id(&c.id))
        && folder_name(&b.name).is_ok()
        && check_selection(&b.selection).is_ok()
        && b.options.schedule.is_valid()
        && (b.server.is_some() || b.folder.is_absolute())
        && b.copies
            .iter()
            .all(|c| c.server.is_some() || c.folder.is_absolute())
}

impl Backups {
    pub fn export(&self) -> Result<String, Error> {
        let mut preferences = self.preferences()?;
        preferences.paused_until = None;
        let all = Exported {
            backupme_settings: FORMAT,
            preferences,
            backups: self.list()?.into_iter().map(choices).collect(),
        };
        let text = serde_json::to_string_pretty(&all).map_err(|_| Error::InvalidSettings)?;
        self.note(Action::ExportSettings, None);
        Ok(text)
    }

    /// Ajoute les sauvegardes d'un fichier, suspendues, sans toucher à celles
    /// d'ici. Les préférences ne changent que si la liste était vide.
    pub fn import(&self, text: &str) -> Result<Imported, Error> {
        let all: Exported = serde_json::from_str(text).map_err(|_| Error::InvalidSettings)?;
        if all.backupme_settings != FORMAT {
            return Err(Error::InvalidSettings);
        }
        let mut done = Imported::default();
        self.change_all(|backups, preferences| {
            if backups.is_empty() {
                *preferences = Preferences {
                    paused_until: None,
                    ..all.preferences
                };
            }
            for b in all.backups {
                let mut b = choices(b);
                if backups
                    .iter()
                    .any(|o| o.id == b.id || same_name(&o.name, &b.name))
                {
                    done.known.push(b.name);
                } else if is_sound(&b) {
                    let before = b.preparations.len();
                    b.preparations.retain(|p| {
                        !matches!(p, Preparation::Command { .. }) && p.validate().is_ok()
                    });
                    done.commands += before - b.preparations.len();
                    b.options.paused = true;
                    done.added.push(b.name.clone());
                    backups.push(b);
                } else {
                    done.refused.push(b.name);
                }
            }
        })?;
        self.note(Action::ImportSettings, None);
        Ok(done)
    }
}
