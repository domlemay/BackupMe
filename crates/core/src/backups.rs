//! Les sauvegardes créées par l'utilisateur : réglages, lancement, historique.
//!
//! Le fichier de réglages ne contient aucun secret. La clé de cet ordinateur
//! va dans le trousseau du système, et le mot de passe n'est jamais gardé.

use crate::{
    alerts::Space,
    disks,
    journal::{self, Action, Entry, Journal, State},
    lock::Lock,
    plain::{self, Plain},
    power,
    preparation::{Preparation, Prepared, Reason, MAX_PREPARATIONS},
    restic::{Compared, Error as ResticError, Problems, Progress, Restic, Snapshot},
    selection::{temporary_folders, valid_name_pattern, Selection},
    server::{self, Link, Login, Server},
    settings::{Keep, Options, Preferences, WhenFull},
    spot::{Room, Spot},
    vault::{disk_error, Vault},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

pub const MIN_PASSWORD: usize = 10;
const HISTORY: usize = 30;
/// Actions montrées au plus dans l'historique.
const SHOWN: usize = 1000;
/// Sous-dossier qui contient le dépôt restic.
pub(crate) const VAULT_FOLDER: &str = "coffre";
/// Fichier vide qui garde de la place sur le disque.
const RESERVE_FILE: &str = "reserve.backupme";
/// Le manque de place n'efface jamais les versions les plus récentes.
pub const MIN_VERSIONS: usize = 5;
/// Le contrôle hebdomadaire relit une part du coffre : tout est relu en 12 semaines.
const CHECK_PARTS: u32 = 12;
const CHECK_EVERY_DAYS: i64 = 7;
/// Chaque mois, quelques fichiers pris au hasard sont récupérés pour vrai.
const TRY_EVERY_DAYS: i64 = 30;

/// Garde les clés des coffres. En pratique, le trousseau du système.
pub trait Secrets: Send + Sync {
    fn set(&self, id: &str, secret: &str) -> Result<(), String>;
    fn get(&self, id: &str) -> Option<String>;
    fn delete(&self, id: &str);
}

/// Erreur montrée à l'utilisateur, traduite par la fenêtre selon son code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum Error {
    InvalidName,
    InvalidPattern {
        pattern: String,
    },
    NameTaken,
    PasswordTooShort,
    NothingSelected,
    /// Les fichiers choisis n'existent plus ou leur disque est débranché.
    SourcesMissing,
    DestinationInUse,
    DestinationUnwritable {
        detail: String,
    },
    NotEnoughSpace {
        required: u64,
        free: u64,
    },
    /// La clé de cet ordinateur manque : il faut le mot de passe.
    KeyMissing,
    WrongPassword,
    VaultMissing,
    DiskFull,
    Cancelled,
    NotFound,
    InvalidSchedule,
    /// Un autre travail est en cours pour cette personne.
    Busy,
    /// Ce dossier réunit plusieurs sauvegardes.
    SeveralVaults {
        names: Vec<String>,
    },
    /// Serveur injoignable, ou connexion coupée.
    ServerUnreachable {
        detail: String,
    },
    /// La clé du serveur n'est plus celle que la personne a acceptée.
    ServerChanged {
        found: String,
    },
    /// Le serveur refuse le nom, le mot de passe ou la clé.
    ServerRefused,
    /// Le mot de passe convient, mais le serveur n'accepte aucune clé.
    ServerNoKeys,
    /// Aucun trousseau pour garder la clé qui ouvre le serveur.
    KeychainMissing,
    /// Une base, une machine virtuelle ou une commande n'a pas réussi.
    PreparationFailed {
        step: String,
        reason: Reason,
        detail: String,
    },
    /// Cette sauvegarde lance des programmes choisis par la personne : jamais
    /// avec les droits d'administrateur que demandent les fichiers ouverts.
    TooManyRights,
    /// Un service plus ancien effacerait ce réglage en écrivant le fichier.
    ServiceOutdated,
    /// Ce fichier n'est pas un export des réglages.
    InvalidSettings,
    /// Sauvegarde automatique remise à plus tard : batterie ou pause.
    Deferred,
    Other {
        detail: String,
    },
}

impl From<ResticError> for Error {
    fn from(e: ResticError) -> Self {
        match e {
            ResticError::WrongPassword => Error::WrongPassword,
            ResticError::RepositoryMissing => Error::VaultMissing,
            ResticError::DiskFull => Error::DiskFull,
            ResticError::Cancelled => Error::Cancelled,
            ResticError::Locked => Error::Busy,
            ResticError::Server(e) => e.into(),
            e => Error::Other {
                detail: e.to_string(),
            },
        }
    }
}

impl From<server::Error> for Error {
    fn from(e: server::Error) -> Self {
        match e {
            server::Error::Unreachable(detail) => Error::ServerUnreachable { detail },
            server::Error::Changed { found } => Error::ServerChanged { found },
            server::Error::Refused => Error::ServerRefused,
            server::Error::Missing => Error::VaultMissing,
            server::Error::Denied => Error::DestinationUnwritable {
                detail: "accès refusé par le serveur".into(),
            },
            server::Error::Full => Error::DiskFull,
            server::Error::Other(detail) => Error::Other { detail },
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        if plain::is_name_error(&e) {
            return Error::InvalidName;
        }
        disk_error(e).into()
    }
}

/// Forme de la sauvegarde sur sa destination.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// Coffre chiffré.
    #[default]
    Vault,
    /// Les mêmes fichiers et dossiers, sans chiffrement.
    Plain,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backup {
    pub id: String,
    pub name: String,
    pub selection: Selection,
    #[serde(default)]
    pub format: Format,
    /// Dossier choisi, qui contient le coffre et son mode d'emploi.
    pub folder: PathBuf,
    /// Serveur où se trouve ce dossier, sinon un disque.
    #[serde(default)]
    pub server: Option<Server>,
    /// Place du serveur à la dernière sauvegarde.
    #[serde(default)]
    pub room: Option<Room>,
    /// Dernières exécutions, la plus récente en premier.
    #[serde(default)]
    pub runs: Vec<Run>,
    #[serde(default)]
    pub options: Options,
    /// Dernier contrôle réussi du coffre.
    #[serde(default)]
    pub checked: Option<String>,
    #[serde(default)]
    pub check_part: u32,
    /// Le dernier contrôle a trouvé des données abîmées.
    #[serde(default)]
    pub damaged: bool,
    /// Dernier essai de restauration réussi.
    #[serde(default)]
    pub tried: Option<String>,
    /// Fichier que le dernier essai n'a pas pu relire. Il fait partie du suivant.
    #[serde(default)]
    pub unreadable: Option<String>,
    /// Fichiers de la dernière version. `None` quand le choix des fichiers vient
    /// de changer : la comparaison ne dirait rien.
    #[serde(default)]
    pub known_files: Option<u64>,
    /// Changement à expliquer. D'ici là, aucune ancienne version ne s'efface.
    #[serde(default)]
    pub suspect: Option<Suspect>,
    /// Autres endroits où la sauvegarde est copiée.
    #[serde(default)]
    pub copies: Vec<crate::copies::Copy>,
    /// À faire avant et après chaque sauvegarde.
    #[serde(default)]
    pub preparations: Vec<Preparation>,
    /// Réglages d'une version plus récente, gardés tels quels : le service et la
    /// fenêtre écrivent le même fichier et n'ont pas toujours la même version.
    #[serde(flatten)]
    pub later: serde_json::Map<String, serde_json::Value>,
}

impl Backup {
    pub fn last_success(&self) -> Option<&Run> {
        self.runs
            .iter()
            .find(|r| matches!(r.outcome, Outcome::Success | Outcome::Incomplete))
    }

