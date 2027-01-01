//! Mettre une machine virtuelle en pause, savoir quoi copier, et la remettre en
//! marche. Hyper-V sait exporter une machine sans l'arrêter.

use super::{failed, Preparation, Prepared, Reason, AFTER, BEFORE, CHECK};
use crate::backups::{folder_name, Error};
use std::{
    collections::HashSet,
    ffi::{OsStr, OsString},
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
};

/// Disques de machine virtuelle, qui peuvent être hors de son dossier.
const DISKS: &[&str] = &["vdi", "vmdk", "vhd", "vhdx", "hdd", "qcow", "qed"];
/// Système : la machine de virt-manager. Session : celle d'un simple compte.
const LIBVIRT: &[&str] = &["qemu:///system", "qemu:///session"];

/// Ce que son programme dit d'une machine.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Machine {
    pub state: State,
    /// Dossier de la machine, puis ses disques rangés ailleurs.
    pub places: Vec<PathBuf>,
    libvirt: Option<Libvirt>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum State {
    Running,
    Stopped,
    /// En train de changer, ou inconnu : on n'y touche pas.
    Other(String),
}

/// Ce que libvirt garde hors de portée d'un simple compte.
#[derive(Debug, PartialEq, Eq)]
struct Libvirt {
    uri: &'static str,
    description: String,
    /// Disques que ce compte ne peut pas lire : libvirt les copie lui-même.
    closed: Vec<PathBuf>,
}

impl Preparation {
    pub(super) fn machine(&self, cancel: &AtomicBool) -> Result<Machine, Error> {
        let odd = || failed(&self.label(), Reason::Failed, "réponse inattendue");
        match self {
            Preparation::Virtualbox { machine } => {
                let args = ["showvminfo", machine, "--machinereadable"].map(OsString::from);
                let said = self.program(&["VBoxManage"], &args, CHECK, cancel)?;
                virtualbox(&said).ok_or_else(odd)
            }
            Preparation::Parallels { machine } => {
                let args = ["list", "--info", "--json", machine].map(OsString::from);
                let said = self.program(&["prlctl"], &args, CHECK, cancel)?;
                parallels(&said).ok_or_else(odd)
            }
            Preparation::Vmware { file } => {
                let said = self.vmrun(&["list".into()], CHECK, cancel)?;
                vmware(file, &said)
                    .map_err(|e| failed(&self.label(), Reason::Failed, e.to_string()))
            }
            Preparation::Libvirt { machine } => self.libvirt(machine, cancel),
            _ => Err(odd()),
        }
    }

    /// Une machine en marche garde son état dans un fichier, puis s'arrête.
    pub(super) fn pause(&self, m: &Machine, cancel: &AtomicBool) -> Result<(), Error> {
        match self {
            Preparation::Virtualbox { machine } => {
                let args = ["controlvm", machine, "savestate"].map(OsString::from);
                self.program(&["VBoxManage"], &args, BEFORE, cancel)
            }
            Preparation::Parallels { machine } => {
                let args = ["suspend", machine].map(OsString::from);
                self.program(&["prlctl"], &args, BEFORE, cancel)
            }
            // « hard » : ne demande rien au système invité, qui n'a peut-être
            // pas les outils de VMware.
            Preparation::Vmware { file } => self.vmrun(
                &["suspend".into(), file.into(), "hard".into()],
                BEFORE,
                cancel,
            ),
            Preparation::Libvirt { machine } => {
                let uri = m.libvirt.as_ref().map_or(LIBVIRT[0], |l| l.uri);
                self.virsh(uri, &["managedsave", machine], BEFORE, cancel)
            }
            _ => Ok(String::new()),
        }
        .map(drop)
    }

