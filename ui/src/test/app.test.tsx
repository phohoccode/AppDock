import { describe, it, expect, beforeEach, vi } from 'vitest';
import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { App } from '../App';
import { createInitialStoreState, useAppStore } from '../store/useAppStore';
import { desktopApi } from '../api/tauri';
import { formatPermissionList } from '../lib/permissions';
import { normalizeSearchText } from '../pages/AppsPage';
import type { DryRunReportDto, PackageRowDto } from '../types/ipc';

const MOCK_ROWS: PackageRowDto[] = [
  {
    packageId: 'android',
    friendlyName: 'Android System',
    origin: 'system',
    state: 'enabled',
    baseApkPath: '/system/framework/framework-res.apk',
    tier: 'unsafe',
    safetyLocked: true,
    lockReason: 'Core Android Framework',
    summaryEn: 'Core Android Framework; disabling causes immediate bootloop.',
    summaryVi: 'Khung hệ thống Android lõi; tắt sẽ gây treo máy ngay lập tức.',
    summaryUrls: [],
    impactEn: '',
    impactVi: '',
    neededBy: [],
    sourceLabelEn: 'AppDock Safety Engine',
    sourceLabelVi: 'Hệ thống bảo vệ AppDock',
    conflicts: [],
  },
  {
    packageId: 'com.facebook.system',
    friendlyName: 'Meta App Installer',
    origin: 'system',
    state: 'enabled',
    baseApkPath: '/system/app/MetaStub/base.apk',
    tier: 'recommended',
    safetyLocked: false,
    lockReason: null,
    summaryEn: 'Preinstalled Meta installer stub.',
    summaryVi: 'Trình cài đặt Meta cài sẵn.',
    summaryUrls: [],
    impactEn: '',
    impactVi: '',
    neededBy: [],
    sourceLabelEn: 'AppDock Built-in',
    sourceLabelVi: 'CSDL mặc định AppDock',
    conflicts: [],
  },
  {
    packageId: 'com.example.demo',
    friendlyName: 'Demo User App',
    origin: 'user',
    state: 'enabled',
    baseApkPath: '/data/app/Demo/base.apk',
    tier: 'unknown',
    safetyLocked: false,
    lockReason: null,
    summaryEn: 'Not listed in active catalogs.',
    summaryVi: 'Chưa có trong cơ sở dữ liệu.',
    summaryUrls: [],
    impactEn: '',
    impactVi: '',
    neededBy: [],
    sourceLabelEn: 'Unknown',
    sourceLabelVi: 'Chưa rõ',
    conflicts: [],
  },
];

function seedConnectedDevice() {
  const s = useAppStore.getState();
  s.onDeviceSelected({
    viewGen: 1,
    sessionGen: 1,
    device: {
      physicalSerial: 'TEST_SER',
      transportSerial: 'TEST_SER',
      displayName: 'OPPO Reno6 5G',
      manufacturer: 'OPPO',
      model: 'CPH2251',
      androidRelease: '13',
      sdkInt: 33,
      connection: 'wifi',
    },
    users: [{ id: 0, name: 'Owner', accessible: true }],
    preferredUserId: 0,
    unresolvedJournalCount: 0,
  });
  s.onPackagesLoaded({
    viewGen: 1,
    userId: 0,
    rows: MOCK_ROWS,
    counts: {
      total: 3,
      user: 1,
      system: 2,
      updatedSystem: 0,
      enabled: 3,
      disabled: 0,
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
      totalPackages: 3,
      classifiedPackages: 2,
      unknownPackages: 1,
      classifiedPercent: 66.7,
      recommended: 1,
      optional: 0,
      advanced: 0,
      expert: 0,
      unsafeTier: 1,
      conflictCount: 0,
    },
    elapsedMs: 145,
    roundTrips: 2,
  });
}

