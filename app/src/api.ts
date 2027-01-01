import { invoke } from "@tauri-apps/api/core";
import type { StepName } from "./i18n";

// Doit rester identique aux types de crates/core et aux commandes de src-tauri.

export interface Selection {
  rules: Record<string, boolean>;
  skip_temporary: boolean;
  skip_names: string[];
}
export interface Size {
  files: number;
  bytes: number;
  unreadable: number;
}
export interface Problems {
  count: number;
  first: string[];
  /** Certains noms sont refusés par la destination. */
  names?: boolean;
}
export interface Run {
  started: string;
  finished: string;
  outcome: "success" | "incomplete" | "failed" | "cancelled";
  files: number;
  bytes: number;
  added: number;
  problems: Problems;
  error: Failure | null;
  upkeep: Failure | null;
  /** Ce qui devait repartir après la sauvegarde n'est pas reparti. */
  after?: Failure | null;
  scheduled: boolean;
}
export type Schedule =
  | { every: "manual" }
  | { every: "hour"; minute: number }
  | { every: "day"; hour: number; minute: number }
  | { every: "week"; weekday: number; hour: number; minute: number }
  | { every: "month"; day: number; hour: number; minute: number };
export interface Options {
  schedule: Schedule;
  keep: "all" | "history" | "last";
  when_full: "stop" | "make_room";
  reserve: number;
  paused: boolean;
}
export type SupportPage = "payment" | "other";
export interface Preferences {
  speed: "quiet" | "normal" | "max";
  limit: number;
  wait_on_battery: boolean;
  late_days: number;
  low_space: number;
  notify_success: boolean;
  stay_active: boolean;
  start_with_session: boolean;
  check_updates: boolean;
  paused_until: string | null;
}
export type Alert =
  | { kind: "failed"; error: Failure | null }
  | { kind: "late"; days: number }
  | { kind: "copy_failed"; folder: string; error: Failure }
  | { kind: "after_failed"; error: Failure }
  | { kind: "damaged" }
  | { kind: "suspect"; since: string; lost: number; of: number }
  | { kind: "low_space"; free: number; total: number };
export type TaskState =
  | { kind: "idle" | "queued" | "retrying" }
  | { kind: "running"; progress: Progress | null };
/** Une sauvegarde, avec ce que le service et le disque en disent. */
export interface Row extends Backup {
  alerts: Alert[];
  space: { free: number; total: number; reserved: number } | null;
  managed: boolean;
  next: string | null;
  state: TaskState | null;
}
export type Action =
  | "create"
  | "backup"
  | "clean"
  | "check"
  | "trial"
  | "copy"
  | "quick_copy"
  | "restore"
  | "delete_version"
  | "edit_files"
  | "edit_options"
  | "edit_copies"
  | "edit_preparations"
  | "pause"
  | "resume"
  | "remove"
  | "preferences"
  | "export_settings"
  | "import_settings"
  | "pause_all"
  | "resume_all"
  | "install_service"
  | "remove_service"
  | "allow_open_files"
  | "deny_open_files";
/** Ce qu'un fichier de réglages a ajouté. */
export interface Imported {
  added: string[];
  known: string[];
  refused: string[];
  commands: number;
}
export interface Update {
  current: string;
  /** Faux dans une copie fabriquée à la main : rien ne peut être vérifié. */
  possible: boolean;
  version: string | null;
  notes: string | null;
}
/** Une action de l'historique. */
export interface Entry {
  id: string;
  action: Action;
  state: "running" | "success" | "incomplete" | "failed" | "cancelled" | "interrupted";
  started: string;
  finished: string | null;
  backup: string | null;
  name: string | null;
  scheduled: boolean;
  error: Failure | null;
  files: number;
  added: number;
  missing: number;
  removed: number;
  version: string | null;
  place: string | null;
  times: number;
}
export interface Overview {
  backups: Row[];
  service: "ready" | "outdated" | "missing";
  open_files: boolean;
  preferences: Preferences;
  os: string;
}
export type ServiceAction = "install" | "uninstall" | "allow_open_files" | "deny_open_files";
/** Coffre chiffré, ou les mêmes fichiers sans chiffrement. */
export type Format = "vault" | "plain";
export interface Backup {
  id: string;
  name: string;
  selection: Selection;
  format: Format;
  folder: string;
  server: Server | null;
  runs: Run[];
  options: Options;
  checked: string | null;
  tried: string | null;
  unreadable: string | null;
  damaged: boolean;
  copies: Copy[];
  preparations: Preparation[];
}
/** Base à exporter. Ce qui est vide suit les réglages de l'outil. */
export interface Database {
  database: string;
  user: string;
  host: string;
  port: number | null;
}
/** À faire avant et après chaque sauvegarde. */
export type Preparation =
  | ({ kind: "mysql" | "postgres" | "sqlserver" | "mongodb" | "redis" | "firebird" } & Database)
  | { kind: "virtualbox" | "parallels" | "libvirt" | "hyperv"; machine: string }
  | { kind: "sqlite" | "vmware"; file: string }
  | { kind: "command"; before: string; after: string };