    fn reserve_path(&self) -> PathBuf {
        self.folder.join(RESERVE_FILE)
    }

    /// Place de la destination. `None` si le disque est débranché, ou si le
    /// serveur ne l'a jamais dite.
    pub fn space(&self) -> Option<Space> {
        if self.server.is_some() {
            return self.room.map(|r| Space {
                free: r.free,
                total: r.total,
                reserved: 0,
            });
        }
        if !self.is_there() {
            return None;
        }
        Some(Space {
            free: fs4::available_space(&self.folder).ok()?,
            total: fs4::total_space(&self.folder).ok()?,
            reserved: fs::metadata(self.reserve_path()).map_or(0, |m| m.len()),
        })
    }

    /// Le disque de cette sauvegarde est branché.
    fn is_there(&self) -> bool {
        match self.format {
            Format::Vault => is_vault_folder(&self.vault_path()),
            Format::Plain => self.folder.join(plain::MARK).is_file(),
        }
    }

    /// Dépôt restic d'un coffre chiffré.
    pub fn vault_path(&self) -> PathBuf {
        match self.server {
            None => self.folder.join(VAULT_FOLDER),
            // `join` mettrait une barre inversée sous Windows.
            Some(_) => format!("{}/{VAULT_FOLDER}", self.folder.display()).into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub started: String,
    pub finished: String,
    pub outcome: Outcome,
    pub files: u64,
    pub bytes: u64,
    pub added: u64,
    pub problems: Problems,
    /// Raison d'un échec.
    #[serde(default)]
    pub error: Option<Error>,
    /// La sauvegarde a réussi, mais pas le ménage ou le contrôle du coffre.
    #[serde(default)]
    pub upkeep: Option<Error>,
    /// Ce qui devait repartir après la sauvegarde n'est pas reparti.
    #[serde(default)]
    pub after: Option<Error>,
    /// Lancée par l'horaire, et non à la main.
    #[serde(default)]
    pub scheduled: bool,
}

/// Changement trop grand pour passer sans question : un rançongiciel, ou un
/// dossier effacé par erreur.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suspect {
    /// Début de la sauvegarde qui l'a vu : les versions d'avant sont les bonnes.
    pub since: String,
    /// Fichiers modifiés ou disparus, sur `of`.
    pub lost: u64,
    pub of: u64,
}

/// Sous ce nombre de fichiers, tout changer est courant.
const SUSPECT_FROM: u64 = 50;

/// Combien des `before` fichiers ont changé ou disparu, si c'est au moins la
/// moitié. Renommer un dossier ou changer des permissions ne compte pas : rien
/// ne disparaît et aucun contenu n'est nouveau.
fn too_many_changes(before: u64, now: u64, c: Compared) -> Option<u64> {
    let gone = if c.partial {
        0
    } else {
        before.saturating_sub(now)
    };
    let other = before.saturating_sub(c.same).saturating_sub(gone);
    let lost = gone + other.min(c.fresh);
    (before >= SUSPECT_FROM && lost * 2 >= before).then_some(lost)
}

/// Façon de lancer une sauvegarde.
#[derive(Debug, Clone, Copy, Default)]
pub struct Launch<'a> {
    /// Exigé si la clé de cet ordinateur manque.
    pub password: Option<&'a str>,
    pub scheduled: bool,
    pub open_files: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Success,
    /// Une version existe, mais des fichiers y manquent.
    Incomplete,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewBackup {
    pub name: String,
    pub selection: Selection,
    #[serde(default)]
    pub format: Format,
    /// Dossier où ranger la sauvegarde. Un sous-dossier à son nom y est créé.
    pub destination: PathBuf,
    /// Serveur qui a ce dossier, déjà joint avec la clé de l'ordinateur.
    #[serde(default)]
    pub server: Option<Server>,
    #[serde(default)]
    pub options: Options,
}

/// Ce qu'il faut savoir d'une destination avant de la choisir.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Destination {
    pub folder: PathBuf,
    pub free: Option<u64>,
    pub total: Option<u64>,
    /// Une panne de ce disque emporterait les originaux et la sauvegarde.
    pub same_disk: bool,
    pub in_use: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct Settings {
    version: u32,
    backups: Vec<Backup>,
    #[serde(default)]
    preferences: Preferences,
}

pub struct Backups {
    dir: PathBuf,
    home: Option<PathBuf>,
    restic: Restic,
    secrets: Box<dyn Secrets>,
}

impl Backups {
    /// `dir` appartient à l'utilisateur connecté.
    pub fn new(
        dir: PathBuf,
        home: Option<PathBuf>,
        restic: Restic,
        secrets: Box<dyn Secrets>,
    ) -> Self {
        Self {
            dir,
            home,
            restic,
            secrets,
        }
    }

    fn lock_file(&self, name: &str) -> Result<File, Error> {
        fs::create_dir_all(&self.dir)?;
        Ok(File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join(name))?)
    }

    /// La fenêtre et le service écrivent dans les mêmes réglages. Le verrou
    /// tombe quand le résultat disparaît.
    fn lock(&self) -> Result<Lock, Error> {
        Ok(Lock::wait(self.lock_file("reglages.verrou")?)?)
    }

    /// Une seule sauvegarde à la fois, même entre la fenêtre et le service.
    pub(crate) fn lock_job(&self) -> Result<Lock, Error> {
        Lock::attempt(self.lock_file("travail.verrou")?)?.ok_or(Error::Busy)
    }

    fn read(&self) -> Result<Settings, Error> {
        match fs::read(self.dir.join("sauvegardes.json")) {
            // Un fichier illisible n'est jamais remplacé par une liste vide.
            Ok(b) => serde_json::from_slice(&b).map_err(|e| Error::Other {
                detail: e.to_string(),
            }),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Settings {
                version: 1,
                ..Settings::default()
            }),
            Err(e) => Err(e.into()),
        }
    }

    fn write(&self, s: &Settings) -> Result<(), Error> {
        fs::create_dir_all(&self.dir)?;
        let mut f = tempfile::NamedTempFile::new_in(&self.dir)?;
        let json = serde_json::to_vec_pretty(s).map_err(io::Error::from)?;
        f.write_all(&json)?;
        f.as_file().sync_all()?;
        f.persist(self.dir.join("sauvegardes.json"))
            .map_err(|e| e.error)?;
        Ok(())
    }

    pub(crate) fn change<T>(&self, id: &str, f: impl FnOnce(&mut Backup) -> T) -> Result<T, Error> {
        let _guard = self.lock()?;
        let mut s = self.read()?;
        let b = s
            .backups
            .iter_mut()
            .find(|b| b.id == id)
            .ok_or(Error::NotFound)?;
        let out = f(b);
        self.write(&s)?;
        Ok(out)
    }

    pub(crate) fn change_all(
        &self,
        f: impl FnOnce(&mut Vec<Backup>, &mut Preferences),
    ) -> Result<(), Error> {
        let _guard = self.lock()?;
        let mut s = self.read()?;
        f(&mut s.backups, &mut s.preferences);
        self.write(&s)
    }

    pub fn list(&self) -> Result<Vec<Backup>, Error> {
        Ok(self.read()?.backups)
    }

    pub fn preferences(&self) -> Result<Preferences, Error> {
        Ok(self.read()?.preferences)
    }

