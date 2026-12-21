export type Theme = 'system' | 'light' | 'dark';
export type Motion = 'system' | 'reduce' | 'full';
export type Response = 'default' | 'concise' | 'formal' | 'explanatory';
export type Nudges = 'default' | 'minimal' | 'proactive';

import { storage } from './storageapi.js';

// localStorage only mirrors the settings so the theme is right on the first paint; storage is the source of truth.
const KEY = 'qaebo-proto-settings';
const state: { theme: Theme; motion: Motion; response: Response; nudges: Nudges; notch: boolean; shiftAlert: boolean } = {
  theme: 'system',
  motion: 'system',
  response: 'default',
  nudges: 'default',
  notch: false,
  shiftAlert: true,
};
const listeners = new Set<() => void>();
const mq = matchMedia('(prefers-reduced-motion: reduce)');

// eslint-disable-next-line @typescript-eslint/no-explicit-any
function merge(saved: Record<string, any>): void {
  if (['system', 'light', 'dark'].includes(saved.theme)) state.theme = saved.theme;
  if (['system', 'reduce', 'full'].includes(saved.motion)) state.motion = saved.motion;
  if (['default', 'concise', 'formal', 'explanatory'].includes(saved.response)) state.response = saved.response;
  if (['default', 'minimal', 'proactive'].includes(saved.nudges)) state.nudges = saved.nudges; // an older saved 'normal' falls back to default
  if (typeof saved.notch === 'boolean') state.notch = saved.notch;
  if (typeof saved.shiftAlert === 'boolean') state.shiftAlert = saved.shiftAlert;
}
try {
  merge(JSON.parse(localStorage.getItem(KEY) ?? '{}'));
} catch {
  /* no saved settings */
}

/** Loads the saved settings (desktop app). Storage holds text, so true/false come back as words. */
export async function loadSettings(): Promise<void> {
  const res = await storage.settingAll();
  if (!res.ok) return;
  merge(Object.fromEntries(Object.entries(res.value).map(([k, v]) => [k, v === 'true' ? true : v === 'false' ? false : v])));
  apply();
  listeners.forEach((fn) => fn());
}

export const settings = state;
export const onSettings = (fn: () => void): void => {
  listeners.add(fn);
};

export function apply(): void {
  const root = document.documentElement;
  if (state.theme === 'system') root.removeAttribute('data-theme');
  else root.setAttribute('data-theme', state.theme);
  if (state.motion === 'system') root.removeAttribute('data-motion');
  else root.setAttribute('data-motion', state.motion);
}

export function setSetting<K extends keyof typeof state>(key: K, value: (typeof state)[K]): void {
  state[key] = value;
  try {
    localStorage.setItem(KEY, JSON.stringify(state));
  } catch {
    /* storage unavailable */
  }
  void storage.settingSet(String(key), String(value));
  apply();
  listeners.forEach((fn) => fn());
}

export function reducedMotion(): boolean {
  return state.motion === 'reduce' || (state.motion === 'system' && mq.matches);
}
mq.addEventListener('change', () => listeners.forEach((fn) => fn()));
