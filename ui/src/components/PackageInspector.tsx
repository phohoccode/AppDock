import { useEffect, useMemo, useRef, useState, type RefObject } from 'react';
import { Copy, Download, LayoutGrid, Trash2, X } from 'lucide-react';
import { motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import {
  formatBytes,
  originLabel,
  rowTierLabel,
  rowTierTooltip,
  t,
} from '../lib/i18n';
import { formatInstallerName } from '../lib/installers';
import { INSTANT_TRANSITION, SPRING_GENTLE, SPRING_SHEET } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import type { ActionItemInput, ControlAction } from '../types/ipc';
import { AppIcon } from './AppIcon';
import { AppleButton, AppleIconButton, PillBadge } from './AppleControls';
import { ContextMenu, type ContextMenuItem } from './ContextMenu';
import { ControlsTab } from './inspector/ControlsTab';
import { OverviewTab } from './inspector/OverviewTab';
import { rowBadgeTone } from './PackageTable';

export function PackageInspector({
  onRequestDryRun,
  width,
  isDrawer = false,
  asideRef,
}: {
  onRequestDryRun: (items: ActionItemInput[]) => void;
  width: number;
  isDrawer?: boolean;
  asideRef?: RefObject<HTMLElement | null>;
}) {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const focusedPackage = useAppStore((s) => s.focusedPackage);
  const row = useAppStore((s) =>
    s.focusedPackage ? (s.rows.find((r) => r.packageId === s.focusedPackage) ?? null) : null,
  );
  const setInspectorOpen = useAppStore((s) => s.setInspectorOpen);
  const details = useAppStore((s) =>
    s.focusedPackage ? s.detailsCache[s.focusedPackage] : undefined,
  );
  const detailsError = useAppStore((s) =>
    s.focusedPackage ? s.detailsErrors[s.focusedPackage] : undefined,
  );
  const isInspecting = useAppStore((s) =>
    Boolean(s.focusedPackage && s.inspectingPackages[s.focusedPackage]),
  );
  const markInspecting = useAppStore((s) => s.markInspecting);
  const clearDetailsError = useAppStore((s) => s.clearDetailsError);
  const iconInfo = useAppStore((s) =>
    s.focusedPackage ? s.iconStates[s.focusedPackage] : undefined,
  );
  const clearIconStateFor = useAppStore((s) => s.clearIconStateFor);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const loadingPackages = useAppStore((s) => s.loadingPackages);
  const dryRunLoading = useAppStore((s) => s.dryRunLoading);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const isRestricted = useAppStore((s) =>
    Boolean(s.focusedPackage && s.restrictedPackages[s.focusedPackage]),
  );
  const recordRestrictBackgroundResult = useAppStore((s) => s.recordRestrictBackgroundResult);
  const setControlPlanPreview = useAppStore((s) => s.setControlPlanPreview);
  const reduced = useAppStore((s) => s.reducedEffects);
  const pushToast = useAppStore((s) => s.pushToast);

  const [subTab, setSubTab] = useState<'overview' | 'controls'>('overview');
  const [techOpen, setTechOpen] = useState(false);
  const [controlBusy, setControlBusy] = useState(false);
  const [restricting, setRestricting] = useState(false);
  const [moreMenuPos, setMoreMenuPos] = useState<{ x: number; y: number } | null>(null);
  const moreBtnRef = useRef<HTMLButtonElement>(null);

  const requestControl = async (action: ControlAction) => {
    if (!focusedPackage) return;
    setControlBusy(true);
    try {
      const plan = await desktopApi.buildControlPlan({
        packageId: focusedPackage,
        mode: safetyMode,
        action,
      });
      setControlPlanPreview(plan);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setControlBusy(false);
    }
  };

  // Auto-inspect focused package (stops retrying automatically on error)
  useEffect(() => {
    if (!activeDevice || !focusedPackage) return;
    if (details || isInspecting || detailsError) {
      return;
    }
    markInspecting(focusedPackage);
    void desktopApi.inspectPackage(focusedPackage).catch((e) => {
      useAppStore.getState().onPackageDetailsError({
        viewGen: useAppStore.getState().activeViewGen,
        packageId: focusedPackage,
        error: String(e),
      });
    });
  }, [activeDevice, focusedPackage, details, isInspecting, detailsError, markInspecting]);

  useEffect(() => {
    setTechOpen(false);
    setSubTab('overview');
    setMoreMenuPos(null);
  }, [focusedPackage]);

  // Close drawer with Escape when in narrow responsive overlay mode (only if no modal/sheet is open)
  useEffect(() => {
    if (!isDrawer) return;
    const onKey = (e: KeyboardEvent) => {
      const st = useAppStore.getState();
      const hasBlockingModal =
        Boolean(st.activeUtilitySheet) ||
        Boolean(st.dryRunReport) ||
        Boolean(st.controlPlanPreview) ||
        Boolean(st.tweakPlanPreview);
      if (e.key === 'Escape' && !moreMenuPos && !hasBlockingModal) {
        setInspectorOpen(false);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [isDrawer, moreMenuPos, setInspectorOpen]);

  const busy = batchRunning || loadingPackages || dryRunLoading || restricting;
  const lockedOrBusy = Boolean(row?.safetyLocked) || busy;

  const handleExportApk = async () => {
    if (!row) return;
    try {
      const dir = await desktopApi.pickFolder();
      if (dir) {
        await desktopApi.exportPackageApk({
          packageId: row.packageId,
          destDir: dir,
          splitFolder: false,
        });
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const handleRestrictBackground = async () => {
    if (!row || lockedOrBusy) return;
    setRestricting(true);
    try {
      const report = await desktopApi.batchRestrictBackground({
        packageIds: [row.packageId],
        mode: safetyMode,
      });
      recordRestrictBackgroundResult(report, { showCompletionModal: false });
      if (report.succeeded.includes(row.packageId)) {
        // Re-read live details immediately so Standby Bucket & AppOps reflect the change
        void desktopApi.inspectPackage(row.packageId).catch(() => undefined);
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    } finally {
      setRestricting(false);
    }
  };

  // Destructive actions cleanly housed in More Actions menu (routed via Safety Engine)
  const moreActionItems: ContextMenuItem[] = useMemo(() => {
    if (!row || row.state === 'uninstalledForUser') return [];
    const lockTip = row.safetyLocked
      ? (row.lockReason ??
        t(lang, 'Protected to prevent device issues', 'Được bảo vệ để tránh lỗi máy'))
      : undefined;
    return [
      {
        id: 'more-clear-data',
        label: t(lang, 'Clear App Data', 'Xóa toàn bộ dữ liệu app'),
        icon: <Trash2 size={14} />,
        danger: true,
        disabled: lockedOrBusy || controlBusy,
        title: lockTip,
        onSelect: () => void requestControl({ kind: 'clearData' }),
      },
      {
        id: 'more-remove',
        label: t(lang, 'Uninstall App', 'Gỡ bỏ ứng dụng'),
        icon: <Trash2 size={14} />,
        danger: true,
        disabled: lockedOrBusy,
        title: lockTip,
        onSelect: () => onRequestDryRun([{ packageId: row.packageId, action: 'remove' }]),
      },
    ];
  }, [row, lockedOrBusy, controlBusy, lang, onRequestDryRun]);

  const panelClasses = isDrawer
    ? 'fixed top-[var(--titlebar-h)] right-0 bottom-0 z-40 apple-glass-sheet border-l border-[var(--border)]'
    : 'shrink-0 h-full bg-[var(--bg-inspector)] border-l border-[var(--border)]';

  const panelStyle = isDrawer
    ? { width: Math.min(width, Math.max(300, window.innerWidth - 32)) }
    : { width };

  if (!row) {
    return (
      <motion.aside
        ref={asideRef}
        key="inspector-empty"
        style={panelStyle}
        initial={reduced ? false : { opacity: 0, x: 14 }}
        animate={{ opacity: 1, x: 0 }}
        exit={reduced ? undefined : { opacity: 0, x: 14 }}
        transition={reduced ? INSTANT_TRANSITION : SPRING_SHEET}
        className={`${panelClasses} flex flex-col items-center justify-center text-center p-6`}
      >
        <LayoutGrid size={28} strokeWidth={1.6} className="text-[var(--text-muted)] mb-2" />
        <p className="type-body text-[var(--text-muted)]">
          {t(lang, 'Select an app to view details', 'Chọn một ứng dụng để xem chi tiết')}
        </p>
      </motion.aside>
    );
  }

  const summary = lang === 'vi' ? row.summaryVi : row.summaryEn;
  const impact = lang === 'vi' ? row.impactVi : row.impactEn;
  const friendlyInstaller = formatInstallerName(details?.installerPackage, lang);
  const apkBytes = details?.totalApkSizeBytes ?? iconInfo?.sizeBytes ?? null;

  const handleCopyId = async () => {
    try {
      if (!navigator.clipboard?.writeText) {
        throw new Error('Clipboard API unavailable');
      }
      await navigator.clipboard.writeText(row.packageId);
      pushToast({
        level: 'info',
        en: `Copied ${row.packageId}`,
        vi: `Đã sao chép ${row.packageId}`,
      });
    } catch {
      pushToast({
        level: 'error',
        en: `Could not copy ${row.packageId} to clipboard.`,
        vi: `Không thể sao chép ${row.packageId} vào bộ nhớ tạm.`,
      });
    }
  };

  const openMoreMenu = () => {
    const r = moreBtnRef.current?.getBoundingClientRect();
    if (!r) return;
    setMoreMenuPos({ x: r.right - 220, y: r.bottom + 6 });
  };

  const st = details?.storageBytes;
  const totalStorage =
    st && (st.appBytes != null || st.dataBytes != null || st.cacheBytes != null)
      ? (st.appBytes ?? 0) + (st.dataBytes ?? 0) + (st.cacheBytes ?? 0)
      : null;

  return (
    <motion.aside
      ref={asideRef}
      key="inspector-pane"
      aria-label={t(lang, 'Application Inspector', 'Thông tin chi tiết ứng dụng')}
      style={panelStyle}
      initial={reduced ? false : { opacity: 0, x: 14 }}
      animate={{ opacity: 1, x: 0 }}
      exit={reduced ? undefined : { opacity: 0, x: 14 }}
      transition={reduced ? INSTANT_TRANSITION : SPRING_SHEET}
      className={`${panelClasses} flex flex-col overflow-hidden`}
    >
      {/* Fixed Precision Identity Header + Clean Underline 2-Tab Navigation */}
      <div className="shrink-0 px-4 pt-3.5 pb-0 border-b border-[var(--border)]">
        <div className="flex items-start gap-2.5">
          <AppIcon
            packageId={row.packageId}
            friendlyName={row.friendlyName}
            origin={row.origin}
            cacheKey={iconInfo?.status === 'ready' ? iconInfo.cacheKey : undefined}
            size={40}
          />
          <div className="min-w-0 flex-1">
            <h2
              title={row.friendlyName}
              className="text-[15px] font-semibold tracking-[-0.015em] text-[var(--text-primary)] leading-snug line-clamp-2 break-words"
            >
              {row.friendlyName}
            </h2>
            <button
              type="button"
              onClick={() => void handleCopyId()}
              title={t(lang, 'Click to copy app ID', 'Nhấn để sao chép mã ứng dụng')}
              className="mt-0.5 inline-flex items-center gap-1 max-w-full font-mono-code text-[11.5px] text-[var(--text-muted)] hover:text-[var(--accent-text)] transition-colors cursor-pointer text-left"
            >
              <span className="truncate">{row.packageId}</span>
              <Copy size={10.5} className="shrink-0 opacity-70" />
            </button>
          </div>
          <AppleIconButton
            size="sm"
            aria-label={t(lang, 'Hide Info', 'Ẩn chi tiết')}
            title={t(lang, 'Hide Info (Ctrl+I)', 'Ẩn chi tiết (Ctrl+I)')}
            onClick={() => setInspectorOpen(false)}
          >
            <X size={14.5} />
          </AppleIconButton>
        </div>

        {/* Quiet Metadata Badges */}
        <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
          <PillBadge
            label={rowTierLabel(row, lang)}
            tone={rowBadgeTone(row)}
            title={rowTierTooltip(row, lang)}
          />
          <PillBadge label={originLabel(row.origin, lang)} tone="neutral" />
          {details?.risk?.popupAdCandidate && (
            <PillBadge label={t(lang, 'Ad Risk', 'Nghi quảng cáo')} tone="warning" />
          )}
        </div>

        {/* Oversized APK manual icon loader */}
        {iconInfo?.status === 'tooLarge' && row.baseApkPath && (
          <div className="mt-2">
            <AppleButton
              variant="secondary"
              size="compact"
              icon={<Download size={12.5} className="text-[var(--text-muted)]" />}
              title={t(
                lang,
                `AppDock skips auto-loading icons from large APKs to stay fast. Click to read the ${formatBytes(iconInfo.sizeBytes ?? 0)} APK and extract its original icon.`,
                `AppDock bỏ qua tự tải icon với tệp APK lớn để giữ tốc độ nhanh. Nhấn để đọc tệp APK (${formatBytes(iconInfo.sizeBytes ?? 0)}) và lấy icon gốc.`,
              )}
              onClick={() => {
                clearIconStateFor(row.packageId);
                void desktopApi.requestPackageIcon(row.packageId, row.baseApkPath, true);
              }}
            >
              {t(
                lang,
                `Load Icon (reads ${formatBytes(iconInfo.sizeBytes ?? 0)} APK)`,
                `Tải icon (đọc APK ${formatBytes(iconInfo.sizeBytes ?? 0)})`,
              )}
            </AppleButton>
          </div>
        )}

        {/* Figma-style Clean Underline 2-Tab Navigation */}
        <div
          role="tablist"
          aria-label={t(lang, 'Inspector sections', 'Mục chi tiết ứng dụng')}
          className="mt-3 flex items-center gap-4 -mb-px"
        >
          {(
            [
              ['overview', t(lang, 'Overview', 'Tổng quan')],
              ['controls', t(lang, 'Permissions & Data', 'Quyền & Dữ liệu')],
            ] as const
          ).map(([val, label]) => {
            const active = subTab === val;
            return (
              <button
                key={val}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => setSubTab(val)}
                className={`relative pb-2 text-[12.5px] font-medium cursor-pointer transition-colors duration-100 ${
                  active
                    ? 'text-[var(--text-primary)] font-semibold'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                }`}
              >
                {label}
                {active && (
                  <motion.span
                    layoutId={reduced ? undefined : 'inspector-underline'}
                    transition={reduced ? INSTANT_TRANSITION : SPRING_SHEET}
                    className="absolute left-0 right-0 bottom-0 h-[2px] rounded-full bg-[var(--accent-bright)]"
                  />
                )}
              </button>
            );
          })}
        </div>
      </div>

      {/* Scrollable Inspector Body */}
      <div className="flex-1 min-h-0 overflow-y-auto px-4 py-4">
        <motion.div
          key={subTab}
          initial={reduced ? false : { opacity: 0, y: 6 }}
          animate={{ opacity: 1, y: 0 }}
          transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
        >
          {subTab === 'controls' && (
            <ControlsTab
              lang={lang}
              row={row}
              details={details}
              isRestricted={isRestricted}
              restricting={restricting}
              controlBusy={controlBusy}
              busy={busy}
              lockedOrBusy={lockedOrBusy}
              apkBytes={apkBytes}
              totalStorage={totalStorage}
              onRestrictBackground={handleRestrictBackground}
              onRequestControl={requestControl}
            />
          )}

          {subTab === 'overview' && (
            <OverviewTab
              lang={lang}
              row={row}
              details={details}
              detailsError={detailsError}
              isInspecting={isInspecting}
              busy={busy}
              lockedOrBusy={lockedOrBusy}
              loadingPackages={loadingPackages}
              batchRunning={batchRunning}
              summary={summary}
              impact={impact}
              friendlyInstaller={friendlyInstaller}
              apkBytes={apkBytes}
              techOpen={techOpen}
              setTechOpen={setTechOpen}
              setSubTab={setSubTab}
              moreBtnRef={moreBtnRef}
              moreActionItems={moreActionItems}
              moreMenuPos={moreMenuPos}
              onOpenMoreMenu={openMoreMenu}
              onExportApk={handleExportApk}
              onRequestDryRun={onRequestDryRun}
              onRetryInspect={() => {
                clearDetailsError(row.packageId);
                markInspecting(row.packageId);
                void desktopApi.inspectPackage(row.packageId).catch((e) => {
                  useAppStore.getState().onPackageDetailsError({
                    viewGen: useAppStore.getState().activeViewGen,
                    packageId: row.packageId,
                    error: String(e),
                  });
                });
              }}
            />
          )}
        </motion.div>
      </div>

      {/* More Actions Menu */}
      <ContextMenu
        open={Boolean(moreMenuPos)}
        x={moreMenuPos?.x ?? 0}
        y={moreMenuPos?.y ?? 0}
        ariaLabel={t(lang, 'More app actions', 'Thêm thao tác ứng dụng')}
        items={moreActionItems}
        onClose={() => setMoreMenuPos(null)}
      />
    </motion.aside>
  );
}
