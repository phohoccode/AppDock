import { formatErrorNotice } from '../../lib/errorNotice';
import type { FontScale, NavTab, SafetyMode, UtilitySheet } from '../../types/ipc';
import {
  clampInspectorWidth,
  extractPrefs,
  INITIAL_PREFS,
  nextNotificationId,
  savePersistedPrefs,
} from '../persistence';
import type {
  AppSliceCreator,
  PersistedPrefs,
  PrefsSlice,
  SettingsSectionId,
  SystemToolId,
  ToastItem,
} from '../types';

export function initialPrefsState(overrides?: Partial<PersistedPrefs>) {
  return {
    lang: overrides?.lang ?? INITIAL_PREFS.lang,
    theme: overrides?.theme ?? INITIAL_PREFS.theme,
    fontScale: (overrides?.fontScale ?? INITIAL_PREFS.fontScale) as FontScale,
    soundEnabled: overrides?.soundEnabled ?? INITIAL_PREFS.soundEnabled,
    reducedEffects: overrides?.reducedEffects ?? INITIAL_PREFS.reducedEffects,
    windowFocused: true,
    windowMaximized: false,
    activeTab: 'apps' as NavTab,
    activeUtilitySheet: null as UtilitySheet,
    safetyMode: 'safe' as SafetyMode,
    includeCommunitySafeToClean:
      overrides?.includeCommunitySafeToClean ?? INITIAL_PREFS.includeCommunitySafeToClean,
    sidebarCollapsed: overrides?.sidebarCollapsed ?? INITIAL_PREFS.sidebarCollapsed,
    inspectorOpen: overrides?.inspectorOpen ?? INITIAL_PREFS.inspectorOpen,
    inspectorWidth: overrides?.inspectorWidth ?? INITIAL_PREFS.inspectorWidth,
    systemTool: 'lag' as SystemToolId,
    settingsSection: 'general' as SettingsSectionId,
    toasts: [] as ToastItem[],
  };
}

export const createPrefsSlice: AppSliceCreator<PrefsSlice> = (set) => ({
  ...initialPrefsState(),

  setLang: (lang) =>
    set((s) => {
      savePersistedPrefs(extractPrefs(s, { lang }));
      return { lang };
    }),
  setTheme: (theme) =>
    set((s) => {
      savePersistedPrefs(extractPrefs(s, { theme }));
      return { theme };
    }),
  setFontScale: (fontScale) =>
    set((s) => {
      savePersistedPrefs(extractPrefs(s, { fontScale }));
      return { fontScale };
    }),
  setSoundEnabled: (soundEnabled) =>
    set((s) => {
      savePersistedPrefs(extractPrefs(s, { soundEnabled }));
      return { soundEnabled };
    }),
  setWindowFocused: (windowFocused) => set({ windowFocused }),
  setWindowMaximized: (windowMaximized) => set({ windowMaximized }),
  setActiveTab: (activeTab) => set({ activeTab }),
  setActiveUtilitySheet: (activeUtilitySheet) => set({ activeUtilitySheet }),
  setSafetyMode: (safetyMode) => set({ safetyMode }),
  setIncludeCommunitySafeToClean: (includeCommunitySafeToClean) =>
    set((s) => {
      savePersistedPrefs(extractPrefs(s, { includeCommunitySafeToClean }));
      return { includeCommunitySafeToClean };
    }),
  setSidebarCollapsed: (sidebarCollapsed) =>
    set((s) => {
      savePersistedPrefs(extractPrefs(s, { sidebarCollapsed }));
      return { sidebarCollapsed };
    }),
  setInspectorOpen: (inspectorOpen) =>
    set((s) => {
      savePersistedPrefs(extractPrefs(s, { inspectorOpen }));
      return { inspectorOpen };
    }),
  setInspectorWidth: (w) =>
    set((s) => {
      const inspectorWidth = clampInspectorWidth(w);
      savePersistedPrefs(extractPrefs(s, { inspectorWidth }));
      return { inspectorWidth };
    }),
  setSystemTool: (systemTool) => set({ systemTool }),
  setSettingsSection: (settingsSection) => set({ settingsSection }),
  pushToast: (notice) =>
    set((s) => {
      const normalized =
        notice.level === 'error' && notice.en === notice.vi
          ? { level: 'error' as const, ...formatErrorNotice(notice.en) }
          : notice;
      // Deduplicate identical active toasts and cap visible stack at 3 for a clean corner.
      const deduped = s.toasts.filter(
        (t) => !(t.level === normalized.level && t.en === normalized.en && t.vi === normalized.vi),
      );
      const id = nextNotificationId();
      const next = [...deduped.slice(-2), { id, ...normalized }];
      return { toasts: next };
    }),
  pushErrorToast: (err) =>
    set((s) => {
      const normalized = { level: 'error' as const, ...formatErrorNotice(err) };
      const deduped = s.toasts.filter(
        (t) => !(t.level === normalized.level && t.en === normalized.en && t.vi === normalized.vi),
      );
      const id = nextNotificationId();
      const next = [...deduped.slice(-2), { id, ...normalized }];
      return { toasts: next };
    }),
  dismissToast: (id) =>
    set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
});
