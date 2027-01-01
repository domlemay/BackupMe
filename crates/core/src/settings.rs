//! Réglages choisis par l'utilisateur, sans aucun secret.

use crate::{restic::Speed, schedule::Schedule};
use serde::{Deserialize, Serialize};

/// Versions à garder.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keep {
    /// Tout garder. Vaut aussi pour les sauvegardes créées avant ce réglage :
    /// aucune version n'est effacée sans un choix de l'utilisateur.
    #[default]
    All,
    /// Le dernier jour au complet, puis 7 jours, 4 semaines et 12 mois.
    History,
    /// La plus récente seulement.
    Last,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WhenFull {
    #[default]
    Stop,
    /// Effacer les plus vieilles versions, sans descendre sous `MIN_VERSIONS`.
    MakeRoom,
}

/// Réglages propres à une sauvegarde.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub schedule: Schedule,
    pub keep: Keep,
    pub when_full: WhenFull,
    /// Octets réservés sur le disque, pour que rien d'autre ne les prenne.
    pub reserve: u64,
    /// Suspendue : l'horaire est gardé, mais ne lance rien.
    pub paused: bool,
}

/// Réglages communs à toutes les sauvegardes d'une personne.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub speed: Speed,
    /// Débit d'écriture au plus, en Mo par seconde. Zéro : sans limite.
    pub limit: u32,
    pub wait_on_battery: bool,
    /// Avertir si rien n'a réussi depuis ce nombre de jours.
    pub late_days: u32,
    /// Avertir sous ce pourcentage d'espace libre.
    pub low_space: u32,
    pub notify_success: bool,
    /// Garder l'icône près de l'horloge quand la fenêtre se ferme.
    pub stay_active: bool,
    /// Lancer l'icône à l'ouverture de session. Le service, lui, part toujours
    /// avec l'ordinateur.
    pub start_with_session: bool,
    /// Demander une fois par jour à GitHub s'il existe une nouvelle version.
    pub check_updates: bool,
    /// Pause demandée depuis le menu près de l'horloge.
    pub paused_until: Option<jiff::Timestamp>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            speed: Speed::Quiet,
            limit: 0,
            wait_on_battery: true,
            late_days: 3,
            low_space: 10,
            notify_success: false,
            stay_active: true,
            start_with_session: true,
            check_updates: true,
            paused_until: None,
        }
    }
}
