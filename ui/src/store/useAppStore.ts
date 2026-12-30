import { create } from 'zustand';
import { createDeviceSlice, initialDeviceState } from './slices/deviceSlice';
import { createExecutionSlice, initialExecutionState } from './slices/executionSlice';
import { createPackagesSlice, initialPackagesState } from './slices/packagesSlice';
import { createPrefsSlice, initialPrefsState } from './slices/prefsSlice';
import { createSystemSlice, initialSystemState } from './slices/systemSlice';
import type { AppStoreState, PersistedPrefs } from './types';

export {
  clampInspectorWidth,
  DEFAULT_INSPECTOR_WIDTH,
  MAX_INSPECTOR_WIDTH,
  MIN_INSPECTOR_WIDTH,
} from './persistence';

export type {
  ActionCompletionState,
  AppStoreState,
  BatchProgressUi,
  CompletedAppItem,
  IconState,
  SettingsSectionId,
  SystemToolId,
  ToastItem,
} from './types';

/** Produces a clean initial data snapshot (used by store init and test isolation). */
export function createInitialStoreState(overrides?: Partial<PersistedPrefs>) {
  return {
    ...initialPrefsState(overrides),
    ...initialDeviceState(),
    ...initialPackagesState(),
    ...initialExecutionState(),
    ...initialSystemState(),
  };
}

/** Single unified Zustand store composed from domain slices with atomic cross-slice updates. */
export const useAppStore = create<AppStoreState>((...a) => ({
  ...createPrefsSlice(...a),
  ...createDeviceSlice(...a),
  ...createPackagesSlice(...a),
  ...createExecutionSlice(...a),
  ...createSystemSlice(...a),
}));
