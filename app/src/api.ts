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
}
export interface Run {
  started: string;
  finished: string;
  outcome: "success" | "incomplete" | "failed" | "cancelled";
  files: number;
  bytes: number;
  added: number;
  problems: Problems;
}
export interface Backup {
  id: string;
  name: string;
  selection: Selection;
  folder: string;
  runs: Run[];
}
export interface NewBackup {
  name: string;
  selection: Selection;
  destination: string;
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
export interface Progress {
  percent_done: number;
  total_files: number;
  files_done: number;
  total_bytes: number;
  bytes_done: number;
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
  | { code: "destination_unwritable" | "other"; detail: string }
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
        | "not_found";
    };

export const api = {
  places: () => invoke<{ home: string; disks: Disk[] }>("places"),
  listFolder: (path: string) => invoke<FileEntry[]>("list_folder", { path }),
  measure: (token: string, selection: Selection) =>
    invoke<Size | null>("measure", { token, selection }),
  stopMeasures: () => invoke<void>("stop_measures"),
  pickFolder: () => invoke<string | null>("pick_folder"),
  destination: (value: NewBackup) => invoke<Destination>("destination", { new: value }),
  newRecoveryKey: () => invoke<string>("new_recovery_key"),
  saveRecoveryKey: (name: string, text: string) =>
    invoke<boolean>("save_recovery_key", { name, text }),
  print: () => invoke<void>("print_page"),
  list: () => invoke<Backup[]>("list_backups"),
  create: (value: NewBackup, password: string, recoveryKey: string) =>
    invoke<Backup>("create_backup", { new: value, password, recoveryKey }),
  updateSelection: (id: string, selection: Selection) =>
    invoke<void>("update_selection", { id, selection }),
  forget: (id: string, password: string) => invoke<void>("forget_backup", { id, password }),
  run: (id: string, password: string | null) => invoke<Run>("run_backup", { id, password }),
  cancel: () => invoke<void>("cancel_job"),
  openVault: (password: string, id: string | null, folder: string | null) =>
    invoke<void>("open_vault", { id, folder, password }),
  closeVault: () => invoke<void>("close_vault"),
  versions: (source: Source) => invoke<Version[]>("versions", { source }),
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
