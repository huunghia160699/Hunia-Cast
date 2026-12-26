import { invoke, isTauri } from '@tauri-apps/api/core';
export interface Display { id: string; name: string; x: number; y: number; width: number; height: number; scaleFactor: number; primary: boolean }
export interface AppWindow { id: string; title: string; appName: string; pid: number; minimized: boolean }
export interface Preferences { showMinimized: boolean; refreshSeconds: number }
export interface UpdateConfiguration { configured: boolean; development: boolean; channel: string; version: string }
export type ProjectionFrame = { kind: 'image' | 'video' | 'window' | 'ppt' | 'test' | 'black'; dataUrl: string | null; fit: 'contain' | 'cover'; volume?: number; slide?: number; pptImage?: string; pptNative?: boolean; cueId?: string; sinkId?:string };
export interface AudioSession {id:string;name:string;pid:number;volume:number;muted:boolean}
export interface PdfPage {count:number;url:string|null}
export interface SavedScenario {data:unknown;sources:DroppedSource[];failed:number;recovered:boolean}
export interface VideoSource { id: string; name: string; url: string }
export interface DroppedSource { id: string; name: string; url: string; kind: 'image' | 'video' | 'ppt' | 'pdf' | 'shortcut' | 'audio' }
export interface PptInfo { count: number }
export interface PptSlide { url: string; note: string }
export interface PptStatus { active: boolean; id: string; index: number; mode?: "native" | "static" }
export interface VideoPlayback { revision: number; time: number; duration: number; paused: boolean; volume: number; ended: boolean; error?: string | null }
export interface VideoControl { revision: number; action: 'play' | 'pause' | 'seek' | 'volume'; value?: number | null }
export interface ProjectionStatus { active: boolean; ready: boolean; displayId: string | null; kind: ProjectionFrame['kind'] | null; error?: string | null; video?: VideoPlayback | null; videoUrl?: string | null; presentedRevision?: number | null; cueId?: string | null; pptId?: string | null }
export interface OutputFrame { revision: number; frame: ProjectionFrame }
export interface UpdateInfo { available: boolean; version: string | null; notes: string | null }
export const defaults: Preferences = { showMinimized: true, refreshSeconds: 5 };
export const desktop = isTauri();
export const native = {
  audioPick:(id:string)=>invoke<DroppedSource|null>('audio_pick',{id}),
  audioSessions:(action:'list'|'volume'|'mute',id?:string,value?:number)=>invoke<AudioSession[]>('audio_sessions',{action,id:id??null,value:value??null}),
  pdfPage:(id:string,page:number)=>invoke<PdfPage>('pdf_page',{id,page}),
  websiteDock:(id:string,rect:{x:number;y:number;width:number;height:number}|null)=>invoke<void>('website_dock',{id,rect}),
  websiteOpen:(id:string,url:string,token:string)=>invoke<void>('website_open',{id,url,token}),
  shortcutLaunch:(id:string)=>invoke<string>('shortcut_launch',{id}),
  saveScenario:(data:unknown,ids:string[])=>invoke<void>('scenario_save',{data,ids}),
  loadScenario:()=>invoke<SavedScenario|null>('scenario_load'),
  checkScenario:(ids:string[])=>invoke<string[]>('scenario_check',{ids}),
  openAssetDirectory:()=>invoke<void>('open_asset_directory'),
  pptPick: (id: string) => invoke<VideoSource | null>('ppt_pick', { id }),
  pptInfo: (id: string) => invoke<PptInfo>('ppt_info', { id }),
  pptSlide: (id: string, index: number, thumbnail = false) => invoke<PptSlide>('ppt_slide', { id, index, thumbnail }),
  pptCaptureLive: (token: string, revision: number) => invoke<void>('ppt_capture_live', {token,revision}),
  pptStatus: () => invoke<PptStatus>('ppt_status'),
  pptNavigate: (id: string, action: 'next' | 'previous' | 'goto', index?: number) => invoke<PptStatus>('ppt_navigate', { id, action, index: index ?? null }),
  captureStart: (token: string, id: string, pid: number) => invoke<void>('window_capture_start', { token, id, pid }),
  captureFrame: (token: string, after: number) => invoke<ArrayBuffer>('window_capture_frame', { token, after }),
  importDropped: (id: string, path: string) => invoke<DroppedSource>('media_import_dropped', { id, path }),
  mediaPick: (ids: string[]) => invoke<{sources:DroppedSource[];failed:number}>('media_pick',{ids}),
  videoPick: (id: string) => invoke<VideoSource | null>('video_pick', { id }),
  projectionAudioRoute:(sinkId:string)=>invoke<void>('projection_audio_route',{sinkId}),
  projectionVideoControl: (revision: number, action: VideoControl['action'], value?: number) => invoke<void>('projection_video_control', { revision, action, value: value ?? null }),
  projectionVideoReport: (playback: VideoPlayback) => invoke<void>('projection_video_report', { playback }),
  projectionStart: (displayId: string, frame: ProjectionFrame) => invoke<void>('projection_start', { displayId, frame }),
  projectionLiveFrame: () => invoke<OutputFrame | null>('projection_live_frame'),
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




