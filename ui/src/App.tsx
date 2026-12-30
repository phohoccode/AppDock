import { useCallback } from 'react';
import { Loader2, PackagePlus, RefreshCw, Tag } from 'lucide-react';
import { AnimatePresence, MotionConfig, motion } from 'motion/react';
import { desktopApi } from './api/tauri';
import { useDesktopEvents } from './hooks/useDesktopEvents';
import { useGlobalShortcuts } from './hooks/useGlobalShortcuts';
import { useWindowChrome } from './hooks/useWindowChrome';
import {
  APP_VERSION,
  APPDOCK_RELEASES_URL,
  APPDOCK_REPO_URL,
  t,
} from './lib/i18n';
import { INSTANT_TRANSITION, SPRING_GENTLE, SPRING_SNAPPY } from './lib/motion';
import { useAppStore } from './store/useAppStore';
import type { ActionItemInput } from './types/ipc';
import { AppleButton } from './components/AppleControls';
import { ApkInstallConfirmModal } from './components/ApkInstallConfirmModal';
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

export function App() {
  const lang = useAppStore((s) => s.lang);
  const reducedEffects = useAppStore((s) => s.reducedEffects);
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

  const dragOverApk = useWindowChrome();
  useGlobalShortcuts();
  useDesktopEvents();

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
        <footer className="h-[28px] shrink-0 px-3 bg-[var(--bg-shell)] border-t border-[var(--border)] flex items-center justify-between gap-3 text-[11.5px] text-[var(--text-muted)] select-none">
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

          <div className="hidden md:flex items-center gap-3 shrink-0 text-[11.5px] text-[var(--text-muted)]">
            <span>{t(lang, '↑↓ Navigate', '↑↓ Di chuyển')}</span>
            <span>{t(lang, 'Space Select', 'Space Chọn')}</span>
            <span>{t(lang, 'Enter Details', 'Enter Chi tiết')}</span>
            <span>{t(lang, 'Ctrl+I Panel', 'Ctrl+I Ẩn/Hiện chi tiết')}</span>
            <span>{t(lang, 'Ctrl+K Commands', 'Ctrl+K Lệnh nhanh')}</span>
          </div>
        </footer>

        <RecoverySheet onRequestDryRun={handleRequestDryRun} />
        <ReviewChangesModal onRequestDryRun={handleRequestDryRun} />
        <ApkInstallConfirmModal />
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
