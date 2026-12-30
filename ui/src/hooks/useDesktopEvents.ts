import { useEffect } from 'react';
import { desktopApi, isTauriRuntime } from '../api/tauri';
import { useAppStore } from '../store/useAppStore';
import type {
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
} from '../types/ipc';

const MAX_ICON_BATCH_SIZE = 32;
const MAX_ICON_FLUSH_LATENCY_MS = 40;

/**
 * Subscribes once to all Rust Core Tauri push events with bounded icon-event
 * micro-batching, stale viewGen filtering, and full listener/timer cleanup on unmount.
 */
export function useDesktopEvents() {
  useEffect(() => {
    if (!isTauriRuntime()) return;
    let cancelled = false;
    const unlisteners: Array<() => void> = [];

    let pendingIcons: IconEventDto[] = [];
    let rafId: number | null = null;
    let timerId: ReturnType<typeof setTimeout> | null = null;

    const cancelPendingTimers = () => {
      if (rafId !== null) {
        window.cancelAnimationFrame(rafId);
        rafId = null;
      }
      if (timerId !== null) {
        clearTimeout(timerId);
        timerId = null;
      }
    };

    const dropPendingIcons = () => {
      cancelPendingTimers();
      pendingIcons = [];
    };

    const flushPendingIcons = () => {
      cancelPendingTimers();
      if (cancelled || pendingIcons.length === 0) {
        pendingIcons = [];
        return;
      }
      const batch = pendingIcons;
      pendingIcons = [];
      useAppStore.getState().onIconEventsBatch(batch);
    };

    const enqueueIconEvent = (ev: IconEventDto) => {
      if (cancelled) return;
      if (ev.viewGen !== useAppStore.getState().activeViewGen) return;
      pendingIcons.push(ev);
      if (pendingIcons.length >= MAX_ICON_BATCH_SIZE) {
        flushPendingIcons();
        return;
      }
      if (timerId === null) {
        timerId = setTimeout(flushPendingIcons, MAX_ICON_FLUSH_LATENCY_MS);
      }
      if (rafId === null && typeof window.requestAnimationFrame === 'function') {
        rafId = window.requestAnimationFrame(flushPendingIcons);
      }
    };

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
        register('appdock://device-disconnected', () => {
          dropPendingIcons();
          s.onDeviceDisconnected();
        }),
        register<DeviceSelectedDto>('appdock://device-selected', (p) => {
          dropPendingIcons();
          s.onDeviceSelected(p);
        }),
        register<PackagesLoadedDto>('appdock://packages-loaded', (p) => {
          dropPendingIcons();
          s.onPackagesLoaded(p);
        }),
        register<{ viewGen: number; rows: PackageRowDto[]; coverage: CoverageDto }>(
          'appdock://packages-reclassified',
          (p) => {
            flushPendingIcons();
            s.onPackagesReclassified(p);
          },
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
        register<IconEventDto>('appdock://icon-event', enqueueIconEvent),
        register('appdock://icon-cache-cleared', () => {
          dropPendingIcons();
          s.onIconCacheCleared();
        }),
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
      dropPendingIcons();
      for (const u of unlisteners) u();
    };
  }, []);
}
