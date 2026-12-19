// Loads everything the screens keep in storage (SPEC-005). Called at start-up and again after a repair.

import { storage } from './storageapi.js';
import { loadArtifacts } from './artifacts.js';
import { loadNotes } from './notes.js';
import { loadTasks } from './tasks.js';
import { loadSettings } from './store.js';

/** Returns the storage status: "ready", "needs_repair", or "not_ready" before the user has confirmed a folder. */
export async function loadAll(): Promise<string> {
  const status = await storage.status();
  if (!status.ok || status.value !== 'ready') return status.ok ? status.value : status.error;
  await Promise.all([loadArtifacts(), loadNotes(), loadTasks(), loadSettings()]);
  return 'ready';
}