    /// Repart sans fenêtre : il n'y a peut-être personne devant l'ordinateur.
    pub(super) fn restart(&self, go: &AtomicBool) -> Result<(), Error> {
        // L'arrêt demandé a pu échouer : une machine en marche n'est pas une erreur.
        let now = self.machine(go);
        if now.as_ref().is_ok_and(|m| m.state == State::Running) {
            return Ok(());
        }
        let c = match self {
            Preparation::Virtualbox { machine } => {
                let mut c = self.starter(&["VBoxManage"])?;
                c.args(["startvm", machine, "--type", "headless"]);
                c
            }
            Preparation::Parallels { machine } => {
                let mut c = self.tool(&["prlctl"])?;
                c.args(["start", machine]);
                c
            }
            Preparation::Vmware { file } => {
                let mut c = self.starter(&["vmrun"])?;
                c.args(["-T", vmware_kind(), "start"])
                    .arg(file)
                    .arg("nogui");
                c
            }
            Preparation::Libvirt { machine } => {
                let uri = now?.libvirt.map_or(LIBVIRT[0], |l| l.uri);
                // Le service de libvirt démarre la sienne, sauf dans une session.
                let mut c = if uri == LIBVIRT[0] {
                    self.tool(&["virsh"])?
                } else {
                    self.starter(&["virsh"])?
                };
                c.args(["--connect", uri, "start", machine]);
                c
            }
            _ => return Ok(()),
        };
        self.call(c, AFTER, go).map(drop)
    }

    /// Un programme qui peut démarrer une machine, même lancé par le service.
    fn starter(&self, names: &[&str]) -> Result<Command, Error> {
        let tool = self.tool(names)?;
        #[cfg(target_os = "linux")]
        if let Some(mut c) = super::tools::outside() {
            c.arg(tool.get_program());
            return Ok(c);
        }
        Ok(tool)
    }

    fn vmrun(
        &self,
        args: &[OsString],
        limit: std::time::Duration,
        cancel: &AtomicBool,
    ) -> Result<String, Error> {
        let mut all = vec![OsString::from("-T"), vmware_kind().into()];
        all.extend_from_slice(args);
        self.program(&["vmrun"], &all, limit, cancel)
    }

    fn virsh(
        &self,
        uri: &str,
        args: &[&str],
        limit: std::time::Duration,
        cancel: &AtomicBool,
    ) -> Result<String, Error> {
        let mut c = self.tool(&["virsh"])?;
        // Ses réponses sont traduites.
        c.env("LC_ALL", "C.UTF-8");
        c.args(["--quiet", "--connect", uri]).args(args);
        self.call(c, limit, cancel)
    }

    fn libvirt(&self, name: &str, cancel: &AtomicBool) -> Result<Machine, Error> {
        let mut found = Err(failed(&self.label(), Reason::ProgramMissing, "virsh"));
        for uri in LIBVIRT {
            found = self
                .virsh(uri, &["domstate", name], CHECK, cancel)
                .map(|s| (*uri, s));
            if found.is_ok() {
                break;
            }
        }
        let (uri, state) = found?;
        let state = match state.trim() {
            "running" | "paused" | "idle" => State::Running,
            "shut off" | "crashed" => State::Stopped,
            other => State::Other(other.into()),
        };
        let ask = |args: &[&str]| self.virsh(uri, args, CHECK, cancel);
        let description = ask(&["dumpxml", "--inactive", name])?;
        let disks = libvirt_disks(&description)
            .ok_or_else(|| failed(&self.label(), Reason::Unsupported, "disque"))?;
        // Un disque peut dépendre d'un autre, qu'il ne fait que compléter.
        let (mut open, mut closed, mut seen) = (Vec::new(), Vec::new(), HashSet::new());
        let mut left = disks;
        while let Some(d) = left.pop() {
            if !seen.insert(d.clone()) {
                continue;
            }
            let text = d.to_string_lossy();
            let volume = ask(&["vol-dumpxml", &text]);
            let base = match &volume {
                Ok(v) => between(v, "<backingStore>", "</backingStore>")
                    .and_then(|b| between(b, "<path>", "</path>"))
                    .map(plain),
                Err(_) => self.backing(&d, cancel)?,
            };
            left.extend(base.map(PathBuf::from).filter(|b| b.is_absolute()));
            if fs::File::open(&d).is_ok() {
                open.push(d);
            } else {
                // Sans réserve connue de libvirt, personne ne peut le copier.
                // En marche, le disque appartient encore à QEMU.
                if state != State::Running {
                    volume?;
                }
                closed.push(d);
            }
        }
        Ok(Machine {
            state,
            places: open,
            libvirt: Some(Libvirt {
                uri,
                description,
                closed,
            }),
        })
    }

