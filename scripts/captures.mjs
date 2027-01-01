// Refait les captures d'écran de la documentation et de l'aide.
//
//   node scripts/captures.mjs             toutes
//   node scripts/captures.mjs accueil     celles dont le nom contient ce mot
//
// L'interface est la vraie, compilée par Vite. Seules les réponses du programme
// sont remplacées par des données inventées : le dépôt est public, et aucune
// capture ne doit montrer un vrai fichier ou un vrai nom.
import { mkdirSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const app = join(root, "app");
const { chromium } = createRequire(import.meta.url)("playwright");
const { createServer } = await import(join(app, "node_modules/vite/dist/node/index.js"));

const NOW = "2027-01-14T14:05:00-05:00";
const GB = 1e9;
const at = (days, time) => {
  const d = new Date(`2027-01-14T${time}:00-05:00`);
  return new Date(d.getTime() + days * 86_400_000).toISOString();
};

/** Données inventées, dans la langue de la capture. */
function sample(lang) {
  const L = (fr, en) => (lang === "fr" ? fr : en);
  const home = "C:\\Users\\Alex";
  const disk = { free: 1.31e12, total: 2e12 };
  const folder = (name, size) => ({ name, path: `${home}\\${name}`, folder: true, hidden: false, size });
  const work = L("Documents de travail", "Work documents");
  const photos = L("Photos de famille", "Family photos");
  const books = L("Comptabilité", "Bookkeeping");
  const run = (days, time, seconds, added, more = {}) => ({
    started: at(days, time),
    finished: new Date(Date.parse(at(days, time)) + seconds * 1000).toISOString(),
    outcome: "success",
    files: 3142,
    bytes: 26.9 * GB,
    added: added * 1e6,
    problems: { count: 0, first: [] },
    error: null,
    upkeep: null,
    scheduled: true,
    ...more,
  });
  const place = `E:\\BackupMe\\${work}`;
  const daily = { every: "day", hour: 20, minute: 0 };
  const row = (id, name, more) => ({
    id,
    name,
    selection: { rules: {}, skip_temporary: true, skip_names: [] },
    format: "vault",
    folder: `E:\\BackupMe\\${name}`,
    server: null,
    room: null,
    runs: [],
    options: { schedule: daily, keep: "history", when_full: "stop", reserve: 0, paused: false },
    checked: at(-3, "20:06"),
    tried: at(-12, "20:08"),
    unreadable: null,
    copies: [],
    preparations: [],
    damaged: false,
    alerts: [],
    space: { ...disk, reserved: 0 },
    managed: true,
    next: at(0, "20:00"),
    state: { kind: "idle" },
    ...more,
  });
  const workRuns = [
    run(-1, "20:00", 134, 412),
    run(-2, "20:00", 71, 96),
    run(-3, "16:42", 188, 1120, { scheduled: false }),
    run(-4, "20:00", 64, 38),
    run(-5, "20:00", 58, 15),
    run(-6, "20:00", 1510, 24800),
  ];
  const size = { files: 18204, bytes: 212 * GB };
  const copies = [
    { id: "c1", folder: `${home}\\OneDrive\\BackupMe\\${work}`, server: null, when: { every: "backup" }, done: at(-1, "20:04"), error: null },
    { id: "c2", folder: `F:\\BackupMe\\${work}, archives`, server: null, when: { every: "month", keep: 6 }, done: at(-13, "20:05"), error: null },
  ];
  const rows = [
    row("travail", work, { runs: workRuns, copies }),
    row("photos", photos, {
      runs: [1, 2, 3, 4].map((n) => run(-7 * n, "14:00", 420, 2300 / n, size)),
      options: { schedule: { every: "week", weekday: 4, hour: 14, minute: 0 }, keep: "history", when_full: "stop", reserve: 0, paused: false },
      state: { kind: "running", progress: { percent_done: 0.64, total_files: 18204, files_done: 11650, total_bytes: 212 * GB, bytes_done: 135.7 * GB } },
    }),
    row("compta", books, {
      runs: [0, 0, 0, 0, 0].map((_, i) => run(0, `${String(14 - i).padStart(2, "0")}:00`, 9, 4 + i, { files: 684, bytes: 3.6 * GB })),
      options: { schedule: { every: "hour", minute: 0 }, keep: "history", when_full: "stop", reserve: 0, paused: false },
      next: at(0, "15:00"),
    }),
  ];
  const missing = { code: "vault_missing" };
  const failed = (days, time) =>
    run(days, time, 3, 0, { outcome: "failed", files: 0, bytes: 0, error: missing });
  const broken = row("travail", work, {
    runs: [failed(0, "13:15"), failed(-1, "20:00"), ...workRuns.slice(1)],
    alerts: [{ kind: "failed", error: missing }],
    space: null,
    next: at(0, "17:15"),
    state: { kind: "retrying" },
  });
  const suspect = row("travail", work, {
    runs: workRuns,
    alerts: [{ kind: "suspect", since: at(-1, "20:00"), lost: 2817, of: 3142 }],
  });
  const folders = [
    [L("Bureau", "Desktop"), 2.3],
    ["Documents", 26.9],
    [L("Images", "Pictures"), 118.4],
    [L("Musique", "Music"), 14.2],
    [L("Téléchargements", "Downloads"), 11.7],
    [L("Vidéos", "Videos"), 84],
  ];
  const inside = [
    [L("Clients", "Clients"), 14.2],
    [L("Contrats", "Contracts"), 1.8],
    [L("Factures", "Invoices"), 0.9],
    [L("Archives 2019 à 2023", "Archive 2019 to 2023"), 9.6],
  ];
  const version = (days, time, i) => ({
    id: `v${i}`,
    time: at(days, time),
    hostname: "PC-ALEX",
    paths: [`${home}\\Documents`],
    summary: { total_files_processed: 3142 - i * 7, total_bytes_processed: (26.9 - i * 0.2) * GB, data_added_packed: 0 },
  });
  const item = (name, state, bytes, isFolder = false) => ({
    name,
    path: `/C/Users/Alex/Documents/${name}`,
    folder: isFolder,
    size: bytes,
    state,
  });
  const entry = (id, action, days, time, seconds, name, more = {}) => ({
    id,
    action,
    state: "success",
    started: at(days, time),
    finished: seconds && new Date(Date.parse(at(days, time)) + seconds * 1000).toISOString(),
    backup: { [work]: "travail", [photos]: "photos", [books]: "compta" }[name] ?? null,
    name,
    scheduled: true,
    error: null,
    files: 0,
    added: 0,
    missing: 0,
    removed: 0,
    version: null,
    place: null,
    times: 1,
    ...more,
  });
  const history = [
    entry("h1", "backup", 0, "14:00", null, photos, { state: "running" }),
    entry("h2", "backup", 0, "14:00", 9, books, { files: 684, added: 4e6 }),
    entry("h3", "restore", 0, "10:32", 6, work, {
      version: at(-2, "20:00"),
      place: `${home}\\Documents\\${L("Entente fournisseur.pdf", "Supplier agreement.pdf")}`,
      scheduled: false,
    }),
    entry("h4", "backup", -1, "20:00", 134, work, { files: 3142, added: 412e6 }),
    entry("h5", "edit_options", -1, "16:20", 1, work, { scheduled: false }),
    entry("h6", "backup", -2, "09:00", 3, books, { state: "failed", error: missing, times: 3 }),
    entry("h7", "check", -3, "20:06", 310, work),
    entry("h8", "trial", -12, "20:08", 14, work, { files: 10, version: at(-12, "20:00") }),
  ];
  const test = ["prepare", "create_repository", "backup", "verify", "reject_wrong_password", "restore", "compare"];
  return {
    work,
    /** Sélecteurs des dossiers à cocher dans l'arbre. */
    picks: [L("Contrats", "Contracts"), L("Factures", "Invoices"), "Clients"],
    replies: {
      get_overview: {
        backups: rows,
        service: "ready",
        open_files: false,
        preferences: { speed: "quiet", limit: 0, wait_on_battery: true, late_days: 3, low_space: 10, notify_success: false, stay_active: true, start_with_session: true, check_updates: true, paused_until: null },
        os: "windows",
      },
      get_history: history,
      asked_view: null,
      places: {
        home,
        disks: [
          { mount: "C:\\", name: "Windows", free: 186 * GB, total: 512 * GB, removable: false },
          { mount: "E:\\", name: "Archives", ...disk, removable: true },
        ],
        clouds: [{ name: "OneDrive", path: `${home}\\OneDrive` }],
      },
      destination: { folder: place, ...disk, same_disk: false, in_use: false },
      // Un exemple qui se voit : cette clé n'ouvre rien.
      new_recovery_key: L("EXEM-PLE2-EXEM-PLE3-EXEM-PLE4", "SAMP-LE22-SAMP-LE33-SAMP-LE44"),
      versions: [
        version(-1, "20:00", 0),
        version(-2, "20:00", 1),
        version(-3, "16:42", 2),
        version(-7, "20:00", 3),
        version(-14, "20:00", 4),
        version(-31, "20:00", 5),
      ],
      browse: [
        item(L("Clients", "Clients"), "changed", 0, true),
        item(L("Factures", "Invoices"), "same", 0, true),
        item(L("Bail 2027.docx", "Lease 2027.docx"), "same", 84_000),
        item(L("Budget annuel.xlsx", "Yearly budget.xlsx"), "changed", 212_000),
        item(L("Entente fournisseur.pdf", "Supplier agreement.pdf"), "missing", 1_400_000),
      ],
      search: {
        found: [
          { ...item("Budget", "unknown", 0, true), modified: "", version: "v0", count: 6 },
          ...[["changed", 205_000, -3, 0, 2], ["changed", 181_000, -9, 3, 1], ["changed", 164_000, -33, 4, 2]].map(
            ([state, size, day, v, count]) => ({
              ...item(L("Budget annuel.xlsx", "Yearly budget.xlsx"), state, size),
              modified: at(day, "15:12"),
              version: `v${v}`,
              count,
            }),
          ),
          { ...item(L("Budget du chalet.xlsx", "Cottage budget.xlsx"), "missing", 48_000), modified: at(-40, "10:20"), version: "v4", count: 2 },
        ],
        more: false,
      },
      // Empreinte inventée.
      server_fingerprint: "SHA256:Exemple0Seulement1Exemple2Seulement3Exemple4x",
      close_vault: null,
      stop_measures: null,
      "plugin:app|version": "1.0.0",
      check_update: { current: "1.0.0", possible: true, version: null, notes: null },
    },
    lists: {
      [home]: folders.map(([n, s]) => folder(n, s * GB)),
      [`${home}\\Documents`]: inside.map(([n, s]) => folder(`Documents\\${n}`, s * GB)).map((f) => ({ ...f, name: f.path.split("\\").pop() })),
    },
    sizes: Object.fromEntries([
      [home, 257.5 * GB],
      ...folders.map(([n, s]) => [`${home}\\${n}`, s * GB]),
      ...inside.map(([n, s]) => [`${home}\\Documents\\${n}`, s * GB]),
    ]),
    service: {
      status: { type: "status", service_version: "1.0.0", restic_version: "0.20.0", uptime_seconds: 3 * 86400, os: "windows" },
      check_access: {
        type: "access",
        folders: ["Desktop", "Documents", "Downloads"].map((f) => ({ folder: f, readable: 1, denied: 0 })),
        engine: null,
      },
      self_test: {
        type: "self_test",
        ok: true,
        files: 4,
        bytes: 7340066,
        steps: test.map((step, i) => ({ step, ok: true, millis: [16, 1240, 706, 683, 457, 679, 4][i], detail: null })),
      },
    },
    broken,
    suspect,
    server: L("Serveur de test", "Test server"),
  };
}

/** Dans la page, à la place du programme : une commande inconnue est une erreur. */
function pretend(data) {
  let next = 1;
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  window.__TAURI_INTERNALS__ = {
    transformCallback: () => next++,
    async invoke(command, args) {
      if (command === "plugin:event|listen") return next++;
      if (command === "list_folder") return data.lists[args.path] ?? [];
      if (command === "call_service") return data.service[args.command];
      if (command === "measure") {
        const bytes = Object.entries(args.selection.rules)
          .filter(([, on]) => on)
          .reduce((sum, [path]) => sum + (data.sizes[path] ?? 0), 0);
        return { files: Math.round(bytes / 8_560_000), bytes, unreadable: 0 };
      }
      if (command in data.replies) return data.replies[command];
      throw new Error(`Commande sans réponse d'exemple : ${command}`);
    },
  };
}

const menu = (p, n) => p.locator("nav.side .entry").nth(n).click();
const next = (p) => p.locator("footer .primary").click();
const wizard = async (p, data, until) => {
  await p.locator("header .primary").click();
  await p.locator("main input[type=text]").fill(data.work);
  await p.locator(".tree .fold").nth(2).click();
  for (const name of data.picks) await p.locator(".pick", { hasText: name }).click();
  await p.locator(".total .small").waitFor();
  if (until === 0) return;
  await next(p);
  await p.locator(".space").waitFor();
  if (until === 1) return;
  await next(p);
  for (const n of [0, 1]) await p.locator("input[type=password]").nth(n).fill("exemple-seulement");
  await p.locator("main input[type=checkbox]").check();
  if (until === 2) return;
  await next(p);
  if (until === 3) return;
  await next(p);
};

/** `only` garde une partie de l'écran. `change` modifie les données d'exemple. */
const shots = [
  { name: "accueil" },
  { name: "creer-1-fichiers", go: (p, d) => wizard(p, d, 0) },
  { name: "creer-2-destination", go: (p, d) => wizard(p, d, 1) },
  {
    name: "serveur",
    go: async (p, d) => {
      await wizard(p, d, 1);
      await p.locator("main select").first().selectOption({ index: 3 });
      const fields = p.locator("main input");
      for (const [n, text] of ["vps.example.com", "22", "alex", "exemple-seulement"].entries()) await fields.nth(n).fill(text);
      await p.locator("main .actions .secondary").first().click();
      await p.locator("main .notice .path").waitFor();
    },
  },
  { name: "creer-3-protection", go: (p, d) => wizard(p, d, 2) },
  {
    name: "copies-lisibles",
    go: async (p, d) => {
      await wizard(p, d, 1);
      await next(p);
      await p.locator(".format input").nth(1).check();
    },
  },
  { name: "creer-4-horaire", go: (p, d) => wizard(p, d, 3) },
  { name: "creer-5-resume", go: (p, d) => wizard(p, d, 4) },
  { name: "details", go: (p) => p.locator(".title").first().click() },
  {
    name: "copies",
    go: async (p) => {
      await p.locator(".title").first().click();
      await p.locator("section.stack", { has: p.locator(".path") }).evaluate((e) => (e.style.padding = "20px"));
    },
    only: (p) => p.locator("section.stack", { has: p.locator(".path") }),
  },
  {
    name: "preparations",
    change: (d) => {
      d.replies.get_overview.backups[0].preparations = [
        { kind: "mysql", database: "boutique", user: "", host: "", port: null },
        { kind: "virtualbox", machine: d.server },
      ];
    },
    go: async (p) => {
      await p.locator(".title").first().click();
      await p.locator(".preparations .secondary").click();
      await p.locator(".preparations").evaluate((e) => (e.style.padding = "20px"));
    },
    only: (p) => p.locator(".preparations"),
  },
  {
    name: "probleme",
    change: (d) => (d.replies.get_overview.backups = [d.broken]),
    go: (p) => p.locator(".title").first().click(),
  },
  {
    name: "suspect",
    change: (d) => (d.replies.get_overview.backups = [d.suspect]),
    go: (p) => p.locator(".title").first().click(),
  },
  {
    name: "restaurer",
    go: async (p) => {
      await menu(p, 1);
      for (const n of [2, 4]) await p.locator(".items .pick").nth(n).click();
    },
  },
  {
    name: "chercher",
    go: async (p) => {
      await menu(p, 1);
      await p.locator("input[type=search]").fill("budget");
      await p.locator("form[role=search] button").click();
      await p.locator(".found").first().waitFor();
    },
  },
  {
    name: "mise-a-jour",
    change: (d) => (d.replies.check_update.version = "1.1.0"),
    go: async (p) => {
      await p.locator(".entry.update").click();
      await p.locator("dialog").waitFor();
    },
  },
  {
    name: "soutenir",
    go: async (p) => {
      await p.locator("nav .bottom .entry").click();
      await p.locator("dialog").waitFor();
    },
  },
  { name: "historique", go: (p) => menu(p, 2) },
  { name: "reglages", go: (p) => menu(p, 3) },
  {
    name: "installer-service",
    change: (d) => (d.replies.get_overview.service = "missing"),
    only: (p) => p.locator(".notice.wrap"),
  },
  {
    name: "service",
    go: (p) => menu(p, 3),
    only: (p) => p.locator("section.pad", { has: p.locator("dl") }).first(),
  },
  {
    name: "essai",
    go: async (p) => {
      await menu(p, 3);
      await p.locator("section.pad > .primary").click();
      await p.locator(".steps").waitFor();
    },
    only: (p) => p.locator("section.pad", { has: p.locator(".steps") }),
  },
  {
    name: "acces-mac",
    change: (d) => {
      const names = ["Desktop", "Documents", "Downloads", "Library/Mail", "Library/Mobile Documents", "/Volumes"];
      d.replies.get_overview.os = d.service.status.os = "macos";
      d.service.check_access.engine = names.map((folder) => ({ folder, readable: 0, denied: 1 }));
    },
    go: (p) => menu(p, 3),
    only: (p) => p.locator("section.pad", { has: p.locator(".warn") }),
  },
];

const WIDTH = 1000;
const filter = process.argv[2] ?? "";
const server = await createServer({
  root: app,
  configFile: join(app, "vite.config.ts"),
  logLevel: "error",
  plugins: [
    {
      // L'aide peut déjà montrer une image que ce script n'a pas encore faite.
      name: "images-a-faire",
      enforce: "pre",
      resolveId: (id) => (/[\\/]docs[\\/]images[\\/].+\.webp$/.test(id) ? "\0image" : undefined),
      load: (id) => (id === "\0image" ? 'export default ""' : undefined),
    },
  ],
  server: { port: 4179, strictPort: true },
});
await server.listen();
let count = 0;
async function capture(lang) {
  // La langue du navigateur décide du format des champs d'heure.
  const browser = await chromium.launch({
    args: [`--lang=${lang}-CA`],
    env: { ...process.env, LANGUAGE: `${lang}_CA` },
  });
  try {
    const dir = join(root, "docs/images", lang);
    mkdirSync(dir, { recursive: true });
    const context = await browser.newContext({
      locale: lang === "fr" ? "fr-CA" : "en-CA",
      timezoneId: "America/Toronto",
      viewport: { width: WIDTH, height: 700 },
      deviceScaleFactor: 2,
      reducedMotion: "reduce",
    });
    for (const shot of shots.filter((s) => s.name.includes(filter))) {
      const data = sample(lang);
      shot.change?.(data);
      const page = await context.newPage();
      page.setDefaultTimeout(10_000);
      const errors = [];
      page.on("pageerror", (e) => errors.push(e.message));
      page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
      await page.clock.setFixedTime(new Date(NOW));
      await page.addInitScript(pretend, data);
      await page.goto("http://localhost:4179/");
      await page.locator("main article, main .notice").first().waitFor();
      await shot.go?.(page, data);
      // La fenêtre prend la hauteur de son contenu, pour ne rien couper.
      const height = await page.evaluate(() => document.querySelector("main").scrollHeight);
      await page.setViewportSize({ width: WIDTH, height: Math.max(560, height) });
      await page.evaluate(async () => {
        document.activeElement?.blur();
        document.querySelector("main").scrollTo(0, 0);
        await document.fonts.ready;
      });
      await page.mouse.move(0, 0);
      await page.waitForTimeout(400);
      const png = await (shot.only ? shot.only(page) : page).screenshot();
      // WebP avec coins arrondis et contour, pour se détacher d'une page blanche.
      const webp = await page.evaluate(async (source) => {
        const image = new Image();
        image.src = `data:image/png;base64,${source}`;
        await image.decode();
        const canvas = document.createElement("canvas");
        [canvas.width, canvas.height] = [image.width, image.height];
        const c = canvas.getContext("2d");
        c.beginPath();
        c.roundRect(1, 1, image.width - 2, image.height - 2, 22);
        c.save();
        c.clip();
        c.drawImage(image, 0, 0);
        c.restore();
        c.strokeStyle = "#b4c2be";
        c.lineWidth = 2;
        c.stroke();
        return canvas.toDataURL("image/webp", 0.9).split(",")[1];
      }, png.toString("base64"));
      if (errors.length) throw new Error(`${lang}/${shot.name} : ${errors.join("\n")}`);
      writeFileSync(join(dir, `${shot.name}.webp`), Buffer.from(webp, "base64"));
      count++;
      await page.close();
    }
  } finally {
    await browser.close();
  }
}
try {
  await Promise.all(["fr", "en"].map(capture));
} finally {
  await server.close();
}
console.log(`${count} captures dans docs/images`);
