// `addons.request` / `addons.respond` (addons/addons.md): hands a request from one addon's page to another addon's
// background page and its answer back. Rust has already checked that the asker may ask (`addon_check_request`).

/** A request not answered in this long fails. */
const REQUEST_MS = 10 * 60_000;

type Waiting = { to: string; done: (result: unknown) => void; failed: (e: Error) => void };

/** Each addon's background page, once it has loaded: posts an event to it. */
const pages = new Map<string, (event: object) => void>();
/** Requests sent before the target's background page loaded, waiting for it. */
const early = new Map<string, (() => void)[]>();
const waiting = new Map<number, Waiting>();
let next = 0;

/** A background page that can take requests; the returned function is called when it closes. Requests still waiting
 *  on it then fail. */
export function registerBackground(addon: string, post: (event: object) => void): () => void {
  pages.set(addon, post);
  for (const send of early.get(addon) ?? []) send();
  early.delete(addon);
  return () => {
    if (pages.get(addon) === post) pages.delete(addon);
    for (const [id, w] of waiting) if (w.to === addon) w.failed(new Error(`"${addon}" closed before answering.`)), waiting.delete(id);
  };
}

/** Sends `message` (from another addon, or the app itself: null) to `to`'s background page as `{ koldron: 1, event: "request", from, id, message }`; resolves with
 *  its `addons.respond`. */
export function sendRequest(from: string | null, to: string, message: unknown): Promise<unknown> {
  return new Promise((resolve, reject) => {
    const id = ++next;
    const timer = setTimeout(() => {
      waiting.delete(id);
      reject(new Error(`"${to}" didn't answer within 10 minutes.`));
    }, REQUEST_MS);
    const stop = () => clearTimeout(timer);
    waiting.set(id, { to, done: (r) => (stop(), resolve(r)), failed: (e) => (stop(), reject(e)) });
    const send = () => waiting.has(id) && pages.get(to)?.({ koldron: 1, event: "request", from, id, message });
    if (pages.has(to)) send();
    else early.set(to, [...(early.get(to) ?? []), send]);
  });
}

/** `addons.respond` from `addon`'s background page: answers request `id` sent to it. */
export function respond(addon: string, id: number, result: unknown, error: string | null): void {
  const w = waiting.get(id);
  if (!w || w.to !== addon) throw new Error("No request with that id is waiting for this addon.");
  waiting.delete(id);
  if (error === null) w.done(result);
  else w.failed(new Error(error));
}

/** Every open page of each addon, once loaded: for events to the whole addon (`settings-changed`, `settings-button`). */
const frames = new Map<string, Set<(event: object) => void>>();

/** A page of `addon` loaded; the returned function is called when it closes. */
export function registerFrame(addon: string, post: (event: object) => void): () => void {
  const set = frames.get(addon) ?? new Set();
  frames.set(addon, set.add(post));
  return () => void set.delete(post);
}

/** Posts `event` to every open page of `addon`. */
export function sendToAddon(addon: string, event: object): void {
  for (const post of frames.get(addon) ?? []) post({ koldron: 1, ...event });
}