    /// Disque dont dépend celui-ci, d'après QEMU.
    fn backing(&self, disk: &Path, cancel: &AtomicBool) -> Result<Option<String>, Error> {
        let args = ["info", "--force-share", "--output=json"].map(OsString::from);
        let args: Vec<_> = args.into_iter().chain([disk.into()]).collect();
        let said = self.program(&["qemu-img"], &args, CHECK, cancel)?;
        let info: serde_json::Value = serde_json::from_str(&said).unwrap_or_default();
        let base = info["full-backing-filename"].as_str();
        Ok(base.map(str::to_owned))
    }

    /// Hyper-V copie la machine lui-même, même en marche.
    pub(super) fn hyperv(&self, to: Option<&Path>, cancel: &AtomicBool) -> Result<(), Error> {
        let Preparation::Hyperv { machine } = self else {
            return Ok(());
        };
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let program = Path::new(&root)
            .join("System32")
            .join("WindowsPowerShell\\v1.0\\powershell.exe");
        if !program.is_file() {
            return Err(failed(&self.label(), Reason::Unsupported, "Hyper-V"));
        }
        // Les noms passent par l'environnement : ils ne peuvent rien lancer.
        let script = "$ErrorActionPreference = 'Stop'; \
            [Console]::OutputEncoding = [Text.Encoding]::UTF8; \
            try { $vm = @(Get-VM | Where-Object Name -eq $env:BACKUPME_MACHINE); \
            if ($vm.Count -ne 1) { throw \"$($vm.Count) machine(s)\" }; \
            if ($env:BACKUPME_TO) { Export-VM -VM $vm[0] -Path $env:BACKUPME_TO } } \
            catch { [Console]::WriteLine($_.Exception.Message); exit 1 }";
        let mut c = Command::new(program);
        c.args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("BACKUPME_MACHINE", machine)
            .env("BACKUPME_TO", to.unwrap_or(Path::new("")));
        let limit = if to.is_some() { BEFORE } else { CHECK };
        self.call(c, limit, cancel).map(drop)
    }
}

impl Machine {
    /// Copie ce que la personne ne peut pas lire, une fois la machine arrêtée.
    pub(super) fn fetch(
        &self,
        p: &Preparation,
        into: &Prepared,
        cancel: &AtomicBool,
    ) -> Result<(), Error> {
        let (Some(l), Preparation::Libvirt { machine }) = (&self.libvirt, p) else {
            return Ok(());
        };
        let name = folder_name(machine)?;
        fs::write(into.file(&name, "xml")?, &l.description)?;
        for d in &l.closed {
            let file = d.file_name().unwrap_or_default().to_string_lossy();
            let (start, end) = file.rsplit_once('.').unwrap_or((&file, "img"));
            let to = into.file(start, end)?;
            p.virsh(
                l.uri,
                &[
                    "vol-download",
                    &d.to_string_lossy(),
                    &to.to_string_lossy(),
                    "--sparse",
                ],
                BEFORE,
                cancel,
            )?;
        }
        Ok(())
    }
}

/// Dossier d'une machine et ses disques rangés ailleurs, sans répétition.
fn places(folder: PathBuf, mut disks: Vec<PathBuf>) -> Vec<PathBuf> {
    disks.retain(|d| !d.starts_with(&folder));
    disks.sort();
    disks.dedup();
    std::iter::once(folder).chain(disks).collect()
}

fn is_disk(p: &Path) -> bool {
    let kind = p.extension().and_then(OsStr::to_str).map(str::to_lowercase);
    kind.is_some_and(|k| DISKS.contains(&k.as_str()))
}

