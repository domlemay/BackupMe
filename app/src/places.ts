import type { Disk } from "./api";
import { t } from "./i18n";
import { baseName } from "./rules";

export function diskName(d: Disk): string {
  const label = d.name.startsWith("/dev/") ? "" : d.name;
  if (d.mount === "/") return label || t.wizard.systemDisk;
  const short = /^[A-Za-z]:/.test(d.mount) ? d.mount.slice(0, 2) : baseName(d.mount);
  return label && label !== short ? `${label} (${short})` : short;
}
