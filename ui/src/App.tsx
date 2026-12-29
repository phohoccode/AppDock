import { useCallback, useEffect } from 'react';
import { Loader2, RefreshCw } from 'lucide-react';
import { AnimatePresence, MotionConfig, motion } from 'motion/react';
import { desktopApi, isTauriRuntime } from './api/tauri';
import { t } from './lib/i18n';
import { INSTANT_TRANSITION, SPRING_GENTLE, SPRING_SNAPPY } from './lib/motion';
import { useAppStore } from './store/useAppStore';
import type {
  ActionItemInput,
  ActiveTaskDto,
  ApkInstallStatusDto,
  BatchFinishedDto,
  BatchProgressDto,
  CatalogStatusDto,
  CoverageDto,
  DeviceSelectedDto,
  DevicesUpdatedDto,
  HistoryLoadedDto,
  IconEventDto,
  NoticeDto,
  PackageDeltaDto,
  PackageDetailsDto,
  PackageDetailsErrorDto,
  PackageRowDto,
  PackagesLoadedDto,
  ServerInfoDto,
} from './types/ipc';
import { AppleButton } from './components/AppleControls';
import { ControlReviewModal } from './components/ControlReviewModal';
import { InstallApkModal } from './components/InstallApkModal';
import { ProgressModal } from './components/ProgressModal';
import { ReviewChangesModal } from './components/ReviewChangesModal';
import { Sidebar } from './components/Sidebar';
import { TitleBar } from './components/TitleBar';
import { ToastStack } from './components/ToastStack';
import { TweakReviewModal } from './components/TweakReviewModal';
import { AppsPage } from './pages/AppsPage';
import { ProfilesPage } from './pages/ProfilesPage';
import { RecoveryPage } from './pages/RecoveryPage';
import { SettingsPage } from './pages/SettingsPage';
import { SystemPage } from './pages/SystemPage';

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