fn virtualbox(said: &str) -> Option<Machine> {
    let value = |v: &str| {
        let v = v.trim().trim_matches('"');
        // VirtualBox double les barres inversées sous Windows.
        v.replace("\\\\", "\\")
    };
    let (mut state, mut folder, mut disks) = (None, None, Vec::new());
    for (key, v) in said.lines().filter_map(|l| l.split_once('=')) {
        let v = value(v);
        match key.trim().trim_matches('"') {
            "VMState" => state = Some(v),
            "CfgFile" => folder = Path::new(&v).parent().map(Path::to_owned),
            "SnapFldr" if Path::new(&v).is_absolute() && Path::new(&v).is_dir() => {
                disks.push(v.into())
            }
            _ => {
                let p = PathBuf::from(&v);
                if p.is_absolute() && is_disk(&p) {
                    disks.push(p);
                }
            }
        }
    }
    Some(Machine {
        state: match state?.as_str() {
            "running" | "paused" => State::Running,
            "poweroff" | "aborted" | "aborted-saved" | "saved" => State::Stopped,
            other => State::Other(other.into()),
        },
        places: places(folder.filter(|f| f.is_absolute())?, disks),
        libvirt: None,
    })
}

fn parallels(said: &str) -> Option<Machine> {
    // Un avertissement peut précéder la réponse.
    let all: serde_json::Value = serde_json::from_str(&said[said.find('[')?..]).ok()?;
    let vm = all.get(0)?;
    let home = PathBuf::from(vm["Home"].as_str()?);
    let mut disks = Vec::new();
    for h in vm["Hardware"]
        .as_object()
        .into_iter()
        .flat_map(|h| h.values())
    {
        if let Some(i) = h["image"].as_str().map(PathBuf::from) {
            if i.is_absolute() && is_disk(&i) {
                disks.push(i);
            }
        }
    }
    Some(Machine {
        state: match vm["State"].as_str()? {
            "running" | "paused" => State::Running,
            "stopped" | "suspended" => State::Stopped,
            other => State::Other(other.into()),
        },
        places: places(home.is_absolute().then_some(home)?, disks),
        libvirt: None,
    })
}

fn vmware_kind() -> &'static str {
    if cfg!(target_os = "macos") {
        "fusion"
    } else {
        "ws"
    }
}

/// `running` est la liste des machines en marche, un chemin par ligne.
fn vmware(file: &Path, running: &str) -> std::io::Result<Machine> {
    let real = dunce::canonicalize(file)?;
    let text = String::from_utf8_lossy(&fs::read(file)?).into_owned();
    let folder = real.parent().unwrap_or(&real).to_owned();
    let mut disks: Vec<PathBuf> = text
        .lines()
        .filter_map(|l| l.split_once('='))
        .filter(|(k, _)| k.trim().to_ascii_lowercase().ends_with(".filename"))
        .map(|(_, v)| folder.join(v.trim().trim_matches('"')))
        .filter(|p| is_disk(p))
        .collect();
    // Une machine clonée dépend des disques d'une autre.
    let mut left: Vec<PathBuf> = fs::read_dir(&folder)?
        .flatten()
        .map(|e| e.path())
        .chain(disks.clone())
        .collect();
    let mut seen = HashSet::new();
    while let Some(d) = left.pop() {
        if !is_disk(&d) || !seen.insert(d.clone()) {
            continue;
        }
        let parent = vmdk_parent(&d).map(|p| d.parent().unwrap_or(&folder).join(p));
        if let Some(p) = parent {
            // Ses morceaux sont à côté de lui.
            disks.extend(p.parent().map(Path::to_owned));
            left.push(p);
        }
    }
    let on = running
        .lines()
        .any(|l| dunce::canonicalize(l.trim()).is_ok_and(|p| p == real));
    Ok(Machine {
        state: if on { State::Running } else { State::Stopped },
        places: places(folder, disks),
        libvirt: None,
    })
}

fn vmdk_parent(disk: &Path) -> Option<String> {
    let mut head = Vec::new();
    let file = fs::File::open(disk).ok()?;
    file.take(64 * 1024).read_to_end(&mut head).ok()?;
    let text = String::from_utf8_lossy(&head);
    between(&text, "parentFileNameHint=\"", "\"").map(str::to_owned)
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let from = text.find(start)? + start.len();
    let len = text[from..].find(end)?;
    Some(&text[from..from + len])
}

