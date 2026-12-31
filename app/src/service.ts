import { invoke } from "@tauri-apps/api/core";
import type { StepName } from "./i18n";

// Doit rester identique à crates/core/src/protocol.rs.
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
interface Failure {
  type: "error";
  code: string;
  message: string;
}
interface Answers {
  status: Status;
  self_test: SelfTest;
  check_access: Access;
}

export async function call<C extends keyof Answers>(command: C): Promise<Answers[C]> {
  const answer = await invoke<Answers[C] | Failure>("call_service", { command });
  if (answer.type === "error") throw new Error(answer.message);
  return answer;
}
