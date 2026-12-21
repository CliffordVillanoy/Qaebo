// Typed calls to the model manager commands (SPEC-003). Desktop app only: in a plain browser every call reports "unavailable".

type Invoke = (command: string, args?: object) => Promise<unknown>;

export type Phase = 'idle' | 'downloading' | 'paused' | 'verifying' | 'ready' | 'failed';
export type Failure = 'damaged' | 'server' | 'disk_full' | 'other';

export interface Status {
  phase: Phase;
  failure: Failure | null;
  model_id: string | null;
  received: number;
  total: number;
  active: string | null;
  installed: string[];
  last_repair_unix: number | null;
}

export interface ModelView {
  id: string;
  name: string;
  model: string;
  size_bytes: number;
  installed: boolean;
  active: boolean;
  placeholder: boolean;
  meets_minimum: boolean;
  recommended: boolean;
  download_allowed: boolean;
}

export interface ImportResult {
  outcome: 'known' | 'unknown' | 'cancelled';
  id: string | null;
  sha256: string | null;
}

export interface Problem {
  id: string;
  kind: 'missing' | 'damaged';
}

/** The core's verdict on a folder (SPEC-004). `issue` blocks the folder; `cloud` only warns. */
export interface FolderCheck {
  path: string;
  issue: 'system_folder' | 'read_only' | 'bad_name' | null;
  cloud: string | null;
  free_bytes: number;
}

/** What the storage step shows for a folder. The three error texts and the warning are the frozen deck wording. */
export interface FolderInfo {
  path: string;
  freeGb: number;
  warn: string;
  err: string;
}

const FOLDER_ERRORS: Record<string, string> = {
  system_folder: 'Qaebo can not use this folder. Windows folders are not allowed.',
  read_only: 'Qaebo can not save here. This folder is read-only.',
  bad_name: 'Qaebo can not use this name. Choose another folder name.',
};

export function folderInfo(check: FolderCheck): FolderInfo {
  return {
    path: check.path,
    freeGb: Math.floor(check.free_bytes / 2 ** 30),
    warn: check.cloud ? `${check.cloud} may upload files in this folder.` : '',
    err: check.issue ? (FOLDER_ERRORS[check.issue] ?? FOLDER_ERRORS.bad_name) : '',
  };
}

export type Result<T> = { ok: true; value: T } | { ok: false; error: string };

/** Wraps `invoke` so a rejected command becomes a short error code instead of an exception. */
export function makeApi(invoke: Invoke | undefined) {
  const call = async <T>(command: string, args: object = {}): Promise<Result<T>> => {
    if (!invoke) return { ok: false, error: 'unavailable' };
    try {
      return { ok: true, value: (await invoke(command, args)) as T };
    } catch (error) {
      return { ok: false, error: String(error) };
    }
  };
  return {
    available: () => invoke !== undefined,
    list: () => call<ModelView[]>('model_list'),
    status: () => call<Status>('model_status'),
    startDownload: (id: string) => call<null>('model_download_start', { id }),
    pause: () => call<null>('model_download_pause'),
    resume: () => call<null>('model_download_resume'),
    switchTo: (id: string) => call<null>('model_switch', { id }),
    selfTest: () => call<boolean>('model_self_test'),
    check: () => call<Problem[]>('model_check'),
    recordRepair: () => call<null>('model_record_repair'),
    /** A repair download. The caller has already shown the size and asked (Q73). */
    repairDownload: (id: string) => call<null>('model_repair_download', { id, confirmed: true }),
    pickFile: () => call<string | null>('model_pick_file'),
    importFile: (path: string) => call<ImportResult>('model_import', { path }),
    importCancel: () => call<null>('model_import_cancel'),
    acceptUnknown: (sha256: string) => call<string>('model_accept_unknown', { sha256 }),
    discardUnknown: () => call<null>('model_discard_unknown'),
    checkFolder: (path: string) => call<FolderCheck>('folder_check', { path }),
    defaultFolder: () => call<FolderCheck>('folder_default'),
    pickFolder: () => call<string | null>('folder_pick'),
    /** The user confirmed the folder: the core re-checks it, remembers it and returns the resolved path. */
    useFolder: (path: string) => call<string>('folder_use', { path }),
  };
}

export const tauriInvoke = typeof window === 'undefined' ? undefined : (window as unknown as { __TAURI_INTERNALS__?: { invoke: Invoke } }).__TAURI_INTERNALS__?.invoke;
export const api = makeApi(tauriInvoke);

/** Machine check for the "Recommended" badge and the slower-device warning. Until it loads, the prototype's fixed values apply. */
export const fit: { loaded: boolean; recommended: string; meets: Record<string, boolean> } = { loaded: false, recommended: 'balanced', meets: {} };

export async function refreshFit(): Promise<void> {
  const list = await api.list();
  if (!list.ok) return;
  fit.recommended = list.value.find((model) => model.recommended)?.id ?? 'balanced';
  fit.meets = Object.fromEntries(list.value.map((model) => [model.id, model.meets_minimum]));
  fit.loaded = true;
}

export const isRecommended = (id: string, prototypeValue: boolean): boolean => (fit.loaded ? id === fit.recommended : prototypeValue);
export const isHeavy = (id: string, prototypeValue: boolean): boolean => (fit.loaded ? !fit.meets[id] : prototypeValue);

if (api.available()) void refreshFit();

/** 0..1 for the progress bar. */
export function fraction(status: Pick<Status, 'received' | 'total'>): number {
  return status.total > 0 ? Math.min(1, status.received / status.total) : 0;
}

/** Which existing error card (ERRORS in nudges.ts) shows for a download or switch failure code. */
export function errorCardFor(code: string): 'damaged' | 'server' | 'save' {
  switch (code) {
    case 'damaged':
    case 'self_test_failed':
    case 'start_failed':
      return 'damaged';
    case 'server':
      return 'server';
    default:
      return 'save'; // disk_full, not_enough_space, other
  }
}

/** "95 MB/s" style speed from two samples, or 0 when there is nothing to measure. */
export function megabytesPerSecond(bytesBefore: number, bytesNow: number, millis: number): number {
  return millis > 0 && bytesNow > bytesBefore ? (bytesNow - bytesBefore) / 1_000_000 / (millis / 1000) : 0;
}
