export type ProbeState = 'idle' | 'busy' | 'offline' | 'unknown';

export interface SessionInfo {
  sessionId: number;
  username: string | null;
  state: string;
  station: string | null;
  kind: string;
}

export interface ProbeResult {
  machineId: string;
  state: ProbeState;
  checkedAt: number;
  latencyMs: number | null;
  sessions: SessionInfo[];
  reason: string | null;
  code: string | null;
}

export interface Machine {
  id: string;
  name: string;
  ip: string;
  username: string;
  remark: string;
  hasPassword: boolean;
  createdAt: number;
  updatedAt: number;
}

export type RowStatus = 'ok' | 'invalid' | 'duplicate_in_file' | 'duplicate_existing';

export interface ImportPreviewRow {
  index: number;
  line: number;
  name: string;
  ip: string;
  username: string;
  hasPassword: boolean;
  remark: string;
  status: RowStatus;
  message: string | null;
}

export interface ImportPreview {
  format: string;
  rows: ImportPreviewRow[];
  total: number;
  valid: number;
  invalid: number;
  newCount: number;
  existingCount: number;
  duplicateInFileCount: number;
}

export type ImportMode = 'skip' | 'overwrite';

export interface ImportResult {
  total: number;
  added: number;
  updated: number;
  skippedExisting: number;
  skippedInvalid: number;
  skippedDuplicate: number;
  affectedIds: string[];
}

export interface ConnectResult {
  machineId: string;
  ip: string;
  pid: number;
  startedAt: number;
}

export interface ActiveSession {
  machineId: string;
  ip: string;
  pid: number;
  startedAt: number;
}

export interface SessionEndedPayload {
  machineId: string;
  ip: string;
  exitCode: number | null;
}

export type DisplayStatus = 'checking' | 'idle' | 'busy' | 'offline' | 'unknown' | 'local';

export interface MachineFormInput {
  name?: string;
  ip: string;
  username: string;
  password?: string;
  remark?: string;
}

export type ToastKind = 'success' | 'error' | 'info' | 'warning';

export interface ToastItem {
  id: string;
  kind: ToastKind;
  title: string;
  message?: string;
}
