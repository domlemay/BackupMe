use crate::{other, Account, Caller, Worker};
use interprocess::local_socket::Stream;
use std::{
    ffi::{c_void, OsStr},
    fs::File,
    io, mem,
    os::windows::{
        ffi::OsStrExt,
        io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::PWSTR,
    Win32::{
        Foundation::*,
        Security::{Authentication::Identity::*, Authorization::*, Cryptography::*, *},
        Storage::FileSystem::CreateDirectoryW,
        System::{
            Environment::*, JobObjects::*, Pipes::CreatePipe, Power::*, RemoteDesktop::*,
            Threading::*, WindowsProgramming::GetComputerNameW,
        },
        UI::{
            Shell::*,
            WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL},
        },
    },
};

/// Ouverte à tous les comptes, contrairement à la session « tâche ».
const NETWORK_LOGON: SECURITY_LOGON_TYPE = SECURITY_LOGON_TYPE(3);

fn check(ok: i32) -> io::Result<()> {
    if ok != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}

/// Prend possession d'une poignée rendue par Windows.
fn owned(h: HANDLE) -> OwnedHandle {
    // SAFETY: appelée seulement avec une poignée neuve, que personne d'autre ne ferme.
    unsafe { OwnedHandle::from_raw_handle(h) }
}

fn raw(h: &OwnedHandle) -> HANDLE {
    h.as_raw_handle()
}

/// Informations d'un jeton, alignées pour être lues comme une structure.
fn token_info(token: HANDLE, class: TOKEN_INFORMATION_CLASS) -> io::Result<Vec<u64>> {
    let mut size = 0;
    // SAFETY: le premier appel demande la taille, le second remplit ce tampon.
    unsafe {
        GetTokenInformation(token, class, null_mut(), 0, &mut size);
        let mut buffer = vec![0u64; (size as usize).div_ceil(8).max(1)];
        check(GetTokenInformation(
            token,
            class,
            buffer.as_mut_ptr().cast(),
            (buffer.len() * 8) as u32,
            &mut size,
        ))?;
        Ok(buffer)
    }
}

fn sid_text(sid: PSID) -> io::Result<String> {
    let mut text: PWSTR = null_mut();
    // SAFETY: `sid` est valide, et le texte rendu est libéré après sa copie.
    unsafe {
        check(ConvertSidToStringSidW(sid, &mut text))?;
        let len = (0..).take_while(|i| *text.add(*i) != 0).count();
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
        LocalFree(text.cast());
        Ok(s)
    }
}

fn token_account(token: HANDLE) -> io::Result<Account> {
    let info = token_info(token, TokenUser)?;
    // SAFETY: Windows a rempli ce tampon avec un TOKEN_USER.
    let user = unsafe { &*info.as_ptr().cast::<TOKEN_USER>() };
    sid_text(user.User.Sid).map(Account)
}

pub fn current() -> io::Result<Account> {
    let mut token = null_mut();
    // SAFETY: rend une poignée neuve en cas de succès.
    unsafe {
        check(OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_QUERY,
            &mut token,
        ))?
    };
    token_account(raw(&owned(token)))
}

/// À appeler après avoir lu la requête : Windows l'exige.
pub fn caller(conn: &Stream) -> io::Result<Caller> {
    let Stream::NamedPipe(pipe) = conn;
    let _guard = pipe.inner().impersonate_client()?;
    let mut token = null_mut();
    // SAFETY: rend une poignée neuve en cas de succès. L'ouverture se fait avec
    // les droits du service, car le client peut n'avoir prêté que son identité.
    unsafe {
        check(OpenThreadToken(
            GetCurrentThread(),
            TOKEN_QUERY,
            1,
            &mut token,
        ))?
    };
    let token = owned(token);
    let mut sid = [0u64; 9];
    let mut size = mem::size_of_val(&sid) as u32;
    let mut admin = 0;
    // SAFETY: le tampon contient le plus grand SID possible (68 octets). Un jeton
    // nul désigne celui du client. Un groupe désactivé par l'UAC ne compte pas.
    unsafe {
        check(CreateWellKnownSid(
            WinBuiltinAdministratorsSid,
            null_mut(),
            sid.as_mut_ptr().cast(),
            &mut size,
        ))?;
        check(CheckTokenMembership(
            null_mut(),
            sid.as_mut_ptr().cast(),
            &mut admin,
        ))?;
    }
    Ok(Caller {
        account: token_account(raw(&token))?,
        admin: admin != 0,
    })
}

