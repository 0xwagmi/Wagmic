import { invoke } from "@tauri-apps/api/core";
import { get, writable } from "svelte/store";

export const colors = { Violet:"#b197ff", Blue:"#83baff", Mint:"#73daba", Peach:"#ffb180", Rose:"#f795b8" };
export type Pad = {
  id: number;
  soundPath: string | null;
  name: string;
  color: keyof typeof colors;
  hotkey: string;
  canonical: string | null;
  error: string;
};

const storage = "sb.pads";
export function empty(id: number): Pad {
  return { id, soundPath:null, name:"", color:"Violet", hotkey:"", canonical:null, error:"" };
}

export function restore(raw: unknown): Pad[] {
  return Array.from({ length:16 }, (_, id) => {
    const p = Array.isArray(raw) && raw[id];
    if (typeof p?.soundPath !== "string" || !p.soundPath.trim() || p.soundPath.includes("\0")) return empty(id);
    return {
      ...empty(id), soundPath:p.soundPath,
      name: (typeof p.name === "string" && p.name.trim()) || p.soundPath.split(/[\\/]/).pop(),
      hotkey: typeof p.hotkey === "string" ? p.hotkey.trim() : "",
      color: typeof p.color === "string" && Object.hasOwn(colors,p.color) ? p.color : "Violet",
    };
  });
}

function initial() {
  try { return restore(JSON.parse(localStorage.getItem(storage) || "[]")); }
  catch { return restore(null); }
}
export const pads = writable<Pad[]>(initial());
export const warning = writable("");
export const readPads = () => get(pads);
export const capturing = writable(false);

const mods = ["Ctrl","Alt","Shift","Super"];
const functionKey = /^F([1-9]|1\d|2[0-4])$/;
const punctuation: Record<string,string> = {
  Minus:"-", Equal:"=", BracketLeft:"[", BracketRight:"]", Backslash:"\\", Semicolon:";",
  Quote:"'", Comma:",", Period:".", Slash:"/", Backquote:"\x60"
};
function token(code:string) {
  if (/^Key[A-Z]$|^Digit\d$/.test(code)) return code.slice(-1);
  if (/^Numpad\d$/.test(code)) return "Num"+code.slice(-1);
  if (code.startsWith("Arrow")) return code.slice(5);
  return Object.hasOwn(punctuation,code) ? punctuation[code] : code;
}
export function chord(e: KeyboardEvent) {
  return [...mods.filter((_,i) => [e.ctrlKey,e.altKey,e.shiftKey,e.metaKey][i]),token(e.code)].join("+");
}
function normalize(value:string) {
  const parts = value.split("+");
  const key = token(parts.pop() || "");
  if (parts.some(m => !mods.includes(m)) || new Set(parts).size !== parts.length) return "";
  if (!functionKey.test(key) && !Object.values(punctuation).includes(key) &&
      !/^([A-Z0-9]|Num\d|NumpadEnter|Space|Enter|Tab|Up|Down|Left|Right|Home|End|PageUp|PageDown|Insert|Delete)$/.test(key)) return "";
  return [...mods.filter(m => parts.includes(m)),key].join("+");
}
export function conflict(value:string, id:number, list:Pad[]) {
  const key = normalize(value);
  if (!key) return "Unsupported shortcut";
  if (!functionKey.test(key.split("+").pop()!) && !/(Ctrl|Alt|Super)\+/.test(key))
    return "Add Ctrl, Alt or Super, or use an F-key";
  if (["Alt+Tab","Alt+F4","Ctrl+Alt+Delete","Super+Tab","Super+L","Super+Q"].includes(key))
    return "Reserved system shortcut";
  const other = list.find(p => p.id !== id && normalize(p.hotkey) === key);
  return other ? "Already on pad " + (other.id+1) : "";
}

// Persist user edits immediately. Native results belong to shortcuts, not a
// snapshot of the grid: a slow response must never undo a rename or swap.
let registered = new Map<string,string>();
let wanted:string[] = [];
let running = false;
let revision = 0;
function annotate(list:Pad[], results:Map<string,string>) {
  return list.map((p,i) => {
    const key = normalize(p.hotkey);
    const problem = p.hotkey && conflict(p.hotkey,i,list.slice(0,i));
    const result = results.get(key);
    const error = problem || (result === "!invalid" ? "Invalid shortcut" :
      result === "!duplicate" ? "Duplicate shortcut" :
      result === "!occupied" ? "Shortcut in use or reserved by your system" :
      result === "!failed" ? "Shortcut registration failed" : "");
    return {...p, error, canonical: error ? null : result || null};
  });
}

export function registerHotkeys(force = false) {
  const list = readPads();
  const next = annotate(list,new Map()).filter(p => p.hotkey && !p.error).map(p => normalize(p.hotkey)).sort();
  const changed = JSON.stringify(next) !== JSON.stringify(wanted);
  wanted = next;
  if (!changed && !force) return;
  // Only keep results for unchanged bindings until the native response arrives.
  for (const key of registered.keys()) if (!next.includes(key)) registered.delete(key);
  pads.set(annotate(list,registered));
  revision++;
  if (!running) void reconcile();
}

async function reconcile() {
  running = true;
  while (true) {
    const version = revision;
    const keys = wanted;
    let results: string[];
    try {
      results = await invoke<string[]>("set_hotkeys",{ accelerators:keys });
      warning.set("");
    } catch (e) {
      warning.set(String(e));
      results = keys.map(() => "!failed");
    }
    if (version !== revision) continue;
    registered = new Map(keys.map((k,i) => [k,results[i] || "!occupied"]));
    pads.set(annotate(readPads(),registered));
    if (version === revision) break;
  }
  running = false;
}

export const saveWarning = writable("");
export function save(list:Pad[]) {
  const before = readPads();
  const keysChanged = list.some((p,i) => p.hotkey !== before[i].hotkey);
  const next = list.map((p,id) => ({...p,id}));
  pads.set(keysChanged ? annotate(next,registered) : next);
  try {
    localStorage.setItem(storage,JSON.stringify(next.map(({id,soundPath,name,color,hotkey}) =>
      ({id,soundPath,name,color,hotkey}))));
    saveWarning.set("");
  } catch { saveWarning.set("Storage unavailable. Changes will last only for this session."); }
  if (keysChanged) registerHotkeys();
}

export function padForAccelerator(list: Pad[], accel: string) {
  return get(capturing) ? -1 : list.findIndex(p => p.canonical === accel);
}
