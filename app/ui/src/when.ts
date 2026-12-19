// History labels for saved chats ("Yesterday", "2 days ago", "Last week"), built from the save time.

const DAY = 86400;

/** `updated` is Unix seconds from the core. Without it the label saved with the chat is kept. */
export function whenLabel(updated: number, saved: string, nowSeconds = Date.now() / 1000): string {
  if (!updated) return saved;
  const days = Math.floor(nowSeconds / DAY) - Math.floor(updated / DAY);
  if (days <= 0) return 'Today';
  if (days === 1) return 'Yesterday';
  if (days < 7) return `${days} days ago`;
  if (days < 14) return 'Last week';
  return new Date(updated * 1000).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' });
}
