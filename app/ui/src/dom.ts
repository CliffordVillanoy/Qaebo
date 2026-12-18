// Safe DOM helpers: text is always set as text nodes, never parsed as HTML.
type Child = Node | string | null | false | undefined;
type Attrs = Record<string, unknown>;

export function h<K extends keyof HTMLElementTagNameMap>(tag: K, attrs: Attrs = {}, ...kids: Child[]): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === undefined || v === false || v === null) continue;
    if (k.startsWith('on') && typeof v === 'function') el.addEventListener(k.slice(2).toLowerCase(), v as EventListener);
    else if (k === 'class') el.className = String(v);
    else el.setAttribute(k, v === true ? '' : String(v));
  }
  for (const c of kids) if (c) el.append(c);
  return el;
}

/** Lucide icon copied to public/icons, drawn with a CSS mask so it follows currentColor. */
export function icon(name: string): HTMLSpanElement {
  const s = h('span', { class: 'icon', 'aria-hidden': 'true' });
  s.style.setProperty('--i', `url(public/icons/${name}.svg)`);
  return s;
}

export function clear(el: Element): void {
  while (el.firstChild) el.removeChild(el.firstChild);
}