export function App() {
  const lang = useAppStore((s) => s.lang);
  const theme = useAppStore((s) => s.theme);
  const reducedEffects = useAppStore((s) => s.reducedEffects);
  const windowFocused = useAppStore((s) => s.windowFocused);
  const activeTab = useAppStore((s) => s.activeTab);
  const unresolvedCount = useAppStore((s) => s.unresolvedJournalCount);
  const dryRunLoading = useAppStore((s) => s.dryRunLoading);
  const activeTask = useAppStore((s) => s.activeTask);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const apkInstallRunning = useAppStore((s) => s.apkInstall.running);

  // Resolve System / Light / Dark theme + reduced-effects + inactive window state
  useEffect(() => {
    const root = document.documentElement;
    const mq =
      typeof window.matchMedia === 'function'
        ? window.matchMedia('(prefers-color-scheme: dark)')
        : null;

    const applyTheme = () => {
      const isDark = theme === 'dark' || (theme === 'system' && Boolean(mq?.matches));
      root.classList.toggle('dark', isDark);
      root.classList.toggle('reduced-effects', reducedEffects);
      root.classList.toggle('window-inactive', !windowFocused);
    };

    applyTheme();
    if (theme === 'system' && mq) {
      const onChange = () => applyTheme();
      mq.addEventListener('change', onChange);
      return () => mq.removeEventListener('change', onChange);
    }
    return undefined;
  }, [theme, reducedEffects, windowFocused]);

  // Native window focus & maximize state tracking (cleaned up on unmount)
  useEffect(() => {
    let cancelled = false;
    const unlisteners: Array<() => void> = [];

    const setupWindowListeners = async () => {
      try {
        const initialMax = await desktopApi.window.isMaximized();
        if (!cancelled) useAppStore.getState().setWindowMaximized(initialMax);

        const uFocus = await desktopApi.window.onFocusChanged((focused) => {
          useAppStore.getState().setWindowFocused(focused);
        });
        if (cancelled) uFocus();
        else unlisteners.push(uFocus);

        const uResize = await desktopApi.window.onResized(() => {
          void desktopApi.window.isMaximized().then((m) => {
            if (!cancelled) useAppStore.getState().setWindowMaximized(m);
          });
        });
        if (cancelled) uResize();
        else unlisteners.push(uResize);
      } catch {
        // Ignore gracefully in non-Tauri test environments
      }
    };

    void setupWindowListeners();
    return () => {
      cancelled = true;
      for (const u of unlisteners) u();
    };
  }, []);

  // Global desktop keyboard shortcuts (respects modals, inputs, and busy state)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const state = useAppStore.getState();
      const modalOpen =
        Boolean(state.dryRunReport) ||
        Boolean(state.controlPlanPreview) ||
        Boolean(state.tweakPlanPreview) ||
        Boolean(state.pendingApkInstallPaths && state.pendingApkInstallPaths.length > 0) ||
        state.batchProgress.running ||
        state.apkInstall.running;
      if (modalOpen) return;

      const mod = e.ctrlKey || e.metaKey;
      if (!mod || e.altKey) return;

      const key = e.key.toLowerCase();

      // Ctrl+K / Ctrl+F always focus search (even if inside search input)
      if (key === 'k' || key === 'f') {
        e.preventDefault();
        if (state.activeTab !== 'apps') {
          state.setActiveTab('apps');
          window.setTimeout(() => window.dispatchEvent(new CustomEvent('appdock:focus-search')), 30);
        } else {
          window.dispatchEvent(new CustomEvent('appdock:focus-search'));
        }
        return;
      }

      // Skip all other shortcuts when typing inside inputs/textareas/contenteditable
      if (isEditableElement(e.target)) return;

      if (key === '1') {
        e.preventDefault();
        state.setActiveTab('apps');
      } else if (key === '2') {
        e.preventDefault();
        state.setActiveTab('recovery');
        void desktopApi.refreshHistory();
      } else if (key === '3') {
        e.preventDefault();
        state.setActiveTab('profiles');
      } else if (key === '4') {
        e.preventDefault();
        state.setActiveTab('settings');
      } else if (key === '5') {
        e.preventDefault();
        state.setActiveTab('system');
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

  // Subscribe once to all Rust Core push events
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let cancelled = false;
    const unlisteners: Array<() => void> = [];

    const setup = async () => {
      const s = useAppStore.getState();
      const register = async <T,>(ev: string, fn: (p: T) => void) => {
        const unlisten = await desktopApi.listenEvent<T>(ev, fn);
        if (cancelled) unlisten();
        else unlisteners.push(unlisten);
      };

      await Promise.all([
        register<ServerInfoDto>('appdock://server-ready', (p) => s.onServerReady(p)),
        register<DevicesUpdatedDto>('appdock://devices-updated', (p) => s.onDevicesUpdated(p)),
        register('appdock://device-disconnected', () => s.onDeviceDisconnected()),
        register<DeviceSelectedDto>('appdock://device-selected', (p) => s.onDeviceSelected(p)),
        register<PackagesLoadedDto>('appdock://packages-loaded', (p) => s.onPackagesLoaded(p)),
        register<{ viewGen: number; rows: PackageRowDto[]; coverage: CoverageDto }>(
          'appdock://packages-reclassified',
          (p) => s.onPackagesReclassified(p),
        ),
        register<PackageDeltaDto>('appdock://package-delta', (p) => s.onPackageDelta(p)),
        register<{ viewGen: number; details: PackageDetailsDto }>(
          'appdock://package-details',
          (p) => s.onPackageDetails(p),
        ),
        register<PackageDetailsErrorDto>(
          'appdock://package-details-error',
          (p) => s.onPackageDetailsError(p),
        ),
        register<IconEventDto>('appdock://icon-event', (p) => s.onIconEvent(p)),
        register('appdock://icon-cache-cleared', () => s.onIconCacheCleared()),
        register<BatchProgressDto>('appdock://batch-progress', (p) => s.onBatchProgress(p)),
        register<BatchFinishedDto>('appdock://batch-finished', (p) => s.onBatchFinished(p)),
        register<ApkInstallStatusDto>('appdock://apk-install', (p) => s.onApkInstall(p)),
        register<ActiveTaskDto>('appdock://task-busy', (p) => s.onTaskBusy(p)),
        register<HistoryLoadedDto>('appdock://history-loaded', (p) => s.onHistoryLoaded(p)),
        register<{ unresolvedCount?: number }>('appdock://journal-reconciled', (p) =>
          s.onJournalReconciled(p),
        ),
        register<CatalogStatusDto>('appdock://catalog-status', (p) => s.onCatalogStatus(p)),
        register<NoticeDto>('appdock://notice', (p) => s.pushToast(p)),
      ]);

      if (!cancelled) {
        void desktopApi.getCatalogStatus().then((c) => useAppStore.getState().onCatalogStatus(c));
        void desktopApi.refreshDevices();
      }
    };

    void setup();
    return () => {
      cancelled = true;
      for (const u of unlisteners) u();
    };
  }, []);

  const handleRequestDryRun = useCallback(async (items: ActionItemInput[]) => {
    const store = useAppStore.getState();
    if (store.dryRunLoading || store.batchProgress.running) return;
    store.setDryRunLoading(true);
    store.setPendingDryRunItems(items);
    try {
      const report = await desktopApi.buildDryRun({
        mode: store.safetyMode,
        downgradeSystemUninstall: store.downgradeSystemUninstallInSafe,
        items,
      });
      store.setDryRunReport(report);
    } catch (e) {
      store.pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      store.setDryRunLoading(false);
    }
  }, []);

  const showLightweightStrip =
    !batchRunning && !apkInstallRunning && (dryRunLoading || activeTask !== null);

  const taskLabel = dryRunLoading
    ? t(lang, 'Checking safety rules...', 'Đang kiểm tra an toàn...')
    : activeTask?.kind === 'savingState'
      ? t(lang, 'Saving app state...', 'Đang lưu trạng thái ứng dụng...')
      : activeTask?.kind === 'exportingApk'
        ? `${t(lang, 'Exporting APK...', 'Đang xuất APK...')}${activeTask.subject ? ` (${activeTask.subject})` : ''}`
        : activeTask?.kind === 'connectingWifi'
          ? `${t(lang, 'Connecting to', 'Đang kết nối tới')} ${activeTask.subject ?? ''}...`
          : activeTask?.kind === 'pairingWifi'
            ? t(lang, 'Pairing wireless device...', 'Đang ghép đôi thiết bị...')
            : activeTask?.kind === 'syncingDevice'
              ? t(lang, 'Checking device state...', 'Đang đối chiếu trạng thái thiết bị...')
              : '';

  return (
    <MotionConfig reducedMotion={reducedEffects ? 'always' : 'user'}>
      <div className="h-screen w-screen flex flex-col overflow-hidden bg-[var(--bg-surface)] text-[var(--text-primary)]">
        <TitleBar />

        <div className="flex-1 min-h-0 flex overflow-hidden">
          <Sidebar />

          <main className="relative flex-1 min-w-0 h-full flex flex-col overflow-hidden">
            {unresolvedCount > 0 && (
              <div className="mx-5 mt-3 px-3.5 py-2 rounded-[var(--radius-panel)] bg-[var(--warning-soft)] border border-[color-mix(in_srgb,var(--warning)_40%,transparent)] flex flex-wrap items-center justify-between gap-2 shrink-0">
                <span className="type-subheadline font-semibold text-[var(--warning)]">
                  {t(
                    lang,
                    'Some previous changes were interrupted.',
                    'Một số thao tác trước đó bị gián đoạn.',
                  )}{' '}
                  ({unresolvedCount})
                </span>
                <AppleButton
                  variant="secondary"
                  size="compact"
                  icon={<RefreshCw size={13} className="text-[var(--text-muted)]" />}
                  onClick={() => void desktopApi.reconcileJournal()}
                >
                  {t(lang, 'Check Device', 'Kiểm tra máy')}
                </AppleButton>
              </div>
            )}

            {/* Subtle GPU-only space transition */}
            <motion.div
              key={activeTab}
              initial={reducedEffects ? false : { opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              transition={reducedEffects ? INSTANT_TRANSITION : SPRING_GENTLE}
              className="flex-1 min-h-0 flex overflow-hidden"
            >
              {activeTab === 'apps' && <AppsPage onRequestDryRun={handleRequestDryRun} />}
              {activeTab === 'system' && <SystemPage />}
              {activeTab === 'recovery' && <RecoveryPage onRequestDryRun={handleRequestDryRun} />}
              {activeTab === 'profiles' && <ProfilesPage onRequestDryRun={handleRequestDryRun} />}
              {activeTab === 'settings' && <SettingsPage />}
            </motion.div>

            {/* Floating Liquid Glass Activity Pill */}
            <AnimatePresence>
              {showLightweightStrip && (
                <motion.div
                  key="task-pill"
                  initial={reducedEffects ? false : { opacity: 0, y: 10, scale: 0.96 }}
                  animate={{ opacity: 1, y: 0, scale: 1 }}
                  exit={reducedEffects ? undefined : { opacity: 0, y: 8, scale: 0.96 }}
                  transition={reducedEffects ? INSTANT_TRANSITION : SPRING_SNAPPY}
                  className="apple-glass fixed bottom-4 left-1/2 -translate-x-1/2 z-30 h-[36px] px-4 rounded-full border flex items-center gap-2.5 type-subheadline font-semibold text-[var(--accent)]"
                >
                  <Loader2 size={14} className="animate-spin" />
                  <span>{taskLabel}</span>
                </motion.div>
              )}
            </AnimatePresence>
          </main>
        </div>

        <ReviewChangesModal onRequestDryRun={handleRequestDryRun} />
        <ControlReviewModal />
        <TweakReviewModal />
        <InstallApkModal />
        <ProgressModal />
        <ToastStack />
      </div>
    </MotionConfig>
  );
}
