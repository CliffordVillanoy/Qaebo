export type Theme = 'system' | 'light' | 'dark';
export type Motion = 'system' | 'reduce' | 'full';
export type Response = 'default' | 'concise' | 'formal' | 'explanatory';
export type Nudges = 'default' | 'minimal' | 'proactive';

const KEY = 'qaebo-proto-settings';
const state: { theme: Theme; motion: Motion; response: Response; nudges: Nudges; notch: boolean; shiftAlert: boolean } = { theme: 'system', motion: 'system', response: 'default', nudges: 'default', notch: false, shiftAlert: true };
const listeners = new Set<() => void>();
const mq = matchMedia('(prefers-reduced-motion: reduce)');

try {
  const saved = JSON.parse(localStorage.getItem(KEY) ?? '{}');
  if (['system', 'light', 'dark'].includes(saved.theme)) state.theme = saved.theme;
  if (['system', 'reduce', 'full'].includes(saved.motion)) state.motion = saved.motion;
  if (['default', 'concise', 'formal', 'explanatory'].includes(saved.response)) state.response = saved.response;
  if (['default', 'minimal', 'proactive'].includes(saved.nudges)) state.nudges = saved.nudges; // an older saved 'normal' falls back to default
  if (typeof saved.notch === 'boolean') state.notch = saved.notch;
  if (typeof saved.shiftAlert === 'boolean') state.shiftAlert = saved.shiftAlert;
} catch { /* no saved settings */ }

export const settings = state;
export const onSettings = (fn: () => void): void => { listeners.add(fn); };

export function apply(): void {
  const root = document.documentElement;
  if (state.theme === 'system') root.removeAttribute('data-theme'); else root.setAttribute('data-theme', state.theme);
  if (state.motion === 'system') root.removeAttribute('data-motion'); else root.setAttribute('data-motion', state.motion);
}

export function setSetting<K extends keyof typeof state>(key: K, value: (typeof state)[K]): void {
  state[key] = value;
  try { localStorage.setItem(KEY, JSON.stringify(state)); } catch { /* storage unavailable */ }
  apply();
  listeners.forEach((fn) => fn());
}

export function reducedMotion(): boolean {
  return state.motion === 'reduce' || (state.motion === 'system' && mq.matches);
}
mq.addEventListener('change', () => listeners.forEach((fn) => fn()));
