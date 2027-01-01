//! Un fichier ou un dossier, sur un disque ou sur un serveur.

use crate::{
    backups::Error,
    server::{self, Link},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    pub free: u64,
    pub total: u64,
}

#[derive(Clone)]
pub enum Spot {
    Disk(PathBuf),
    /// Le chemin utilise toujours des barres obliques, même depuis Windows.
    Server(Arc<Link>, String),
}

pub struct Child {
    pub name: String,
    pub folder: bool,
    pub size: u64,
}

fn found<T>(r: Result<T, server::Error>) -> Result<Option<T>, Error> {
    match r {
        Ok(v) => Ok(Some(v)),
        Err(server::Error::Missing) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn present<T>(r: io::Result<T>) -> Result<Option<T>, Error> {
    match r {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

impl Spot {
    /// `inner` peut contenir plusieurs noms séparés par `/`.
    pub fn join(&self, inner: &str) -> Self {
        match self {
            Spot::Disk(p) => Spot::Disk(inner.split('/').fold(p.clone(), |p, n| p.join(n))),
            Spot::Server(l, p) => Spot::Server(
                Arc::clone(l),
                format!("{}/{inner}", p.trim_end_matches('/')),
            ),
        }
    }

    pub fn path(&self) -> PathBuf {
        match self {
            Spot::Disk(p) => p.clone(),
            Spot::Server(_, p) => p.into(),
        }
    }

    pub fn exists(&self) -> Result<bool, Error> {
        match self {
            Spot::Disk(p) => Ok(present(fs::metadata(p))?.is_some()),
            Spot::Server(l, p) => Ok(l.exists(p)?),
        }
    }

    /// Contenu d'un petit fichier. `None` s'il n'existe pas.
    pub fn read(&self) -> Result<Option<Vec<u8>>, Error> {
        match self {
            Spot::Disk(p) => present(fs::read(p)),
            Spot::Server(l, p) => found(l.read(p)),
        }
    }

    pub fn write(&self, content: &[u8]) -> Result<(), Error> {
        match self {
            Spot::Disk(p) => Ok(fs::write(p, content)?),
            Spot::Server(l, p) => Ok(l.write(p, content)?),
        }
    }

    pub fn create_folder(&self) -> Result<(), Error> {
        match self {
            Spot::Disk(p) => Ok(fs::create_dir_all(p)?),
            Spot::Server(l, p) => Ok(l.create_folders(p)?),
        }
    }

    /// Contenu direct. Vide si le dossier n'existe pas.
    pub fn children(&self) -> Result<Vec<Child>, Error> {
        match self {
            Spot::Disk(p) => {
                let mut all = Vec::new();
                for e in present(fs::read_dir(p))?.into_iter().flatten() {
                    let e = e?;
                    let meta = e.metadata()?;
                    all.push(Child {
                        name: e.file_name().to_string_lossy().into_owned(),
                        folder: meta.is_dir(),
                        size: meta.len(),
                    });
                }
                Ok(all)
            }
            Spot::Server(l, p) => Ok(found(l.list(p))?.unwrap_or_default()),
        }
    }

    /// Contenu direct de plusieurs dossiers d'un même endroit, dans l'ordre.
    pub fn children_of(folders: &[Spot]) -> Result<Vec<Vec<Child>>, Error> {
        let mut paths = Vec::new();
        for f in folders {
            if let (Spot::Server(_, p), true) = (f, folders.len() > 1) {
                paths.push(p.clone());
            }
        }
        match folders.first() {
            Some(Spot::Server(l, _)) if !paths.is_empty() => Ok(l.list_many(paths)?),
            _ => folders.iter().map(Spot::children).collect(),
        }
    }

    /// Fichiers directs et ceux des sous-dossiers directs, avec leur taille.
    pub fn files(&self) -> Result<BTreeMap<String, u64>, Error> {
        let mut out = BTreeMap::new();
        let mut folders = Vec::new();
        for c in self.children()? {
            if c.folder {
                folders.push(c.name);
            } else {
                out.insert(c.name, c.size);
            }
        }
        let inside = match self {
            Spot::Disk(_) => folders
                .iter()
                .map(|f| self.join(f).children())
                .collect::<Result<Vec<_>, _>>()?,
            // Un coffre a 256 sous-dossiers : les demander un à un serait lent.
            Spot::Server(l, _) => {
                let paths = folders
                    .iter()
                    .map(|f| self.join(f).path().to_string_lossy().into_owned())
                    .collect();
                l.list_many(paths)?
            }
        };
        for (folder, children) in folders.iter().zip(inside) {
            for c in children.into_iter().filter(|c| !c.folder) {
                out.insert(format!("{folder}/{}", c.name), c.size);
            }
        }
        Ok(out)
    }

    pub fn reader(&self) -> Result<Box<dyn Read + '_>, Error> {
        Ok(match self {
            Spot::Disk(p) => Box::new(File::open(p)?),
            Spot::Server(l, p) => Box::new(l.reader(p)?),
        })
    }

    /// Fichier neuf. Appelez `finish` pour être certain qu'il est écrit.
    pub fn writer(&self) -> Result<Writer<'_>, Error> {
        Ok(match self {
            Spot::Disk(p) => Writer::Disk(File::create(p)?),
            Spot::Server(l, p) => Writer::Server(Box::new(l.writer(p)?)),
        })
    }

    /// Prend le nom `to`, au même endroit, même s'il est déjà pris.
    pub fn rename(&self, to: &Spot) -> Result<(), Error> {
        match (self, to) {
            (Spot::Disk(a), Spot::Disk(b)) => Ok(fs::rename(a, b)?),
            (Spot::Server(l, a), Spot::Server(_, b)) => Ok(l.rename(a, b)?),
            _ => Err(Error::NotFound),
        }
    }

    pub fn remove_file(&self) -> Result<(), Error> {
        match self {
            Spot::Disk(p) => present(fs::remove_file(p)).map(drop),
            Spot::Server(l, p) => found(l.remove_file(p)).map(drop),
        }
    }

    /// Efface ce dossier seulement s'il est vide.
    pub fn remove_empty_folder(&self) {
        // Un dossier plein refuse, et c'est voulu.
        match self {
            Spot::Disk(p) => drop(fs::remove_dir(p)),
            Spot::Server(l, p) => drop(l.remove_empty(p)),
        }
    }

    /// Efface ce dossier et tout son contenu.
    pub fn remove_folder(&self) -> Result<(), Error> {
        match self {
            Spot::Disk(p) => present(fs::remove_dir_all(p)).map(drop),
            Spot::Server(l, p) => Ok(l.remove_folder(p)?),
        }
    }

    pub fn room(&self) -> Option<Room> {
        match self {
            Spot::Disk(p) => Some(Room {
                free: fs4::available_space(p).ok()?,
                total: fs4::total_space(p).ok()?,
            }),
            Spot::Server(l, p) => l.room(p),
        }
    }
}

pub enum Writer<'a> {
    Disk(File),
    Server(Box<server::Remote<'a>>),
}

impl Write for Writer<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        match self {
            Writer::Disk(f) => f.write(b),
            Writer::Server(f) => f.write(b),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Writer::Disk(f) => f.flush(),
            Writer::Server(f) => f.flush(),
        }
    }
}

impl Writer<'_> {
    pub fn finish(self) -> Result<(), Error> {
        match self {
            Writer::Disk(f) => Ok(f.sync_all()?),
            Writer::Server(f) => Ok(f.finish()?),
        }
    }
}

/// Le dossier existe, ou au moins celui qui le contient. Plus haut, ce serait
/// l'emplacement vide d'un disque débranché.
pub fn check_plugged(folder: &Path) -> io::Result<()> {
    match folder.parent() {
        Some(up) if !folder.exists() => fs::metadata(up).map(drop),
        _ => fs::metadata(folder).map(drop),
    }
}