/// Vrai si le canal appartient au système : un simple utilisateur ne peut pas
/// lui donner ce propriétaire. Soi-même est accepté pour les essais.
pub fn is_trusted_server(conn: &Stream) -> io::Result<bool> {
    let Stream::NamedPipe(pipe) = conn;
    let (mut owner, mut descriptor) = (null_mut(), null_mut());
    // SAFETY: `owner` pointe dans `descriptor`, libéré après usage.
    unsafe {
        let code = GetSecurityInfo(
            pipe.inner().as_handle().as_raw_handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        );
        if code != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
        let system = IsWellKnownSid(owner, WinLocalSystemSid) != 0
            || IsWellKnownSid(owner, WinBuiltinAdministratorsSid) != 0;
        let text = sid_text(owner);
        LocalFree(descriptor);
        Ok(system || Account(text?) == current()?)
    }
}

/// Crée un dossier réservé au système et aux administrateurs, ou reprend le
/// sien. Tous les comptes peuvent créer un dossier sous ProgramData : celui
/// qu'une autre personne y aurait préparé est mis de côté, car son propriétaire
/// pourrait toujours s'en redonner l'accès.
pub fn private_dir(path: &Path) -> io::Result<()> {
    let text = wide("O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)");
    let name = wide(path);
    let mut descriptor = null_mut();
    // SAFETY: les textes vivent pendant les appels, et le descripteur est
    // libéré après usage.
    unsafe {
        check(ConvertStringSecurityDescriptorToSecurityDescriptorW(
            text.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        ))?;
        let done = (|| {
            if std::fs::symlink_metadata(path).is_ok() {
                if is_ours(path)? {
                    return lock_dir(&name, descriptor);
                }
                let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
                let aside = format!("BackupMe.refuse-{}", now.as_millis());
                std::fs::rename(path, path.with_file_name(aside))?;
            }
            let attributes = SECURITY_ATTRIBUTES {
                nLength: mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: descriptor,
                bInheritHandle: 0,
            };
            check(CreateDirectoryW(name.as_ptr(), &attributes))
        })();
        LocalFree(descriptor);
        done
    }
}

