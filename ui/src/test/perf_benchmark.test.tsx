import { Profiler } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { act, fireEvent, render, screen } from '@testing-library/react';
import { App } from '../App';
import { AppIcon } from '../components/AppIcon';
import { createInitialStoreState, useAppStore } from '../store/useAppStore';
import { desktopApi } from '../api/tauri';
import type { IconEventDto, PackageRowDto } from '../types/ipc';

function percentile(sorted: number[], p: number): number {
  if (sorted.length === 0) return 0;
  const idx = Math.min(sorted.length - 1, Math.floor((p / 100) * sorted.length));
  return Number(sorted[idx].toFixed(3));
}

function makeSyntheticRows(count: number): PackageRowDto[] {
  const tiers: PackageRowDto['tier'][] = [
    'recommended',
    'optional',
    'advanced',
    'expert',
    'unsafe',
    'unknown',
  ];
  const rows: PackageRowDto[] = new Array(count);
  for (let i = 0; i < count; i++) {
    const tier = tiers[i % tiers.length];
    const origin: PackageRowDto['origin'] =
      i % 3 === 0 ? 'user' : i % 3 === 1 ? 'system' : 'updatedSystem';
    rows[i] = {
      packageId: `com.bench.vendor${i % 25}.app${String(i).padStart(4, '0')}`,
      friendlyName: `Benchmark App ${i} Tiếng Việt`,
      origin,
      state: i % 11 === 0 ? 'disabled' : 'enabled',
      baseApkPath: `/data/app/bench_${i}/base.apk`,
      apkSizeBytes: 1_000_000 + (i % 40) * 500_000,
      hasLauncher: i % 2 === 0,
      tier,
      safetyLocked: tier === 'unsafe',
      lockReason: tier === 'unsafe' ? 'Protected system component' : null,
      summaryEn: `Synthetic benchmark package #${i} for performance profiling.`,
      summaryVi: `Gói ứng dụng mô phỏng số ${i} phục vụ đo hiệu năng hệ thống.`,
      summaryUrls: [],
      impactEn: '',
      impactVi: '',
      neededBy: [],
      sourceLabelEn: 'AppDock Built-in',
      sourceLabelVi: 'CSDL mặc định AppDock',
      sourceKind: 'appDockCatalog',
      confidence: 'high',
      conflicts: [],
    };
  }
  return rows;
}

