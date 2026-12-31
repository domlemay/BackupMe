import type { Disk, Server } from "./api";
import { t } from "./i18n";
import { baseName, join } from "./rules";

export function diskName(d: Disk): string {
  const label = d.name.startsWith("/dev/") ? "" : d.name;
  if (d.mount === "/") return label || t.wizard.systemDisk;
  const short = /^[A-Za-z]:/.test(d.mount) ? d.mount.slice(0, 2) : baseName(d.mount);
  return label && label !== short ? `${label} (${short})` : short;
}

/** Disque qui contient ce dossier : le plus précis gagne. */
export function mountOf(folder: string, disks: Disk[]): string | undefined {
  const inside = (d: Disk): boolean =>
    folder === d.mount || folder.startsWith(/[\\/]$/.test(d.mount) ? d.mount : join(d.mount, ""));
  return disks.filter(inside).sort((a, b) => b.mount.length - a.mount.length)[0]?.mount;
}

/** Dossier d’une sauvegarde ou d’une copie, avec son serveur s’il y en a un. */
export function placeName(p: { folder: string; server: Server | null }): string {
  return p.server ? `${p.server.user}@${p.server.host}:${p.folder}` : p.folder;
}