/// Un vrai dossier, et non un lien, qui appartient au système ou aux
/// administrateurs.
fn is_ours(path: &Path) -> io::Result<bool> {
    if !std::fs::symlink_metadata(path)?.is_dir() {
        return Ok(false);
    }
    let (mut owner, mut descriptor) = (null_mut(), null_mut());
    // SAFETY: `owner` pointe dans `descriptor`, libéré après usage.
    unsafe {
        let code = GetNamedSecurityInfoW(
            wide(path).as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        );
        if code != ERROR_SUCCESS {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
        let ours = IsWellKnownSid(owner, WinLocalSystemSid) != 0
            || IsWellKnownSid(owner, WinBuiltinAdministratorsSid) != 0;
        LocalFree(descriptor);
        Ok(ours)
    }
}

/// Remplace toutes les permissions d'un dossier par celles de `descriptor`.
///
/// # Safety
/// `name` finit par un zéro, et `descriptor` est valide.
unsafe fn lock_dir(name: &[u16], descriptor: PSECURITY_DESCRIPTOR) -> io::Result<()> {
    let (mut present, mut acl, mut defaulted) = (0, null_mut(), 0);
    check(GetSecurityDescriptorDacl(
        descriptor,
        &mut present,
        &mut acl,
        &mut defaulted,
    ))?;
    let code = SetNamedSecurityInfoW(
        name.as_ptr().cast_mut(),
        SE_FILE_OBJECT,
        DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
        null_mut(),
        null_mut(),
        acl,
        null_mut(),
    );
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}

pub struct Process {
    process: OwnedHandle,
    /// Fermer ce groupe arrête le programme et tout ce qu'il a lancé.
    job: Option<OwnedHandle>,
    _session: Session,
}

impl Process {
    pub fn is_running(&mut self) -> bool {
        // SAFETY: la poignée est valide tant que `self` existe.
        unsafe { WaitForSingleObject(raw(&self.process), 0) == WAIT_TIMEOUT }
    }

    pub fn kill(&mut self) {
        drop(self.job.take());
        // SAFETY: comme plus haut.
        unsafe { WaitForSingleObject(raw(&self.process), 5000) };
    }
}

/// Jeton d'une personne, avec son profil chargé si elle n'a pas de session.
struct Session {
    token: OwnedHandle,
    profile: HANDLE,
    interactive: bool,
}

// SAFETY: une poignée Windows peut servir depuis n'importe quel fil.
unsafe impl Send for Session {}

impl Drop for Session {
    fn drop(&mut self) {
        if !self.profile.is_null() {
            // SAFETY: ce profil a été chargé avec ce jeton.
            unsafe { UnloadUserProfile(raw(&self.token), self.profile) };
        }
    }
}

/// Jeton de la session ouverte par `account`, s'il y en a une.
fn open_session(account: &Account) -> Option<OwnedHandle> {
    let (mut list, mut count) = (null_mut(), 0);
    // SAFETY: Windows rend `count` éléments, libérés après la lecture.
    let ids: Vec<u32> = unsafe {
        if WTSEnumerateSessionsW(null_mut(), 0, 1, &mut list, &mut count) == 0 {
            return None;
        }
        let ids = std::slice::from_raw_parts(list, count as usize)
            .iter()
            .map(|s| s.SessionId)
            .collect();
        WTSFreeMemory(list.cast());
        ids
    };
    ids.into_iter().find_map(|id| {
        let mut token = null_mut();
        // SAFETY: rend une poignée neuve en cas de succès.
        if unsafe { WTSQueryUserToken(id, &mut token) } == 0 {
            return None;
        }
        let token = owned(token);
        (token_account(raw(&token)).ok().as_ref() == Some(account)).then_some(token)
    })
}

fn primary(token: HANDLE) -> io::Result<OwnedHandle> {
    let mut out = null_mut();
    // SAFETY: rend une poignée neuve en cas de succès.
    unsafe {
        check(DuplicateTokenEx(
            token,
            TOKEN_ALL_ACCESS,
            null(),
            SecurityImpersonation,
            TokenPrimary,
            &mut out,
        ))?
    };
    Ok(owned(out))
}

fn is_elevated(token: HANDLE) -> bool {
    // SAFETY: Windows a rempli ce tampon avec un TOKEN_ELEVATION.
    token_info(token, TokenElevation)
        .is_ok_and(|b| unsafe { (*b.as_ptr().cast::<TOKEN_ELEVATION>()).TokenIsElevated != 0 })
}

/// Le jeton aux pleins droits d'un administrateur, ou au contraire un jeton
/// qui n'en a aucun.
fn with_rights(token: OwnedHandle, full: bool) -> io::Result<OwnedHandle> {
    let token = if is_elevated(raw(&token)) == full {
        token
    } else {
        linked(&token, full).unwrap_or(token)
    };
    if full {
        Ok(token)
    } else {
        ordinary(&token)
    }
}

/// L'autre jeton de la même session, quand le contrôle de compte en a fait deux.
fn linked(token: &OwnedHandle, full: bool) -> Option<OwnedHandle> {
    let info = token_info(raw(token), TokenLinkedToken).ok()?;
    // SAFETY: Windows a rempli ce tampon avec un TOKEN_LINKED_TOKEN, dont la
    // poignée nous appartient.
    let other = owned(unsafe { (*info.as_ptr().cast::<TOKEN_LINKED_TOKEN>()).LinkedToken });
    if is_elevated(raw(&other)) != full {
        return None;
    }
    primary(raw(&other)).ok()
}

/// Retire le groupe des administrateurs et tous les privilèges, dont celui qui
/// lit les fichiers interdits. Vaut aussi quand le contrôle de compte est
/// désactivé, car il n'y a alors qu'un jeton, aux pleins droits.
fn ordinary(token: &OwnedHandle) -> io::Result<OwnedHandle> {
    let info = token_info(raw(token), TokenUser)?;
    // SAFETY: Windows a rempli ce tampon avec un TOKEN_USER.
    let user = unsafe { (*info.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    let mut admins = [0u64; 9]; // SECURITY_MAX_SID_SIZE, 68 octets
    let mut size = mem::size_of_val(&admins) as u32;
    let mut out = null_mut();
    // SAFETY: les tampons vivent pendant les appels, et le jeton rendu est neuf.
    let made = unsafe {
        check(CreateWellKnownSid(
            WinBuiltinAdministratorsSid,
            null_mut(),
            admins.as_mut_ptr().cast(),
            &mut size,
        ))?;
        let disabled = SID_AND_ATTRIBUTES {
            Sid: admins.as_mut_ptr().cast(),
            Attributes: 0,
        };
        check(CreateRestrictedToken(
            raw(token),
            DISABLE_MAX_PRIVILEGE,
            1,
            &disabled,
            0,
            null(),
            0,
            null(),
            &mut out,
        ))?;
        owned(out)
    };
    // Ce qui est créé appartient à la personne, plus aux administrateurs.
    let owner = TOKEN_OWNER { Owner: user };
    let access = wide(format!("D:(A;;GA;;;SY)(A;;GA;;;{})", sid_text(user)?));
    let mut descriptor = null_mut();
    // SAFETY: `user` pointe dans son tampon, et le descripteur est libéré.
    unsafe {
        check(SetTokenInformation(
            raw(&made),
            TokenOwner,
            (&raw const owner).cast(),
            mem::size_of_val(&owner) as u32,
        ))?;
        check(ConvertStringSecurityDescriptorToSecurityDescriptorW(
            access.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            null_mut(),
        ))?;
        let (mut present, mut acl, mut defaulted) = (0, null_mut(), 0);
        let done = check(GetSecurityDescriptorDacl(
            descriptor,
            &mut present,
            &mut acl,
            &mut defaulted,
        ))
        .and_then(|()| {
            let dacl = TOKEN_DEFAULT_DACL { DefaultDacl: acl };
            let size = (mem::size_of_val(&dacl) + usize::from((*acl).AclSize)) as u32;
            check(SetTokenInformation(
                raw(&made),
                TokenDefaultDacl,
                (&raw const dacl).cast(),
                size,
            ))
        });
        LocalFree(descriptor);
        done?;
    }
    Ok(made)
}

/// Nom et domaine d'un compte.
fn lookup(account: &Account) -> io::Result<(String, String)> {
    let text = wide(&account.0);
    let mut sid = null_mut();
    let (mut name, mut domain) = ([0u16; 512], [0u16; 512]);
    let (mut name_len, mut domain_len) = (512, 512);
    let mut kind = 0;
    // SAFETY: les longueurs annoncées sont celles des tampons, et le SID est
    // libéré après usage.
    unsafe {
        check(ConvertStringSidToSidW(text.as_ptr(), &mut sid))?;
        let ok = check(LookupAccountSidW(
            null(),
            sid,
            name.as_mut_ptr(),
            &mut name_len,
            domain.as_mut_ptr(),
            &mut domain_len,
            &mut kind,
        ));
        LocalFree(sid);
        ok?;
    }
    if kind != SidTypeUser {
        return Err(other("ce compte n'est pas une personne"));
    }
    let text = |b: &[u16], n: u32| String::from_utf16_lossy(&b[..n as usize]);
    Ok((text(&name, name_len), text(&domain, domain_len)))
}

fn computer_name() -> String {
    let mut buffer = [0u16; 64];
    let mut len = 64;
    // SAFETY: `len` donne la taille du tampon.
    if unsafe { GetComputerNameW(buffer.as_mut_ptr(), &mut len) } == 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..len as usize])
}

/// Ouvre une session sans mot de passe (« S4U »), comme le Planificateur de
/// tâches de Windows. Elle donne accès aux fichiers locaux, pas au réseau.
fn silent_logon(account: &Account) -> io::Result<OwnedHandle> {
    let (name, domain) = lookup(account)?;
    let local = domain.eq_ignore_ascii_case(&computer_name());
    let ansi = |s: &'static [u8]| LSA_STRING {
        Length: s.len() as u16,
        MaximumLength: s.len() as u16,
        Buffer: s.as_ptr().cast_mut().cast(),
    };
    let nt = |code: NTSTATUS| {
        if code == 0 {
            Ok(())
        } else {
            // SAFETY: simple conversion d'un nombre.
            Err(io::Error::from_raw_os_error(
                unsafe { LsaNtStatusToWinError(code) } as i32,
            ))
        }
    };
    // Les deux textes doivent suivre la structure, dans un seul bloc.
    let texts: Vec<u16> = name.encode_utf16().chain(domain.encode_utf16()).collect();
    let (name_len, domain_len) = (
        name.encode_utf16().count() * 2,
        domain.encode_utf16().count() * 2,
    );
    let head = mem::size_of::<MSV1_0_S4U_LOGON>();
    let size = head + texts.len() * 2;
    let mut block = vec![0u64; size.div_ceil(8)];
    let base = block.as_mut_ptr().cast::<u8>();
    // SAFETY: `block` est aligné et assez grand pour la structure et les textes.
    // MSV1_0_S4U_LOGON et KERB_S4U_LOGON ont la même forme.
    unsafe {
        let at = base.add(head).cast::<u16>();
        at.copy_from_nonoverlapping(texts.as_ptr(), texts.len());
        let string = |offset: usize, len: usize| LSA_UNICODE_STRING {
            Length: len as u16,
            MaximumLength: len as u16,
            Buffer: at.add(offset / 2),
        };
        base.cast::<MSV1_0_S4U_LOGON>().write(MSV1_0_S4U_LOGON {
            MessageType: if local { MsV1_0S4ULogon } else { KerbS4ULogon },
            Flags: 0,
            UserPrincipalName: string(0, name_len),
            DomainName: string(name_len, domain_len),
        });
    }
    let mut lsa = null_mut();
    let mut mode = 0;
    // SAFETY: tous les pointeurs visent des variables vivantes. La connexion
    // est fermée dans tous les cas.
    unsafe {
        nt(LsaRegisterLogonProcess(
            &ansi(b"BackupMe"),
            &mut lsa,
            &mut mode,
        ))?;
        let result = (|| {
            let package = if local {
                ansi(b"MICROSOFT_AUTHENTICATION_PACKAGE_V1_0")
            } else {
                ansi(b"Kerberos")
            };
            let mut id = 0;
            nt(LsaLookupAuthenticationPackage(lsa, &package, &mut id))?;
            let mut source: TOKEN_SOURCE = mem::zeroed();
            for (to, from) in source.SourceName.iter_mut().zip(b"BackupMe") {
                *to = *from as _;
            }
            AllocateLocallyUniqueId(&mut source.SourceIdentifier);
            let (mut profile, mut profile_len) = (null_mut(), 0);
            let mut logon: LUID = mem::zeroed();
            let mut token = null_mut();
            let mut quotas: QUOTA_LIMITS = mem::zeroed();
            let mut sub = 0;
            nt(LsaLogonUser(
                lsa,
                &ansi(b"BackupMe"),
                NETWORK_LOGON,
                id,
                base.cast::<c_void>(),
                size as u32,
                null(),
                &source,
                &mut profile,
                &mut profile_len,
                &mut logon,
                &mut token,
                &mut quotas,
                &mut sub,
            ))?;
            if !profile.is_null() {
                LsaFreeReturnBuffer(profile);
            }
            Ok(owned(token))
        })();
        LsaDeregisterLogonProcess(lsa);
        result
    }
}