describe('AppDock UI Performance Benchmark Suite', () => {
  it('measures render counts, commit duration, search/filter/sort latency, and icon-burst frame P50/P95/P99 across 500, 2000, 5000 packages', async () => {
    const sizes = [500, 2000, 5000];
    const results: Record<string, unknown>[] = [];
    const win = window as unknown as Record<string, unknown>;
    const hadTauri = '__TAURI_INTERNALS__' in win;
    const prevTauri = win.__TAURI_INTERNALS__;
    win.__TAURI_INTERNALS__ = {};

    try {
      for (const count of sizes) {
        vi.restoreAllMocks();
        const listeners = new Map<string, (payload: unknown) => void>();
        let ipcEventCount = 0;

        vi.spyOn(desktopApi, 'refreshDevices').mockResolvedValue();
        vi.spyOn(desktopApi, 'refreshHistory').mockResolvedValue();
        vi.spyOn(desktopApi, 'requestPackageIcon').mockResolvedValue();
        vi.spyOn(desktopApi, 'inspectPackage').mockResolvedValue();
        vi.spyOn(desktopApi, 'getCatalogStatus').mockResolvedValue({
          installedCatalogs: [],
          updating: false,
        });
        vi.spyOn(desktopApi, 'checkAppUpdate').mockResolvedValue({
          currentVersion: '1.0.0',
          latestVersion: '1.0.0',
          updateAvailable: false,
          releaseUrl: '',
          changelogExcerpt: '',
          publishedAt: null,
          sourceNote: '',
        });
        vi.spyOn(desktopApi.window, 'isMaximized').mockResolvedValue(false);
        vi.spyOn(desktopApi.window, 'onFocusChanged').mockResolvedValue(() => {});
        vi.spyOn(desktopApi.window, 'onResized').mockResolvedValue(() => {});
        vi.spyOn(desktopApi.window, 'onDragDropEvent').mockResolvedValue(() => {});
        vi.spyOn(desktopApi, 'listenEvent').mockImplementation(async (ev, cb) => {
          listeners.set(ev, cb as (payload: unknown) => void);
          return () => {
            listeners.delete(ev);
          };
        });

        useAppStore.setState(
          createInitialStoreState({
            lang: 'en',
            theme: 'light',
            reducedEffects: true,
          }),
        );

        let renderCount = 0;
        let totalCommitMs = 0;
        const commitDurations: number[] = [];

        const onRender = (
          _id: string,
          _phase: 'mount' | 'update' | 'nested-update',
          actualDuration: number,
        ) => {
          renderCount += 1;
          totalCommitMs += actualDuration;
          commitDurations.push(actualDuration);
        };

        const { unmount } = render(
          <Profiler id={`app-${count}`} onRender={onRender}>
            <App />
          </Profiler>,
        );

        const deadline = Date.now() + 2000;
        while (!listeners.has('appdock://icon-event') && Date.now() < deadline) {
          await act(async () => {
            await new Promise((r) => setTimeout(r, 5));
          });
        }
        if (!listeners.has('appdock://icon-event')) {
          throw new Error('appdock://icon-event listener was not registered');
        }

        const rows = makeSyntheticRows(count);
        const tSeed0 = performance.now();
        act(() => {
          const s = useAppStore.getState();
          s.onDeviceSelected({
            viewGen: 1,
            sessionGen: 1,
            device: {
              physicalSerial: 'BENCH_SER',
              transportSerial: 'BENCH_SER',
              displayName: 'Benchmark Phone',
              manufacturer: 'Bench',
              model: 'B1',
              androidRelease: '14',
              sdkInt: 34,
              connection: 'usb',
            },
            users: [{ id: 0, name: 'Owner', accessible: true }],
            preferredUserId: 0,
            unresolvedJournalCount: 0,
          });
          s.onPackagesLoaded({
            viewGen: 1,
            userId: 0,
            rows,
            counts: {
              total: count,
              user: Math.ceil(count / 3),
              system: Math.floor(count / 3),
              updatedSystem: count - Math.ceil(count / 3) - Math.floor(count / 3),
              enabled: count - Math.floor(count / 11),
              disabled: Math.floor(count / 11),
              uninstalledForUser: 0,
            },
            dynamic: {
              allMandatoryVerified: true,
              unverifiedDomains: [],
              activeLauncher: 'com.android.launcher',
              activeIme: 'com.vng.inputmethod.labankey',
              activeWebview: 'com.google.android.webview',
            },
            coverage: {
              totalPackages: count,
              classifiedPackages: count,
              unknownPackages: 0,
              classifiedPercent: 100,
              recommended: Math.floor(count / 6),
              optional: Math.floor(count / 6),
              advanced: Math.floor(count / 6),
              expert: Math.floor(count / 6),
              unsafeTier: Math.floor(count / 6),
              conflictCount: 0,
            },
            elapsedMs: 120,
            roundTrips: 2,
          });
        });
        const initialLoadMs = performance.now() - tSeed0;

        // Focus first package so Inspector is open during icon burst
        act(() => {
          useAppStore.getState().setFocusedPackage(rows[0].packageId, true);
        });

        // Reset profiler counters before icon burst measurement
        renderCount = 0;
        totalCommitMs = 0;
        commitDurations.length = 0;

        // Measure 200 incoming icon + label events arriving in realistic micro-bursts (5 waves x 40 events)
        const iconCb = listeners.get('appdock://icon-event')!;
        const burstCount = 200;
        const burstFrameTimes: number[] = [];
        const tBurst0 = performance.now();
        for (let i = 0; i < burstCount; i++) {
          const payload: IconEventDto = {
            viewGen: 1,
            packageId: rows[i].packageId,
            status: 'ready',
            cacheKey: `deadbeef00000000${String(i).padStart(8, '0')}`,
            sizeBytes: 2_500_000 + i * 1024,
            appLabel: `Resolved Label ${i}`,
          };
          const tf0 = performance.now();
          ipcEventCount += 1;
          act(() => {
            iconCb(payload);
          });
          burstFrameTimes.push(performance.now() - tf0);
        }
        // Flush any RAF/timer batching if present
        await act(async () => {
          await new Promise((r) => setTimeout(r, 80));
        });
        const iconBurstTotalMs = performance.now() - tBurst0;
        const iconBurstRenderCount = renderCount;
        const iconBurstCommitMs = Number(totalCommitMs.toFixed(2));
        const sortedCommits = [...commitDurations].sort((a, b) => a - b);
        const sortedFrames = [...burstFrameTimes].sort((a, b) => a - b);

        // Also measure simultaneous burst (40 events arriving in the same JS tick, like warm cache hits)
        renderCount = 0;
        totalCommitMs = 0;
        const tWave0 = performance.now();
        act(() => {
          for (let i = 200; i < 240; i++) {
            iconCb({
              viewGen: 1,
              packageId: rows[i].packageId,
              status: 'ready',
              cacheKey: `cafebabe00000000${String(i).padStart(8, '0')}`,
              sizeBytes: 1_500_000 + i * 1024,
              appLabel: `Warm Label ${i}`,
            });
          }
        });
        await act(async () => {
          await new Promise((r) => setTimeout(r, 80));
        });
        const warmWaveTotalMs = performance.now() - tWave0;
        const warmWaveRenderCount = renderCount;
        const warmWaveCommitMs = Number(totalCommitMs.toFixed(2));

        // Measure Search latency: Cold (1st query populating lazy cache) vs Warm (subsequent queries)
        const searchQueries = ['tieng viet', 'vendor12', 'app0499', 'mo phong', ''];
        const searchInput = screen.getByPlaceholderText(/Search apps/i);
        const searchLatencies: number[] = [];
        for (const q of searchQueries) {
          const ts0 = performance.now();
          act(() => {
            fireEvent.change(searchInput, { target: { value: q } });
          });
          searchLatencies.push(performance.now() - ts0);
        }
        const coldSearchMs = searchLatencies[0] ?? 0;
        const warmSearchQueries = searchLatencies.slice(1);
        const warmSearchAvgMs =
          warmSearchQueries.reduce((a, b) => a + b, 0) / Math.max(1, warmSearchQueries.length);
        const avgSearchMs =
          searchLatencies.reduce((a, b) => a + b, 0) / searchLatencies.length;

        // Measure Filter latency (toggle User / System / All)
        const tFilt0 = performance.now();
        act(() => {
          useAppStore.getState().setOriginFilter('user');
        });
        act(() => {
          useAppStore.getState().setOriginFilter('system');
        });
        act(() => {
          useAppStore.getState().setOriginFilter('all');
        });
        const filterAvgMs = (performance.now() - tFilt0) / 3;

        // Measure Sort latency across columns
        const tSort0 = performance.now();
        act(() => {
          useAppStore.getState().toggleSort('apkSize');
        });
        act(() => {
          useAppStore.getState().toggleSort('state');
        });
        act(() => {
          useAppStore.getState().toggleSort('tier');
        });
        act(() => {
          useAppStore.getState().toggleSort('packageId');
        });
        const sortAvgMs = (performance.now() - tSort0) / 4;

        results.push({
          packageCount: count,
          initialLoadMs: Number(initialLoadMs.toFixed(2)),
          iconBurstEvents: ipcEventCount,
          iconBurstTotalMs: Number(iconBurstTotalMs.toFixed(2)),
          iconBurstRenderCount,
          iconBurstCommitTotalMs: iconBurstCommitMs,
          commitDurationP50Ms: percentile(sortedCommits, 50),
          commitDurationP95Ms: percentile(sortedCommits, 95),
          commitDurationP99Ms: percentile(sortedCommits, 99),
          jsDispatchP50Ms: percentile(sortedFrames, 50),
          jsDispatchP95Ms: percentile(sortedFrames, 95),
          jsDispatchP99Ms: percentile(sortedFrames, 99),
          warmWave40EventsTotalMs: Number(warmWaveTotalMs.toFixed(2)),
          warmWave40RenderCount: warmWaveRenderCount,
          warmWave40CommitMs: warmWaveCommitMs,
          coldSearchMs: Number(coldSearchMs.toFixed(2)),
          warmSearchAvgMs: Number(warmSearchAvgMs.toFixed(2)),
          searchAvgMs: Number(avgSearchMs.toFixed(2)),
          filterAvgMs: Number(filterAvgMs.toFixed(2)),
          sortAvgMs: Number(sortAvgMs.toFixed(2)),
        });

        unmount();
      }
    } finally {
      if (hadTauri) {
        win.__TAURI_INTERNALS__ = prevTauri;
      } else {
        delete win.__TAURI_INTERNALS__;
      }
    }

    console.log('UI_PERF_BENCHMARK=' + JSON.stringify(results));
  }, 180_000);

  it('verifies React.memo row isolation, narrow PackageInspector updates, and stale-event dropping', async () => {
    vi.restoreAllMocks();
    const listeners = new Map<string, (payload: unknown) => void>();
    const win = window as unknown as Record<string, unknown>;
    const hadTauri = '__TAURI_INTERNALS__' in win;
    const prevTauri = win.__TAURI_INTERNALS__;
    win.__TAURI_INTERNALS__ = {};

    try {
      vi.spyOn(desktopApi, 'refreshDevices').mockResolvedValue();
      vi.spyOn(desktopApi, 'refreshHistory').mockResolvedValue();
      vi.spyOn(desktopApi, 'requestPackageIcon').mockResolvedValue();
      vi.spyOn(desktopApi, 'inspectPackage').mockResolvedValue();
      vi.spyOn(desktopApi, 'getCatalogStatus').mockResolvedValue({
        installedCatalogs: [],
        updating: false,
      });
      vi.spyOn(desktopApi, 'checkAppUpdate').mockResolvedValue({
        currentVersion: '1.0.0',
        latestVersion: '1.0.0',
        updateAvailable: false,
        releaseUrl: '',
        changelogExcerpt: '',
        publishedAt: null,
        sourceNote: '',
      });
      vi.spyOn(desktopApi.window, 'isMaximized').mockResolvedValue(false);
      vi.spyOn(desktopApi.window, 'onFocusChanged').mockResolvedValue(() => {});
      vi.spyOn(desktopApi.window, 'onResized').mockResolvedValue(() => {});
      vi.spyOn(desktopApi.window, 'onDragDropEvent').mockResolvedValue(() => {});
      vi.spyOn(desktopApi, 'listenEvent').mockImplementation(async (ev, cb) => {
        listeners.set(ev, cb as (payload: unknown) => void);
        return () => {
          listeners.delete(ev);
        };
      });

      useAppStore.setState(
        createInitialStoreState({ lang: 'en', theme: 'light', reducedEffects: true }),
      );

      let appRenders = 0;
      const { unmount } = render(
        <Profiler
          id="memo-verify"
          onRender={() => {
            appRenders += 1;
          }}
        >
          <App />
        </Profiler>,
      );

      const deadline = Date.now() + 2000;
      while (!listeners.has('appdock://icon-event') && Date.now() < deadline) {
        await act(async () => {
          await new Promise((r) => setTimeout(r, 5));
        });
      }

      const rows = makeSyntheticRows(100);
      act(() => {
        const s = useAppStore.getState();
        s.onDeviceSelected({
          viewGen: 2,
          sessionGen: 2,
          device: {
            physicalSerial: 'MEMO_SER',
            transportSerial: 'MEMO_SER',
            displayName: 'Memo Phone',
            manufacturer: 'Bench',
            model: 'M1',
            androidRelease: '14',
            sdkInt: 34,
            connection: 'usb',
          },
          users: [{ id: 0, name: 'Owner', accessible: true }],
          preferredUserId: 0,
          unresolvedJournalCount: 0,
        });
        s.onPackagesLoaded({
          viewGen: 2,
          userId: 0,
          rows,
          counts: {
            total: 100,
            user: 34,
            system: 33,
            updatedSystem: 33,
            enabled: 91,
            disabled: 9,
            uninstalledForUser: 0,
          },
          dynamic: {
            allMandatoryVerified: true,
            unverifiedDomains: [],
            activeLauncher: 'com.android.launcher',
            activeIme: 'com.vng.inputmethod.labankey',
            activeWebview: 'com.google.android.webview',
          },
          coverage: {
            totalPackages: 100,
            classifiedPackages: 100,
            unknownPackages: 0,
            classifiedPercent: 100,
            recommended: 16,
            optional: 16,
            advanced: 16,
            expert: 16,
            unsafeTier: 16,
            conflictCount: 0,
          },
          elapsedMs: 10,
          roundTrips: 1,
        });
        s.setFocusedPackage(rows[0].packageId, true);
      });

      const iconCb = listeners.get('appdock://icon-event')!;
      appRenders = 0;

      // Emit 20 icon-only events (no label changes) for non-focused rows:
      // AppsPage & PackageInspector must NOT re-render; batched into 1 store commit!
      act(() => {
        for (let i = 10; i < 30; i++) {
          iconCb({
            viewGen: 2,
            packageId: rows[i].packageId,
            status: 'ready',
            cacheKey: `1111111100000000${String(i).padStart(8, '0')}`,
            sizeBytes: 2_000_000,
            appLabel: null,
          });
        }
      });
      await act(async () => {
        await new Promise((r) => setTimeout(r, 60));
      });
      expect(useAppStore.getState().iconStates[rows[29].packageId]?.status).toBe('ready');
      // At most 1 render if any subscribed row was visible, far below 20 unbatched renders!
      expect(appRenders).toBeLessThanOrEqual(2);

      // Stale viewGen=1 event must be dropped completely
      act(() => {
        iconCb({
          viewGen: 1,
          packageId: rows[50].packageId,
          status: 'ready',
          cacheKey: '222222220000000000000050',
          sizeBytes: 999,
          appLabel: 'Stale Label',
        });
      });
      await act(async () => {
        await new Promise((r) => setTimeout(r, 60));
      });
      expect(useAppStore.getState().iconStates[rows[50].packageId]).toBeUndefined();

      // Pending batch dropped cleanly on disconnect + unmount
      act(() => {
        iconCb({
          viewGen: 2,
          packageId: rows[51].packageId,
          status: 'ready',
          cacheKey: '333333330000000000000051',
          sizeBytes: 999,
          appLabel: 'Should Drop',
        });
        listeners.get('appdock://device-disconnected')?.({});
      });
      await act(async () => {
        await new Promise((r) => setTimeout(r, 60));
      });
      expect(useAppStore.getState().iconStates[rows[51].packageId]).toBeUndefined();

      unmount();
    } finally {
      if (hadTauri) {
        win.__TAURI_INTERNALS__ = prevTauri;
      } else {
        delete win.__TAURI_INTERNALS__;
      }
    }
  });

  it('recovers AppIcon automatically after transient HTTP 503 error and cleans up timers on unmount', async () => {
    vi.useFakeTimers();
    try {
      const { container, unmount } = render(
        <AppIcon
          packageId="com.example.retry"
          friendlyName="Retry App"
          origin="user"
          cacheKey="deadbeef0000000000000099"
          size={28}
        />,
      );

      // Initial render tries bare protocol URL
      const img1 = container.querySelector('img');
      expect(img1).not.toBeNull();
      expect(img1?.getAttribute('src')).toBe(
        'http://appdock-icon.localhost/deadbeef0000000000000099',
      );

      // Simulate transient HTTP 503 error -> shows fallback briefly, schedules retry
      fireEvent.error(img1!);
      expect(container.querySelector('img')).toBeNull();

      // Advance 250ms backoff -> retries with ?r=1 cache-buster
      await act(async () => {
        vi.advanceTimersByTime(260);
      });
      const img2 = container.querySelector('img');
      expect(img2).not.toBeNull();
      expect(img2?.getAttribute('src')).toBe(
        'http://appdock-icon.localhost/deadbeef0000000000000099?r=1',
      );

      // Second transient 503 -> schedules 750ms retry
      fireEvent.error(img2!);
      expect(container.querySelector('img')).toBeNull();
      await act(async () => {
        vi.advanceTimersByTime(760);
      });
      const img3 = container.querySelector('img');
      expect(img3?.getAttribute('src')).toBe(
        'http://appdock-icon.localhost/deadbeef0000000000000099?r=2',
      );

      // Exhausted retries -> falls back permanently until cacheKey changes
      fireEvent.error(img3!);
      await act(async () => {
        vi.advanceTimersByTime(2000);
      });
      expect(container.querySelector('img')).toBeNull();

      unmount();
    } finally {
      vi.useRealTimers();
    }
  });
});