/** Serveur ou VPS joint par SFTP. `fingerprint` : clé acceptée par la personne. */
export interface Server {
  host: string;
  port: number;
  user: string;
  fingerprint: string;
}
/** Le mot de passe sert une fois, puis il est oublié. */
export interface Account {
  server: Server;
  password: string;
  folder: string;
}
export interface NewBackup {
  name: string;
  selection: Selection;
  format: Format;
  destination: string;
  server: Server | null;
  options: Options;
}
export interface Destination {
  folder: string;
  free: number | null;
  total: number | null;
  same_disk: boolean;
  in_use: boolean;
}
export interface Disk {
  mount: string;
  name: string;
  free: number;
  total: number;
  removable: boolean;
}
export interface Cloud {
  name: string;
  path: string;
}
export type CopyWhen = { every: "backup" } | { every: "month"; keep: number };
/** Un autre endroit où la sauvegarde est copiée. */
export interface Copy {
  id: string;
  folder: string;
  server: Server | null;
  when: CopyWhen;
  done: string | null;
  error: Failure | null;
}
export interface FileEntry {
  name: string;
  path: string;
  folder: boolean;
  hidden: boolean;
  size: number;
}
export interface Version {
  id: string;
  time: string;
  hostname: string;
  paths: string[];
  summary: { total_files_processed: number; total_bytes_processed: number; data_added_packed: number };
}
export interface Item {
  name: string;
  path: string;
  folder: boolean;
  size: number;
  state: "same" | "changed" | "missing" | "unknown";
}
/** Un contenu d'un fichier trouvé dans les versions, ou un dossier. */
export interface Match extends Item {
  modified: string;
  /** Version la plus récente qui le contient. */
  version: string;
  count: number;
}
export interface Matches {
  found: Match[];
  more: boolean;
}
export interface Progress {
  percent_done: number;
  total_files: number;
  files_done: number;
  total_bytes: number;
  bytes_done: number;
  /** La copie est finie : il reste à remettre en marche ce qui a été arrêté. */
  closing: boolean;
}
export type Source = { kind: "known"; id: string } | { kind: "opened" };
export type Place = { kind: "beside" } | { kind: "replace" } | { kind: "folder"; folder: string };
export interface Restored {
  paths: string[];
  problems: Problems;
}
export type Failure =
  | { code: "not_enough_space"; required: number; free: number }
  | { code: "invalid_pattern"; pattern: string }
  | { code: "destination_unwritable" | "server_unreachable" | "other"; detail: string }
  | { code: "server_changed"; found: string }
  | {
      code: "preparation_failed";
      step: string;
      reason: "program_missing" | "failed" | "too_long" | "invalid" | "unsupported";
      detail: string;
    }
  | { code: "several_vaults"; names: string[] }
  | {
      code:
        | "invalid_name"
        | "name_taken"
        | "password_too_short"
        | "nothing_selected"
        | "sources_missing"
        | "destination_in_use"
        | "key_missing"
        | "wrong_password"
        | "vault_missing"
        | "disk_full"
        | "cancelled"
        | "not_found"
        | "invalid_schedule"
        | "busy"
        | "server_refused"
        | "server_no_keys"
        | "keychain_missing"
        | "too_many_rights"
        | "service_outdated"
        | "invalid_settings"
        | "deferred";
    };