fn session(account: &Account, full: bool) -> io::Result<Session> {
    if let Some(token) = open_session(account) {
        return Ok(Session {
            token: with_rights(token, full)?,
            profile: null_mut(),
            interactive: true,
        });
    }
    let token = primary(raw(&silent_logon(account)?))?;
    let mut name = wide(lookup(account)?.0);
    // SAFETY: structure remplie de zéros, puis des champs exigés.
    let mut info: PROFILEINFOW = unsafe { mem::zeroed() };
    info.dwSize = mem::size_of::<PROFILEINFOW>() as u32;
    info.dwFlags = 1; // PI_NOUI
    info.lpUserName = name.as_mut_ptr();
    // SAFETY: `info` et `name` vivent pendant l'appel.
    unsafe { check(LoadUserProfileW(raw(&token), &mut info))? };
    let loaded = Session {
        token,
        profile: info.hProfile,
        interactive: false,
    };
    let token = with_rights(primary(raw(&loaded.token))?, full)?;
    let profile = loaded.profile;
    mem::forget(loaded);
    Ok(Session {
        token,
        profile,
        interactive: false,
    })
}

/// Paire de canaux. Seul le bout donné au programme est transmis.
fn pipe(child_reads: bool) -> io::Result<(OwnedHandle, File)> {
    let (mut read, mut write) = (null_mut(), null_mut());
    // SAFETY: rend deux poignées neuves en cas de succès.
    unsafe { check(CreatePipe(&mut read, &mut write, null(), 0))? };
    let (read, write) = (owned(read), owned(write));
    let (child, ours) = if child_reads {
        (read, write)
    } else {
        (write, read)
    };
    // SAFETY: la poignée est valide.
    unsafe {
        check(SetHandleInformation(
            raw(&child),
            HANDLE_FLAG_INHERIT,
            HANDLE_FLAG_INHERIT,
        ))?
    };
    Ok((child, File::from(ours)))
}

