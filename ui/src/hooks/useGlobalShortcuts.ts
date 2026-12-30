import { useEffect } from 'react';
import { desktopApi } from '../api/tauri';
import { useAppStore } from '../store/useAppStore';

function isCommandSearchInput(el: EventTarget | null): boolean {
  return el instanceof HTMLElement && el.dataset.commandSearchInput === 'true';
}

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

function closeCommandPalette() {
  window.dispatchEvent(new CustomEvent('appdock:close-command-palette'));
}

/**
 * Registers global desktop keyboard shortcuts (Ctrl+K/F, Ctrl+1/2/3, Ctrl+H,
 * Ctrl+I, Ctrl+\, Ctrl+R), supporting both `e.key` and physical `e.code`
 * (for Vietnamese/non-Latin keyboard layouts), working seamlessly from the
 * Quick Commands search bar while protecting regular form inputs and modals.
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
      if (!mod || e.altKey || e.shiftKey) return;

      const key = e.key.toLowerCase();
      const code = e.code;

      if (key === 'k' || code === 'KeyK' || key === 'f' || code === 'KeyF') {
        e.preventDefault();
        window.dispatchEvent(new CustomEvent('appdock:focus-search'));
        return;
      }

      // Block shortcuts inside regular form inputs (e.g. Wireless IP/Port, Snapshot label),
      // but allow non-editing app shortcuts while the Quick Commands search bar is focused.
      if (isEditableElement(e.target) && !isCommandSearchInput(e.target)) return;

      if (key === '1' || code === 'Digit1') {
        e.preventDefault();
        closeCommandPalette();
        state.setActiveTab('apps');
      } else if (key === '2' || code === 'Digit2') {
        e.preventDefault();
        closeCommandPalette();
        state.setActiveTab('system');
      } else if (key === '3' || code === 'Digit3') {
        e.preventDefault();
        closeCommandPalette();
        state.setActiveTab('settings');
      } else if (key === 'h' || code === 'KeyH') {
        e.preventDefault();
        closeCommandPalette();
        state.setActiveUtilitySheet('recovery');
        void desktopApi.refreshHistory();
      } else if (key === 'i' || code === 'KeyI') {
        e.preventDefault();
        closeCommandPalette();
        if (state.activeTab !== 'apps') {
          state.setActiveTab('apps');
          state.setInspectorOpen(true);
        } else {
          state.setInspectorOpen(!state.inspectorOpen);
        }
      } else if (key === '\\' || code === 'Backslash') {
        e.preventDefault();
        closeCommandPalette();
        state.setSidebarCollapsed(!state.sidebarCollapsed);
      } else if (key === 'r' || code === 'KeyR') {
        e.preventDefault();
        closeCommandPalette();
        if (!state.loadingPackages && !state.batchProgress.running) {
          if (state.activeDevice) state.setLoadingPackages(true);
          void desktopApi.refreshDevices().catch(() => {
            useAppStore.getState().setLoadingPackages(false);
          });
        }
      }
    };

    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, []);
}
