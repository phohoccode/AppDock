import type { AppStoreState, PersistedPrefs } from './types';

const PREFS_STORAGE_KEY = 'appdock.ui.prefs.v2';

export const DEFAULT_INSPECTOR_WIDTH = 360;
export const MIN_INSPECTOR_WIDTH = 300;
export const MAX_INSPECTOR_WIDTH = 480;

export function clampInspectorWidth(w: number): number {
  if (!Number.isFinite(w)) return DEFAULT_INSPECTOR_WIDTH;
  return Math.max(MIN_INSPECTOR_WIDTH, Math.min(MAX_INSPECTOR_WIDTH, Math.round(w)));
}

export function loadPersistedPrefs(): PersistedPrefs {
  const defaults: PersistedPrefs = {
    lang: 'en',
    theme: 'system',
    fontScale: 'normal',
    reducedEffects: false,
    sidebarCollapsed: false,
    inspectorOpen: true,
    inspectorWidth: DEFAULT_INSPECTOR_WIDTH,
    includeCommunitySafeToClean: false,
  };
  if (typeof window === 'undefined') return defaults;
  try {
    const raw = window.localStorage.getItem(PREFS_STORAGE_KEY);
    if (!raw) return defaults;
    const parsed = JSON.parse(raw) as Partial<PersistedPrefs>;
    return {
      lang: parsed.lang === 'vi' || parsed.lang === 'en' ? parsed.lang : defaults.lang,
      theme:
        parsed.theme === 'system' || parsed.theme === 'light' || parsed.theme === 'dark'
          ? parsed.theme
          : defaults.theme,
      fontScale:
        parsed.fontScale === 'normal' ||
        parsed.fontScale === 'comfortable' ||
        parsed.fontScale === 'large'
          ? parsed.fontScale
          : defaults.fontScale,
      // Ignore any stale `reducedEffects: true` persisted from pre-v1.3 builds now that
      // the manual toggle was removed; OS `prefers-reduced-motion` is still respected.
      reducedEffects: false,
      sidebarCollapsed:
        typeof parsed.sidebarCollapsed === 'boolean'
          ? parsed.sidebarCollapsed
          : defaults.sidebarCollapsed,
      inspectorOpen:
        typeof parsed.inspectorOpen === 'boolean'
          ? parsed.inspectorOpen
          : defaults.inspectorOpen,
      inspectorWidth:
        typeof parsed.inspectorWidth === 'number' && Number.isFinite(parsed.inspectorWidth)
          ? clampInspectorWidth(parsed.inspectorWidth)
          : defaults.inspectorWidth,
      includeCommunitySafeToClean:
        typeof parsed.includeCommunitySafeToClean === 'boolean'
          ? parsed.includeCommunitySafeToClean
          : defaults.includeCommunitySafeToClean,
    };
  } catch {
    return defaults;
  }
}

export function savePersistedPrefs(prefs: PersistedPrefs) {
  if (typeof window === 'undefined') return;
  try {
    window.localStorage.setItem(PREFS_STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // Ignore storage quota or private-mode failures cleanly
  }
}

export function extractPrefs(
  s: AppStoreState,
  patch?: Partial<PersistedPrefs>,
): PersistedPrefs {
  return {
    lang: patch?.lang ?? s.lang,
    theme: patch?.theme ?? s.theme,
    fontScale: patch?.fontScale ?? s.fontScale,
    reducedEffects: patch?.reducedEffects ?? s.reducedEffects,
    sidebarCollapsed: patch?.sidebarCollapsed ?? s.sidebarCollapsed,
    inspectorOpen: patch?.inspectorOpen ?? s.inspectorOpen,
    inspectorWidth: patch?.inspectorWidth ?? s.inspectorWidth,
    includeCommunitySafeToClean:
      patch?.includeCommunitySafeToClean ?? s.includeCommunitySafeToClean,
  };
}

export const INITIAL_PREFS = loadPersistedPrefs();

let notificationCounter = 1;
export function nextNotificationId(): number {
  return notificationCounter++;
}