/// Lance `program` avec les droits de `account`. `open_files` lui donne les
/// pleins droits d'un administrateur, si ce compte les a.
pub fn spawn(
    account: &Account,
    program: &Path,
    args: &[&str],
    open_files: bool,
) -> io::Result<Worker> {
    // Les arguments viennent du service, jamais d'une requête.
    let line = std::iter::once(format!("\"{}\"", program.display()))
        .chain(args.iter().map(|a| (*a).to_owned()))
        .collect::<Vec<_>>()
        .join(" ");
    let mut line = wide(line);
    let program = wide(program);
    let session = session(account, open_files)?;
    let (child_in, input) = pipe(true)?;
    let (child_out, output) = pipe(false)?;
    let inherited = [raw(&child_in), raw(&child_out)];

    // SAFETY: les structures vivent jusqu'à la fin de l'appel, et chaque
    // ressource prise est rendue, même en cas d'échec.
    unsafe {
        let job = CreateJobObjectW(null(), null());
        check((!job.is_null()).into())?;
        let job = owned(job);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        check(SetInformationJobObject(
            raw(&job),
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            mem::size_of_val(&limits) as u32,
        ))?;

        let mut environment = null_mut();
        check(CreateEnvironmentBlock(
            &mut environment,
            raw(&session.token),
            0,
        ))?;
        let mut size = 0;
        InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size);
        let mut attributes = vec![0u64; size.div_ceil(8)];
        let list: LPPROC_THREAD_ATTRIBUTE_LIST = attributes.as_mut_ptr().cast();
        let mut desktop = wide(if session.interactive {
            "winsta0\\default"
        } else {
            ""
        });
        let mut start: STARTUPINFOEXW = mem::zeroed();
        start.StartupInfo.cb = mem::size_of::<STARTUPINFOEXW>() as u32;
        start.StartupInfo.lpDesktop = desktop.as_mut_ptr();
        start.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        start.StartupInfo.hStdInput = inherited[0];
        start.StartupInfo.hStdOutput = inherited[1];
        start.lpAttributeList = list;
        let mut made: PROCESS_INFORMATION = mem::zeroed();
        let result = (|| {
            check(InitializeProcThreadAttributeList(list, 1, 0, &mut size))?;
            let done = check(UpdateProcThreadAttribute(
                list,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                inherited.as_ptr().cast(),
                mem::size_of_val(&inherited),
                null_mut(),
                null(),
            ))
            .and_then(|()| {
                check(CreateProcessAsUserW(
                    raw(&session.token),
                    program.as_ptr(),
                    line.as_mut_ptr(),
                    null(),
                    null(),
                    1,
                    CREATE_NO_WINDOW
                        | CREATE_SUSPENDED
                        | CREATE_UNICODE_ENVIRONMENT
                        | EXTENDED_STARTUPINFO_PRESENT,
                    environment,
                    null(),
                    (&raw const start).cast(),
                    &mut made,
                ))
            });
            DeleteProcThreadAttributeList(list);
            done
        })();
        DestroyEnvironmentBlock(environment);
        result?;
        let (process, thread) = (owned(made.hProcess), owned(made.hThread));
        // Dans le groupe avant de démarrer : rien ne peut lui survivre.
        if let Err(e) = check(AssignProcessToJobObject(raw(&job), raw(&process))) {
            TerminateProcess(raw(&process), 1);
            return Err(e);
        }
        ResumeThread(raw(&thread));
        Ok(Worker {
            input: Some(input),
            output: Some(output),
            process: Process {
                process,
                job: Some(job),
                _session: session,
            },
        })
    }
}

