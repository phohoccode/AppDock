import { useCallback, useEffect, useState } from 'react';
import { Loader2, PackagePlus, RefreshCw, Tag } from 'lucide-react';
import { AnimatePresence, MotionConfig, motion } from 'motion/react';
import { desktopApi, isTauriRuntime } from './api/tauri';
import {
  APP_VERSION,
  APPDOCK_RELEASES_URL,
  APPDOCK_REPO_URL,
  t,
} from './lib/i18n';
import { INSTANT_TRANSITION, SPRING_GENTLE, SPRING_SNAPPY } from './lib/motion';
import { useAppStore } from './store/useAppStore';
import type {
  ActionItemInput,
  ActiveTaskDto,
  AdTrapEventDto,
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
  OtaDriftDto,
  PackageDeltaDto,
  PackageDetailsDto,
  PackageDetailsErrorDto,
  PackageRowDto,
  PackageStoppedDto,
  PackagesLoadedDto,
  QrPairingStatusDto,
  ServerInfoDto,
} from './types/ipc';
import { AppleButton } from './components/AppleControls';
import { ControlReviewModal } from './components/ControlReviewModal';
import { ProgressModal } from './components/ProgressModal';
import { QrPairingModal } from './components/QrPairingModal';
import { RecoverySheet } from './components/RecoverySheet';
import { ReviewChangesModal } from './components/ReviewChangesModal';
import { Sidebar } from './components/Sidebar';
import { TitleBar } from './components/TitleBar';
import { ToastStack } from './components/ToastStack';
import { TweakReviewModal } from './components/TweakReviewModal';
import { AppsPage } from './pages/AppsPage';
import { SettingsPage } from './pages/SettingsPage';
import { SystemPage } from './pages/SystemPage';

