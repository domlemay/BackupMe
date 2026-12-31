import "@fontsource-variable/hanken-grotesk";
import "./style.css";
import { helpView } from "./help";
import { duration, locale, t } from "./i18n";
import { call, type Access, type SelfTest, type Status } from "./service";

document.documentElement.lang = locale;

type Child = Node | string;
function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className = "",
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) node.className = className;
  node.append(...children);
  return node;
}

function button(label: string, className: string, onClick: () => void): HTMLButtonElement {
  const b = el("button", className, label);
  b.type = "button";
  b.addEventListener("click", onClick);
  return b;
}

const statusCard = el("section", "card");
statusCard.setAttribute("aria-live", "polite");
const testResult = el("div");
testResult.setAttribute("aria-live", "polite");
const testButton = button(t.runTest, "primary", () => void runTest());
const testCard = el(
  "section",
  "card",
  el("h2", "", t.test),
  el("p", "", t.testIntro),
  testButton,
  testResult,
);
const accessList = el("dl");
const accessCard = el(
  "section",
  "card",
  el("h2", "", t.access),
  el("p", "", t.accessIntro),
  accessList,
);

const mark = el("span", "mark");
mark.setAttribute("aria-hidden", "true");
const views = [
  {
    label: t.nav,
    view: el("div", "", el("h1", "", t.title), el("p", "", t.intro), statusCard, testCard, accessCard),
  },
  { label: t.help, view: helpView() },
];
const tabs = views.map(({ label }, i) => button(label, "tab", () => show(i)));
function show(index: number): void {
  views.forEach(({ view }, i) => (view.hidden = i !== index));
  tabs.forEach((tab, i) => {
    if (i === index) tab.setAttribute("aria-current", "page");
    else tab.removeAttribute("aria-current");
  });
  window.scrollTo(0, 0);
}
show(0);
document
  .querySelector("#app")!
  .append(
    el("nav", "side", el("div", "logo", mark, "BackupMe"), ...tabs),
    el("main", "", ...views.map(({ view }) => view)),
  );

function row(label: string, value: string, state = ""): Node[] {
  return [el("dt", "", label), el("dd", state, value)];
}

function showStatus(s: Status): void {
  statusCard.replaceChildren(
    el("h2", "good", t.running),
    el(
      "dl",
      "",
      ...row(t.version, s.service_version),
      ...row(t.restic, s.restic_version ?? t.resticMissing, s.restic_version ? "" : "bad"),
      ...row(t.uptime, duration(s.uptime_seconds)),
    ),
  );
}

function showAccess(a: Access): void {
  accessList.replaceChildren(
    // Ce que restic peut lire décide de la sauvegarde.
    ...(a.engine ?? a.folders).flatMap(({ folder, readable, denied }) => {
      const label = t.folders[folder] ?? folder;
      if (readable && denied) return row(label, t.partial, "warn");
      if (denied) return row(label, t.denied, "bad");
      return readable ? row(label, t.allowed, "good") : row(label, t.absent);
    }),
  );
}

function showTest(r: SelfTest): void {
  testResult.replaceChildren(
    el("p", r.ok ? "good" : "bad", r.ok ? t.testOk : t.testFailed),
    el(
      "ol",
      "",
      ...r.steps.map((s) =>
        el(
          "li",
          s.ok ? "good" : "bad",
          el("span", "", t.steps[s.step] + (s.detail ? ` : ${s.detail}` : "")),
          el("span", "time", `${s.millis} ms`),
        ),
      ),
    ),
  );
}

async function refresh(): Promise<void> {
  statusCard.replaceChildren(el("h2", "", t.checking));
  testCard.hidden = accessCard.hidden = true;
  try {
    showStatus(await call("status"));
    showAccess(await call("check_access"));
    testCard.hidden = accessCard.hidden = false;
  } catch (e) {
    console.error(e);
    statusCard.replaceChildren(
      el("h2", "bad", t.unreachable),
      el("p", "", t.unreachableHelp),
      button(t.retry, "secondary", () => void refresh()),
    );
  }
}

async function runTest(): Promise<void> {
  testButton.disabled = true;
  testButton.textContent = t.testing;
  testResult.replaceChildren();
  try {
    showTest(await call("self_test"));
  } catch (e) {
    testResult.replaceChildren(el("p", "bad", `${t.testFailed} : ${String(e)}`));
  } finally {
    testButton.disabled = false;
    testButton.textContent = t.runTest;
  }
}

void refresh();