describe('AppDock Desktop v2 UI interaction & safety gates', () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    vi.spyOn(desktopApi, 'inspectPackage').mockResolvedValue();
    vi.spyOn(desktopApi, 'requestPackageIcon').mockResolvedValue();
    vi.spyOn(desktopApi, 'refreshHistory').mockResolvedValue();
    useAppStore.setState(
      createInitialStoreState({
        lang: 'en',
        theme: 'light',
        reducedEffects: true,
      }),
    );
    seedConnectedDevice();
  });

  it('switches language between English and Vietnamese and toggles Dark Mode', async () => {
    const user = userEvent.setup();
    render(<App />);

    expect(screen.getByRole('heading', { name: 'Apps' })).toBeInTheDocument();

    // Switch language via TitleBar button
    await user.click(screen.getByRole('button', { name: 'EN' }));
    expect(screen.getByRole('heading', { name: 'Ứng dụng' })).toBeInTheDocument();

    // Navigate to Settings and switch to Dark Mode
    await user.click(screen.getByRole('button', { name: 'Cài đặt' }));
    expect(screen.getByRole('heading', { name: 'Cài đặt' })).toBeInTheDocument();

    await user.click(screen.getByRole('tab', { name: 'Tối' }));
    expect(document.documentElement.classList.contains('dark')).toBe(true);
  });

  it('enforces mandatory user-data-loss acknowledgment before enabling Apply Changes in Review modal', async () => {
    const user = userEvent.setup();
    const dryRunReport: DryRunReportDto = {
      planId: 'plan-123',
      deviceModel: 'CPH2251',
      userId: 0,
      executableSteps: [
        {
          packageId: 'com.example.demo',
          friendlyName: 'Demo User App',
          effectiveAction: 'remove',
          reversibility: 'irreversibleUserDataLoss',
          adbCommands: ['pm uninstall --user 0 com.example.demo'],
        },
      ],
      blockedItems: [],
      warnings: [
        {
          en: 'Removing Demo User App permanently deletes its app data.',
          vi: 'Gỡ Demo User App sẽ xóa vĩnh viễn dữ liệu bên trong.',
        },
      ],
      requiresExpertAck: false,
      requiresSystemUninstallAck: false,
      requiresUserDataLossAck: true,
    };

    const execSpy = vi.spyOn(desktopApi, 'executePlan').mockResolvedValue();
    useAppStore.getState().setDryRunReport(dryRunReport);
    render(<App />);

    const applyBtn = screen.getByRole('button', { name: /Apply Changes \(1\)/i });
    expect(applyBtn).toBeDisabled();

    // Check required data-loss confirmation
    const ackBox = screen.getByLabelText(/permanently deletes their data/i);
    await user.click(ackBox);
    expect(applyBtn).toBeEnabled();

    await user.click(applyBtn);
    await waitFor(() => {
      expect(execSpy).toHaveBeenCalledWith({
        planId: 'plan-123',
        expertModeAcknowledged: false,
        systemUninstallAcknowledged: false,
        userDataLossAcknowledged: true,
        captureSnapshotFirst: true,
      });
    });
  });

  it('shows live step-by-step progress modal and calls cancelActiveBatch immediately when Stop is clicked', async () => {
    const user = userEvent.setup();
    const cancelSpy = vi.spyOn(desktopApi, 'cancelActiveBatch').mockResolvedValue(true);

    useAppStore.getState().onBatchProgress({
      kind: 'step',
      preparingSnapshot: false,
      stepIndex: 4,
      totalSteps: 14,
      completedSteps: 3,
      succeeded: 3,
      failed: 0,
      packageId: 'com.example.demo',
      friendlyName: 'Demo User App',
      action: 'remove',
    });

    render(<App />);
    const dialog = screen.getByRole('dialog');
    expect(within(dialog).getByText('Removing 4 / 14')).toBeInTheDocument();
    expect(within(dialog).getByText('21%')).toBeInTheDocument();
    expect(within(dialog).getByText('3 done')).toBeInTheDocument();

    await user.click(within(dialog).getByRole('button', { name: 'Stop' }));
    expect(cancelSpy).toHaveBeenCalledTimes(1);
    expect(within(dialog).getByRole('button', { name: 'Stopping...' })).toBeDisabled();
  });

  it('shows contextual SelectionBar actions and triggers dry-run without allowing locked packages', async () => {
    const user = userEvent.setup();
    const dryRunSpy = vi.spyOn(desktopApi, 'buildDryRun').mockResolvedValue({
      planId: 'plan-batch',
      deviceModel: 'CPH2251',
      userId: 0,
      executableSteps: [],
      blockedItems: [],
      warnings: [],
      requiresExpertAck: false,
      requiresSystemUninstallAck: false,
      requiresUserDataLossAck: false,
    });

    // Attempt to select locked package 'android' -> must be ignored by store
    useAppStore.getState().toggleSelectPackage('android');
    expect(useAppStore.getState().selectedPackages['android']).toBeUndefined();

    // Select an active recommended package
    useAppStore.getState().toggleSelectPackage('com.facebook.system');
    render(<App />);

    expect(screen.getByText('1 selected')).toBeInTheDocument();
    const region = screen.getByRole('region', { name: /selected apps actions/i });
    await user.click(within(region).getByRole('button', { name: 'Disable' }));

    await waitFor(() => {
      expect(dryRunSpy).toHaveBeenCalledWith({
        mode: 'safe',
        downgradeSystemUninstall: true,
        items: [{ packageId: 'com.facebook.system', action: 'disable' }],
      });
    });
  });

  it('toggles Reduced Effects class on document root and dismisses Review modal with Escape', async () => {
    const user = userEvent.setup();
    useAppStore.setState({ reducedEffects: false });
    render(<App />);

    await user.click(screen.getByRole('button', { name: 'Settings' }));
    const toggleSwitch = screen.getByRole('switch', { name: /reduce motion & transparency/i });
    expect(toggleSwitch).toHaveAttribute('aria-checked', 'false');
    expect(document.documentElement.classList.contains('reduced-effects')).toBe(false);

    await user.click(toggleSwitch);
    expect(toggleSwitch).toHaveAttribute('aria-checked', 'true');
    expect(document.documentElement.classList.contains('reduced-effects')).toBe(true);

    // Open Review modal and dismiss via Escape key
    act(() => {
      useAppStore.getState().setDryRunReport({
        planId: 'plan-esc',
        deviceModel: 'CPH2251',
        userId: 0,
        executableSteps: [],
        blockedItems: [],
        warnings: [],
        requiresExpertAck: false,
        requiresSystemUninstallAck: false,
        requiresUserDataLossAck: false,
      });
    });
    await waitFor(() => expect(screen.getByRole('dialog')).toBeInTheDocument());
    await user.keyboard('{Escape}');
    await waitFor(() => expect(useAppStore.getState().dryRunReport).toBeNull());
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  });

  it('handles 2,000-package dataset filtering and search cleanly without lag', async () => {
    const user = userEvent.setup();
    const bigRows: PackageRowDto[] = Array.from({ length: 2000 }, (_, i) => ({
      ...MOCK_ROWS[1],
      packageId: `com.synthetic.pkg${i}`,
      friendlyName: i === 1500 ? 'Target Special Utility' : `Synthetic App ${i}`,
      origin: i % 3 === 0 ? 'user' : 'system',
      tier: i % 5 === 0 ? 'recommended' : 'unknown',
    }));

    const t0 = performance.now();
    useAppStore.getState().onPackagesLoaded({
      viewGen: 1,
      userId: 0,
      rows: bigRows,
      counts: {
        total: 2000,
        user: 667,
        system: 1333,
        updatedSystem: 0,
        enabled: 2000,
        disabled: 0,
        uninstalledForUser: 0,
      },
      dynamic: useAppStore.getState().dynamicProtections!,
      coverage: useAppStore.getState().coverage,
      elapsedMs: 120,
      roundTrips: 2,
    });
    render(<App />);
    const searchInput = screen.getByPlaceholderText('Search apps...');
    await user.type(searchInput, 'Target Special');
    const elapsed = performance.now() - t0;

    expect(screen.getByText(/2000 total/i)).toBeInTheDocument();
    expect(elapsed).toBeLessThan(2000);
  });

  it('drops stale viewGen events when device/user view generation advances', () => {
    const s = useAppStore.getState();
    expect(s.activeViewGen).toBe(1);
    // Advance viewGen to 2
    s.onDeviceSelected({
      viewGen: 2,
      sessionGen: 2,
      device: s.activeDevice!,
      users: s.users,
      preferredUserId: 0,
      unresolvedJournalCount: 0,
    });
    // Stale packages-loaded from viewGen=1 MUST be ignored!
    s.onPackagesLoaded({
      viewGen: 1,
      userId: 0,
      rows: MOCK_ROWS,
      counts: s.counts,
      dynamic: s.dynamicProtections!,
      coverage: s.coverage,
      elapsedMs: 100,
      roundTrips: 2,
    });
    expect(useAppStore.getState().rows).toHaveLength(0);
  });

  it('persists System/Light/Dark preferences in localStorage and resolves System mode cleanly', async () => {
    const user = userEvent.setup();
    window.localStorage.clear();
    render(<App />);

    await user.click(screen.getByRole('button', { name: 'Settings' }));
    await user.click(screen.getByRole('tab', { name: 'Dark' }));
    expect(document.documentElement.classList.contains('dark')).toBe(true);
    expect(window.localStorage.getItem('appdock.ui.prefs.v2')).toContain('"theme":"dark"');

    await user.click(screen.getByRole('tab', { name: 'System' }));
    expect(window.localStorage.getItem('appdock.ui.prefs.v2')).toContain('"theme":"system"');
  });

  it('supports desktop keyboard shortcuts and respects open modals and text inputs', async () => {
    const user = userEvent.setup();
    render(<App />);

    // Ctrl+2 switches to Recovery
    fireEvent.keyDown(window, { key: '2', ctrlKey: true });
    await waitFor(() => expect(screen.getByRole('heading', { name: 'Recovery' })).toBeInTheDocument());

    // Ctrl+1 returns to Apps
    fireEvent.keyDown(window, { key: '1', ctrlKey: true });
    await waitFor(() => expect(screen.getByRole('heading', { name: 'Apps' })).toBeInTheDocument());

    // Ctrl+I toggles Inspector closed
    expect(useAppStore.getState().inspectorOpen).toBe(true);
    fireEvent.keyDown(window, { key: 'i', ctrlKey: true });
    expect(useAppStore.getState().inspectorOpen).toBe(false);

    // Ctrl+K focuses search input
    fireEvent.keyDown(window, { key: 'k', ctrlKey: true });
    const searchInput = screen.getByPlaceholderText('Search apps...');
    expect(document.activeElement).toBe(searchInput);

    // While typing inside search input, Ctrl+2 must NOT navigate away
    fireEvent.keyDown(searchInput, { key: '2', ctrlKey: true });
    expect(useAppStore.getState().activeTab).toBe('apps');

    // When modal is open, global shortcuts must be ignored
    act(() => {
      useAppStore.getState().setDryRunReport({
        planId: 'plan-shortcut-guard',
        deviceModel: 'CPH2251',
        userId: 0,
        executableSteps: [],
        blockedItems: [],
        warnings: [],
        requiresExpertAck: false,
        requiresSystemUninstallAck: false,
        requiresUserDataLossAck: false,
      });
    });
    await waitFor(() => expect(screen.getByRole('dialog')).toBeInTheDocument());
    fireEvent.keyDown(window, { key: '4', ctrlKey: true });
    expect(useAppStore.getState().activeTab).toBe('apps');
    await user.keyboard('{Escape}');
  });

  it('opens Liquid Glass ContextMenu on right-click, locks protected apps, and routes mutations through buildDryRun', async () => {
    const user = userEvent.setup();
    const dryRunSpy = vi.spyOn(desktopApi, 'buildDryRun').mockResolvedValue({
      planId: 'plan-ctx',
      deviceModel: 'CPH2251',
      userId: 0,
      executableSteps: [],
      blockedItems: [],
      warnings: [],
      requiresExpertAck: false,
      requiresSystemUninstallAck: false,
      requiresUserDataLossAck: false,
    });

    // Mock scroll viewport dimensions for @tanstack/react-virtual in jsdom
    Object.defineProperty(HTMLElement.prototype, 'getBoundingClientRect', {
      configurable: true,
      value: () => ({ width: 800, height: 600, top: 0, left: 0, bottom: 600, right: 800 }),
    });
    Object.defineProperty(HTMLElement.prototype, 'offsetHeight', {
      configurable: true,
      value: 600,
    });
    Object.defineProperty(HTMLElement.prototype, 'clientHeight', {
      configurable: true,
      value: 600,
    });

    render(<App />);

    // Verify keyboard ↑/↓ & Space row navigation inside virtualized table
    // Sorted by packageId: ['android', 'com.example.demo', 'com.facebook.system']
    // onPackagesLoaded auto-focuses the first unlocked row ('com.example.demo' or 'com.facebook.system')
    const grid = screen.getByRole('grid', { name: /Installed applications/i });
    fireEvent.keyDown(grid, { key: 'ArrowDown' });
    expect(useAppStore.getState().focusedPackage).toBe('com.facebook.system');
    fireEvent.keyDown(grid, { key: 'ArrowUp' });
    expect(useAppStore.getState().focusedPackage).toBe('com.example.demo');
    fireEvent.keyDown(grid, { key: ' ' });
    expect(useAppStore.getState().selectedPackages['com.example.demo']).toBe(true);
    fireEvent.keyDown(grid, { key: 'Escape' });
    expect(useAppStore.getState().selectedPackages).toEqual({});

    // Right-click protected Android System row -> Disable & Remove MUST be disabled
    const lockedRow = screen.getByText('Android System').closest('[role="row"]')!;
    fireEvent.contextMenu(lockedRow, { clientX: 200, clientY: 200 });
    const lockedMenu = await screen.findByRole('menu', { name: /Actions for Android System/i });
    expect(within(lockedMenu).getByRole('menuitem', { name: /Disable App/i })).toBeDisabled();
    expect(within(lockedMenu).getByRole('menuitem', { name: /Remove App/i })).toBeDisabled();
    await user.keyboard('{Escape}');

    // Right-click unlocked Meta App Installer row -> Disable routes through buildDryRun
    const safeRow = screen.getByText('Meta App Installer').closest('[role="row"]')!;
    fireEvent.contextMenu(safeRow, { clientX: 220, clientY: 260 });
    const safeMenu = await screen.findByRole('menu', { name: /Actions for Meta App Installer/i });
    await user.click(within(safeMenu).getByRole('menuitem', { name: /Disable App/i }));

    await waitFor(() => {
      expect(dryRunSpy).toHaveBeenCalledWith({
        mode: 'safe',
        downgradeSystemUninstall: true,
        items: [{ packageId: 'com.facebook.system', action: 'disable' }],
      });
    });
  });

  it('traps focus inside ReviewChangesModal and restores focus on close', async () => {
    const user = userEvent.setup();
    render(<App />);
    const settingsBtn = screen.getByRole('button', { name: 'Settings' });
    settingsBtn.focus();
    expect(document.activeElement).toBe(settingsBtn);

    act(() => {
      useAppStore.getState().setDryRunReport({
        planId: 'plan-focus',
        deviceModel: 'CPH2251',
        userId: 0,
        executableSteps: [],
        blockedItems: [],
        warnings: [],
        requiresExpertAck: false,
        requiresSystemUninstallAck: false,
        requiresUserDataLossAck: false,
      });
    });

    const dialog = await screen.findByRole('dialog');
    expect(dialog.contains(document.activeElement)).toBe(true);

    await user.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(document.activeElement).toBe(settingsBtn);
  });

  it('clears Inspector spinner on ADB error and lets user retry cleanly', async () => {
    const user = userEvent.setup();
    const inspectSpy = vi.spyOn(desktopApi, 'inspectPackage').mockResolvedValue();
    render(<App />);

    act(() => {
      useAppStore.getState().onPackageDetailsError({
        viewGen: 1,
        packageId: 'com.facebook.system',
        error: 'ADB timeout',
      });
    });

    expect(await screen.findByText(/Could not load package details/i)).toBeInTheDocument();
    expect(screen.queryByText(/Loading info/i)).not.toBeInTheDocument();

    const retryBtn = screen.getByRole('button', { name: /Retry/i });
    await user.click(retryBtn);
    expect(inspectSpy).toHaveBeenCalledWith('com.facebook.system');
  });

  it('gates UAD-NG onboarding on AppsPage behind explicit GPL-3.0 consent checkbox', async () => {
    const user = userEvent.setup();
    const dlSpy = vi.spyOn(desktopApi, 'downloadUadCatalog').mockResolvedValue();
    render(<App />);

    const banner = screen.getByRole('region', { name: /Optional UAD-NG Community List/i });
    const dlBtn = within(banner).getByRole('button', { name: /Download UAD-NG/i });
    expect(dlBtn).toBeDisabled();

    await user.click(within(banner).getByRole('checkbox', { name: /GNU GPL-3\.0/i }));
    expect(dlBtn).toBeEnabled();

    await user.click(dlBtn);
    expect(dlSpy).toHaveBeenCalledWith(true);

    await user.click(within(banner).getByRole('button', { name: /Dismiss/i }));
    await waitFor(() =>
      expect(
        screen.queryByRole('region', { name: /Optional UAD-NG Community List/i }),
      ).not.toBeInTheDocument(),
    );
  });

  it('keeps APK install optional flags off by default and allows canceling active APK install', async () => {
    const user = userEvent.setup();
    const installSpy = vi.spyOn(desktopApi, 'installApks').mockResolvedValue();
    const cancelSpy = vi.spyOn(desktopApi, 'cancelActiveBatch').mockResolvedValue(true);

    useAppStore.getState().setPendingApkInstallPaths(['C:\\tmp\\demo.apk']);
    render(<App />);

    const dialog = await screen.findByRole('dialog');
    const downgradeBox = within(dialog).getByRole('checkbox', { name: /Allow older version/i });
    const grantBox = within(dialog).getByRole('checkbox', { name: /Grant app permissions automatically/i });
    expect(downgradeBox).not.toBeChecked();
    expect(grantBox).not.toBeChecked();

    await user.click(within(dialog).getByRole('button', { name: /Install Now \(1\)/i }));
    await waitFor(() => {
      expect(installSpy).toHaveBeenCalledWith({
        paths: ['C:\\tmp\\demo.apk'],
        allowDowngrade: false,
        grantRuntimePermissions: false,
      });
    });

    act(() => {
      useAppStore.getState().onApkInstall({
        running: true,
        label: 'demo.apk',
        splitCount: 1,
        outcome: null,
        detail: null,
      });
    });
    const progDialog = await screen.findByRole('dialog');
    await user.click(within(progDialog).getByRole('button', { name: 'Stop' }));
    expect(cancelSpy).toHaveBeenCalledTimes(1);
    expect(within(progDialog).getByRole('button', { name: 'Stopping...' })).toBeDisabled();
  });

  it('shows Reset Updates only for updatedSystem apps and rebuilds plan when keep_data (-k) is toggled', async () => {
    const user = userEvent.setup();
    const updatedRow: PackageRowDto = {
      ...MOCK_ROWS[1],
      packageId: 'com.google.android.youtube',
      friendlyName: 'YouTube',
      origin: 'updatedSystem',
    };
    const dryRunSpy = vi.spyOn(desktopApi, 'buildDryRun').mockResolvedValue({
      planId: 'plan-keep-data',
      deviceModel: 'CPH2251',
      userId: 0,
      executableSteps: [
        {
          packageId: 'com.example.demo',
          friendlyName: 'Demo User App',
          effectiveAction: 'removeKeepData',
          reversibility: 'irreversibleUserDataLoss',
          adbCommands: ['pm uninstall -k --user 0 com.example.demo'],
        },
      ],
      blockedItems: [],
      warnings: [],
      requiresExpertAck: false,
      requiresSystemUninstallAck: false,
      requiresUserDataLossAck: true,
    });

    useAppStore.getState().onPackagesLoaded({
      viewGen: 1,
      userId: 0,
      rows: [...MOCK_ROWS, updatedRow],
      counts: {
        total: 4,
        user: 1,
        system: 2,
        updatedSystem: 1,
        enabled: 4,
        disabled: 0,
        uninstalledForUser: 0,
      },
      dynamic: useAppStore.getState().dynamicProtections!,
      coverage: useAppStore.getState().coverage,
      elapsedMs: 100,
      roundTrips: 1,
    });
    useAppStore.getState().setFocusedPackage('com.google.android.youtube', true);

    render(<App />);
    const resetBtn = screen.getByRole('button', { name: /Reset Updates/i });
    await user.click(resetBtn);
    await waitFor(() => {
      expect(dryRunSpy).toHaveBeenCalledWith({
        mode: 'safe',
        downgradeSystemUninstall: true,
        items: [{ packageId: 'com.google.android.youtube', action: 'resetUpdates' }],
      });
    });

    act(() => {
      useAppStore.getState().setPendingDryRunItems([{ packageId: 'com.example.demo', action: 'remove' }]);
      useAppStore.getState().setDryRunReport({
        planId: 'plan-rm',
        deviceModel: 'CPH2251',
        userId: 0,
        executableSteps: [
          {
            packageId: 'com.example.demo',
            friendlyName: 'Demo User App',
            effectiveAction: 'remove',
            reversibility: 'irreversibleUserDataLoss',
            adbCommands: ['pm uninstall --user 0 com.example.demo'],
          },
        ],
        blockedItems: [],
        warnings: [],
        requiresExpertAck: false,
        requiresSystemUninstallAck: false,
        requiresUserDataLossAck: true,
      });
    });
    const keepBox = await screen.findByRole('checkbox', { name: /Keep app data & cache/i });
    expect(keepBox).not.toBeChecked();
    await user.click(keepBox);
    await waitFor(() => {
      expect(dryRunSpy).toHaveBeenCalledWith({
        mode: 'safe',
        downgradeSystemUninstall: true,
        items: [{ packageId: 'com.example.demo', action: 'removeKeepData' }],
      });
    });
  });

  it('exposes mDNS scan and explicit confirmation gate for USB TCP/IP in SettingsPage', async () => {
    const user = userEvent.setup();
    const mdnsSpy = vi.spyOn(desktopApi, 'discoverWirelessDevices').mockResolvedValue([
      {
        instanceName: 'adb-tls-1',
        ip: '192.168.1.50',
        port: 41234,
        endpoint: '192.168.1.50:41234',
        kind: 'tlsConnect',
      },
    ]);
    const tcpipSpy = vi.spyOn(desktopApi, 'enableUsbTcpip').mockResolvedValue('restarting in TCP mode port: 5555');

    useAppStore.setState({
      activeDevice: { ...useAppStore.getState().activeDevice!, connection: 'usb' },
      activeTab: 'settings',
    });

    render(<App />);
    await user.click(screen.getByRole('button', { name: /Scan Wi-Fi Devices/i }));
    expect(mdnsSpy).toHaveBeenCalledTimes(1);
    expect(await screen.findByText('192.168.1.50:41234')).toBeInTheDocument();

    const enableTcpipBtn = screen.getByRole('button', { name: /Enable Wi-Fi Mode/i });
    expect(enableTcpipBtn).toBeDisabled();
    await user.click(screen.getByRole('checkbox', { name: /confirm enabling Wi-Fi connection/i }));
    expect(enableTcpipBtn).toBeEnabled();
    await user.click(enableTcpipBtn);
    await waitFor(() => {
      expect(tcpipSpy).toHaveBeenCalledWith({ port: 5555, confirmed: true });
    });
  });

  it('does not silently hide removed system apps beyond 40 in RecoveryPage', async () => {
    const user = userEvent.setup();
    const removedRows: PackageRowDto[] = Array.from({ length: 45 }, (_, i) => ({
      ...MOCK_ROWS[1],
      packageId: `com.oem.removed${i}`,
      friendlyName: `Removed Sys ${i}`,
      origin: 'system',
      state: 'uninstalledForUser',
    }));
    useAppStore.setState({ rows: removedRows, activeTab: 'recovery' });

    render(<App />);
    expect(screen.queryByText('Removed Sys 44')).not.toBeInTheDocument();
    const expandBtn = screen.getByRole('button', { name: /Show all removed system apps \(\+5\)/i });
    await user.click(expandBtn);
    expect(screen.getByText('Removed Sys 44')).toBeInTheDocument();
  });

  it('reports clipboard error honestly when navigator.clipboard.writeText rejects', async () => {
    const user = userEvent.setup();
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText: vi.fn().mockRejectedValue(new Error('Permission denied')) },
    });

    render(<App />);
    await user.click(screen.getByTitle(/Click to copy app ID/i));
    expect(await screen.findByText(/Could not copy com\.facebook\.system/i)).toBeInTheDocument();
  });

  it('matches Vietnamese diacritics and punctuation variants in search and updates row label live on icon event', async () => {
    expect(normalizeSearchText('PC-Covid')).toBe('pc covid');
    expect(normalizeSearchText('Trình Duyệt')).toBe('trinh duyet');
    expect(normalizeSearchText('Đang bật')).toBe('dang bat');

    useAppStore.setState({
      rows: [
        {
          ...MOCK_ROWS[1],
          packageId: 'com.mic.bluezone',
          friendlyName: 'Mic Bluezone',
          origin: 'user',
          hasLauncher: true,
        },
        {
          ...MOCK_ROWS[1],
          packageId: 'com.heytap.browser',
          friendlyName: 'Trình Duyệt',
          origin: 'system',
          hasLauncher: true,
        },
      ],
    });

    act(() => {
      useAppStore.getState().onIconEvent({
        viewGen: 0,
        packageId: 'com.mic.bluezone',
        status: 'ready',
        cacheKey: 'stale-key',
        sizeBytes: 100,
        appLabel: 'WRONG STALE',
      });
      useAppStore.getState().onIconEvent({
        viewGen: 1,
        packageId: 'com.mic.bluezone',
        status: 'ready',
        cacheKey: 'real-key',
        sizeBytes: 28_274_981,
        appLabel: 'PC-Covid',
      });
    });

    const updated = useAppStore.getState().rows.find((r) => r.packageId === 'com.mic.bluezone');
    expect(updated?.friendlyName).toBe('PC-Covid');

    const user = userEvent.setup();
    render(<App />);

    expect(screen.getByRole('tab', { name: /Home Screen \(2\)/i })).toBeInTheDocument();

    const searchInput = screen.getByPlaceholderText('Search apps...');
    await user.type(searchInput, 'PC Covid');
    await waitFor(() => {
      expect(screen.getByText('com.mic.bluezone')).toBeInTheDocument();
    });

    await user.clear(searchInput);
    await user.type(searchInput, 'trinh duyet');
    await waitFor(() => {
      expect(screen.getByText('com.heytap.browser')).toBeInTheDocument();
    });
  });

  it('renders TitleBar dropdown in document.body portal and syncs activeDevice connection on onDevicesUpdated', async () => {
    const user = userEvent.setup();
    render(<App />);

    act(() => {
      const dev = useAppStore.getState().activeDevice!;
      useAppStore.getState().onDevicesUpdated({
        devices: [{ ...dev, connection: 'wifi', transportSerial: '192.168.1.50:5555' }],
        unauthorizedSerials: [],
      });
    });
    expect(useAppStore.getState().activeDevice?.connection).toBe('wifi');

    const header = document.querySelector('header')!;
    await user.click(screen.getByRole('button', { name: /OPPO Reno6 5G · Wi-Fi/i }));
    const menu = await screen.findByRole('menu');
    expect(header.contains(menu)).toBe(false);
    expect(document.body.contains(menu)).toBe(true);
  });

  it('maps Android permissions into plain-language Vietnamese and sorts sensitive permissions first', () => {
    const mapped = formatPermissionList(
      [
        'android.permission.POST_NOTIFICATIONS',
        'android.permission.SYSTEM_ALERT_WINDOW',
        'com.android.vending.BILLING',
        'com.google.android.gms.permission.AD_ID',
      ],
      'vi',
    );
    expect(mapped[0].raw).toBe('android.permission.SYSTEM_ALERT_WINDOW');
    expect(mapped[0].sensitive).toBe(true);
    expect(mapped[0].label).toBe('Hiển thị đè lên ứng dụng khác');
    expect(mapped.some((p) => p.label === 'Gửi thông báo')).toBe(true);
    expect(mapped.some((p) => p.label === 'Thanh toán trong ứng dụng (Google Play)')).toBe(true);
    expect(mapped.some((p) => p.label === 'Dùng mã định danh quảng cáo')).toBe(true);
  });

  it('shows Inspector Privacy & Storage tabs and gates Clear Data behind mandatory data-loss acknowledgment', async () => {
    const user = userEvent.setup();
    const ctrlSpy = vi.spyOn(desktopApi, 'buildControlPlan').mockResolvedValue({
      planId: 'ctrl-clear-1',
      packageId: 'com.facebook.system',
      userId: 0,
      deviceModel: 'OPPO Reno6 5G',
      actionLabel: 'ClearData',
      previousState: 'data_bytes=4096',
      irreversible: true,
      requiresDataLossAck: true,
      requiresExpertAck: false,
      warningEn: 'PERMANENTLY deletes all app data.',
      warningVi: 'XÓA VĨNH VIỄN toàn bộ dữ liệu.',
      adbCommands: ['pm clear --user 0 com.facebook.system'],
    });
    const execSpy = vi.spyOn(desktopApi, 'executeControlPlan').mockResolvedValue('cleared');

    act(() => {
      useAppStore.getState().onPackageDetails({
        viewGen: 1,
        details: {
          packageId: 'com.facebook.system',
          versionName: '1.0',
          versionCode: 1,
          totalApkSizeBytes: 1024,
          installerPackage: 'com.android.vending',
          lastUpdateTime: '2026-12-01',
          grantedPermissions: ['android.permission.POST_NOTIFICATIONS'],
          declaredPermissions: ['android.permission.POST_NOTIFICATIONS'],
          installPermissions: [],
          runtimePermissions: [
            {
              name: 'android.permission.POST_NOTIFICATIONS',
              granted: true,
              flags: [],
              isFixed: false,
            },
          ],
          deniedPermissions: [],
          appOps: [],
          standbyBucket: 'active',
          storageBytes: { appBytes: 2048, dataBytes: 4096, cacheBytes: 512 },
          clearCacheSupported: false,
          risk: {
            packageId: 'com.facebook.system',
            level: 'low',
            score: 0,
            popupAdCandidate: false,
            findings: [],
          },
        },
      });
    });

    render(<App />);

    // Privacy tab renders summary & toggleable runtime permission
    await user.click(screen.getByRole('tab', { name: 'Privacy' }));
    expect(await screen.findByText(/Privacy & Risk Summary/i)).toBeInTheDocument();
    expect(screen.getByText(/Send notifications/i)).toBeInTheDocument();

    // Storage tab marks Clear Cache unsupported on SDK < 33 and gates Clear Data
    await user.click(screen.getByRole('tab', { name: 'Storage' }));
    expect(screen.getByRole('button', { name: /Cache Clear Unsupported/i })).toBeDisabled();

    await user.click(screen.getByRole('button', { name: /Clear Data\.\.\./i }));
    await waitFor(() => expect(ctrlSpy).toHaveBeenCalledTimes(1));

    const dialog = await screen.findByRole('dialog');
    const applyBtn = within(dialog).getByRole('button', { name: /Apply Change/i });
    expect(applyBtn).toBeDisabled();
    await user.click(
      within(dialog).getByRole('checkbox', { name: /permanently deletes app data/i }),
    );
    expect(applyBtn).toBeEnabled();
    await user.click(applyBtn);
    await waitFor(() => {
      expect(execSpy).toHaveBeenCalledWith({
        planId: 'ctrl-clear-1',
        dataLossAcknowledged: true,
        expertAcknowledged: false,
      });
    });
  });

  it('renders Curated Cleanup Templates in ProfilesPage and routes Preview through DryRunReport', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'listCuratedProfiles').mockResolvedValue([
      {
        id: 'minimal-cleanup',
        version: '2026.12.1',
        nameEn: 'Minimal Cleanup',
        nameVi: 'Dọn gọn cơ bản',
        descriptionEn: 'Low-risk diagnostic and preload stubs.',
        descriptionVi: 'Rủi ro thấp.',
        riskNoteEn: 'Low risk.',
        riskNoteVi: 'Rủi ro thấp.',
        provenance: 'AppDock Clean-Room (Apache-2.0)',
        targetRom: null,
        candidateCount: 11,
        matchedOnDevice: 1,
        matchedPackages: ['com.facebook.system'],
      },
    ]);
    const previewSpy = vi.spyOn(desktopApi, 'previewCuratedProfile').mockResolvedValue({
      planId: 'plan-curated-1',
      deviceModel: 'OPPO Reno6 5G',
      userId: 0,
      executableSteps: [],
      blockedItems: [],
      warnings: [],
      requiresExpertAck: false,
      requiresSystemUninstallAck: false,
      requiresUserDataLossAck: false,
    });

    useAppStore.setState({ activeTab: 'profiles' });
    render(<App />);
    expect(await screen.findByText('Minimal Cleanup')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Preview' }));
    await waitFor(() => {
      expect(previewSpy).toHaveBeenCalledWith({
        profileId: 'minimal-cleanup',
        mode: 'safe',
        downgradeSystemUninstall: true,
      });
    });
    expect(useAppStore.getState().dryRunReport?.planId).toBe('plan-curated-1');
  });

  it('supports user-initiated Software Update check in SettingsPage without auto-execution', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'checkAppUpdate').mockResolvedValue({
      currentVersion: '1.0.0',
      latestVersion: 'v2.1.0',
      updateAvailable: true,
      releaseUrl: 'https://github.com/phohoccode/AppDock/releases/tag/v2.1.0',
      changelogExcerpt: '- Added Privacy Inspector',
      publishedAt: '2026-12-29T00:00:00Z',
      sourceNote: 'GitHub Releases API',
    });

    useAppStore.setState({ activeTab: 'settings' });
    render(<App />);
    await user.click(screen.getByRole('button', { name: /Check for Updates/i }));
    expect(await screen.findByText(/Update available: v2\.1\.0/i)).toBeInTheDocument();
    expect(screen.getByText(/Added Privacy Inspector/i)).toBeInTheDocument();
  });

  it('collapses and expands Sidebar via button and Ctrl+\\ while persisting layout without clearing selection', async () => {
    const user = userEvent.setup();
    window.localStorage.clear();
    useAppStore.getState().toggleSelectPackage('com.facebook.system');
    render(<App />);

    const aside = screen.getByRole('complementary', { name: /Sidebar/i });
    expect(aside).toHaveAttribute('data-collapsed', 'false');

    await user.click(screen.getByRole('button', { name: /Collapse sidebar/i }));
    expect(aside).toHaveAttribute('data-collapsed', 'true');
    expect(window.localStorage.getItem('appdock.ui.prefs.v2')).toContain('"sidebarCollapsed":true');
    expect(useAppStore.getState().selectedPackages['com.facebook.system']).toBe(true);

    // Ctrl+\ expands sidebar back
    fireEvent.keyDown(window, { key: '\\', ctrlKey: true });
    expect(aside).toHaveAttribute('data-collapsed', 'false');
    expect(useAppStore.getState().selectedPackages['com.facebook.system']).toBe(true);
  });

  it('resizes Inspector via drag handle, resets on double-click, and preserves selection across open/close', async () => {
    window.localStorage.clear();
    Object.defineProperty(window, 'innerWidth', { configurable: true, writable: true, value: 1440 });
    useAppStore.getState().toggleSelectPackage('com.facebook.system');
    render(<App />);

    const sep = screen.getByRole('separator', { name: /Resize inspector panel/i });
    expect(sep).toHaveAttribute('aria-valuenow', '360');

    // Drag left by 60px -> width increases from 360 to 420
    fireEvent.mouseDown(sep, { clientX: 1080 });
    fireEvent.mouseMove(window, { clientX: 1020 });
    fireEvent.mouseUp(window);

    expect(useAppStore.getState().inspectorWidth).toBe(420);
    expect(window.localStorage.getItem('appdock.ui.prefs.v2')).toContain('"inspectorWidth":420');
    expect(useAppStore.getState().selectedPackages['com.facebook.system']).toBe(true);

    // Double-click resets to default 360px
    fireEvent.doubleClick(sep);
    expect(useAppStore.getState().inspectorWidth).toBe(360);

    // Close and reopen Inspector -> selection remains intact
    fireEvent.keyDown(window, { key: 'i', ctrlKey: true });
    expect(useAppStore.getState().inspectorOpen).toBe(false);
    fireEvent.keyDown(window, { key: 'i', ctrlKey: true });
    expect(useAppStore.getState().inspectorOpen).toBe(true);
    expect(useAppStore.getState().selectedPackages['com.facebook.system']).toBe(true);
  });

  it('switches Inspector to overlay drawer on narrow windows (960px) and closes on Escape', async () => {
    const user = userEvent.setup();
    Object.defineProperty(window, 'innerWidth', { configurable: true, writable: true, value: 960 });
    render(<App />);

    // In drawer mode, docked resize separator is omitted and Inspector is fixed overlay
    expect(screen.queryByRole('separator', { name: /Resize inspector panel/i })).not.toBeInTheDocument();
    const inspector = screen.getByRole('complementary', { name: /Application Inspector/i });
    expect(inspector.className).toContain('fixed');

    await user.keyboard('{Escape}');
    await waitFor(() => expect(useAppStore.getState().inspectorOpen).toBe(false));

    // Restore standard desktop width for subsequent tests
    Object.defineProperty(window, 'innerWidth', { configurable: true, writable: true, value: 1440 });
  });

  it('customizes table columns, density, sorting, and resets cleanly via Workspace More Actions -> Columns popover', async () => {
    const user = userEvent.setup();
    window.localStorage.clear();
    Object.defineProperty(window, 'innerWidth', { configurable: true, writable: true, value: 1440 });
    render(<App />);

    // Default columns include APK Size
    expect(screen.getByRole('button', { name: 'APK Size' })).toBeInTheDocument();

    // Open Columns popover via Workspace More Actions (...) menu
    await user.click(screen.getByRole('button', { name: /Workspace actions/i }));
    const wsMenu = await screen.findByRole('menu', { name: /Workspace actions/i });
    await user.click(within(wsMenu).getByRole('menuitem', { name: /Customize Columns/i }));
    const pop = await screen.findByRole('dialog', { name: /Table Columns & Density/i });

    // Switch density to Compact
    await user.click(within(pop).getByRole('tab', { name: 'Compact' }));
    expect(useAppStore.getState().tableDensity).toBe('compact');

    // Toggle Version and App Type columns on
    await user.click(within(pop).getByRole('checkbox', { name: 'Version' }));
    await user.click(within(pop).getByRole('checkbox', { name: 'App Type' }));
    expect(useAppStore.getState().visibleColumns.version).toBe(true);
    expect(useAppStore.getState().visibleColumns.type).toBe(true);
    expect(screen.getByRole('button', { name: 'Version' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Type' })).toBeInTheDocument();

    // Close popover and sort via Workspace More Actions menu
    await user.keyboard('{Escape}');
    await user.click(screen.getByRole('button', { name: /Workspace actions/i }));
    const sortMenu = await screen.findByRole('menu', { name: /Workspace actions/i });
    await user.click(within(sortMenu).getByRole('menuitem', { name: /Sort by APK Size/i }));
    expect(useAppStore.getState().sortCol).toBe('apkSize');

    // Re-open Columns popover and Reset Columns
    await user.click(screen.getByRole('button', { name: /Workspace actions/i }));
    const wsMenu2 = await screen.findByRole('menu', { name: /Workspace actions/i });
    await user.click(within(wsMenu2).getByRole('menuitem', { name: /Customize Columns/i }));
    const pop2 = await screen.findByRole('dialog', { name: /Table Columns & Density/i });
    await user.click(within(pop2).getByRole('button', { name: /Reset Columns/i }));
    expect(useAppStore.getState().visibleColumns.version).toBe(false);
    expect(useAppStore.getState().visibleColumns.apkSize).toBe(true);
  });

  it('routes Inspector More Actions destructive items through Safety Engine and shows friendly Install Source', async () => {
    const user = userEvent.setup();
    const dryRunSpy = vi.spyOn(desktopApi, 'buildDryRun').mockResolvedValue({
      planId: 'plan-more-rm',
      deviceModel: 'CPH2251',
      userId: 0,
      executableSteps: [],
      blockedItems: [],
      warnings: [],
      requiresExpertAck: false,
      requiresSystemUninstallAck: false,
      requiresUserDataLossAck: false,
    });

    act(() => {
      useAppStore.getState().onPackageDetails({
        viewGen: 1,
        details: {
          packageId: 'com.facebook.system',
          versionName: '4.2.1',
          versionCode: 421,
          minSdk: 26,
          targetSdk: 34,
          firstInstallTime: '2025-02-14 09:30:00',
          totalApkSizeBytes: 3_400_000,
          installerPackage: 'com.android.vending',
          lastUpdateTime: '2026-11-20 14:15:00',
          grantedPermissions: [],
        },
      });
    });

    render(<App />);

    // Friendly installer name shown in Application Information group
    expect(screen.getByText('Google Play Store')).toBeInTheDocument();

    // More Actions menu houses Uninstall App... routed via buildDryRun
    await user.click(screen.getByRole('button', { name: /More Actions/i }));
    const menu = await screen.findByRole('menu', { name: /More app actions/i });
    await user.click(within(menu).getByRole('menuitem', { name: /Uninstall \(Keep Data\)\.\.\./i }));

    await waitFor(() => {
      expect(dryRunSpy).toHaveBeenCalledWith({
        mode: 'safe',
        downgradeSystemUninstall: true,
        items: [{ packageId: 'com.facebook.system', action: 'removeKeepData' }],
      });
    });

    // Protected package disables destructive items in More Actions
    act(() => {
      useAppStore.getState().setFocusedPackage('android', true);
    });
    await user.click(screen.getByRole('button', { name: /More Actions/i }));
    const lockedMenu = await screen.findByRole('menu', { name: /More app actions/i });
    expect(within(lockedMenu).getByRole('menuitem', { name: /Uninstall App\.\.\./i })).toBeDisabled();
    expect(within(lockedMenu).getByRole('menuitem', { name: /Clear App Data\.\.\./i })).toBeDisabled();
  });

  it('benchmarks virtualized table render, search, sort, and inspector toggle across 500, 2,000, and 5,000 packages', () => {
    const sizes = [500, 2000, 5000] as const;
    const metrics: Array<{
      count: number;
      renderMs: number;
      searchMs: number;
      sortMs: number;
      inspectorToggleMs: number;
    }> = [];

    for (const count of sizes) {
      const fixture: PackageRowDto[] = Array.from({ length: count }, (_, i) => ({
        ...MOCK_ROWS[1],
        packageId: `com.bench.app${i}`,
        friendlyName: i === count - 10 ? 'Benchmark Needle App' : `Bench Utility ${i}`,
        origin: i % 4 === 0 ? 'user' : 'system',
        state: i % 10 === 0 ? 'disabled' : 'enabled',
        tier: i % 5 === 0 ? 'recommended' : i % 3 === 0 ? 'advanced' : 'unknown',
      }));

      useAppStore.setState(
        createInitialStoreState({ lang: 'en', theme: 'light', reducedEffects: true }),
      );
      seedConnectedDevice();
      useAppStore.getState().onPackagesLoaded({
        viewGen: 1,
        userId: 0,
        rows: fixture,
        counts: {
          total: count,
          user: Math.ceil(count / 4),
          system: count - Math.ceil(count / 4),
          updatedSystem: 0,
          enabled: count - Math.ceil(count / 10),
          disabled: Math.ceil(count / 10),
          uninstalledForUser: 0,
        },
        dynamic: useAppStore.getState().dynamicProtections!,
        coverage: useAppStore.getState().coverage,
        elapsedMs: 100,
        roundTrips: 1,
      });

      const tRender0 = performance.now();
      const { unmount } = render(<App />);
      const renderMs = performance.now() - tRender0;

      const tSearch0 = performance.now();
      act(() => {
        useAppStore.getState().setSearchQuery('Benchmark Needle');
      });
      const searchMs = performance.now() - tSearch0;

      act(() => {
        useAppStore.getState().setSearchQuery('');
      });

      const tSort0 = performance.now();
      act(() => {
        useAppStore.getState().toggleSort('tier');
      });
      const sortMs = performance.now() - tSort0;

      const tInsp0 = performance.now();
      act(() => {
        useAppStore.getState().setInspectorOpen(false);
        useAppStore.getState().setInspectorOpen(true);
      });
      const inspectorToggleMs = performance.now() - tInsp0;

      metrics.push({
        count,
        renderMs: Math.round(renderMs * 10) / 10,
        searchMs: Math.round(searchMs * 10) / 10,
        sortMs: Math.round(sortMs * 10) / 10,
        inspectorToggleMs: Math.round(inspectorToggleMs * 10) / 10,
      });
      unmount();
    }

    // Emit measured metrics so they are recorded verbatim in test output
    console.info('BENCHMARK_TABLE_METRICS=' + JSON.stringify(metrics));
    for (const m of metrics) {
      expect(m.searchMs).toBeLessThan(2000);
      expect(m.sortMs).toBeLessThan(2000);
    }
  });

  it('navigates to SystemPage, shows Device Health, catches Popup Ad Culprit into Inspector, and confirms Private DNS via TweakReviewModal', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'probeDeviceHealth').mockResolvedValue({
      batteryLevel: 84,
      batteryTempC: 32.5,
      batteryVoltageMv: 4180,
      batteryStatus: 'Discharging',
      batteryHealth: 'Good',
      memTotalKb: 8_000_000,
      memAvailableKb: 3_200_000,
      dataTotalKb: 120_000_000,
      dataFreeKb: 42_000_000,
      securityPatch: '2026-10-05',
      abi: 'arm64-v8a',
      hardware: 'mt6877',
      wmPhysicalSize: '1080x2400',
      wmOverrideSize: null,
      wmPhysicalDensity: 480,
      wmOverrideDensity: null,
      privateDnsMode: 'opportunistic',
      privateDnsSpecifier: null,
      windowAnimationScale: 1.0,
      transitionAnimationScale: 1.0,
      animatorDurationScale: 1.0,
    });
    vi.spyOn(desktopApi, 'findPopupAdCulprit').mockResolvedValue({
      focusedPackage: 'com.example.demo',
      focusedActivity: 'com.example.demo/.AdActivity',
      overlayWindows: [
        { packageId: 'com.example.demo', windowType: 'APPLICATION_OVERLAY', isVisible: true },
      ],
    });
    const buildTweakSpy = vi.spyOn(desktopApi, 'buildTweakPlan').mockResolvedValue({
      planId: 'tweak-dns-1',
      deviceModel: 'OPPO Reno6 5G',
      actionLabel: 'SetPrivateDns(hostname: dns.adguard-dns.com)',
      previousState: 'mode=opportunistic, host=none',
      warningEn: 'Enables DNS-over-TLS ad blocking.',
      warningVi: 'Bật DNS-over-TLS chặn quảng cáo.',
      adbCommands: [
        'settings put global private_dns_mode hostname',
        'settings put global private_dns_specifier dns.adguard-dns.com',
      ],
    });
    const execTweakSpy = vi.spyOn(desktopApi, 'executeTweakPlan').mockResolvedValue();

    render(<App />);

    // Open System tab via Sidebar
    await user.click(screen.getByRole('button', { name: 'System' }));
    expect(await screen.findByText('84%')).toBeInTheDocument();
    expect(screen.getByText('arm64-v8a')).toBeInTheDocument();

    // Trigger AdGuard DNS preset -> opens TweakReviewModal -> confirm executes sealed plan
    await user.click(screen.getByRole('button', { name: 'AdGuard DNS' }));
    expect(buildTweakSpy).toHaveBeenCalledWith({
      kind: 'setPrivateDns',
      mode: 'hostname',
      hostname: 'dns.adguard-dns.com',
    });
    const tweakDialog = await screen.findByRole('dialog', { name: /Confirm System Tweak/i });
    await user.click(within(tweakDialog).getByRole('button', { name: /Apply Tweak/i }));
    await waitFor(() => {
      expect(execTweakSpy).toHaveBeenCalledWith('tweak-dns-1');
    });

    // Catch popup ad culprit and jump directly to Apps Inspector
    await user.click(screen.getByRole('button', { name: /Detect Active App & Overlays/i }));
    expect(await screen.findByText('com.example.demo/.AdActivity')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Inspect App' }));

    expect(await screen.findByRole('heading', { name: 'Apps' })).toBeInTheDocument();
    expect(useAppStore.getState().focusedPackage).toBe('com.example.demo');
    expect(useAppStore.getState().inspectorOpen).toBe(true);
  });

  it('supports batch Restrict Background from SelectionBar through safety-gated IPC', async () => {
    const user = userEvent.setup();
    const restrictSpy = vi.spyOn(desktopApi, 'batchRestrictBackground').mockResolvedValue({
      succeeded: ['com.example.demo'],
      blocked: [],
      failed: [],
    });

    act(() => {
      useAppStore.getState().toggleSelectPackage('com.example.demo');
    });

    render(<App />);

    const bar = screen.getByRole('region', { name: /Selected apps actions/i });
    await user.click(within(bar).getByRole('button', { name: /Restrict Background/i }));

    await waitFor(() => {
      expect(restrictSpy).toHaveBeenCalledWith({
        packageIds: ['com.example.demo'],
        mode: 'safe',
      });
    });
  });

  it('exposes all 8 allowlisted AppOps, Per-App Logcat viewer, and single-source Privacy link in Inspector', async () => {
    const user = userEvent.setup();
    const logcatSpy = vi
      .spyOn(desktopApi, 'readPackageLogcat')
      .mockResolvedValue('12-29 14:00:01.000 I/DemoApp: Started cleanly');

    act(() => {
      useAppStore.getState().setFocusedPackage('com.example.demo', true);
      useAppStore.getState().onPackageDetails({
        viewGen: 1,
        details: {
          packageId: 'com.example.demo',
          versionName: '1.0.0',
          versionCode: 10,
          totalApkSizeBytes: 1_200_000,
          installerPackage: 'com.android.vending',
          lastUpdateTime: '2026-12-01 10:00:00',
          grantedPermissions: ['android.permission.CAMERA'],
          runtimePermissions: [
            { name: 'android.permission.CAMERA', granted: true, flags: [], isFixed: false },
          ],
          appOps: [],
          clearCacheSupported: true,
        },
      });
    });

    render(<App />);

    // Overview links cleanly to Privacy tab (no duplicate inline permissions disclosure)
    const privacyJump = screen.getByRole('button', { name: /Permissions & Privacy \(1\)/i });
    await user.click(privacyJump);
    expect(screen.getByText(/Runtime Permissions/i)).toBeInTheDocument();

    // Switch back to Overview -> Technical Details -> Read Logcat
    await user.click(screen.getByRole('tab', { name: 'Overview' }));
    await user.click(screen.getByRole('button', { name: /Technical Details/i }));
    await user.click(screen.getByRole('button', { name: /Read Logcat/i }));
    await waitFor(() => {
      expect(logcatSpy).toHaveBeenCalledWith('com.example.demo', 200);
    });
    expect(await screen.findByText(/Started cleanly/i)).toBeInTheDocument();

    // Switch to Storage tab -> verify all 8 allowlisted AppOps controls are present
    await user.click(screen.getByRole('tab', { name: 'Storage' }));
    const expectedOps = [
      'Draw over apps',
      'Install other apps',
      'Run in background',
      'Run any in background',
      'Start foreground service',
      'Post notifications',
      'Modify system settings',
      'Usage access',
    ];
    for (const label of expectedOps) {
      expect(screen.getByRole('combobox', { name: label })).toBeInTheDocument();
    }
  });

  it('offers 1-click Switch to Expert Mode when Safe Mode downgrades system uninstall to Disable', async () => {
    const user = userEvent.setup();
    const dryRunSpy = vi.spyOn(desktopApi, 'buildDryRun').mockResolvedValue({
      planId: 'expert-plan-2',
      deviceModel: 'OPPO Reno6 5G',
      userId: 0,
      executableSteps: [
        {
          packageId: 'com.facebook.system',
          friendlyName: 'Meta App Installer',
          effectiveAction: 'remove',
          reversibility: 'reversibleViaInstallExisting',
          adbCommands: ['pm uninstall --user 0 com.facebook.system'],
        },
      ],
      blockedItems: [],
      warnings: [],
      requiresExpertAck: true,
      requiresSystemUninstallAck: true,
      requiresUserDataLossAck: false,
    });

    act(() => {
      useAppStore.getState().setPendingDryRunItems([
        { packageId: 'com.facebook.system', action: 'remove' },
      ]);
      useAppStore.getState().setDryRunReport({
        planId: 'safe-downgraded-1',
        deviceModel: 'OPPO Reno6 5G',
        userId: 0,
        executableSteps: [
          {
            packageId: 'com.facebook.system',
            friendlyName: 'Meta App Installer',
            effectiveAction: 'disable',
            reversibility: 'reversibleViaEnable',
            adbCommands: ['pm disable-user --user 0 com.facebook.system'],
          },
        ],
        blockedItems: [],
        warnings: [
          {
            en: 'Safe Mode downgraded system uninstall to Disable.',
            vi: 'Chế độ An toàn đã chuyển gỡ app hệ thống sang Tắt.',
          },
        ],
        requiresExpertAck: false,
        requiresSystemUninstallAck: false,
        requiresUserDataLossAck: false,
      });
    });

    render(<App />);
    const switchBtn = await screen.findByRole('button', { name: /Switch to Expert Mode/i });
    await user.click(switchBtn);

    await waitFor(() => {
      expect(useAppStore.getState().safetyMode).toBe('expert');
      expect(dryRunSpy).toHaveBeenCalledWith({
        mode: 'expert',
        downgradeSystemUninstall: true,
        items: [{ packageId: 'com.facebook.system', action: 'remove' }],
      });
    });
  });

  it('filters Ad / Risk apps via Filter Popover and runs Analyze Active Ad via Workspace More Actions', async () => {
    const user = userEvent.setup();
    vi.spyOn(desktopApi, 'findPopupAdCulprit').mockResolvedValue({
      focusedPackage: 'com.example.demo',
      focusedActivity: 'com.example.demo/.PopupAd',
      overlayWindows: [],
    });

    act(() => {
      useAppStore.getState().setInspectorOpen(false);
      useAppStore.getState().setRiskSignals({
        accessibilityPackages: ['com.example.demo'],
        notificationListenerPackages: [],
        deviceAdminPackages: [],
      });
    });

    render(<App />);

    // Open Filter Popover and enable Risk Indicators filter
    await user.click(screen.getByRole('button', { name: /Filters/i }));
    const filterDialog = await screen.findByRole('dialog', { name: /Application Filters/i });
    await user.click(within(filterDialog).getByRole('checkbox', { name: /Ad \/ Risk signals only/i }));

    expect(screen.getByLabelText(/1 active filters/i)).toBeInTheDocument();
    expect(screen.getByText('Demo User App')).toBeInTheDocument();
    expect(screen.queryByText('Meta App Installer')).not.toBeInTheDocument();

    // Reset Filters restores full list
    await user.click(within(filterDialog).getByRole('button', { name: /Reset Filters/i }));
    expect(screen.queryByLabelText(/active filters/i)).not.toBeInTheDocument();
    expect(screen.getByText('Meta App Installer')).toBeInTheDocument();
    await user.keyboard('{Escape}');

    // Run Analyze Active Ad via Workspace More Actions (...) menu
    await user.click(screen.getByRole('button', { name: /Workspace actions/i }));
    const wsMenu = await screen.findByRole('menu', { name: /Workspace actions/i });
    await user.click(within(wsMenu).getByRole('menuitem', { name: /Analyze Active Ad/i }));
    await waitFor(() => {
      expect(useAppStore.getState().focusedPackage).toBe('com.example.demo');
      expect(useAppStore.getState().inspectorOpen).toBe(true);
    });
  });

  it('enforces Apple HIG Minimal Toolbar: 3 primary tabs, grouped Filter Popover, compact icon buttons, and contextual Safe Selection without protected apps', async () => {
    const user = userEvent.setup();
    const snapSpy = vi.spyOn(desktopApi, 'captureSnapshot').mockResolvedValue();

    act(() => {
      useAppStore.getState().setInspectorOpen(false);
    });
    render(<App />);

    // 1. Primary segmented control has EXACTLY 3 tabs: All, Home Screen, Safe to Clean
    const primaryTabs = screen.getByRole('tablist', { name: /Primary app views/i });
    const tabs = within(primaryTabs).getAllByRole('tab');
    expect(tabs).toHaveLength(3);
    expect(tabs[0]).toHaveTextContent(/^All$/);
    expect(tabs[1]).toHaveTextContent(/^Home Screen/);
    expect(tabs[2]).toHaveTextContent(/^Safe to Clean/);

    // 2. Select All Safe is NOT rendered on the All tab
    expect(screen.queryByRole('button', { name: /Select All Safe/i })).not.toBeInTheDocument();

    // 3. Compact icon buttons work with tooltips and aria-labels
    await user.click(screen.getByRole('button', { name: 'Save State' }));
    expect(snapSpy).toHaveBeenCalledWith('Saved state');
    const toggleInspBtn = screen.getByRole('button', { name: 'Show Inspector' });
    await user.click(toggleInspBtn);
    expect(useAppStore.getState().inspectorOpen).toBe(true);
    await user.click(screen.getByRole('button', { name: 'Hide Inspector' }));
    expect(useAppStore.getState().inspectorOpen).toBe(false);

    // 4. Filter Popover exposes all 4 groups, counts active filters, and resets cleanly
    await user.click(screen.getByRole('button', { name: /Filters/i }));
    const pop = await screen.findByRole('dialog', { name: /Application Filters/i });
    expect(within(pop).getByText(/Application Type/i)).toBeInTheDocument();
    expect(within(pop).getByText(/^Status$/i)).toBeInTheDocument();
    expect(within(pop).getByText(/Safety Classification/i)).toBeInTheDocument();
    expect(within(pop).getByText(/Risk Indicators/i)).toBeInTheDocument();

    await user.click(within(pop).getByRole('tab', { name: 'User' }));
    await user.click(within(pop).getByRole('button', { name: 'Active' }));
    expect(screen.getByLabelText(/2 active filters/i)).toBeInTheDocument();
    expect(screen.getByText('Demo User App')).toBeInTheDocument();
    expect(screen.queryByText('Meta App Installer')).not.toBeInTheDocument();

    await user.click(within(pop).getByRole('button', { name: /Reset Filters/i }));
    await user.keyboard('{Escape}');

    // 5. Switching to Safe to Clean tab reveals contextual bottom selection bar; protected & unknown apps are NEVER selected
    await user.click(tabs[2]);
    const safeRegion = await screen.findByRole('region', { name: /Safe to clean suggestions/i });
    await user.click(within(safeRegion).getByRole('button', { name: /Select All Safe/i }));

    // Also try passing locked 'android' directly to selectAllSafeRecommended -> store guard MUST block it
    act(() => {
      useAppStore.getState().selectAllSafeRecommended(['android', 'com.example.demo']);
    });
    expect(useAppStore.getState().selectedPackages).toEqual({ 'com.facebook.system': true });
    expect(screen.getByRole('region', { name: /Selected apps actions/i })).toBeInTheDocument();
  });
});