const SUPPORTED_APK_EXT = /\.(apk|apks|xapk|apkm)$/i;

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
  const rowsCount = useAppStore((s) => s.rows.length);
  const selectedCount = useAppStore((s) => Object.keys(s.selectedPackages).length);
  const updateResult = useAppStore((s) => s.updateCheckResult);
  const pushToast = useAppStore((s) => s.pushToast);
  const [dragOverApk, setDragOverApk] = useState(false);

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

        const uDragDrop = await desktopApi.window.onDragDropEvent((ev) => {
          if (cancelled) return;
          if (ev.type === 'enter' || ev.type === 'over') {
            setDragOverApk(true);
            return;
          }
          setDragOverApk(false);
          if (ev.type !== 'drop') return;

          const validPaths = (ev.paths ?? []).filter((p) => SUPPORTED_APK_EXT.test(p));
          const store = useAppStore.getState();
          if (validPaths.length === 0) {
            store.pushToast({
              level: 'info',
              en: 'Drop .apk, .apks, .xapk, or .apkm files to install onto your device.',
              vi: 'Kéo thả tệp .apk, .apks, .xapk hoặc .apkm để cài lên điện thoại.',
            });
            return;
          }
          if (!store.activeDevice) {
            store.pushToast({
              level: 'error',
              en: 'Connect an Android device before installing APK packages.',
              vi: 'Vui lòng kết nối điện thoại Android trước khi cài gói APK.',
            });
            return;
          }
          if (store.apkInstall.running || store.batchProgress.running || store.loadingPackages) {
            store.pushToast({
              level: 'info',
              en: 'Another operation is currently running. Please wait until it finishes.',
              vi: 'Đang có thao tác khác chạy. Vui lòng đợi hoàn tất rồi thử lại.',
            });
            return;
          }
          void desktopApi
            .installApks({
              paths: validPaths,
              allowDowngrade: false,
              grantRuntimePermissions: false,
            })
            .catch((e) => {
              useAppStore.getState().pushToast({
                level: 'error',
                en: String(e),
                vi: String(e),
              });
            });
        });
        if (cancelled) uDragDrop();
        else unlisteners.push(uDragDrop);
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
        Boolean(state.activeUtilitySheet) ||
        Boolean(state.actionCompletion) ||
        state.qrPairingOpen ||
        state.batchProgress.running ||
        state.apkInstall.running;
      if (modalOpen) return;

      const mod = e.ctrlKey || e.metaKey;
      if (!mod || e.altKey) return;

      const key = e.key.toLowerCase();

      // Ctrl+K / Ctrl+F always focus the unified Omni-Command Bar in TitleBar
      if (key === 'k' || key === 'f') {
        e.preventDefault();
        window.dispatchEvent(new CustomEvent('appdock:focus-search'));
        return;
      }

      // Skip all other shortcuts when typing inside inputs/textareas/contenteditable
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
        register<PackageStoppedDto>('appdock://package-stopped', (p) => s.onPackageStopped(p)),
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
        register<AdTrapEventDto>('appdock://ad-trap-event', (p) => s.onAdTrapEvent(p)),
        register<OtaDriftDto>('appdock://ota-drift', (p) => s.onOtaDrift(p)),
        register<QrPairingStatusDto>('appdock://qr-pairing-status', (p) => s.onQrPairingStatus(p)),
        register<NoticeDto>('appdock://notice', (p) => s.pushToast(p)),
      ]);

      if (!cancelled) {
        void desktopApi.getCatalogStatus().then((c) => useAppStore.getState().onCatalogStatus(c));
        void desktopApi.refreshDevices();
        void desktopApi
          .checkAppUpdate()
          .then((res) => {
            if (!cancelled) useAppStore.getState().setUpdateCheckResult(res);
          })
          .catch(() => undefined);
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
        downgradeSystemUninstall: true,
        items,
      });
      store.setDryRunReport(report);
    } catch (e) {
      store.pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      store.setDryRunLoading(false);
    }
  }, []);

  const handleRecheckAudit = useCallback(async () => {
    const store = useAppStore.getState();
    if (!store.activeDevice) return;
    try {
      const report = await desktopApi.runDeviceAudit();
      store.setDeviceAudit(report);
      store.setSystemTool('lag');
      store.setActiveTab('system');
    } catch (e) {
      store.pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  }, []);

  const handleUndoOperation = useCallback(
    async (opId: string) => {
      const store = useAppStore.getState();
      try {
        const prop = await desktopApi.buildUndo(opId);
        if (prop.reversibleItems.length === 0) {
          store.pushToast({
            level: 'info',
            en: 'Nothing left to undo for this operation.',
            vi: 'Không còn mục nào có thể hoàn tác cho thao tác này.',
          });
          return;
        }
        await handleRequestDryRun(prop.reversibleItems);
      } catch (e) {
        store.pushToast({ level: 'error', en: String(e), vi: String(e) });
      }
    },
    [handleRequestDryRun],
  );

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

  const localVersionTag = `v${updateResult?.currentVersion?.replace(/^v/i, '') || APP_VERSION}`;
  const latestTag = updateResult?.latestVersion
    ? updateResult.latestVersion.startsWith('v') || updateResult.latestVersion.startsWith('V')
      ? updateResult.latestVersion
      : `v${updateResult.latestVersion}`
    : null;
  const hasUpdate = Boolean(updateResult?.updateAvailable && latestTag);
  const releasesTargetUrl = updateResult?.releaseUrl || APPDOCK_RELEASES_URL;

  const openExternal = async (url: string) => {
    try {
      await desktopApi.openExternalUrl(url);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  return (
    <MotionConfig reducedMotion={reducedEffects ? 'always' : 'user'}>
      <div className="h-screen w-screen flex flex-col overflow-hidden bg-[var(--bg-shell)] text-[var(--text-primary)]">
        <TitleBar />

        <div className="flex-1 min-h-0 flex overflow-hidden">
          <Sidebar />

          <main className="relative flex-1 min-w-0 h-full bg-[var(--bg-canvas)] flex flex-col overflow-hidden">
            {unresolvedCount > 0 && (
              <div className="mx-4 mt-2.5 px-3.5 py-2 rounded-[var(--radius-panel)] bg-[var(--warning-soft)] border border-[color-mix(in_srgb,var(--warning)_40%,transparent)] flex flex-wrap items-center justify-between gap-2 shrink-0">
                <span className="type-subheadline font-semibold text-[var(--warning)]">
                  {t(
                    lang,
                    'A previous cleanup was interrupted (for example, cable unplugged).',
                    'Lần dọn trước bị ngắt giữa chừng (có thể do tuột cáp).',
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
              initial={reducedEffects ? false : { opacity: 0, y: 3 }}
              animate={{ opacity: 1, y: 0 }}
              transition={reducedEffects ? INSTANT_TRANSITION : SPRING_GENTLE}
              className="flex-1 min-h-0 flex overflow-hidden"
            >
              {activeTab === 'apps' && <AppsPage onRequestDryRun={handleRequestDryRun} />}
              {activeTab === 'system' && <SystemPage onRequestDryRun={handleRequestDryRun} />}
              {activeTab === 'settings' && <SettingsPage />}
            </motion.div>

            {/* Floating Activity Pill */}
            <AnimatePresence>
              {showLightweightStrip && (
                <motion.div
                  key="task-pill"
                  initial={reducedEffects ? false : { opacity: 0, y: 10, scale: 0.96 }}
                  animate={{ opacity: 1, y: 0, scale: 1 }}
                  exit={reducedEffects ? undefined : { opacity: 0, y: 8, scale: 0.96 }}
                  transition={reducedEffects ? INSTANT_TRANSITION : SPRING_SNAPPY}
                  className="apple-glass fixed bottom-9 left-1/2 -translate-x-1/2 z-30 h-[34px] px-4 rounded-full border flex items-center gap-2.5 type-subheadline font-semibold text-[var(--accent-text)]"
                >
                  <Loader2 size={14} className="animate-spin" />
                  <span>{taskLabel}</span>
                </motion.div>
              )}
            </AnimatePresence>
          </main>
        </div>

        {/* Native 26px Bottom Status Bar (Metrics + Attribution + Keyboard Hints) */}
        <footer className="h-[26px] shrink-0 px-3 bg-[var(--bg-shell)] border-t border-[var(--border)] flex items-center justify-between gap-3 text-[11px] text-[var(--text-muted)] select-none">
          <div className="flex items-center gap-3 min-w-0">
            <span className="font-mono-code tabular-nums">
              {rowsCount} {t(lang, 'total', 'ứng dụng')}
            </span>
            {selectedCount > 0 && (
              <span className="font-mono-code tabular-nums text-[var(--accent-text)] font-medium">
                {selectedCount} {t(lang, 'selected', 'đã chọn')}
              </span>
            )}
            <span className="text-[var(--border-strong)]">·</span>
            <button
              type="button"
              onClick={() => void openExternal(APPDOCK_REPO_URL)}
              className="hover:text-[var(--text-primary)] transition-colors cursor-pointer truncate"
            >
              © phohoccode
            </button>
            <button
              type="button"
              onClick={() => void openExternal(releasesTargetUrl)}
              className="inline-flex items-center gap-1 font-mono-code hover:text-[var(--text-primary)] transition-colors cursor-pointer shrink-0"
            >
              <Tag size={10.5} className={hasUpdate ? 'text-[var(--accent-text)]' : undefined} />
              <span>{hasUpdate ? `${localVersionTag} → ${latestTag}` : latestTag ?? localVersionTag}</span>
            </button>
          </div>

          <div className="hidden md:flex items-center gap-3 shrink-0 text-[11px] text-[var(--text-muted)]">
            <span>{t(lang, '↑↓ Navigate', '↑↓ Di chuyển')}</span>
            <span>{t(lang, 'Space Select', 'Space Chọn')}</span>
            <span>{t(lang, 'Enter Details', 'Enter Chi tiết')}</span>
            <span>{t(lang, 'Ctrl+I Panel', 'Ctrl+I Ẩn/Hiện chi tiết')}</span>
            <span>{t(lang, 'Ctrl+K Commands', 'Ctrl+K Lệnh nhanh')}</span>
          </div>
        </footer>

        <RecoverySheet onRequestDryRun={handleRequestDryRun} />
        <ReviewChangesModal onRequestDryRun={handleRequestDryRun} />
        <ControlReviewModal />
        <TweakReviewModal />
        <QrPairingModal />
        <ProgressModal
          onRecheckAudit={() => void handleRecheckAudit()}
          onUndoOperation={(opId) => void handleUndoOperation(opId)}
        />
        <ToastStack />

        {/* Global Drag & Drop APK Batch Install Flat Overlay */}
        <AnimatePresence>
          {dragOverApk && (
            <motion.div
              key="apk-drop-overlay"
              aria-live="polite"
              initial={reducedEffects ? false : { opacity: 0 }}
              animate={{ opacity: 1 }}
              exit={reducedEffects ? undefined : { opacity: 0 }}
              transition={reducedEffects ? INSTANT_TRANSITION : SPRING_SNAPPY}
              className="fixed inset-0 z-50 pointer-events-none flex items-center justify-center bg-[var(--bg-canvas)]/80 backdrop-blur-[4px] p-6"
            >
              <div className="rounded-[var(--radius-sheet)] border-2 border-dashed border-[var(--accent)] bg-[var(--bg-card)] px-8 py-6 flex flex-col items-center gap-2 text-center max-w-[420px]">
                <PackagePlus size={30} className="text-[var(--accent)]" />
                <div className="type-title-2 text-[var(--text-primary)]">
                  {t(lang, 'Drop APK Packages to Install', 'Thả gói APK để cài đặt')}
                </div>
                <p className="type-footnote text-[var(--text-muted)]">
                  {t(
                    lang,
                    'Supports .apk, .apks, .xapk, and .apkm Android install packages.',
                    'Hỗ trợ mọi tệp cài đặt Android (.apk, .apks, .xapk, .apkm).',
                  )}
                </p>
              </div>
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </MotionConfig>
  );
}
