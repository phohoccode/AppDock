import { useEffect, useMemo, useRef, useState, type RefObject } from 'react';
import {
  Ban,
  ChevronRight,
  Copy,
  Download,
  ExternalLink,
  LayoutGrid,
  Loader2,
  Lock,
  MoreHorizontal,
  Play,
  RotateCcw,
  ShieldAlert,
  ShieldBan,
  Square,
  Trash2,
  X,
} from 'lucide-react';
import { motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import {
  confidenceLabel,
  formatBytes,
  originLabel,
  rowTierLabel,
  rowTierTooltip,
  t,
} from '../lib/i18n';
import {
  formatInstallerName,
  formatShortTimestamp,
  recoveryCapabilityText,
} from '../lib/installers';
import { INSTANT_TRANSITION, SPRING_SHEET } from '../lib/motion';
import {
  PERMISSION_GROUPS,
  classifyPermissionGroup,
  formatPermission,
} from '../lib/permissions';
import { useAppStore } from '../store/useAppStore';
import type { ActionItemInput, ControlAction } from '../types/ipc';
import { AppIcon } from './AppIcon';
import {
  AppleButton,
  AppleDisclosure,
  AppleIconButton,
  PillBadge,
} from './AppleControls';
import { ContextMenu, type ContextMenuItem } from './ContextMenu';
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
  const rows = useAppStore((s) => s.rows);
  const focusedPackage = useAppStore((s) => s.focusedPackage);
  const setInspectorOpen = useAppStore((s) => s.setInspectorOpen);
  const detailsCache = useAppStore((s) => s.detailsCache);
  const detailsErrors = useAppStore((s) => s.detailsErrors);
  const inspectingPackages = useAppStore((s) => s.inspectingPackages);
  const markInspecting = useAppStore((s) => s.markInspecting);
  const clearDetailsError = useAppStore((s) => s.clearDetailsError);
  const iconStates = useAppStore((s) => s.iconStates);
  const clearIconStateFor = useAppStore((s) => s.clearIconStateFor);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const loadingPackages = useAppStore((s) => s.loadingPackages);
  const dryRunLoading = useAppStore((s) => s.dryRunLoading);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const restrictedPackages = useAppStore((s) => s.restrictedPackages);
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

  const row = rows.find((r) => r.packageId === focusedPackage) ?? null;

  // Auto-inspect focused package (stops retrying automatically on error)
  useEffect(() => {
    if (!activeDevice || !focusedPackage) return;
    if (
      detailsCache[focusedPackage] ||
      inspectingPackages[focusedPackage] ||
      detailsErrors[focusedPackage]
    ) {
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
  }, [activeDevice, focusedPackage, detailsCache, inspectingPackages, detailsErrors, markInspecting]);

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
        label: t(lang, 'Clear App Data...', 'Xóa toàn bộ dữ liệu app...'),
        icon: <Trash2 size={14} />,
        danger: true,
        disabled: lockedOrBusy || controlBusy,
        title: lockTip,
        onSelect: () => void requestControl({ kind: 'clearData' }),
      },
      {
        id: 'more-remove',
        label: t(lang, 'Uninstall App...', 'Gỡ bỏ ứng dụng...'),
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

  const iconInfo = iconStates[row.packageId];
  const details = detailsCache[row.packageId];
  const detailsError = detailsErrors[row.packageId];
  const isInspecting = Boolean(inspectingPackages[row.packageId]);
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
        {subTab === 'controls' && (
          <div className="flex flex-col gap-4">
            {/* Risk Summary */}
            {details?.risk && (
              <section className="pb-3 border-b border-[var(--border)]">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5 text-[14px] font-semibold text-[var(--text-primary)]">
                    <ShieldAlert
                      size={14}
                      className={
                        details.risk.level === 'low'
                          ? 'text-[var(--success)]'
                          : 'text-[var(--warning)]'
                      }
                    />
                    <span>{t(lang, 'Privacy & Risk Summary', 'Mức độ riêng tư & rủi ro')}</span>
                  </div>
                  <PillBadge
                    label={
                      details.risk.level === 'high'
                        ? t(lang, 'High', 'Cao')
                        : details.risk.level === 'elevated'
                          ? t(lang, 'Attention', 'Cần chú ý')
                          : details.risk.level === 'moderate'
                            ? t(lang, 'Moderate', 'Trung bình')
                            : t(lang, 'Low', 'Thấp')
                    }
                    tone={
                      details.risk.level === 'high'
                        ? 'danger'
                        : details.risk.level === 'elevated'
                          ? 'warning'
                          : details.risk.level === 'low'
                            ? 'success'
                            : 'neutral'
                    }
                  />
                </div>
                {details.risk.findings.length === 0 ? (
                  <p className="mt-1.5 type-footnote text-[var(--text-muted)]">
                    {t(
                      lang,
                      'No notable privacy or pop-up ad signals detected.',
                      'Không phát hiện dấu hiệu quyền nhạy cảm hoặc quảng cáo nổi.',
                    )}
                  </p>
                ) : (
                  <ul className="mt-2 flex flex-col gap-2 text-[13px]">
                    {details.risk.findings.map((f) => (
                      <li key={f.code} className="leading-snug">
                        <div className="font-semibold text-[var(--text-primary)]">
                          {lang === 'vi' ? f.titleVi : f.titleEn}
                        </div>
                        <div className="text-[var(--text-muted)]">
                          {lang === 'vi' ? f.evidenceVi : f.evidenceEn}
                        </div>
                      </li>
                    ))}
                  </ul>
                )}
              </section>
            )}

            {/* Storage & Background Control */}
            <section className="pb-3 border-b border-[var(--border)] flex flex-col gap-2.5">
              <h3 className="type-caption uppercase tracking-wide text-[var(--text-muted)]">
                {t(lang, 'Storage & Background', 'Dữ liệu & Chạy ngầm')}
              </h3>
              <div className="inspector-kv-list">
                <InspectorKvRow
                  label={t(lang, 'APK File Size', 'Tệp APK')}
                  value={apkBytes != null ? formatBytes(apkBytes) : '-'}
                />
                {totalStorage != null && (
                  <InspectorKvRow
                    label={t(lang, 'Total Storage', 'Tổng dung lượng')}
                    value={formatBytes(totalStorage)}
                  />
                )}
                {st?.dataBytes != null && (
                  <InspectorKvRow
                    label={t(lang, 'User Data', 'Dữ liệu người dùng')}
                    value={formatBytes(st.dataBytes)}
                  />
                )}
                {st?.cacheBytes != null && (
                  <InspectorKvRow
                    label={t(lang, 'Cache', 'Bộ nhớ tạm')}
                    value={formatBytes(st.cacheBytes)}
                  />
                )}
                {details && (
                  <InspectorKvRow
                    label={t(lang, 'Background', 'Chạy ngầm')}
                    value={(() => {
                      const op = details.appOps?.find((o) => o.op === 'RUN_ANY_IN_BACKGROUND');
                      const appOpBlocked = op && (op.effectiveMode === 'ignore' || op.effectiveMode === 'deny');
                      const sb = details.standbyBucket;
                      if (appOpBlocked || restrictedPackages[row.packageId]) {
                        return t(lang, 'Restricted in background', 'Đang bị chặn chạy nền');
                      }
                      if (sb === 'restricted') {
                        return t(lang, 'Limited in background', 'Hạn chế chạy nền');
                      }
                      if (sb === 'exempted') {
                        return t(lang, 'System priority', 'Được máy ưu tiên chạy nền');
                      }
                      return t(lang, 'Allowed in background', 'Đang cho phép chạy nền');
                    })()}
                  />
                )}
              </div>

              <div className="flex flex-wrap items-center gap-1.5">
                {row.state === 'enabled' && (
                  <AppleButton
                    variant="secondary"
                    size="compact"
                    disabled={lockedOrBusy}
                    icon={
                      restricting ? (
                        <Loader2 size={12.5} className="animate-spin text-[var(--accent)]" />
                      ) : (
                        <ShieldBan size={12.5} className="text-[var(--warning)]" />
                      )
                    }
                    onClick={() => void handleRestrictBackground()}
                  >
                    {t(lang, 'Restrict Background', 'Chặn chạy ngầm')}
                  </AppleButton>
                )}
                <AppleButton
                  variant="secondary"
                  size="compact"
                  disabled={controlBusy || busy || !details?.clearCacheSupported || row.safetyLocked}
                  title={
                    details?.clearCacheSupported === false
                      ? t(
                          lang,
                          'Unsupported on Android below 13.',
                          'Android dưới 13 không hỗ trợ xóa riêng bộ nhớ tạm.',
                        )
                      : undefined
                  }
                  onClick={() => void requestControl({ kind: 'clearCache' })}
                >
                  {details?.clearCacheSupported === false
                    ? t(lang, 'Cache Clear Unsupported', 'Không hỗ trợ xóa tạm')
                    : t(lang, 'Clear Cache', 'Xóa bộ nhớ tạm')}
                </AppleButton>
                <AppleButton
                  variant="danger"
                  size="compact"
                  disabled={controlBusy || busy || row.safetyLocked}
                  onClick={() => void requestControl({ kind: 'clearData' })}
                >
                  {t(lang, 'Clear Data...', 'Xóa dữ liệu...')}
                </AppleButton>
              </div>
            </section>

            {/* App Permissions */}
            <section>
              <h3 className="type-caption uppercase tracking-wide text-[var(--text-muted)] mb-2">
                {t(lang, 'App Permissions', 'Quyền truy cập')} (
                {details?.runtimePermissions?.length ?? 0})
              </h3>
              {!details ? (
                <div className="flex items-center gap-2 type-footnote text-[var(--text-muted)] py-2">
                  <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
                  <span>{t(lang, 'Loading permissions...', 'Đang tải danh sách quyền...')}</span>
                </div>
              ) : (details.runtimePermissions?.length ?? 0) === 0 ? (
                <p className="type-footnote text-[var(--text-muted)]">
                  {t(
                    lang,
                    'This app does not request any sensitive permissions you need to manage.',
                    'Ứng dụng này không yêu cầu quyền nhạy cảm nào để bật/tắt.',
                  )}
                </p>
              ) : (
                <div className="inspector-kv-list">
                  {(details.runtimePermissions ?? []).map((rt) => {
                    const formatted = formatPermission(rt.name, lang);
                    const grp = PERMISSION_GROUPS[classifyPermissionGroup(rt.name)];
                    return (
                      <div key={rt.name} className="inspector-kv-row !items-center" title={rt.name}>
                        <div className="min-w-0 flex-1">
                          <div className="text-[13.5px] font-medium text-[var(--text-primary)] truncate">
                            {formatted.label}
                          </div>
                          <div className="text-[12px] text-[var(--text-muted)]">
                            {lang === 'vi' ? grp.labelVi : grp.labelEn}
                            {rt.isFixed ? ` · ${t(lang, 'System Fixed', 'Hệ thống khóa')}` : ''}
                          </div>
                        </div>
                        <AppleButton
                          variant={rt.granted ? 'toggle' : 'secondary'}
                          size="compact"
                          active={rt.granted}
                          disabled={controlBusy || busy || rt.isFixed || row.safetyLocked}
                          onClick={() =>
                            void requestControl(
                              rt.granted
                                ? { kind: 'revokeRuntimePermission', permission: rt.name }
                                : { kind: 'grantRuntimePermission', permission: rt.name },
                            )
                          }
                        >
                          {rt.granted ? t(lang, 'On', 'Bật') : t(lang, 'Off', 'Tắt')}
                        </AppleButton>
                      </div>
                    );
                  })}
                </div>
              )}
            </section>
          </div>
        )}

        {subTab === 'overview' && (
          <div className="flex flex-col gap-4">
            {/* Protected Banner */}
            {row.safetyLocked && (
              <div className="rounded-[var(--radius-panel)] bg-[var(--danger-soft)] border border-[color-mix(in_srgb,var(--danger)_30%,transparent)] px-3.5 py-2.5 flex items-start gap-2.5">
                <Lock size={14} className="text-[var(--danger)] shrink-0 mt-0.5" />
                <div className="min-w-0">
                  <div className="type-subheadline font-semibold text-[var(--danger)]">
                    {t(lang, 'Essential System App', 'Ứng dụng quan trọng của máy')}
                  </div>
                  {row.lockReason && (
                    <p className="type-footnote text-[var(--text-primary)] mt-0.5 leading-snug">
                      {row.lockReason}
                    </p>
                  )}
                </div>
              </div>
            )}

            {/* Primary Action + Secondary Utilities */}
            <section aria-label={t(lang, 'App actions', 'Thao tác ứng dụng')} className="flex flex-col gap-2">
              <div className="flex items-center gap-2">
                {row.state === 'enabled' && (
                  <AppleButton
                    variant="primary"
                    disabled={lockedOrBusy}
                    icon={<Ban size={14} />}
                    onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'disable' }])}
                    className="flex-1"
                  >
                    {t(lang, 'Disable', 'Tắt ứng dụng')}
                  </AppleButton>
                )}
                {row.state === 'disabled' && (
                  <AppleButton
                    variant="primary"
                    disabled={busy}
                    icon={<Play size={14} />}
                    onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'enable' }])}
                    className="flex-1"
                  >
                    {t(lang, 'Enable', 'Bật lại')}
                  </AppleButton>
                )}
                {row.state === 'uninstalledForUser' && row.origin !== 'user' && (
                  <AppleButton
                    variant="primary"
                    disabled={busy}
                    icon={<RotateCcw size={14} />}
                    onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'restore' }])}
                    className="flex-1"
                  >
                    {t(lang, 'Restore App', 'Khôi phục ứng dụng')}
                  </AppleButton>
                )}

                {moreActionItems.length > 0 && (
                  <AppleButton
                    ref={moreBtnRef}
                    variant="secondary"
                    aria-haspopup="menu"
                    aria-expanded={Boolean(moreMenuPos)}
                    aria-label={t(lang, 'More Actions', 'Thêm thao tác')}
                    title={t(lang, 'Uninstall or Clear Data', 'Gỡ bỏ hoặc Xóa dữ liệu')}
                    icon={<MoreHorizontal size={16} className="text-[var(--text-muted)]" />}
                    onClick={openMoreMenu}
                    className="w-[var(--control-h-md)] px-0 shrink-0"
                  />
                )}
              </div>

              {row.state !== 'uninstalledForUser' && (
                <div className="grid grid-cols-2 gap-1.5">
                  {row.state === 'enabled' && (
                    <>
                      <AppleButton
                        variant="secondary"
                        disabled={loadingPackages || batchRunning}
                        icon={<Play size={13} className="text-[var(--text-muted)]" />}
                        onClick={() => void desktopApi.launchPackage(row.packageId)}
                        className="w-full"
                      >
                        {t(lang, 'Open', 'Mở')}
                      </AppleButton>
                      <AppleButton
                        variant="secondary"
                        disabled={loadingPackages || batchRunning}
                        icon={<Square size={12} className="text-[var(--text-muted)]" />}
                        title={t(lang, 'Force stop app', 'Buộc dừng ứng dụng')}
                        onClick={() => void desktopApi.forceStopPackage(row.packageId)}
                        className="w-full"
                      >
                        {t(lang, 'Force Stop', 'Buộc dừng')}
                      </AppleButton>
                    </>
                  )}
                  <AppleButton
                    variant="secondary"
                    disabled={loadingPackages || batchRunning}
                    icon={<Download size={13} className="text-[var(--text-muted)]" />}
                    title={t(
                      lang,
                      'Saves install files only (.apk/.apks). Does not include app data.',
                      'Chỉ lưu tệp cài đặt (.apk/.apks), không bao gồm dữ liệu ứng dụng.',
                    )}
                    onClick={() => void handleExportApk()}
                    className="w-full"
                  >
                    {t(lang, 'Export APK', 'Xuất APK')}
                  </AppleButton>
                  <AppleButton
                    variant="secondary"
                    disabled={loadingPackages || batchRunning}
                    icon={<ExternalLink size={13} className="text-[var(--text-muted)]" />}
                    title={t(
                      lang,
                      'Open Android App Info screen on the phone',
                      'Mở trang Thông tin ứng dụng ngay trên điện thoại',
                    )}
                    onClick={() => void desktopApi.openAppInfo(row.packageId)}
                    className="w-full"
                  >
                    {t(lang, 'App Info', 'Cài đặt máy')}
                  </AppleButton>
                </div>
              )}
            </section>

            {/* Safety & Classification Group */}
            <section className="pt-3 border-t border-[var(--hairline)]">
              <h3 className="type-section-label mb-1.5">
                {t(lang, 'Safety & Classification', 'Đánh giá & An toàn')}
              </h3>
              {summary && (
                <p className="type-body text-[var(--text-primary)] whitespace-pre-line mb-2">
                  {summary}
                </p>
              )}
              {impact && (
                <p className="type-footnote text-[var(--text-muted)] leading-relaxed mb-2">
                  {impact}
                </p>
              )}
              <div className="inspector-kv-list">
                <InspectorKvRow
                  label={t(lang, 'Source', 'Nguồn thông tin')}
                  value={lang === 'vi' ? row.sourceLabelVi : row.sourceLabelEn}
                />
                {row.confidence && (
                  <InspectorKvRow
                    label={t(lang, 'Trust Level', 'Mức tin cậy')}
                    value={confidenceLabel(row.confidence, lang)}
                  />
                )}
              </div>
              <p className="mt-2 pt-2 border-t border-[var(--hairline)] type-footnote text-[var(--text-muted)] leading-relaxed">
                {recoveryCapabilityText(row.origin, row.state, row.safetyLocked, lang)}
              </p>
            </section>

            {/* Application Information Group */}
            <section className="pt-3 border-t border-[var(--hairline)]">
              <h3 className="type-section-label mb-1.5">
                {t(lang, 'Application Information', 'Thông tin ứng dụng')}
              </h3>

              <div className="inspector-kv-list">
                <InspectorKvRow
                  label={t(lang, 'Type', 'Loại')}
                  value={originLabel(row.origin, lang)}
                />
                <InspectorKvRow
                  label={t(lang, 'APK Size', 'Tệp APK')}
                  value={apkBytes != null ? formatBytes(apkBytes) : '—'}
                  mono
                />
                {details ? (
                  <>
                    <InspectorKvRow
                      label={t(lang, 'Version', 'Phiên bản')}
                      value={
                        details.versionName
                          ? details.versionCode != null
                            ? `${details.versionName} (${details.versionCode})`
                            : details.versionName
                          : '—'
                      }
                      mono
                    />
                    <InspectorKvRow
                      label={t(lang, 'Install Source', 'Nguồn cài đặt')}
                      value={friendlyInstaller ? friendlyInstaller.name : '-'}
                      title={friendlyInstaller?.raw}
                    />
                    {details.firstInstallTime && (
                      <InspectorKvRow
                        label={t(lang, 'Installed', 'Ngày cài')}
                        value={formatShortTimestamp(details.firstInstallTime, lang)}
                        title={details.firstInstallTime}
                      />
                    )}
                    {details.lastUpdateTime && (
                      <InspectorKvRow
                        label={t(lang, 'Updated', 'Cập nhật')}
                        value={formatShortTimestamp(details.lastUpdateTime, lang)}
                        title={details.lastUpdateTime}
                      />
                    )}
                  </>
                ) : isInspecting ? (
                  <div className="py-2 flex items-center gap-2 type-footnote text-[var(--text-muted)]">
                    <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
                    <span>{t(lang, 'Loading info...', 'Đang tải thông tin...')}</span>
                  </div>
                ) : detailsError ? (
                  <div className="mt-1.5 rounded-[var(--radius-inner)] bg-[var(--danger-soft)] border border-[color-mix(in_srgb,var(--danger)_30%,transparent)] px-3 py-2 flex flex-col gap-1.5">
                    <span className="type-footnote text-[var(--danger)] break-words">
                      {t(lang, 'Could not load package details.', 'Không thể tải thông tin chi tiết.')}
                    </span>
                    <div>
                      <AppleButton
                        variant="secondary"
                        size="compact"
                        icon={<RotateCcw size={12} className="text-[var(--text-muted)]" />}
                        onClick={() => {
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
                      >
                        {t(lang, 'Retry', 'Thử lại')}
                      </AppleButton>
                    </div>
                  </div>
                ) : null}
              </div>

              {details && (
                <button
                  type="button"
                  onClick={() => setSubTab('controls')}
                  className="mt-2.5 w-full py-2 px-1 border-t border-[var(--border)] hover:text-[var(--accent)] flex items-center justify-between text-[13.5px] font-medium text-[var(--text-primary)] cursor-pointer transition-colors"
                >
                  <span>
                    {t(lang, 'Permissions & Data', 'Quyền truy cập & Dữ liệu')} (
                    {details.grantedPermissions.length})
                  </span>
                  <ChevronRight size={14} className="text-[var(--text-muted)]" />
                </button>
              )}
            </section>

            {/* Technical Details Disclosure */}
            <section className="pt-3 border-t border-[var(--border)]">
              <AppleDisclosure
                title={t(lang, 'Technical Details', 'Chi tiết kỹ thuật')}
                open={techOpen}
                onToggle={() => setTechOpen((v) => !v)}
              >
                <div className="inspector-kv-list pl-2">
                  <InspectorKvRow label="Package ID" value={row.packageId} mono wrapValue />
                  {details?.targetSdk != null && (
                    <InspectorKvRow
                      label="Android SDK"
                      value={`Target ${details.targetSdk}${
                        details.minSdk != null ? ` · Min ${details.minSdk}` : ''
                      }`}
                    />
                  )}
                  <InspectorKvRow
                    label={t(lang, 'APK Path', 'Đường dẫn APK')}
                    value={row.baseApkPath || '-'}
                    mono
                    wrapValue
                  />
                </div>
              </AppleDisclosure>
            </section>
          </div>
        )}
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

function InspectorKvRow({
  label,
  value,
  mono,
  title,
  wrapValue,
}: {
  label: string;
  value: string;
  mono?: boolean;
  title?: string;
  wrapValue?: boolean;
}) {
  return (
    <div className="inspector-kv-row">
      <span className="text-[var(--text-muted)] font-medium shrink-0">{label}</span>
      <span
        title={title ?? value}
        className={`text-[var(--text-primary)] tabular-nums text-right min-w-0 ${
          mono ? 'font-mono-code text-[12.5px]' : ''
        } ${wrapValue ? 'break-words' : 'truncate'}`}
      >
        {value}
      </span>
    </div>
  );
}
