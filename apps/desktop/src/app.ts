export {};
type Item = { path: string; directory: boolean; size: number };
type Catalog = Record<string, Record<string, string>>;
declare global {
  interface Window {
    __TAURI__: { core: { invoke<T>(command: string, args: object): Promise<T> } };
  }
}

const catalogs: Catalog = await (await fetch("./locales.json")).json();
const get = <T extends HTMLElement = HTMLElement>(id: string) => document.getElementById(id) as T;
const language = get<HTMLSelectElement>("language");
const theme = get<HTMLSelectElement>("theme");
const query = get<HTMLInputElement>("query");
const list = document.querySelector("ul")!;
const actions = ["create", "list", "import", "export", "convert", "verify", "change-password"];
const t = (key: string) => catalogs[language.value][key] ?? catalogs.en[key];
let op = "create";
let files: Item[] = [];
let ascending = true;
let grid = false;
let generation = 0;
let idle: number;
let busy = false;

function message(key = "", error = false) {
  get("status").classList.toggle("error", error);
  get("status").textContent = key ? t(key) : "";
}

function reset() {
  generation++;
  files = [];
  list.replaceChildren();
  query.value = "";
  get("results").hidden = true;
  document.querySelectorAll<HTMLInputElement>("fieldset input").forEach(input => input.value = "");
  message();
}

function restartTimer() {
  clearTimeout(idle);
  idle = window.setTimeout(reset, 180000);
}
for (const event of ["keydown", "pointerdown", "input"]) document.addEventListener(event, restartTimer);

function field(id: string, key: string, kinds: string[] = []) {
  const label = document.createElement("label");
  label.htmlFor = id;
  label.textContent = t(key);
  const bar = document.createElement("div");
  bar.className = "bar";
  const input = document.createElement("input");
  input.id = id;
  input.required = true;
  input.spellcheck = false;
  input.type = kinds.length ? "text" : "password";
  input.autocomplete = "off";
  bar.append(input);
  for (const kind of kinds) {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = t(kind === "save" ? "choose" : kind);
    button.onclick = async () => {
      const current = generation;
      const path = await window.__TAURI__.core.invoke<string | null>("choose", { kind });
      if (path && current === generation) {
        input.value = path;
        input.dispatchEvent(new Event("input", { bubbles: true }));
      }
    };
    bar.append(button);
  }
  get("inputs").append(label, bar);
}

function render() {
  reset();
  document.documentElement.lang = language.value;
  document.querySelectorAll<HTMLElement>("[data-t]").forEach(el => el.textContent = t(el.dataset.t!));
  const nav = document.querySelector("nav")!;
  nav.setAttribute("aria-label", t("actions"));
  nav.replaceChildren();
  for (const action of actions) {
    const button = document.createElement("button");
    button.textContent = t(action);
    button.setAttribute("aria-pressed", String(action === op));
    button.onclick = () => {
      const path = get<HTMLInputElement>("path").value;
      const reuse = op !== "create" && action !== "create";
      op = action;
      render();
      if (reuse) get<HTMLInputElement>("path").value = path;
      get("path").focus();
    };
    nav.append(button);
  }
  get("heading").textContent = get("submit").textContent = t(op);
  const inputs = get("inputs");
  inputs.replaceChildren();
  const create = op === "create";
  field("path", create ? "newVault" : "vault", create ? ["save"] : ["file", "folder"]);
  get("path").oninput = () => {
    files = [];
    list.replaceChildren();
    get("results").hidden = true;
    message();
  };
  if (op === "import") field("other", "source", ["file", "folder"]);
  if (op === "export") field("other", "destination", ["save"]);
  if (op === "convert") field("other", "newVault", ["save"]);
  if (create || op === "convert") {
    const label = document.createElement("label");
    label.htmlFor = "storage";
    label.textContent = t("layout");
    const storage = document.createElement("select");
    storage.id = "storage";
    storage.add(new Option(t("single"), "single"));
    storage.add(new Option(t("chunked"), "chunked"));
    storage.value = op === "convert" ? "chunked" : "single";
    inputs.append(label, storage);
  }
  if (!create) field("password", "password");
  if (create || op === "change-password") {
    field("next", "newPassword");
    field("repeat", "repeat");
  }
  query.placeholder = t("search");
  query.setAttribute("aria-label", t("search"));
}

function showFiles() {
  const lang = language.value;
  const needle = query.value.toLocaleLowerCase(lang);
  const collator = new Intl.Collator(lang, { numeric: true });
  const units = new Intl.NumberFormat(lang, { style: "unit", unit: "byte" });
  const visible = files.filter(e => e.path.toLocaleLowerCase(lang).includes(needle));
  visible.sort((a,b) => collator.compare(a.path,b.path) * (ascending ? 1 : -1));
  list.replaceChildren();
  list.classList.toggle("grid", grid);
  get("layout").textContent = t(grid ? "rows" : "grid");
  get("sort").textContent = t("sort") + (ascending ? " ↑" : " ↓");
  message(visible.length ? "" : "empty");
  for (const item of visible) {
    const li = document.createElement("li");
    const size = document.createElement("span");
    size.textContent = item.directory ? t("folder") : units.format(item.size);
    li.textContent = item.path;
    li.append(size);
    list.append(li);
  }
}

document.querySelector("form")!.onsubmit = async event => {
  event.preventDefault();
  if (busy) return;
  const value = (id: string) => get<HTMLInputElement>(id)?.value ?? "";
  const request = { op, path: value("path"), other: value("other"), password: value("password"),
    next: value("next"), chunked: value("storage") === "chunked" };
  const invalid = (op === "create" || op === "change-password") &&
    (request.next !== value("repeat") || [...request.next].length < 12);
  document.querySelectorAll<HTMLInputElement>("input[type=password]").forEach(el => el.value = "");
  if (invalid) return message("mismatch", true);
  const current = ++generation;
  const controls = document.querySelectorAll<HTMLButtonElement>("nav button, #submit, #language, fieldset");
  busy = true;
  controls.forEach(el => el.disabled = true);
  files = [];
  list.replaceChildren();
  get("results").hidden = true;
  message("busy");
  try {
    const pending = window.__TAURI__.core.invoke<Item[]>("execute", { request });
    request.password = request.next = "";
    const result = await pending;
    if (generation !== current) return;
    if (op === "list") {
      files = result;
      get("results").hidden = false;
      showFiles();
    } else message("done");
  } catch {
    if (generation === current) message("error", true);
  } finally {
    busy = false;
    controls.forEach(el => el.disabled = false);
  }
};

get("clear").onclick = reset;
get("sort").onclick = () => { ascending = !ascending; showFiles(); };
get("layout").onclick = () => { grid = !grid; showFiles(); };
query.oninput = showFiles;
for (const [code, messages] of Object.entries(catalogs)) language.add(new Option(messages.name, code));
language.value = [localStorage.language, ...navigator.languages.map(s => s.split("-")[0]), "en"]
  .find(code => Object.hasOwn(catalogs, code));
language.onchange = () => { localStorage.language = language.value; render(); };
theme.value = localStorage.theme || "auto";
document.documentElement.dataset.theme = theme.value;
theme.onchange = () => document.documentElement.dataset.theme = localStorage.theme = theme.value;
render();
restartTimer();
