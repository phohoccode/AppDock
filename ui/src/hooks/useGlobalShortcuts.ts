import { useEffect } from 'react';
import { desktopApi } from '../api/tauri';
import { useAppStore } from '../store/useAppStore';

function isEditableElement(el: EventTarget | null): boolean {
  if (!(el instanceof HTMLElement)) return false;
  const tag = el.tagName;
  return (
    tag === 'INPUT' ||
    tag === 'TEXTAREA' ||
    tag === 'SELECT' ||
    el.isContentEditable
  );
}

/**
 * Registers global desktop keyboard shortcuts (Ctrl+K/F, Ctrl+1/2/3, Ctrl+H,
 * Ctrl+I, Ctrl+\, Ctrl+R), respecting modals, editable fields, and busy states.
 */
export function useGlobalShortcuts() {
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const state = useAppStore.getState();
      const modalOpen =
        Boolean(state.dryRunReport) ||
        Boolean(state.controlPlanPreview) ||
        Boolean(state.tweakPlanPreview) ||
        Boolean(state.activeUtilitySheet) ||
        Boolean(state.actionCompletion) ||
        state.qrPairingOpen ||
        state.batchProgress.running ||
        state.apkInstall.running;
      if (modalOpen) return;

      const mod = e.ctrlKey || e.metaKey;
      if (!mod || e.altKey) return;

      const key = e.key.toLowerCase();

      if (key === 'k' || key === 'f') {
        e.preventDefault();
        window.dispatchEvent(new CustomEvent('appdock:focus-search'));
        return;
      }

      if (isEditableElement(e.target)) return;

      if (key === '1') {
        e.preventDefault();
        state.setActiveTab('apps');
      } else if (key === '2') {
        e.preventDefault();
        state.setActiveTab('system');
      } else if (key === '3') {
        e.preventDefault();
        state.setActiveTab('settings');
      } else if (key === 'h') {
        e.preventDefault();
        state.setActiveUtilitySheet('recovery');
        void desktopApi.refreshHistory();
      } else if (key === 'i') {
        e.preventDefault();
        if (state.activeTab === 'apps') {
          state.setInspectorOpen(!state.inspectorOpen);
        }
      } else if (key === '\\') {
        e.preventDefault();
        state.setSidebarCollapsed(!state.sidebarCollapsed);
      } else if (key === 'r') {
        e.preventDefault();
        if (!state.loadingPackages && !state.batchProgress.running) {
          if (state.activeDevice) state.setLoadingPackages(true);
          void desktopApi.refreshDevices().catch(() => {
            useAppStore.getState().setLoadingPackages(false);
          });
        }
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);
}
