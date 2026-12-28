import { useCallback, useEffect } from 'react';
import { Loader2, RefreshCw } from 'lucide-react';
import { desktopApi, isTauriRuntime } from './api/tauri';
import { t } from './lib/i18n';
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
  PackageRowDto,
  PackagesLoadedDto,
  ServerInfoDto,
} from './types/ipc';
import { AppleButton } from './components/AppleControls';
import { ProgressModal } from './components/ProgressModal';
import { ReviewChangesModal } from './components/ReviewChangesModal';
import { Sidebar } from './components/Sidebar';
import { TitleBar } from './components/TitleBar';
import { ToastStack } from './components/ToastStack';
import { AppsPage } from './pages/AppsPage';
import { ProfilesPage } from './pages/ProfilesPage';
import { RecoveryPage } from './pages/RecoveryPage';
import { SettingsPage } from './pages/SettingsPage';

export function App() {
  const lang = useAppStore((s) => s.lang);
  const theme = useAppStore((s) => s.theme);
  const reducedEffects = useAppStore((s) => s.reducedEffects);
  const activeTab = useAppStore((s) => s.activeTab);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const downgradeInSafe = useAppStore((s) => s.downgradeSystemUninstallInSafe);
  const unresolvedCount = useAppStore((s) => s.unresolvedJournalCount);
  const dryRunLoading = useAppStore((s) => s.dryRunLoading);
  const activeTask = useAppStore((s) => s.activeTask);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const apkInstallRunning = useAppStore((s) => s.apkInstall.running);

  // Sync Light/Dark and reduced-effects classes on documentElement
  useEffect(() => {
    const root = document.documentElement;
    root.classList.toggle('dark', theme === 'dark');
    root.classList.toggle('reduced-effects', reducedEffects);
  }, [theme, reducedEffects]);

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
        register<IconEventDto>('appdock://icon-event', (p) => s.onIconEvent(p)),
        register('appdock://icon-cache-cleared', () => s.onIconCacheCleared()),
        register<BatchProgressDto>('appdock://batch-progress', (p) => s.onBatchProgress(p)),
        register<BatchFinishedDto>('appdock://batch-finished', (p) => s.onBatchFinished(p)),
        register<ApkInstallStatusDto>('appdock://apk-install', (p) => s.onApkInstall(p)),
        register<ActiveTaskDto>('appdock://task-busy', (p) => s.onTaskBusy(p)),
        register<HistoryLoadedDto>('appdock://history-loaded', (p) => s.onHistoryLoaded(p)),
        register('appdock://journal-reconciled', () => s.onJournalReconciled()),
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

  const handleRequestDryRun = useCallback(
    async (items: ActionItemInput[]) => {
      const store = useAppStore.getState();
      store.setDryRunLoading(true);
      try {
        const report = await desktopApi.buildDryRun({
          mode: safetyMode,
          downgradeSystemUninstall: downgradeInSafe,
          items,
        });
        store.setDryRunReport(report);
      } catch (e) {
        store.pushToast({ level: 'error', en: String(e), vi: String(e) });
      } finally {
        store.setDryRunLoading(false);
      }
    },
    [safetyMode, downgradeInSafe],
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

  return (
    <div className="h-screen w-screen flex flex-col overflow-hidden bg-[var(--bg-surface)] text-[var(--text-primary)]">
      <TitleBar />

      <div className="flex-1 min-h-0 flex overflow-hidden">
        <Sidebar />

        <main className="flex-1 min-w-0 h-full flex flex-col overflow-hidden">
          {unresolvedCount > 0 && (
            <div className="mx-5 mt-3 px-3.5 py-2 rounded-[10px] bg-[var(--warning-soft)] border border-[color-mix(in_srgb,var(--warning)_45%,transparent)] flex flex-wrap items-center justify-between gap-2 shrink-0">
              <span className="text-[13px] font-semibold text-[var(--warning)]">
                {t(
                  lang,
                  'Some previous changes were interrupted.',
                  'Một số thao tác trước đó bị gián đoạn.',
                )}{' '}
                ({unresolvedCount})
              </span>
              <AppleButton
                variant="secondary"
                icon={<RefreshCw size={13} className="text-[var(--text-muted)]" />}
                onClick={() => void desktopApi.reconcileJournal()}
              >
                {t(lang, 'Check Device', 'Kiểm tra máy')}
              </AppleButton>
            </div>
          )}

          {activeTab === 'apps' && <AppsPage onRequestDryRun={handleRequestDryRun} />}
          {activeTab === 'recovery' && <RecoveryPage onRequestDryRun={handleRequestDryRun} />}
          {activeTab === 'profiles' && <ProfilesPage onRequestDryRun={handleRequestDryRun} />}
          {activeTab === 'settings' && <SettingsPage />}

          {showLightweightStrip && (
            <div className="h-[38px] shrink-0 px-4 bg-[var(--bg-card)] border-t border-[var(--border)] flex items-center gap-2.5 text-[13px] font-semibold text-[var(--accent)]">
              <Loader2 size={15} className="animate-spin" />
              <span>{taskLabel}</span>
            </div>
          )}
        </main>
      </div>

      <ReviewChangesModal />
      <ProgressModal />
      <ToastStack />
    </div>
  );
}