/// Texte tiré d'un document XML.
fn plain(s: &str) -> String {
    s.replace("&apos;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Disques d'une machine libvirt, ou rien si l'un n'est pas un simple fichier.
fn libvirt_disks(xml: &str) -> Option<Vec<PathBuf>> {
    let mut all = Vec::new();
    for disk in xml.split("<disk ").skip(1) {
        let disk = disk.split("</disk>").next().unwrap_or_default();
        let head = disk.split('>').next().unwrap_or_default();
        if head.contains("device='cdrom'") || head.contains("device='floppy'") {
            continue;
        }
        let path = between(disk, "<source file='", "'")?;
        all.push(PathBuf::from(plain(path)));
    }
    Some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn reads_what_virtualbox_says() {
        let said = "name=\"Web\"\nCfgFile=\"/vm/Web/Web.vbox\"\nSnapFldr=\"/vm/Web/Snapshots\"\nVMState=\"running\"\n\
                    \"SATA-0-0\"=\"/vm/Web/Web.vdi\"\n\"SATA-1-0\"=\"/autre/Données.VMDK\"\n\
                    \"IDE-0-0\"=\"/iso/debian.iso\"\n\"IDE-1-0\"=\"none\"\n";
        let m = virtualbox(said).unwrap();
        assert_eq!(m.state, State::Running);
        assert_eq!(
            m.places,
            [PathBuf::from("/vm/Web"), "/autre/Données.VMDK".into()]
        );
        assert_eq!(virtualbox("bonjour"), None);
    }

    #[test]
    #[cfg(unix)]
    fn reads_what_parallels_says() {
        let said = r#"[{"ID": "{1}", "Name": "Windows 11", "State": "suspended",
            "Home": "/Users/moi/Parallels/Windows 11.pvm/",
            "Hardware": {"cpu": {"cpus": 2},
              "hdd0": {"enabled": true, "image": "/Users/moi/Parallels/Windows 11.pvm/harddisk.hdd"},
              "hdd1": {"enabled": true, "image": "/Volumes/D/donnees.hdd"},
              "cdrom0": {"enabled": true, "image": "/iso/w.iso"}}}]"#;
        let m = parallels(said).unwrap();
        assert_eq!(m.state, State::Stopped);
        assert_eq!(
            m.places,
            [
                PathBuf::from("/Users/moi/Parallels/Windows 11.pvm"),
                "/Volumes/D/donnees.hdd".into()
            ]
        );
        assert_eq!(parallels("No VM"), None);
    }

    #[test]
    fn finds_every_disk_of_a_vmware_machine() {
        let d = tempfile::tempdir().unwrap();
        let root = dunce::canonicalize(d.path()).unwrap();
        for f in ["web", "modele", "autre"] {
            fs::create_dir(root.join(f)).unwrap();
        }
        let vmx = root.join("web").join("web.vmx");
        let other = root.join("autre").join("d.vmdk");
        fs::write(&other, "x").unwrap();
        let parent = root.join("modele").join("m.vmdk");
        fs::write(&parent, "x").unwrap();
        fs::write(
            root.join("web").join("web.vmdk"),
            format!("parentFileNameHint=\"{}\"\n", parent.display()),
        )
        .unwrap();
        let text = format!(
            "scsi0:0.fileName = \"web.vmdk\"\nscsi0:1.fileName = \"{}\"\nide0:0.fileName = \"x.iso\"\n",
            other.display()
        );
        fs::write(&vmx, text).unwrap();
        let m = vmware(&vmx, &format!("Total running VMs: 1\n{}\n", vmx.display())).unwrap();
        assert_eq!(m.state, State::Running);
        assert_eq!(m.places, [root.join("web"), other, root.join("modele")]);
        let m = vmware(&vmx, "Total running VMs: 0\n").unwrap();
        assert_eq!(m.state, State::Stopped);
    }

    #[test]
    fn a_libvirt_machine_with_a_raw_device_is_refused() {
        let file = "<devices><disk type='file' device='disk'><driver name='qemu'/>\
                    <source file='/vm/l&apos;été.qcow2'/></disk>\
                    <disk type='file' device='cdrom'><target dev='sda'/></disk></devices>";
        assert_eq!(
            libvirt_disks(file).unwrap(),
            [PathBuf::from("/vm/l'été.qcow2")]
        );
        let raw = "<disk type='block' device='disk'><source dev='/dev/sdb'/></disk>";
        assert_eq!(libvirt_disks(raw), None);
    }
}