    pub fn set_preferences(&self, p: Preferences) -> Result<(), Error> {
        let _guard = self.lock()?;
        let mut s = self.read()?;
        let old = std::mem::replace(&mut s.preferences, p);
        self.write(&s)?;
        let new = s.preferences;
        if old == new {
            return Ok(());
        }
        let action = match (old.paused_until == new.paused_until, new.paused_until) {
            (true, _) => Action::Preferences,
            (false, Some(_)) => Action::PauseAll,
            (false, None) => Action::ResumeAll,
        };
        self.note(action, None);
        Ok(())
    }

    fn journal(&self) -> Journal {
        Journal::new(&self.dir)
    }

    /// Note une action réussie et instantanée.
    pub(crate) fn note(&self, action: Action, backup: Option<&Backup>) {
        let mut e = Entry::new(action, journal::now());
        if let Some(b) = backup {
            e = e.of(&b.id, &b.name);
        }
        e.state = State::Success;
        self.journal().done(e);
    }

    /// Exécute `f` et note son début, puis sa fin. `f` peut ajouter des détails.
    pub fn noted<T>(
        &self,
        entry: Entry,
        f: impl FnOnce(&mut Entry) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let mut going = self.journal().start(entry);
        let result = f(&mut going.entry);
        going.entry.conclude(&result);
        going.finish();
        result
    }

    /// Les dernières actions, la plus récente en premier. Les sauvegardes faites
    /// avant l'arrivée de l'historique viennent des réglages.
    pub fn history(&self) -> Result<Vec<Entry>, Error> {
        let older = self
            .list()?
            .iter()
            .flat_map(|b| b.runs.iter().map(move |r| (b, r)))
            .map(|(b, r)| {
                let mut e = Entry::new(Action::Backup, r.started.clone()).of(&b.id, &b.name);
                e.id = format!("{}-{}", b.id, r.started);
                e.finished = Some(r.finished.clone());
                e.scheduled = r.scheduled;
                describe(&mut e, r);
                e
            })
            .collect();
        Ok(self.journal().list(older, SHOWN)?)
    }

    /// Change l'horaire et la conservation.
    pub fn update_options(&self, id: &str, options: Options) -> Result<(), Error> {
        if !options.schedule.is_valid() {
            return Err(Error::InvalidSchedule);
        }
        let (old, b) = self.change(id, |b| {
            let old = std::mem::replace(&mut b.options, options);
            if options.reserve == 0 {
                drop_reserve(b);
            }
            (old, b.clone())
        })?;
        let paused = options.paused;
        if old == options {
            return Ok(());
        }
        let action = match (
            old == Options {
                paused: old.paused,
                ..options
            },
            paused,
        ) {
            (false, _) => Action::EditOptions,
            (true, true) => Action::Pause,
            (true, false) => Action::Resume,
        };
        self.note(action, Some(&b));
        Ok(())
    }

    /// Ajoute une préparation, après l'avoir essayée sans rien changer.
    pub fn add_preparation(&self, id: &str, p: Preparation) -> Result<(), Error> {
        if self.get(id)?.preparations.len() >= MAX_PREPARATIONS {
            return Err(Error::Other {
                detail: format!("{MAX_PREPARATIONS} au plus"),
            });
        }
        p.check()?;
        let b = self.change(id, |b| {
            b.preparations.push(p);
            b.clone()
        })?;
        self.note(Action::EditPreparations, Some(&b));
        Ok(())
    }