/// Sans effet : Windows lance déjà le programme avec les bons droits.
pub fn drop_rights(_: &str) -> io::Result<()> {
    Ok(())
}

type Crypt = unsafe extern "system" fn(
    *const CRYPT_INTEGER_BLOB,
    *mut c_void,
    *mut CRYPT_INTEGER_BLOB,
) -> i32;

fn crypt(data: &[u8], f: Crypt) -> io::Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: data.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    // SAFETY: Windows lit `input` et rend un tampon, libéré après sa copie.
    unsafe {
        check(f(&input, null_mut(), &mut out))?;
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(v)
    }
}

/// Chiffre un secret pour le compte qui appelle, ici le système (DPAPI).
pub fn protect(secret: &[u8]) -> io::Result<Vec<u8>> {
    unsafe extern "system" fn f(
        i: *const CRYPT_INTEGER_BLOB,
        _: *mut c_void,
        o: *mut CRYPT_INTEGER_BLOB,
    ) -> i32 {
        CryptProtectData(
            i,
            null(),
            null(),
            null(),
            null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            o,
        )
    }
    crypt(secret, f)
}

pub fn unprotect(sealed: &[u8]) -> io::Result<Vec<u8>> {
    unsafe extern "system" fn f(
        i: *const CRYPT_INTEGER_BLOB,
        _: *mut c_void,
        o: *mut CRYPT_INTEGER_BLOB,
    ) -> i32 {
        CryptUnprotectData(
            i,
            null_mut(),
            null(),
            null(),
            null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            o,
        )
    }
    crypt(sealed, f)
}

