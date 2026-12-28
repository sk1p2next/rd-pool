import { invoke } from '@tauri-apps/api/core';
import type {
  ActiveSession,
  ConnectResult,
  ImportMode,
  ImportPreview,
  ImportResult,
  Machine,
  MachineFormInput,
  ProbeResult,
} from './types';

export const api = {
  listMachines: () => invoke<Machine[]>('list_machines'),
  addMachine: (input: MachineFormInput) =>
    invoke<Machine>('add_machine', {
      input: {
        name: input.name ?? '',
        ip: input.ip,
        username: input.username,
        password: input.password ?? '',
        remark: input.remark ?? '',
      },
    }),
  updateMachine: (id: string, input: MachineFormInput) =>
    invoke<Machine>('update_machine', {
      id,
      input: {
        name: input.name ?? '',
        ip: input.ip,
        username: input.username,
        password: input.password ?? '',
        remark: input.remark ?? '',
      },
    }),
  deleteMachine: (id: string) => invoke<void>('delete_machine', { id }),
  previewImportFile: (path: string) => invoke<ImportPreview>('preview_import_file', { path }),
  previewImportText: (text: string) => invoke<ImportPreview>('preview_import_text', { text }),
  commitImportFile: (path: string, mode: ImportMode) =>
    invoke<ImportResult>('commit_import_file', { path, mode }),
  commitImportText: (text: string, mode: ImportMode) =>
    invoke<ImportResult>('commit_import_text', { text, mode }),
  probeMachine: (id: string) => invoke<ProbeResult>('probe_machine', { id }),
  connectMachine: (id: string) => invoke<ConnectResult>('connect_machine', { id }),
  listActiveSessions: () => invoke<ActiveSession[]>('list_active_sessions'),
};

export function errText(err: unknown): string {
  if (typeof err === 'string') return err;
  if (err instanceof Error) return err.message;
  if (err && typeof err === 'object') {
    const maybe = err as { message?: unknown; error?: unknown };
    if (typeof maybe.message === 'string') return maybe.message;
    if (typeof maybe.error === 'string') return maybe.error;
  }
  return '发生未知错误';
}