    pub fn remove_preparation(&self, id: &str, p: &Preparation) -> Result<(), Error> {
        let b = self.change(id, |b| {
            if let Some(i) = b.preparations.iter().position(|x| x == p) {
                b.preparations.remove(i);
            }
            b.clone()
        })?;
        self.note(Action::EditPreparations, Some(&b));
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<Backup, Error> {
        self.list()?
            .into_iter()
            .find(|b| b.id == id)
            .ok_or(Error::NotFound)
    }

    /// Dossier de la sauvegarde `id`, sur un disque ou sur un serveur.
    pub(crate) fn spot(
        &self,
        id: &str,
        server: &Option<Server>,
        folder: &Path,
    ) -> Result<Spot, Error> {
        let Some(s) = server else {
            return Ok(Spot::Disk(folder.to_owned()));
        };
        Self::on_server(s, &self.server_login(id)?, folder)
    }

    /// Sans clé dans le trousseau, le serveur refuserait cet ordinateur.
    fn server_login(&self, id: &str) -> Result<Login, Error> {
        let key = self.secrets.get(id).ok_or(Error::ServerRefused)?;
        Ok(Login::Computer(key))
    }

    fn on_server(server: &Server, login: &Login, folder: &Path) -> Result<Spot, Error> {
        let link = Link::open(server, login)?;
        Ok(Spot::Server(
            Arc::new(link),
            folder.to_string_lossy().into_owned(),
        ))
    }

    pub(crate) fn place(&self, b: &Backup) -> Result<Spot, Error> {
        self.spot(&b.id, &b.server, &b.folder)
    }

    /// Coffre d'une sauvegarde de la liste.
    fn vault_of(&self, b: &Backup, secret: String) -> Result<Vault, Error> {
        if b.format == Format::Plain {
            return Ok(self.plain_vault(self.place(b)?, true));
        }
        let remote = match &b.server {
            None => None,
            Some(s) => Some((s.clone(), self.server_login(&b.id)?)),
        };
        Ok(self.vault(b.vault_path(), secret, remote, true))
    }

    fn plain_vault(&self, spot: Spot, local: bool) -> Vault {
        let vault = self.vault(spot.path(), String::new(), None, local);
        Vault::of_plain(self.plain(spot), vault)
    }

    pub(crate) fn plain(&self, spot: Spot) -> Plain {
        Plain::new(spot, self.dir.join("travail"))
    }

    fn vault(
        &self,
        path: PathBuf,
        secret: String,
        remote: Option<(Server, Login)>,
        local: bool,
    ) -> Vault {
        let mut restic = self.restic.clone();
        restic.remote = remote;
        Vault::new(restic, path, secret, self.dir.join("travail"), local)
    }

    /// Sélection réelle : sans les dossiers temporaires, et jamais le coffre.
    fn effective(&self, selection: &Selection, folder: Option<&Path>) -> Selection {
        let mut s = selection.clone();
        if s.skip_temporary {
            for p in self.home.iter().flat_map(|h| temporary_folders(h)) {
                s.exclude_by_default(p);
            }
        }
        if let Some(f) = folder {
            // Une règle placée sous le coffre ne doit pas le rouvrir.
            s.rules.retain(|p, _| !p.starts_with(f));
            s.rules.insert(f.to_owned(), false);
        }
        s
    }

    pub fn measure(
        &self,
        selection: &Selection,
        cancel: &AtomicBool,
    ) -> Option<crate::selection::Size> {
        self.effective(selection, None).measure(None, cancel)
    }

    /// `server_password` ouvre le compte du serveur, s'il y en a un.
    pub fn destination(
        &self,
        new: &NewBackup,
        server_password: &str,
    ) -> Result<Destination, Error> {
        if let Some(s) = &new.server {
            let login = Login::Password(server_password.to_owned());
            let parent = Self::on_server(s, &login, &new.destination)?;
            let Spot::Server(link, path) = &parent else {
                return Err(Error::NotFound);
            };
            let path = link.resolve(path)?;
            let room = link.room_above(&path);
            let folder = Spot::Server(Arc::clone(link), path).join(&folder_name(&new.name)?);
            return Ok(Destination {
                free: room.map(|r| r.free),
                total: room.map(|r| r.total),
                same_disk: false,
                in_use: !folder.children()?.is_empty(),
                folder: folder.path(),
            });
        }
        let folder = disks::resolve(&new.destination).join(folder_name(&new.name)?);
        let disks = disks::list();
        let disk = disks::containing(&disks, &folder);
        let same_disk = disk.is_some_and(|d| {
            new.selection
                .sources()
                .iter()
                .any(|s| disks::containing(&disks, s).is_some_and(|o| o.mount == d.mount))
        });
        // Un dossier réseau n'est pas toujours dans la liste des disques.
        let there = folder.ancestors().find(|a| a.is_dir());
        let ask = |f: fn(&Path) -> io::Result<u64>| there.and_then(|t| f(t).ok());
        Ok(Destination {
            free: disk
                .map(|d| d.free)
                .or_else(|| ask(|p| fs4::available_space(p))),
            total: disk
                .map(|d| d.total)
                .or_else(|| ask(|p| fs4::total_space(p))),
            same_disk,
            in_use: !is_empty_or_absent(&folder),
            folder,
        })
    }

    /// Crée le coffre, avec trois clés : le mot de passe, la clé de récupération
    /// et une clé propre à cet ordinateur.
    pub fn create(
        &self,
        new: NewBackup,
        password: &str,
        recovery_key: &str,
        server_password: &str,
    ) -> Result<Backup, Error> {
        let name = new.name.trim().to_owned();
        check_selection(&new.selection)?;
        if !new.options.schedule.is_valid() {
            return Err(Error::InvalidSchedule);
        }
        let chest = new.format == Format::Vault;
        if chest && (password.chars().count() < MIN_PASSWORD || password.contains('\0')) {
            return Err(Error::PasswordTooShort);
        }
        if self.list()?.iter().any(|b| same_name(&b.name, &name)) {
            return Err(Error::NameTaken);
        }
        let place = self.destination(&new, server_password)?;
        if place.in_use {
            return Err(Error::DestinationInUse);
        }
        let backup = Backup {
            id: random_hex(16)?,
            name,
            selection: new.selection,
            format: new.format,
            folder: place.folder,
            server: new.server,
            room: place
                .free
                .zip(place.total)
                .map(|(free, total)| Room { free, total }),
            runs: Vec::new(),
            options: new.options,
            checked: None,
            check_part: 0,
            damaged: false,
            tried: None,
            unreadable: None,
            known_files: None,
            suspect: None,
            copies: Vec::new(),
            preparations: Vec::new(),
            later: serde_json::Map::new(),
        };
        let entry = Entry::new(Action::Create, journal::now()).of(&backup.id, &backup.name);
        self.noted(entry, |_| {
            if let Some(s) = &backup.server {
                self.introduce(&backup.id, s, server_password)?;
            }
            let spot = match self.place(&backup) {
                Ok(s) => s,
                Err(e) => {
                    self.part_from(&backup.id, &backup.server);
                    self.secrets.delete(&backup.id);
                    return Err(e);
                }
            };
            let made = spot
                .create_folder()
                .map_err(unwritable)
                .and_then(|()| self.fill_vault(&backup, &spot, password, recovery_key))
                .and_then(|()| {
                    let _guard = self.lock()?;
                    let mut s = self.read()?;
                    s.backups.push(backup.clone());
                    self.write(&s)
                });
            if made.is_err() {
                // Ce dossier était vide : tout son contenu vient d'être créé ici.
                let _ = spot.remove_folder();
                self.part_from(&backup.id, &backup.server);
                self.secrets.delete(&backup.id);
            }
            made
        })?;
        Ok(backup)
    }

    /// Fait connaître la clé de cet ordinateur au serveur, avec le mot de passe
    /// du compte. Celui-ci n'est gardé nulle part.
    pub(crate) fn introduce(
        &self,
        id: &str,
        server: &Server,
        server_password: &str,
    ) -> Result<(), Error> {
        let known = self.secrets.get(id);
        let new = known.is_none();
        let key = known.map_or_else(new_computer_key, Ok)?;
        let link = Link::open(server, &Login::Password(server_password.to_owned()))?;
        if new {
            // Sans trousseau, cet ordinateur ne pourrait plus joindre le serveur.
            self.secrets
                .set(id, &key)
                .map_err(|_| Error::KeychainMissing)?;
        }
        let result = link
            .authorize(&key)
            .map_err(Error::from)
            // Certains serveurs acceptent un mot de passe, mais aucune clé.
            .and_then(
                |()| match Link::open(server, &Login::Computer(key.clone())) {
                    Err(server::Error::Refused) => Err(Error::ServerNoKeys),
                    other => other.map(drop).map_err(Error::from),
                },
            );
        if result.is_err() && new {
            let _ = link.revoke(&key);
            self.secrets.delete(id);
        }
        result
    }

    /// Retire la clé de cet ordinateur du serveur, s'il répond.
    pub(crate) fn part_from(&self, id: &str, server: &Option<Server>) {
        if let (Some(s), Some(key)) = (server, self.secrets.get(id)) {
            if let Ok(link) = Link::open(s, &Login::Computer(key.clone())) {
                let _ = link.revoke(&key);
            }
        }
    }

    /// Rétablit l'accès à un serveur qui a changé de clé ou d'adresse, ou qui
    /// refuse cet ordinateur. `copy` désigne un endroit de copie, sinon le coffre.
    pub fn reconnect(
        &self,
        id: &str,
        copy: Option<&str>,
        server: Server,
        server_password: &str,
    ) -> Result<(), Error> {
        let b = self.get(id)?;
        let folder = match copy {
            None => Some(&b.folder),
            Some(c) => b.copies.iter().find(|x| x.id == c).map(|c| &c.folder),
        };
        let folder = folder.ok_or(Error::NotFound)?;
        let login = Login::Password(server_password.to_owned());
        // Avant de changer quoi que ce soit : c'est bien là que sont les données.
        if !Self::on_server(&server, &login, folder)?.exists()? {
            return Err(Error::VaultMissing);
        }
        self.introduce(id, &server, server_password)?;
        self.change(id, |b| match copy {
            None => b.server = Some(server),
            Some(id) => {
                if let Some(c) = b.copies.iter_mut().find(|c| c.id == id) {
                    c.server = Some(server);
                    c.error = None;
                }
            }
        })
    }

    fn fill_vault(
        &self,
        b: &Backup,
        spot: &Spot,
        password: &str,
        recovery_key: &str,
    ) -> Result<(), Error> {
        if b.format == Format::Plain {
            plain::init(spot, self.home.as_deref())?;
            spot.join("LISEZ-MOI.txt").write(PLAIN_README.as_bytes())?;
            // Rien à déchiffrer, mais un serveur pourra la demander.
            if self.secrets.get(&b.id).is_none() {
                let _ = self.secrets.set(&b.id, &new_computer_key()?);
            }
            return Ok(());
        }
        let vault = self.vault_of(b, password.to_owned())?;
        vault.init()?;
        vault.add_key(recovery_key, "recuperation")?;
        spot.join("LISEZ-MOI.txt").write(README.as_bytes())?;
        self.remember(b, &vault)
    }

    /// Donne au coffre une clé gardée par le trousseau. Sans trousseau, le mot
    /// de passe sera demandé à chaque lancement.
    fn remember(&self, b: &Backup, vault: &Vault) -> Result<(), Error> {
        // La clé que les serveurs connaissent déjà reste la même.
        let servers = b.server.is_some() || b.copies.iter().any(|c| c.server.is_some());
        let known = self.secrets.get(&b.id).filter(|_| servers);
        let kept = known.is_some();
        let key = known.map_or_else(new_computer_key, Ok)?;
        if self.secrets.set(&b.id, &key).is_ok() {
            if let Err(e) = vault.add_key(&key, "ordinateur") {
                if !kept {
                    self.secrets.delete(&b.id);
                }
                return Err(e.into());
            }
        }
        Ok(())
    }

    /// Change les fichiers choisis. Les versions existantes restent intactes.
    pub fn update_selection(&self, id: &str, selection: Selection) -> Result<(), Error> {
        check_selection(&selection)?;
        let b = self.change(id, |b| {
            b.selection = selection;
            b.known_files = None;
            b.clone()
        })?;
        self.note(Action::EditFiles, Some(&b));
        Ok(())
    }

    /// Retire la sauvegarde de la liste. Le coffre reste sur son disque.
    pub fn forget(&self, id: &str, password: &str) -> Result<(), Error> {
        match self.unlock(id, password) {
            // Un coffre perdu ne peut plus vérifier de mot de passe.
            Ok(_)
            | Err(
                Error::VaultMissing
                | Error::ServerUnreachable { .. }
                | Error::ServerChanged { .. }
                | Error::ServerRefused,
            ) => {}
            Err(e) => return Err(e),
        }
        let _guard = self.lock()?;
        let mut s = self.read()?;
        let gone = s.backups.iter().position(|b| b.id == id);
        let gone = gone.map(|i| s.backups.remove(i));
        self.write(&s)?;
        if let Some(b) = &gone {
            self.part_from(id, &b.server);
            for c in &b.copies {
                self.part_from(id, &c.server);
            }
        }
        self.secrets.delete(id);
        self.note(Action::Remove, gone.as_ref());
        Ok(())
    }

    /// Coffre ouvert par cet ordinateur, pour parcourir les versions.
    pub fn known_vault(&self, id: &str) -> Result<Vault, Error> {
        let b = self.get(id)?;
        let secret = match b.format {
            Format::Plain => String::new(),
            Format::Vault => self.secrets.get(id).ok_or(Error::KeyMissing)?,
        };
        self.vault_of(&b, secret)
    }

    /// Dossier des réglages de cette personne.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Redonne une clé à cet ordinateur si la sienne manque ou n'ouvre plus le
    /// coffre, ouvert ici avec le mot de passe.
    pub fn renew_key(&self, id: &str, vault: &Vault) -> Result<(), Error> {
        match self.known_vault(id).and_then(|v| Ok(v.versions()?)) {
            Err(Error::KeyMissing | Error::WrongPassword) => self.remember(&self.get(id)?, vault),
            other => other.map(|_| ()),
        }
    }

    /// Clé de cet ordinateur, à confier au service. Des copies lisibles sur un
    /// disque n'en ont pas besoin, mais le service en demande toujours une.
    pub fn computer_key(&self, b: &Backup) -> Option<String> {
        let free = b.format == Format::Plain && b.server.is_none();
        self.secrets
            .get(&b.id)
            .or_else(|| free.then(|| "aucune".to_owned()))
    }

    /// Coffre ouvert avec le mot de passe ou la clé de récupération.
    pub fn unlock(&self, id: &str, typed: &str) -> Result<Vault, Error> {
        let b = self.get(id)?;
        if b.server.is_none() && !b.is_there() {
            return Err(Error::VaultMissing);
        }
        if b.format == Format::Plain {
            return self.vault_of(&b, String::new());
        }
        if typed.is_empty() || typed.contains('\0') {
            return Err(Error::WrongPassword);
        }
        Ok(self.vault_of(&b, String::new())?.unlock(typed)?)
    }

    /// Ouvre un coffre qui n'est pas dans la liste, par exemple celui d'un
    /// ordinateur perdu. `server` vient avec le mot de passe de son compte.
    pub fn open_folder(
        &self,
        folder: &Path,
        server: Option<(Server, String)>,
        typed: &str,
    ) -> Result<Vault, Error> {
        let remote = server.map(|(s, p)| (s, Login::Password(p)));
        let at = match &remote {
            None => Spot::Disk(folder.to_owned()),
            Some((s, login)) => {
                let Spot::Server(link, path) = Self::on_server(s, login, folder)? else {
                    return Err(Error::NotFound);
                };
                let path = link.resolve(&path)?;
                Spot::Server(link, path)
            }
        };
        let chosen = if is_vault(&at)? || holds_vault(&at)? {
            at
        } else {
            // Un dossier au-dessus : souvent celui qui réunit les sauvegardes.
            let mut inside = Vec::new();
            for c in at.children()?.into_iter().filter(|c| c.folder) {
                if is_vault(&at.join(&c.name))? {
                    inside.push(c.name);
                }
            }
            inside.sort();
            match &inside[..] {
                [] => return Err(Error::VaultMissing),
                [one] => at.join(one),
                _ => return Err(Error::SeveralVaults { names: inside }),
            }
        };
        if chosen.join(plain::MARK).exists()? {
            return Ok(self.plain_vault(chosen, false));
        }
        if typed.is_empty() || typed.contains('\0') {
            return Err(Error::WrongPassword);
        }
        let path = match holds_vault(&chosen)? {
            true => chosen.path(),
            false => chosen.join(VAULT_FOLDER).path(),
        };
        Ok(self
            .vault(path, String::new(), remote, false)
            .unlock(typed)?)
    }

    /// Lance une sauvegarde et note son résultat, réussi ou non.
    pub fn run(
        &self,
        id: &str,
        launch: Launch,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<Run, Error> {
        let mut b = self.get(id)?;
        if launch.open_files && !b.preparations.is_empty() {
            return Err(Error::TooManyRights);
        }
        let prefs = self.preferences()?;
        let started = jiff::Timestamp::now();
        if launch.scheduled {
            let paused = b.options.paused || prefs.paused_until.is_some_and(|t| t > started);
            if paused || (prefs.wait_on_battery && power::on_battery()) {
                return Err(Error::Deferred);
            }
        }
        let _job = self.lock_job()?;
        let mut entry = Entry::new(Action::Backup, started.to_string()).of(&b.id, &b.name);
        entry.scheduled = launch.scheduled;
        let mut going = self.journal().start(entry);
        let mut after = None;
        let result = self.run_now(&b, &prefs, launch, cancel, on_progress, &mut after);
        // Rien n'a commencé : la fenêtre demande le mot de passe.
        if let Err(e @ (Error::KeyMissing | Error::WrongPassword)) = &result {
            if !launch.scheduled {
                going.forget();
                return Err(e.clone());
            }
        }
        let mut run = Run {
            started: started.to_string(),
            finished: jiff::Timestamp::now().to_string(),
            outcome: Outcome::Failed,
            files: 0,
            bytes: 0,
            added: 0,
            problems: Problems::default(),
            error: None,
            upkeep: None,
            after,
            scheduled: launch.scheduled,
        };
        let mut compared = None;
        let vault = match result {
            Ok((r, vault, spot)) => {
                run.outcome = if r.problems.count == 0 {
                    Outcome::Success
                } else {
                    Outcome::Incomplete
                };
                (run.files, run.bytes, run.added) = (r.files, r.bytes, r.added);
                run.problems = r.problems;
                compared = Some(r.compared);
                Some((vault, spot))
            }
            Err(Error::Cancelled) => {
                run.outcome = Outcome::Cancelled;
                None
            }
            Err(e) => {
                run.error = Some(e);
                None
            }
        };
        // Noté avant le ménage, qui peut être long ou interrompu.
        describe(&mut going.entry, &run);
        going.finish();
        self.record(id, &run)?;
        if let Some(c) = compared {
            b.suspect = self.compare(&b, &run, c)?;
        }
        if let Some((vault, spot)) = vault {
            if let Err(e) = self.upkeep(&b, &vault, &run, cancel) {
                if e != Error::Cancelled {
                    run.upkeep = Some(e);
                    self.record(id, &run)?;
                }
            }
            if b.server.is_some() {
                let room = spot.room();
                self.change(id, |b| b.room = room)?;
            }
            // Après le ménage, pour ne pas copier ce qui vient d'être effacé.
            if let Err(e) = self.update_copies(id, cancel) {
                if e != Error::Cancelled {
                    return Err(e);
                }
            }
        }
        fill_reserve(&b);
        match (run.outcome, &run.error) {
            (Outcome::Cancelled, _) => Err(Error::Cancelled),
            (_, Some(e)) => Err(e.clone()),
            _ => Ok(run),
        }
    }

    /// Note un changement suspect. Le premier reste : il dit depuis quand.
    fn compare(&self, b: &Backup, run: &Run, c: Compared) -> Result<Option<Suspect>, Error> {
        self.change(&b.id, |now| {
            // Choix modifié pendant la sauvegarde : la suivante repart à neuf.
            if now.selection == b.selection {
                let lost = now
                    .known_files
                    .and_then(|before| Some((before, too_many_changes(before, run.files, c)?)));
                if let (None, Some((of, lost))) = (&now.suspect, lost) {
                    now.suspect = Some(Suspect {
                        since: run.started.clone(),
                        lost,
                        of,
                    });
                }
                now.known_files = Some(run.files);
            }
            now.suspect.clone()
        })
    }

    /// La personne reconnaît le changement : le ménage reprend.
    pub fn accept_changes(&self, id: &str) -> Result<(), Error> {
        self.change(id, |b| b.suspect = None)
    }

    fn record(&self, id: &str, run: &Run) -> Result<(), Error> {
        self.change(id, |b| {
            // Le même essai mis à jour, ou le même échec répété le même jour :
            // une seule ligne, pour ne pas pousser les réussites hors de la liste.
            let day = |r: &Run| r.started.get(..10).map(str::to_owned);
            let same = b.runs.first().is_some_and(|r| {
                r.started == run.started
                    || (run.scheduled
                        && r.scheduled
                        && run.outcome == Outcome::Failed
                        && r.outcome == Outcome::Failed
                        && r.error == run.error
                        && day(r) == day(run))
            });
            if same {
                b.runs.remove(0);
            }
            b.runs.insert(0, run.clone());
            b.runs.truncate(HISTORY);
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn run_now(
        &self,
        b: &Backup,
        prefs: &Preferences,
        launch: Launch,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
        after: &mut Option<Error>,
    ) -> Result<(crate::restic::BackupReport, Vault, Spot), Error> {
        let spot = self.place(b)?;
        if !is_vault(&spot)? {
            return Err(Error::VaultMissing);
        }
        let mut vault = match launch.password {
            Some(p) if b.format == Format::Vault => {
                let v = self.unlock(&b.id, p)?;
                if b.server.is_some() {
                    self.renew_key(&b.id, &v)?;
                } else if self.secrets.get(&b.id).is_none() {
                    self.remember(b, &v)?;
                }
                v
            }
            _ => self.known_vault(&b.id)?,
        };
        vault.tune(prefs.speed, prefs.limit, launch.open_files);
        if b.preparations.is_empty() {
            let report = self.back_up(b, &spot, &vault, &b.selection, cancel, on_progress)?;
            return Ok((report, vault, spot));
        }
        // La destination répond : ce n'est qu'ici qu'on arrête quelque chose.
        let root = self.home.as_deref().unwrap_or(&self.dir);
        let mark = self.dir.join("travail").join(format!("{}.exports", b.id));
        let mut prepared = Prepared::new(root, &b.name, mark)?;
        let mut last = Progress::default();
        let result = prepared.before(&b.preparations, cancel).and_then(|()| {
            let mut selection = b.selection.clone();
            prepared.add_to(&mut selection)?;
            self.back_up(b, &spot, &vault, &selection, cancel, &mut |p| {
                last = p;
                on_progress(p);
            })
        });
        on_progress(Progress {
            percent_done: 1.0,
            closing: true,
            ..Progress::default()
        });
        *after = prepared.finish();
        // Le ménage qui suit peut de nouveau être arrêté.
        on_progress(last);
        Ok((result?, vault, spot))
    }

    /// Copie ce qui est coché vers la destination.
    fn back_up(
        &self,
        b: &Backup,
        spot: &Spot,
        vault: &Vault,
        selection: &Selection,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<crate::restic::BackupReport, Error> {
        let selection = self.effective(selection, b.server.is_none().then_some(&b.folder));
        let mut plan = selection.plan().map_err(|p| Error::Other {
            detail: p.display().to_string(),
        })?;
        let mut missing = Problems::default();
        plan.sources.retain(|s| {
            let there = fs::symlink_metadata(s).is_ok();
            if !there {
                missing.add(s.display().to_string());
            }
            there
        });
        if plan.sources.is_empty() {
            return Err(Error::SourcesMissing);
        }
        // La place réservée sert justement à cette sauvegarde.
        drop_reserve(b);
        if let Some(p) = vault.plain().cloned() {
            return self.run_plain(b, spot, vault, p, &selection, cancel, on_progress);
        }
        let required = needed(b, spot, &selection, cancel)?;
        self.ensure_room(b, spot, vault, required, cancel)?;
        let mut attempt = || {
            let mut work = |flag: &AtomicBool| Ok(vault.backup(&plan, flag, on_progress)?);
            match spot {
                Spot::Disk(p) => watching(p, cancel, work),
                Spot::Server(..) => work(cancel),
            }
        };
        let mut report = match attempt() {
            Err(Error::DiskFull) if b.options.when_full == WhenFull::MakeRoom => {
                let least = spot.room().map_or(0, |r| margin(r.total));
                self.ensure_room(b, spot, vault, required.max(least), cancel)?;
                attempt()?
            }
            other => other?,
        };
        report.compared.partial = missing.count > 0;
        report.problems.merge(missing);
        Ok(report)
    }

    #[allow(clippy::too_many_arguments)]
    fn run_plain(
        &self,
        b: &Backup,
        spot: &Spot,
        vault: &Vault,
        mut plain: Plain,
        selection: &Selection,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(Progress),
    ) -> Result<crate::restic::BackupReport, Error> {
        if let (Spot::Disk(p), Some(home)) = (spot, &self.home) {
            let clouds = disks::clouds(home, &disks::list());
            plain.cloud = clouds.iter().any(|c| p.starts_with(&c.path));
        }
        let mut attempt = |least: u64| {
            let job = plain.prepare(selection, cancel)?;
            self.ensure_room(b, spot, vault, job.required.max(least), cancel)?;
            // Le ménage a pu effacer des versions.
            let job = plain.refresh(job)?;
            let work = |flag: &AtomicBool| plain.backup(job, flag, on_progress);
            match spot {
                Spot::Disk(p) => watching(p, cancel, work),
                Spot::Server(..) => work(cancel),
            }
        };
        let done = match attempt(0) {
            Err(Error::DiskFull) if b.options.when_full == WhenFull::MakeRoom => {
                attempt(spot.room().map_or(0, |r| margin(r.total)))?
            }
            other => other?,
        };
        Ok(crate::restic::BackupReport {
            snapshot_id: done.id,
            files: done.files,
            bytes: done.bytes,
            added: done.added,
            problems: done.problems,
            compared: done.compared,
        })
    }

    /// Vérifie la place, et efface de vieilles versions si l'utilisateur l'a permis.
    fn ensure_room(
        &self,
        b: &Backup,
        spot: &Spot,
        vault: &Vault,
        required: u64,
        cancel: &AtomicBool,
    ) -> Result<(), Error> {
        let mut removed = 0;
        let result = self.free_room(b, spot, vault, required, cancel, &mut removed);
        if removed > 0 {
            let mut e = Entry::new(Action::Clean, journal::now()).of(&b.id, &b.name);
            (e.removed, e.state) = (removed, State::Success);
            self.journal().done(e);
        }
        result
    }

    fn free_room(
        &self,
        b: &Backup,
        spot: &Spot,
        vault: &Vault,
        required: u64,
        cancel: &AtomicBool,
        removed: &mut u64,
    ) -> Result<(), Error> {
        loop {
            // Une place inconnue ne bloque pas : la surveillance continue pendant la copie.
            let Some(Room { free, total }) = spot.room() else {
                return Ok(());
            };
            let required = required.saturating_add(margin(total));
            if required <= free {
                return Ok(());
            }
            let missing = Error::NotEnoughSpace { required, free };
            // `MIN_VERSIONS` protège aussi la sauvegarde qui découvre le changement.
            if b.options.when_full != WhenFull::MakeRoom || b.suspect.is_some() {
                return Err(missing);
            }
            let mine = own_versions(vault)?;
            if mine.len() <= MIN_VERSIONS {
                return Err(missing);
            }
            if let Some(oldest) = mine.last() {
                vault.forget_one(&oldest.id, cancel)?;
                *removed += 1;
            }
        }
    }

    /// Efface les versions que `keep` ne garde pas. Un ménage sans rien à
    /// effacer ne laisse pas de trace.
    fn clean(
        &self,
        b: &Backup,
        vault: &Vault,
        keep: Keep,
        cancel: &AtomicBool,
    ) -> Result<(), Error> {
        let before = vault.versions()?;
        let Some(last) = before.first() else {
            return Ok(());
        };
        let mut e = Entry::new(Action::Clean, journal::now()).of(&b.id, &b.name);
        let result = vault
            .forget(&last.hostname, keep, cancel)
            .and_then(|()| vault.versions())
            .map_err(Error::from);
        if let Ok(after) = &result {
            e.removed = before.len().saturating_sub(after.len()) as u64;
        }
        if result.is_err() || e.removed > 0 {
            e.conclude(&result);
            self.journal().done(e);
        }
        result.map(drop)
    }

    /// Ménage des anciennes versions et contrôle périodique du coffre.
    fn upkeep(
        &self,
        b: &Backup,
        vault: &Vault,
        run: &Run,
        cancel: &AtomicBool,
    ) -> Result<(), Error> {
        // Une version incomplète ne remplace jamais la précédente.
        let unsure = b.options.keep == Keep::Last && run.outcome != Outcome::Success;
        let cleaned = if b.options.keep != Keep::All && !unsure && b.suspect.is_none() {
            self.clean(b, vault, b.options.keep, cancel)
        } else {
            Ok(())
        };
        if cleaned == Err(Error::Cancelled) {
            return cleaned;
        }
        // Un ménage impossible vient souvent d'un coffre abîmé : le contrôle
        // doit se faire quand même.
        if b.damaged || !within(&b.checked, CHECK_EVERY_DAYS) {
            self.check(b, vault, cancel)?;
        }
        if b.unreadable.is_some() || !within(&b.tried, TRY_EVERY_DAYS) {
            self.try_restoring(b, vault, cancel)?;
        }
        cleaned
    }

    /// Relit une part du coffre.
    fn check(&self, b: &Backup, vault: &Vault, cancel: &AtomicBool) -> Result<(), Error> {
        let part = b.check_part % CHECK_PARTS + 1;
        let entry = Entry::new(Action::Check, journal::now()).of(&b.id, &b.name);
        let mut going = self.journal().start(entry);
        let result = vault.check_part(part, CHECK_PARTS, cancel);
        let damaged = matches!(result, Err(ResticError::Failed { .. })) && self.is_reachable(b);
        let result = result.map_err(Error::from);
        going.entry.conclude(&result);
        going.finish();
        if damaged {
            return self.change(&b.id, |b| b.damaged = true);
        }
        result?;
        self.change(&b.id, |b| {
            b.checked = Some(journal::now());
            // Après un échec, la même part est relue : elle vient de réussir.
            b.damaged = false;
            b.check_part = part;
        })
    }

    /// Récupère quelques fichiers de la dernière version, sans les écrire.
    fn try_restoring(&self, b: &Backup, vault: &Vault, cancel: &AtomicBool) -> Result<(), Error> {
        let Some(last) = own_versions(vault)?.into_iter().next() else {
            return Ok(());
        };
        let entry = Entry::new(Action::Trial, journal::now()).of(&b.id, &b.name);
        let mut going = self.journal().start(entry);
        going.entry.version = Some(last.time.clone());
        let result = vault.try_restoring(&last, b.unreadable.as_deref(), cancel);
        let result = match result {
            // Rien d'assez petit à essayer : pas un essai réussi.
            Ok(t) if t.files == 0 && t.bad.is_none() => {
                going.forget();
                return self.change(&b.id, |b| b.unreadable = None);
            }
            r => r.map_err(Error::from),
        };
        let bad = match &result {
            Ok(t) => t.bad.clone().filter(|_| self.is_reachable(b)),
            Err(_) => None,
        };
        let shown = result.and_then(|t| match t.bad {
            None => Ok(t.files),
            Some((_, detail)) => Err(Error::Other { detail }),
        });
        going.entry.files = *shown.as_ref().unwrap_or(&0);
        going.entry.conclude(&shown);
        going.finish();
        if let Some((path, _)) = bad {
            return self.change(&b.id, |b| b.unreadable = Some(path));
        }
        shown?;
        self.change(&b.id, |b| {
            b.tried = Some(journal::now());
            b.unreadable = None;
        })
    }

    /// Un disque débranché pendant un contrôle n'est pas un coffre abîmé.
    fn is_reachable(&self, b: &Backup) -> bool {
        self.place(b).and_then(|s| is_vault(&s)) == Ok(true)
    }
}

/// `date` est connue et n'a pas encore `days` jours.
fn within(date: &Option<String>, days: i64) -> bool {
    date.as_ref()
        .and_then(|t| t.parse::<jiff::Timestamp>().ok())
        .is_some_and(|t| jiff::Timestamp::now().duration_since(t).as_hours() < days * 24)
}

/// Résultat d'une sauvegarde, tel que l'historique le montre.
fn describe(e: &mut Entry, r: &Run) {
    (e.files, e.added, e.missing) = (r.files, r.added, r.problems.count);
    e.conclude(&match r.outcome {
        Outcome::Success | Outcome::Incomplete => Ok(()),
        Outcome::Cancelled => Err(Error::Cancelled),
        Outcome::Failed => Err(r.error.clone().unwrap_or(Error::Other {
            detail: String::new(),
        })),
    });
}

/// Versions faites par cet ordinateur, de la plus récente à la plus ancienne.
fn own_versions(vault: &Vault) -> Result<Vec<Snapshot>, Error> {
    let mut all = vault.versions()?;
    let host = all.first().map(|v| v.hostname.clone());
    all.retain(|v| Some(&v.hostname) == host.as_ref());
    Ok(all)
}

/// Place à toujours laisser libre : 1 % du disque, 500 Mo au plus.
pub(crate) fn margin(total: u64) -> u64 {
    (total / 100).min(500_000_000)
}

fn floor(folder: &Path) -> u64 {
    fs4::total_space(folder).map_or(0, margin)
}

fn drop_reserve(b: &Backup) {
    if b.server.is_none() {
        let _ = fs::remove_file(b.reserve_path());
    }
}

pub(crate) fn unwritable(e: Error) -> Error {
    match e {
        Error::Other { detail } => Error::DestinationUnwritable { detail },
        e => e,
    }
}

fn new_computer_key() -> Result<String, Error> {
    random_hex(32)
}

/// Remet de côté la place demandée, sans remplir le disque. `Space::reserved`
/// montre ce qui a vraiment pu être réservé.
fn fill_reserve(b: &Backup) {
    if b.server.is_some() {
        return;
    }
    let Ok(free) = fs4::available_space(&b.folder) else {
        return;
    };
    let size = b.options.reserve.min(free.saturating_sub(floor(&b.folder)));
    if size == 0 || !b.is_there() {
        return;
    }
    let path = b.reserve_path();
    let made = File::create(&path).and_then(|f| fs4::FileExt::allocate(&f, size));
    if made.is_err() {
        let _ = fs::remove_file(&path);
    }
}

/// Exécute `f` et l'arrête si le disque se remplit, par exemple à cause d'un
/// autre programme.
fn watching<T>(
    folder: &Path,
    cancel: &AtomicBool,
    f: impl FnOnce(&AtomicBool) -> Result<T, Error>,
) -> Result<T, Error> {
    let (stop, full, done) = (
        AtomicBool::new(false),
        AtomicBool::new(false),
        AtomicBool::new(false),
    );
    let limit = floor(folder) / 2;
    thread::scope(|s| {
        s.spawn(|| {
            let mut checked = Instant::now();
            while !done.load(Ordering::Relaxed) {
                if cancel.load(Ordering::Relaxed) {
                    stop.store(true, Ordering::Relaxed);
                }
                if checked.elapsed() > Duration::from_secs(2) {
                    checked = Instant::now();
                    if fs4::available_space(folder).is_ok_and(|free| free < limit) {
                        full.store(true, Ordering::Relaxed);
                        stop.store(true, Ordering::Relaxed);
                    }
                }
                thread::sleep(Duration::from_millis(100));
            }
        });
        let result = f(&stop);
        done.store(true, Ordering::Relaxed);
        match result {
            Err(Error::Cancelled) if full.load(Ordering::Relaxed) => Err(Error::DiskFull),
            r => r,
        }
    })
}

/// Place requise au plus, avant compression.
fn needed(
    b: &Backup,
    spot: &Spot,
    selection: &Selection,
    cancel: &AtomicBool,
) -> Result<u64, Error> {
    let last = b
        .last_success()
        .and_then(|r| r.started.parse::<jiff::Timestamp>().ok());
    let since = last.and_then(|t| std::time::SystemTime::try_from(t).ok());
    let size = selection.measure(since, cancel).ok_or(Error::Cancelled)?;
    Ok(if last.is_some() {
        size.newer_bytes
    } else {
        // Une première copie interrompue reprend ce qui est déjà rangé.
        let there = match spot {
            Spot::Disk(_) => folder_size(&b.vault_path(), cancel),
            Spot::Server(..) => {
                let data = spot.join(VAULT_FOLDER).join("data");
                data.files()?.values().sum()
            }
        };
        size.bytes.saturating_sub(there)
    })
}

fn folder_size(path: &Path, cancel: &AtomicBool) -> u64 {
    Selection {
        rules: [(path.to_owned(), true)].into(),
        ..Selection::default()
    }
    .measure(None, cancel)
    .map_or(0, |s| s.bytes)
}

pub(crate) fn check_selection(s: &Selection) -> Result<(), Error> {
    if let Some(p) = s.skip_names.iter().find(|p| !valid_name_pattern(p)) {
        return Err(Error::InvalidPattern { pattern: p.clone() });
    }
    let plan = s.plan().map_err(|p| Error::Other {
        detail: p.display().to_string(),
    })?;
    if plan.sources.is_empty() || plan.sources.iter().any(|p| !p.is_absolute()) {
        return Err(Error::NothingSelected);
    }
    Ok(())
}

pub(crate) fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn holds_vault(at: &Spot) -> Result<bool, Error> {
    Ok(at.join("config").exists()? && at.join("keys").exists()?)
}

/// Le dossier d'une sauvegarde contient bien un coffre, ou des copies lisibles.
pub(crate) fn is_vault(folder: &Spot) -> Result<bool, Error> {
    Ok(folder.join(plain::MARK).exists()? || holds_vault(&folder.join(VAULT_FOLDER))?)
}

fn is_vault_folder(path: &Path) -> bool {
    path.join("config").is_file() && path.join("keys").is_dir()
}

fn is_empty_or_absent(path: &Path) -> bool {
    match fs::read_dir(path) {
        Ok(mut d) => d.next().is_none(),
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    }
}

/// Nom de dossier accepté par tous les systèmes, pour qu'un disque passe de
/// l'un à l'autre.
pub(crate) fn folder_name(name: &str) -> Result<String, Error> {
    let clean: String = name
        .trim()
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .take(80)
        .collect();
    let clean = clean.trim_end_matches(['.', ' ']);
    let stem = clean.split('.').next().unwrap_or("").to_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    if clean.is_empty() {
        return Err(Error::InvalidName);
    }
    Ok(if reserved {
        format!("{clean}_")
    } else {
        clean.to_owned()
    })
}

pub(crate) fn random_hex(bytes: usize) -> Result<String, Error> {
    let mut b = vec![0u8; bytes];
    getrandom::fill(&mut b).map_err(|e| Error::Other {
        detail: e.to_string(),
    })?;
    Ok(b.iter().map(|b| format!("{b:02x}")).collect())
}

pub(crate) const README: &str = "\
BackupMe
========

FR
Ce dossier contient une sauvegarde chiffrée. Ne modifiez rien dans « coffre ».
Pour récupérer vos fichiers, même sur un autre ordinateur : ouvrez BackupMe,
choisissez Restaurer, puis « Ouvrir une autre sauvegarde », et indiquez ce
dossier. Il faut le mot de passe ou la clé de récupération.
Sans BackupMe, le programme libre restic ouvre aussi « coffre » :
    restic -r coffre restore latest --target restauration
La clé de récupération se tape alors en majuscules, avec ses tirets.

EN
This folder holds an encrypted backup. Do not change anything in \"coffre\".
To get your files back, even on another computer: open BackupMe, choose
Restore, then \"Open another backup\", and select this folder. You need the
password or the recovery key.
Without BackupMe, the free program restic also opens \"coffre\":
    restic -r coffre restore latest --target restored
Type the recovery key in capital letters, with its dashes.
";

pub(crate) const PLAIN_README: &str = "\
BackupMe
========

FR
« Fichiers » montre votre dernière sauvegarde. Ouvrez et copiez ce que vous
voulez, sans BackupMe.
« Anciennes versions » garde, par date, les fichiers changés ou effacés depuis.
Ne modifiez rien ici : votre changement serait perdu à la sauvegarde suivante.
Le dossier « backupme » permet à BackupMe de retrouver chaque version.
Rien n'est chiffré : quiconque a ce dossier peut lire vos fichiers.

EN
\"Fichiers\" shows your latest backup. Open and copy what you want, without
BackupMe.
\"Anciennes versions\" keeps, by date, the files changed or deleted since.
Do not change anything here: your change would be lost at the next backup.
The \"backupme\" folder lets BackupMe find each version.
Nothing is encrypted: anyone who has this folder can read your files.
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names_work_everywhere() {
        assert_eq!(folder_name(" Été: 2026/01 ").unwrap(), "Été- 2026-01");
        assert_eq!(folder_name("con").unwrap(), "con_");
        assert_eq!(folder_name("Comptes.").unwrap(), "Comptes");
        assert_eq!(folder_name(".."), Err(Error::InvalidName));
        assert_eq!(folder_name("  "), Err(Error::InvalidName));
    }
}