export const api = {
  places: () => invoke<{ home: string; disks: Disk[]; clouds: Cloud[] }>("places"),
  listFolder: (path: string) => invoke<FileEntry[]>("list_folder", { path }),
  measure: (token: string, selection: Selection) =>
    invoke<Size | null>("measure", { token, selection }),
  stopMeasures: () => invoke<void>("stop_measures"),
  pickFolder: () => invoke<string | null>("pick_folder"),
  pickFile: (extension: string | null) => invoke<string | null>("pick_file", { extension }),
  destination: (value: NewBackup, serverPassword: string) =>
    invoke<Destination>("destination", { new: value, serverPassword }),
  serverFingerprint: (host: string, port: number) =>
    invoke<string>("server_fingerprint", { host, port }),
  reconnect: (id: string, copy: string | null, a: Account) =>
    invoke<void>("reconnect", { id, copy, server: a.server, serverPassword: a.password }),
  newRecoveryKey: () => invoke<string>("new_recovery_key"),
  saveRecoveryKey: (name: string, text: string) =>
    invoke<boolean>("save_recovery_key", { name, text }),
  print: () => invoke<void>("print_page"),
  exportSettings: (name: string) => invoke<boolean>("export_settings", { name }),
  importSettings: () => invoke<Imported | null>("import_settings"),
  checkUpdate: () => invoke<Update>("check_update"),
  installUpdate: () => invoke<void>("install_update"),
  overview: () => invoke<Overview>("get_overview"),
  history: () => invoke<Entry[]>("get_history"),
  setOptions: (id: string, options: Options) => invoke<void>("set_options", { id, options }),
  acceptChanges: (id: string) => invoke<void>("accept_changes", { id }),
  setPreferences: (preferences: Preferences) => invoke<void>("set_preferences", { preferences }),
  togglePause: () => invoke<void>("toggle_pause"),
  changeService: (action: ServiceAction) => invoke<void>("change_service", { action }),
  openDiskAccess: () => invoke<void>("open_disk_access"),
  openSupport: (page: SupportPage) => invoke<boolean>("open_support", { page }),
  /** `false` si la page de paiement ne répond pas. */
  openPayment: (title: string) => invoke<boolean>("open_payment", { title }),
  askedView: () => invoke<string | null>("asked_view"),
  cancelTask: (id: string) => invoke<void>("cancel_task", { id }),
  deleteVersion: (id: string, version: string, password: string) =>
    invoke<void>("delete_version", { id, version, password }),
  create: (value: NewBackup, password: string, recoveryKey: string, serverPassword: string) =>
    invoke<Backup>("create_backup", { new: value, password, recoveryKey, serverPassword }),
  updateSelection: (id: string, selection: Selection) =>
    invoke<void>("update_selection", { id, selection }),
  forget: (id: string, password: string) => invoke<void>("forget_backup", { id, password }),
  run: (id: string, password: string | null) => invoke<Run | null>("run_backup", { id, password }),
  addCopy: (id: string, folder: string, a: Account | null, when: CopyWhen) =>
    invoke<Copy>("add_copy", {
      id,
      folder: a?.folder ?? folder,
      server: a?.server ?? null,
      serverPassword: a?.password ?? "",
      when,
    }),
  removeCopy: (id: string, copy: string) => invoke<void>("remove_copy", { id, copy }),
  addPreparation: (id: string, preparation: Preparation) =>
    invoke<void>("add_preparation", { id, preparation }),
  removePreparation: (id: string, preparation: Preparation) =>
    invoke<void>("remove_preparation", { id, preparation }),
  quickCopy: (id: string, folder: string, verify: boolean) =>
    invoke<string>("quick_copy", { id, folder, verify }),
  cancel: () => invoke<void>("cancel_job"),
  openVault: (password: string, id: string | null, folder: string | null, a: Account | null = null) =>
    invoke<void>("open_vault", {
      id,
      folder,
      server: a?.server ?? null,
      serverPassword: a?.password ?? "",
      password,
    }),
  closeVault: () => invoke<void>("close_vault"),
  versions: (source: Source) => invoke<Version[]>("versions", { source }),
  search: (source: Source, text: string) => invoke<Matches>("search", { source, text }),
  browse: (source: Source, version: Version, folder: string) =>
    invoke<Item[]>("browse", { source, version, folder }),
  restore: (request: {
    source: Source;
    version: Version;
    items: string[];
    place: Place;
    label: string;
    password: string;
  }) => invoke<Restored>("restore", { request }),
  quit: () => invoke<void>("quit"),
};

export function failure(e: unknown): Failure {
  if (typeof e === "object" && e !== null && "code" in e) return e as Failure;
  return { code: "other", detail: String(e) };
}

// Le service. Doit rester identique à crates/core/src/protocol.rs.
export interface Status {
  type: "status";
  service_version: string;
  restic_version: string | null;
  uptime_seconds: number;
  os: string;
}
export interface SelfTest {
  type: "self_test";
  ok: boolean;
  files: number;
  bytes: number;
  steps: { step: StepName; ok: boolean; millis: number; detail: string | null }[];
}
export interface FolderAccess {
  folder: string;
  readable: number;
  denied: number;
}
export interface Access {
  type: "access";
  folders: FolderAccess[];
  engine: FolderAccess[] | null;
}
interface Answers {
  status: Status;
  self_test: SelfTest;
  check_access: Access;
}

export async function callService<C extends keyof Answers>(command: C): Promise<Answers[C]> {
  const answer = await invoke<Answers[C] | { type: "error"; message: string }>("call_service", {
    command,
  });
  if (answer.type === "error") throw new Error(answer.message);
  return answer;
}