pub fn on_battery() -> bool {
    // SAFETY: structure simple, remplie par Windows. 0 veut dire débranché.
    unsafe {
        let mut s: SYSTEM_POWER_STATUS = mem::zeroed();
        GetSystemPowerStatus(&mut s) != 0 && s.ACLineStatus == 0
    }
}

/// Lance un programme après l'accord d'un administrateur, demandé par
/// Windows, et attend sa fin.
pub fn run_as_admin(program: &Path, args: &[&str]) -> io::Result<()> {
    let (verb, file, line) = (wide("runas"), wide(program), wide(args.join(" ")));
    // SAFETY: les textes vivent pendant l'appel, et la poignée rendue est neuve.
    unsafe {
        let mut info: SHELLEXECUTEINFOW = mem::zeroed();
        info.cbSize = mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpParameters = line.as_ptr();
        info.nShow = if cfg!(debug_assertions) {
            SW_SHOWNORMAL
        } else {
            SW_HIDE
        };
        check(ShellExecuteExW(&mut info))?;
        if info.hProcess.is_null() {
            return Err(other("le programme n'a pas démarré"));
        }
        let process = owned(info.hProcess);
        WaitForSingleObject(raw(&process), INFINITE);
        let mut code = 0;
        check(GetExitCodeProcess(raw(&process), &mut code))?;
        if code == 0 {
            Ok(())
        } else {
            Err(other(format!("code {code}")))
        }
    }
}
