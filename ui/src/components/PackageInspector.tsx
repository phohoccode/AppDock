import { useEffect, useMemo, useRef, useState, type RefObject } from 'react';
import {
  Ban,
  ChevronRight,
  Copy,
  Download,
  ExternalLink,
  FolderOpen,
  LayoutGrid,
  Loader2,
  Lock,
  MoreHorizontal,
  Play,
  RotateCcw,
  ShieldAlert,
  Square,
  Terminal,
  Trash2,
  X,
} from 'lucide-react';
import { motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { formatBytes, originLabel, t, tierLabel } from '../lib/i18n';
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
import type {
  ActionItemInput,
  AppOpMode,
  ControlAction,
  ManagedAppOp,
  StandbyBucket,
} from '../types/ipc';
import { AppIcon } from './AppIcon';
import {
  AppleButton,
  AppleDisclosure,
  AppleIconButton,
  PillBadge,
  SegmentedControl,
} from './AppleControls';
import { ContextMenu, type ContextMenuItem } from './ContextMenu';
import { TierGlyph, tierTone } from './PackageTable';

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
  const setControlPlanPreview = useAppStore((s) => s.setControlPlanPreview);
  const storageOverview = useAppStore((s) => s.storageOverview);
  const reduced = useAppStore((s) => s.reducedEffects);
  const pushToast = useAppStore((s) => s.pushToast);

  const [subTab, setSubTab] = useState<'overview' | 'privacy' | 'storage'>('overview');
  const [techOpen, setTechOpen] = useState(false);
  const [logcatText, setLogcatText] = useState<string | null>(null);
  const [logcatLoading, setLogcatLoading] = useState(false);
  const [controlBusy, setControlBusy] = useState(false);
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

  // Auto-inspect focused package (bounded by Rust semaphore; stops retrying automatically on error)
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
    setLogcatText(null);
    setLogcatLoading(false);
    setSubTab('overview');
    setMoreMenuPos(null);
  }, [focusedPackage]);

  // Close drawer with Escape when in narrow responsive overlay mode
  useEffect(() => {
    if (!isDrawer) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !moreMenuPos) {
        setInspectorOpen(false);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [isDrawer, moreMenuPos, setInspectorOpen]);

  const busy = batchRunning || loadingPackages || dryRunLoading;
  const lockedOrBusy = Boolean(row?.safetyLocked) || busy;

  const handleExport = async (splitFolder: boolean) => {
    if (!row) return;
    try {
      const dir = await desktopApi.pickFolder();
      if (dir) {
        await desktopApi.exportPackageApk({
          packageId: row.packageId,
          destDir: dir,
          splitFolder,
        });
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  // Advanced / Destructive actions cleanly housed in More Actions menu (routed via Safety Engine!)
  const moreActionItems: ContextMenuItem[] = useMemo(() => {
    if (!row) return [];
    const lockTip = row.safetyLocked
      ? (row.lockReason ??
        t(lang, 'Protected to prevent device issues', 'Được bảo vệ để tránh lỗi máy'))
      : undefined;
    const list: ContextMenuItem[] = [];

    if (row.state !== 'uninstalledForUser') {
      list.push({
        id: 'more-export-split',
        label: t(lang, 'Export Split APK Folder...', 'Xuất thư mục Split APK...'),
        icon: <FolderOpen size={14} className="text-[var(--text-muted)]" />,
        disabled: busy,
        onSelect: () => void handleExport(true),
      });
    }

    if (row.state !== 'uninstalledForUser') {
      list.push({
        id: 'more-clear-data',
        label: t(lang, 'Clear App Data...', 'Xóa toàn bộ dữ liệu app...'),
        icon: <Trash2 size={14} />,
        danger: true,
        disabled: lockedOrBusy || controlBusy,
        title: lockTip,
        dividerBefore: true,
        onSelect: () => void requestControl({ kind: 'clearData' }),
      });

      list.push({
        id: 'more-remove-keep-data',
        label: t(lang, 'Uninstall (Keep Data)...', 'Gỡ bỏ (Giữ dữ liệu)...'),
        icon: <Trash2 size={14} />,
        danger: true,
        disabled: lockedOrBusy,
        title: lockTip,
        onSelect: () => onRequestDryRun([{ packageId: row.packageId, action: 'removeKeepData' }]),
      });

      list.push({
        id: 'more-remove',
        label: t(lang, 'Uninstall App...', 'Gỡ bỏ ứng dụng...'),
        icon: <Trash2 size={14} />,
        danger: true,
        disabled: lockedOrBusy,
        title: lockTip,
        onSelect: () => onRequestDryRun([{ packageId: row.packageId, action: 'remove' }]),
      });
    }

    return list;
  }, [row, busy, lockedOrBusy, controlBusy, lang, onRequestDryRun]);

  const panelClasses = isDrawer
    ? 'fixed top-[52px] right-0 bottom-0 z-40 apple-glass-sheet border-l border-[var(--border)] shadow-[var(--shadow-sheet)]'
    : 'shrink-0 h-full bg-[var(--bg-card)] border-l border-[var(--border)]';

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
      {/* Fixed Identity Header + Segmented Navigation */}
      <div className="shrink-0 px-5 pt-4 pb-3 border-b border-[var(--border)] bg-[var(--bg-card)]">
        <div className="flex items-start gap-3">
          <AppIcon
            packageId={row.packageId}
            friendlyName={row.friendlyName}
            origin={row.origin}
            cacheKey={iconInfo?.status === 'ready' ? iconInfo.cacheKey : undefined}
            size={52}
          />
          <div className="min-w-0 flex-1">
            <h2
              title={row.friendlyName}
              className="type-title-2 text-[var(--text-primary)] leading-snug line-clamp-2 break-words"
            >
              {row.friendlyName}
            </h2>
            <button
              type="button"
              onClick={() => void handleCopyId()}
              title={t(lang, 'Click to copy app ID', 'Nhấn để sao chép mã ứng dụng')}
              className="mt-0.5 inline-flex items-center gap-1 max-w-full font-mono-code text-[11.5px] text-[var(--text-muted)] hover:text-[var(--accent)] transition-colors cursor-pointer text-left"
            >
              <span className="truncate">{row.packageId}</span>
              <Copy size={11} className="shrink-0 opacity-70" />
            </button>
          </div>
          <AppleIconButton
            size="sm"
            aria-label={t(lang, 'Hide Info', 'Ẩn chi tiết')}
            title={t(lang, 'Hide Info (Ctrl+I)', 'Ẩn chi tiết (Ctrl+I)')}
            onClick={() => setInspectorOpen(false)}
          >
            <X size={15} />
          </AppleIconButton>
        </div>

        {/* Classification & Status Badges */}
        <div className="mt-3 flex flex-wrap items-center gap-1.5">
          <PillBadge
            label={tierLabel(row.tier, lang)}
            tone={row.safetyLocked ? 'danger' : tierTone(row.tier)}
            icon={<TierGlyph tier={row.tier} locked={row.safetyLocked} />}
          />
          <PillBadge label={originLabel(row.origin, lang)} tone="neutral" />
          {details?.risk?.popupAdCandidate && (
            <PillBadge label={t(lang, 'Ad Risk', 'Nghi quảng cáo')} tone="warning" />
          )}
        </div>

        {/* Oversized APK manual icon loader (transparent transfer size!) */}
        {iconInfo?.status === 'tooLarge' && row.baseApkPath && (
          <div className="mt-2.5">
            <AppleButton
              variant="secondary"
              size="compact"
              icon={<Download size={13} className="text-[var(--text-muted)]" />}
              title={t(
                lang,
                'Downloads APK temporarily to extract its real icon (saved locally).',
                'Tải tạm tệp APK để lấy biểu tượng thật (chỉ cần làm một lần và lưu tạm).',
              )}
              onClick={() => {
                clearIconStateFor(row.packageId);
                void desktopApi.requestPackageIcon(row.packageId, row.baseApkPath, true);
              }}
            >
              {t(lang, 'Load Real Icon', 'Tải icon thật')} ({formatBytes(iconInfo.sizeBytes ?? 0)})
            </AppleButton>
          </div>
        )}

        {/* 3-Tab Sub-Navigation */}
        <div className="mt-3">
          <SegmentedControl
            layoutId="inspector-sub-tab"
            ariaLabel={t(lang, 'Inspector sections', 'Mục chi tiết ứng dụng')}
            value={subTab}
            onChange={setSubTab}
            options={[
              { value: 'overview', label: t(lang, 'Overview', 'Tổng quan') },
              { value: 'privacy', label: t(lang, 'Privacy', 'Quyền') },
              { value: 'storage', label: t(lang, 'Storage', 'Lưu trữ') },
            ]}
          />
        </div>
      </div>

      {/* Scrollable Inspector Body */}
      <div className="flex-1 min-h-0 overflow-y-auto px-5 py-4">
        {subTab === 'privacy' && (
          <div className="flex flex-col gap-4">
            {details?.risk && (
              <section className="rounded-[var(--radius-panel)] bg-[var(--bg-surface)] border border-[var(--border)] p-3.5">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-1.5 text-[13px] font-semibold text-[var(--text-primary)]">
                    <ShieldAlert
                      size={14}
                      className={
                        details.risk.level === 'low'
                          ? 'text-[var(--success)]'
                          : 'text-[var(--warning)]'
                      }
                    />
                    <span>{t(lang, 'Privacy & Risk Summary', 'Phân tích quyền & rủi ro')}</span>
                  </div>
                  <PillBadge
                    label={
                      details.risk.level === 'high'
                        ? t(lang, 'High', 'Cao')
                        : details.risk.level === 'elevated'
                          ? t(lang, 'Elevated', 'Đáng chú ý')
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
                      'No notable privacy or pop-up ad signals detected. (Analyzer only — not an antivirus.)',
                      'Không phát hiện dấu hiệu đáng chú ý. (Chỉ phân tích rủi ro, không phải diệt virus.)',
                    )}
                  </p>
                ) : (
                  <ul className="mt-2.5 flex flex-col gap-2 text-[12px]">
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

            {/* Runtime Permissions (Grant / Revoke routed through Safety Engine) */}
            <section>
              <div className="flex items-center justify-between mb-2">
                <h3 className="type-caption uppercase tracking-wide text-[var(--text-muted)]">
                  {t(lang, 'Runtime Permissions', 'Quyền có thể bật/tắt')} (
                  {details?.runtimePermissions?.length ?? 0})
                </h3>
              </div>
              {!details ? (
                <div className="flex items-center gap-2 type-footnote text-[var(--text-muted)] py-2">
                  <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
                  <span>{t(lang, 'Loading permissions...', 'Đang tải danh sách quyền...')}</span>
                </div>
              ) : (details.runtimePermissions?.length ?? 0) === 0 ? (
                <p className="type-footnote text-[var(--text-muted)]">
                  {t(lang, 'No toggleable runtime permissions.', 'Không có quyền runtime để bật/tắt.')}
                </p>
              ) : (
                <div className="inspector-kv-list">
                  {(details.runtimePermissions ?? []).map((rt) => {
                    const formatted = formatPermission(rt.name, lang);
                    const grp = PERMISSION_GROUPS[classifyPermissionGroup(rt.name)];
                    return (
                      <div
                        key={rt.name}
                        className="inspector-kv-row !items-center"
                        title={rt.name}
                      >
                        <div className="min-w-0 flex-1">
                          <div className="text-[12.5px] font-medium text-[var(--text-primary)] truncate">
                            {formatted.label}
                          </div>
                          <div className="text-[11px] text-[var(--text-muted)]">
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

            <div className="pt-2 border-t border-[var(--border)] flex items-center justify-between text-[11.5px] text-[var(--text-muted)] tabular-nums">
              <span>
                {t(lang, 'Declared', 'Khai báo')}: {details?.declaredPermissions?.length ?? 0}
              </span>
              <span>
                {t(lang, 'Granted', 'Đã cấp')}: {details?.grantedPermissions?.length ?? 0}
              </span>
              <span>
                {t(lang, 'Denied', 'Đã từ chối')}: {details?.deniedPermissions?.length ?? 0}
              </span>
            </div>
          </div>
        )}

        {subTab === 'storage' && (
          <div className="flex flex-col gap-4">
            {(() => {
              const st = details?.storageBytes ?? storageOverview?.packages[row.packageId];
              const unsupported = storageOverview?.supported === false && !st;
              const unmeasured = unsupported
                ? t(lang, 'Unsupported', 'Không hỗ trợ')
                : t(lang, 'Not measured', 'Chưa đo');
              const totalStorage =
                st && (st.appBytes != null || st.dataBytes != null || st.cacheBytes != null)
                  ? (st.appBytes ?? 0) + (st.dataBytes ?? 0) + (st.cacheBytes ?? 0)
                  : null;
              return (
                <section>
                  <h3 className="type-caption uppercase tracking-wide text-[var(--text-muted)] mb-1.5">
                    {t(lang, 'Storage Breakdown', 'Dung lượng chi tiết')}
                  </h3>
                  <div className="inspector-kv-list">
                    <InspectorKvRow
                      label={t(lang, 'APK File Size', 'Tệp APK')}
                      value={apkBytes != null ? formatBytes(apkBytes) : '—'}
                    />
                    <InspectorKvRow
                      label={t(lang, 'Total Storage', 'Tổng dung lượng')}
                      value={totalStorage != null ? formatBytes(totalStorage) : unmeasured}
                    />
                    <InspectorKvRow
                      label={t(lang, 'App Code', 'Mã ứng dụng')}
                      value={st?.appBytes != null ? formatBytes(st.appBytes) : unmeasured}
                    />
                    <InspectorKvRow
                      label={t(lang, 'User Data', 'Dữ liệu người dùng')}
                      value={st?.dataBytes != null ? formatBytes(st.dataBytes) : unmeasured}
                    />
                    <InspectorKvRow
                      label={t(lang, 'Cache', 'Bộ nhớ tạm')}
                      value={st?.cacheBytes != null ? formatBytes(st.cacheBytes) : unmeasured}
                    />
                  </div>
                </section>
              );
            })()}

            <div className="flex flex-wrap items-center gap-2">
              <AppleButton
                variant="secondary"
                disabled={controlBusy || busy || !details?.clearCacheSupported || row.safetyLocked}
                title={
                  details?.clearCacheSupported === false
                    ? t(
                        lang,
                        'Unsupported on Android below 13 (never falls back to Clear Data).',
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
                disabled={controlBusy || busy || row.safetyLocked}
                onClick={() => void requestControl({ kind: 'clearData' })}
              >
                {t(lang, 'Clear Data...', 'Xóa dữ liệu...')}
              </AppleButton>
            </div>

            {/* Standby Bucket */}
            <section className="pt-3 border-t border-[var(--border)] flex flex-col gap-2">
              <h3 className="type-caption uppercase tracking-wide text-[var(--text-muted)]">
                {t(lang, 'Background Standby Limit', 'Giới hạn chạy nền')}
              </h3>
              <div className="flex flex-wrap gap-1.5">
                {(
                  [
                    ['active', t(lang, 'Active', 'Hoạt động')],
                    ['workingSet', t(lang, 'Working', 'Bình thường')],
                    ['frequent', t(lang, 'Frequent', 'Thường dùng')],
                    ['rare', t(lang, 'Rare', 'Ít dùng')],
                    ['restricted', t(lang, 'Restricted', 'Hạn chế')],
                  ] as Array<[StandbyBucket, string]>
                ).map(([b, lbl]) => (
                  <AppleButton
                    key={b}
                    variant={details?.standbyBucket === b ? 'toggle' : 'secondary'}
                    size="compact"
                    active={details?.standbyBucket === b}
                    disabled={controlBusy || busy || row.safetyLocked}
                    onClick={() => void requestControl({ kind: 'setStandbyBucket', bucket: b })}
                  >
                    {lbl}
                  </AppleButton>
                ))}
              </div>
            </section>

            {/* Allowlisted Special Permissions (AppOps) */}
            <section className="pt-3 border-t border-[var(--border)] flex flex-col gap-1.5">
              <h3 className="type-caption uppercase tracking-wide text-[var(--text-muted)]">
                {t(lang, 'Special Controls (AppOps)', 'Quyền đặc biệt (AppOps)')}
              </h3>
              <div className="inspector-kv-list">
                {(
                  [
                    ['systemAlertWindow', 'SYSTEM_ALERT_WINDOW', t(lang, 'Draw over apps', 'Hiển thị đè màn hình')],
                    ['requestInstallPackages', 'REQUEST_INSTALL_PACKAGES', t(lang, 'Install other apps', 'Cài ứng dụng khác')],
                    ['runInBackground', 'RUN_IN_BACKGROUND', t(lang, 'Run in background', 'Chạy nền')],
                    ['runAnyInBackground', 'RUN_ANY_IN_BACKGROUND', t(lang, 'Run any in background', 'Chạy ngầm sâu')],
                    ['startForeground', 'START_FOREGROUND', t(lang, 'Start foreground service', 'Dịch vụ chạy trước')],
                    ['postNotification', 'POST_NOTIFICATION', t(lang, 'Post notifications', 'Gửi thông báo')],
                    ['writeSettings', 'WRITE_SETTINGS', t(lang, 'Modify system settings', 'Sửa cài đặt hệ thống')],
                    ['getUsageStats', 'GET_USAGE_STATS', t(lang, 'Usage access', 'Theo dõi thời gian dùng')],
                  ] as Array<[ManagedAppOp, string, string]>
                ).map(([opKey, rawOp, lbl]) => {
                  const curMode =
                    details?.appOps?.find((o) => o.op === rawOp)?.effectiveMode ?? 'default';
                  return (
                    <div key={opKey} className="inspector-kv-row !items-center">
                      <div className="min-w-0 flex-1">
                        <div className="text-[12.5px] text-[var(--text-primary)] truncate">{lbl}</div>
                        <div className="text-[11px] font-mono-code text-[var(--text-muted)]">
                          {curMode}
                        </div>
                      </div>
                      <select
                        aria-label={lbl}
                        disabled={controlBusy || busy || row.safetyLocked}
                        value={
                          ['allow', 'ignore', 'deny', 'default', 'foreground'].includes(curMode)
                            ? curMode
                            : 'default'
                        }
                        onChange={(e) =>
                          void requestControl({
                            kind: 'setAppOp',
                            op: opKey,
                            mode: e.target.value as AppOpMode,
                          })
                        }
                        className="h-[28px] px-2 rounded-[var(--radius-badge)] bg-[var(--input-bg)] border border-[var(--input-border)] text-[12px] text-[var(--text-primary)] cursor-pointer"
                      >
                        <option value="allow">{t(lang, 'Allow', 'Cho phép')}</option>
                        <option value="ignore">{t(lang, 'Ignore', 'Bỏ qua')}</option>
                        <option value="deny">{t(lang, 'Deny', 'Từ chối')}</option>
                        <option value="foreground">{t(lang, 'Foreground', 'Khi mở app')}</option>
                        <option value="default">{t(lang, 'Default', 'Mặc định')}</option>
                      </select>
                    </div>
                  );
                })}
              </div>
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

            {/* Hierarchical Action Zone: Primary + More Actions, then Secondary Utility Strip */}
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
                    title={t(
                      lang,
                      'More Actions (Uninstall, Clear Data, Export Split...)',
                      'Thêm thao tác (Gỡ bỏ, Xóa dữ liệu, Xuất Split...)',
                    )}
                    icon={<MoreHorizontal size={15} className="text-[var(--text-muted)]" />}
                    onClick={openMoreMenu}
                  />
                )}
              </div>

              {/* Contextual Reset Updates button only for updatedSystem apps */}
              {row.origin === 'updatedSystem' && row.state !== 'uninstalledForUser' && (
                <AppleButton
                  variant="secondary"
                  size="compact"
                  disabled={lockedOrBusy}
                  icon={<RotateCcw size={13} className="text-[var(--text-muted)]" />}
                  title={t(
                    lang,
                    'Uninstall updates and revert this system app to its factory version (validated by Safety Engine).',
                    'Gỡ bản cập nhật để đưa ứng dụng hệ thống về bản gốc (được kiểm tra bởi Safety Engine).',
                  )}
                  onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'resetUpdates' }])}
                  className="w-full"
                >
                  {t(lang, 'Reset Updates', 'Gỡ bản cập nhật')}
                </AppleButton>
              )}

              {/* Secondary Utility Row */}
              {row.state !== 'uninstalledForUser' && (
                <div className="grid grid-cols-2 gap-1.5">
                  {row.state === 'enabled' && (
                    <>
                      <AppleButton
                        variant="secondary"
                        size="compact"
                        disabled={loadingPackages || batchRunning}
                        icon={<Play size={13} className="text-[var(--text-muted)]" />}
                        onClick={() => void desktopApi.launchPackage(row.packageId)}
                      >
                        {t(lang, 'Open', 'Mở')}
                      </AppleButton>
                      <AppleButton
                        variant="secondary"
                        size="compact"
                        disabled={loadingPackages || batchRunning}
                        icon={<Square size={12} className="text-[var(--text-muted)]" />}
                        title={t(lang, 'Force stop app', 'Buộc dừng ứng dụng')}
                        onClick={() => void desktopApi.forceStopPackage(row.packageId)}
                      >
                        {t(lang, 'Force Stop', 'Buộc dừng')}
                      </AppleButton>
                    </>
                  )}
                  <AppleButton
                    variant="secondary"
                    size="compact"
                    disabled={loadingPackages || batchRunning}
                    icon={<Download size={13} className="text-[var(--text-muted)]" />}
                    title={t(
                      lang,
                      'Saves install files only (.apk/.apks). Does not include app data.',
                      'Chỉ lưu tệp cài đặt (.apk/.apks), không bao gồm dữ liệu ứng dụng.',
                    )}
                    onClick={() => void handleExport(false)}
                  >
                    {t(lang, 'Export APK', 'Xuất APK')}
                  </AppleButton>
                  <AppleButton
                    variant="secondary"
                    size="compact"
                    disabled={loadingPackages || batchRunning}
                    icon={<ExternalLink size={13} className="text-[var(--text-muted)]" />}
                    title={t(
                      lang,
                      'Open Android App Info screen on the phone',
                      'Mở trang Thông tin ứng dụng ngay trên điện thoại',
                    )}
                    onClick={() => void desktopApi.openAppInfo(row.packageId)}
                  >
                    {t(lang, 'App Info', 'Cài đặt máy')}
                  </AppleButton>
                </div>
              )}
            </section>

            {/* Safety & Classification Group */}
            <section className="pt-3 border-t border-[var(--border)]">
              <h3 className="type-caption uppercase tracking-wide text-[var(--text-muted)] mb-1.5">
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
                  label={t(lang, 'Source', 'Nguồn đánh giá')}
                  value={lang === 'vi' ? row.sourceLabelVi : row.sourceLabelEn}
                />
                <InspectorKvRow
                  label={t(lang, 'Recovery', 'Khả năng phục hồi')}
                  value={recoveryCapabilityText(row.origin, row.state, row.safetyLocked, lang)}
                  wrapValue
                />
              </div>
            </section>

            {/* Application Information Group */}
            <section className="pt-3 border-t border-[var(--border)]">
              <h3 className="type-caption uppercase tracking-wide text-[var(--text-muted)] mb-1.5">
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
                    />
                    <InspectorKvRow
                      label={t(lang, 'Install Source', 'Nguồn cài đặt')}
                      value={friendlyInstaller ? friendlyInstaller.name : '—'}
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
                  onClick={() => setSubTab('privacy')}
                  className="mt-3 w-full px-3 py-2 rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] hover:border-[var(--accent)]/40 flex items-center justify-between text-[12.5px] font-medium text-[var(--text-primary)] cursor-pointer transition-colors"
                >
                  <span>
                    {t(lang, 'Permissions & Privacy', 'Quyền truy cập & Riêng tư')} (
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
                  {details?.installerPackage && (
                    <InspectorKvRow
                      label={t(lang, 'Installer ID', 'Mã nguồn cài')}
                      value={details.installerPackage}
                      mono
                      wrapValue
                    />
                  )}
                  <InspectorKvRow
                    label={t(lang, 'APK Path', 'Đường dẫn APK')}
                    value={row.baseApkPath || '—'}
                    mono
                    wrapValue
                  />
                </div>
                {row.summaryUrls.length > 0 && (
                  <div className="mt-2 pl-2 flex flex-col gap-1">
                    {row.summaryUrls.map((u) => (
                      <p key={u} className="type-footnote text-[var(--text-muted)] break-all">
                        {u}
                      </p>
                    ))}
                  </div>
                )}
                {row.conflicts.length > 0 && (
                  <div className="mt-2 pl-2 flex flex-col gap-1">
                    {row.conflicts.map((c, idx) => (
                      <p key={idx} className="type-footnote text-[var(--warning)]">
                        {lang === 'vi' ? c.resolutionVi : c.resolutionEn}
                      </p>
                    ))}
                  </div>
                )}

                {/* Bounded Per-App Logcat Viewer */}
                <div className="mt-3 pl-2 flex flex-col gap-2">
                  <div className="flex items-center gap-2">
                    <AppleButton
                      variant="secondary"
                      size="compact"
                      disabled={logcatLoading || busy}
                      icon={
                        logcatLoading ? (
                          <Loader2 size={12} className="animate-spin text-[var(--accent)]" />
                        ) : (
                          <Terminal size={12} className="text-[var(--text-muted)]" />
                        )
                      }
                      onClick={async () => {
                        setLogcatLoading(true);
                        try {
                          const text = await desktopApi.readPackageLogcat(row.packageId, 200);
                          setLogcatText(text);
                        } catch (e) {
                          pushToast({ level: 'error', en: String(e), vi: String(e) });
                        } finally {
                          setLogcatLoading(false);
                        }
                      }}
                    >
                      {t(lang, 'Read Logcat (200 lines)', 'Đọc Logcat (200 dòng)')}
                    </AppleButton>
                    {logcatText && (
                      <AppleButton
                        variant="secondary"
                        size="compact"
                        icon={<Copy size={12} className="text-[var(--text-muted)]" />}
                        onClick={async () => {
                          try {
                            await navigator.clipboard?.writeText(logcatText);
                            pushToast({
                              level: 'info',
                              en: 'Copied logcat output.',
                              vi: 'Đã sao chép nội dung logcat.',
                            });
                          } catch {
                            /* ignore */
                          }
                        }}
                      >
                        {t(lang, 'Copy', 'Sao chép')}
                      </AppleButton>
                    )}
                  </div>
                  {logcatText !== null && (
                    <pre className="max-h-[180px] overflow-auto rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] p-2 font-mono-code text-[10.5px] leading-snug text-[var(--text-secondary)] whitespace-pre-wrap break-all">
                      {logcatText || t(lang, 'No recent log lines for this app.', 'Chưa có nhật ký gần đây cho ứng dụng này.')}
                    </pre>
                  )}
                </div>
              </AppleDisclosure>
            </section>
          </div>
        )}
      </div>

      {/* Liquid Glass More Actions Menu */}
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
          mono ? 'font-mono-code text-[11.5px]' : ''
        } ${wrapValue ? 'break-words' : 'truncate'}`}
      >
        {value}
      </span>
    </div>
  );
}
