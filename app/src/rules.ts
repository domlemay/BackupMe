// Mêmes règles que crates/core/src/selection.rs : la plus proche décide.

export type Rules = Record<string, boolean>;
export type Check = "on" | "off" | "mixed";

const separator = (path: string) => (/^[A-Za-z]:/.test(path) || path.startsWith("\\\\") ? "\\" : "/");

function inside(path: string, folder: string): boolean {
  const sep = separator(folder);
  return path !== folder && path.startsWith(folder.endsWith(sep) ? folder : folder + sep);
}

/** Règle la plus proche au-dessus de `path`, sans compter la sienne. */
function inherited(rules: Rules, path: string): boolean {
  let best = "";
  for (const r of Object.keys(rules)) if (inside(path, r) && r.length > best.length) best = r;
  return best !== "" && rules[best] === true;
}

export function check(rules: Rules, path: string): Check {
  const on = rules[path] ?? inherited(rules, path);
  const mixed = Object.entries(rules).some(([r, v]) => v !== on && inside(r, path));
  return mixed ? "mixed" : on ? "on" : "off";
}

export function toggle(rules: Rules, path: string): Rules {
  const on = check(rules, path) !== "on";
  const next: Rules = {};
  for (const [r, v] of Object.entries(rules)) if (r !== path && !inside(r, path)) next[r] = v;
  if (inherited(next, path) !== on) next[path] = on;
  return next;
}

/** Éléments cochés qui ne sont pas déjà dans un autre élément coché. */
export function sources(rules: Rules): string[] {
  return Object.keys(rules)
    .filter((p) => rules[p] && !Object.keys(rules).some((o) => rules[o] && inside(p, o)))
    .sort();
}

export function baseName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path;
}

export function join(folder: string, name: string): string {
  const sep = separator(folder);
  return folder.endsWith(sep) ? folder + name : folder + sep + name;
}
