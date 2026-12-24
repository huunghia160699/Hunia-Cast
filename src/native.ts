import { invoke, isTauri } from '@tauri-apps/api/core';
export interface Display { id: string; name: string; x: number; y: number; width: number; height: number; scaleFactor: number; primary: boolean }
export interface AppWindow { id: string; title: string; appName: string; pid: number; minimized: boolean }
export interface Preferences { autoCheckUpdates: boolean; showMinimized: boolean; refreshSeconds: number }
export interface UpdateConfiguration { configured: boolean; channel: string; version: string }
export type ProjectionFrame = { kind: 'image' | 'test' | 'black'; dataUrl: string | null; fit: 'contain' | 'cover' };
export interface ProjectionStatus { active: boolean; ready: boolean; displayId: string | null; kind: ProjectionFrame['kind'] | null; error?: string | null }
export interface OutputFrame { revision: number; frame: ProjectionFrame }
export interface UpdateInfo { available: boolean; version: string | null; notes: string | null }
export const defaults: Preferences = { autoCheckUpdates: true, showMinimized: true, refreshSeconds: 5 };
export const desktop = isTauri();
export const native = {
  projectionStart: (displayId: string, frame: ProjectionFrame) => invoke<void>('projection_start', { displayId, frame }),
  projectionFrame: () => invoke<OutputFrame | null>('projection_frame'),
  projectionReady: (revision: number) => invoke<void>('projection_ready', { revision }),
  projectionRejected: (revision: number) => invoke<void>('projection_rejected', { revision }),
  projectionStatus: () => invoke<ProjectionStatus>('projection_status'),
  projectionStop: () => invoke<void>('projection_stop'),
  displays: () => invoke<Display[]>('list_displays'),
  windows: () => invoke<AppWindow[]>('list_windows'),
  icon: (id: string, pid: number) => invoke<string | null>('window_icon', { id, pid }),
  preferences: () => invoke<Preferences>('get_preferences'),
  save: (preferences: Preferences) => invoke<void>('save_preferences', { preferences }),
  logDirectory: () => invoke<string>('log_directory'),
  updateConfiguration: () => invoke<UpdateConfiguration>('update_configuration'),
  checkUpdate: () => invoke<UpdateInfo>('check_update'),
  installUpdate: (expectedVersion: string) => invoke<void>('install_update', { expectedVersion }),
};
export const identity = (w: AppWindow) => w.id + ':' + w.pid;

