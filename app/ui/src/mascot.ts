// Mascot state machine (UI plan v3, section 8). The only artwork is the approved idle SVG (assets/main).
// State is shown by a caption, an accessible status line, and a small CSS cue on the art (data-state). One state at a time.
import { h } from './dom.js';
import { copy } from './copy.js';
import { reducedMotion, onSettings } from './store.js';

export type MascotState = 'idle' | 'greeting' | 'listening' | 'thinking' | 'working' | 'planning' | 'inspecting' | 'success' | 'problem' | 'refusal' | 'focus' | 'break' | 'warming';

export const MASCOT_STATES: MascotState[] = ['idle', 'greeting', 'listening', 'thinking', 'working', 'planning', 'inspecting', 'success', 'problem', 'refusal', 'focus', 'break', 'warming'];

const AUTO_RETURN: Partial<Record<MascotState, number>> = { greeting: 2000, success: 3000, refusal: 3000 };

// The idle art ships gzipped (on-disk budget); it is inflated once in the webview and cached as a blob URL.
const gzipped = new Map<string, Promise<string>>();
function loadGzipped(path: string): Promise<string> {
  let url = gzipped.get(path);
  if (!url) {
    url = fetch(path)
      .then((res) => new Response(res.body!.pipeThrough(new DecompressionStream('gzip'))).blob())
      .then((blob) => URL.createObjectURL(new Blob([blob], { type: 'image/svg+xml' })));
    gzipped.set(path, url);
  }
  return url;
}

export class Mascot {
  readonly img = h('img', { alt: '', draggable: 'false' });
  readonly art = h('div', { class: 'mascot-art' }, this.img);
  readonly status = h('span', { class: 'sr-only', role: 'status' });
  state: MascotState = 'idle';
  private timer = 0;
  private loading = false;
  private listeners = new Set<(s: MascotState) => void>();

  constructor() {
    this.render();
    onSettings(() => this.render());
  }

  /** Onboarding download/check: show the approved Loading art instead of idle. */
  setLoading(v: boolean): void {
    if (this.loading !== v) {
      this.loading = v;
      this.render();
    }
  }

  onChange(fn: (s: MascotState) => void): void {
    this.listeners.add(fn);
  }

  set(state: MascotState): void {
    window.clearTimeout(this.timer);
    this.state = state;
    this.render();
    this.listeners.forEach((fn) => fn(state));
    const back = AUTO_RETURN[state];
    if (back) this.timer = window.setTimeout(() => this.set('idle'), back);
  }

  private render(): void {
    // Reduce Motion: the SVG animates by itself, so swap to a still frame of the same artwork.
    if (reducedMotion()) this.show('public/mascot/idle-still.webp');
    else if (this.loading) this.show('public/mascot/loading.svg');
    else this.showGzipped('public/mascot/idle.svgz');
    this.art.dataset.state = this.state;
    this.status.textContent = copy.mascotLabel[this.state];
  }

  private pending = '';
  private show(src: string): void {
    this.pending = src;
    if (this.img.getAttribute('src') !== src) this.img.setAttribute('src', src);
  }

  private showGzipped(path: string): void {
    this.pending = path;
    loadGzipped(path).then((url) => {
      if (this.pending === path) this.img.setAttribute('src', url);
    });
  }
}
