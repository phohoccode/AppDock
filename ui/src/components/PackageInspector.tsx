import { useEffect, useState } from 'react';
import {
  Ban,
  Copy,
  Download,
  ExternalLink,
  FolderOpen,
  LayoutGrid,
  Loader2,
  Lock,
  Play,
  RotateCcw,
  ShieldAlert,
  Square,
  Trash2,
  X,
} from 'lucide-react';
import { motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { formatBytes, originLabel, t, tierLabel } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SHEET } from '../lib/motion';
import {
  PERMISSION_GROUPS,
  classifyPermissionGroup,
  formatPermission,
  formatPermissionList,
} from '../lib/permissions';
import { useAppStore } from '../store/useAppStore';
import type {
  ActionItemInput,
  AppOpMode,
  ClassificationTier,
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

function tierTone(tier: ClassificationTier) {
  switch (tier) {
    case 'recommended':
      return 'success' as const;
    case 'optional':
      return 'accent' as const;
    case 'advanced':
      return 'warning' as const;
    case 'expert':
      return 'expert' as const;
    case 'unsafe':
      return 'danger' as const;
    case 'unknown':
      return 'neutral' as const;
  }
}

export function PackageInspector({
  onRequestDryRun,
}: {
  onRequestDryRun: (items: ActionItemInput[]) => void;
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
  const [permsOpen, setPermsOpen] = useState(false);
  const [techOpen, setTechOpen] = useState(false);
  const [controlBusy, setControlBusy] = useState(false);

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
    setPermsOpen(false);
    setTechOpen(false);
    setSubTab('overview');
  }, [focusedPackage]);

  if (!row) {
    return (
      <motion.aside
        key="inspector-empty"
        initial={reduced ? false : { opacity: 0, x: 14 }}
        animate={{ opacity: 1, x: 0 }}
        exit={reduced ? undefined : { opacity: 0, x: 14 }}
        transition={reduced ? INSTANT_TRANSITION : SPRING_SHEET}
        className="w-[280px] lg:w-[320px] xl:w-[350px] shrink-0 h-full bg-[var(--bg-card)] border-l border-[var(--border)] flex flex-col items-center justify-center text-center p-6"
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
  const busy = batchRunning || loadingPackages || dryRunLoading;
  const lockedOrBusy = row.safetyLocked || busy;

  const handleExport = async (splitFolder: boolean) => {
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

  return (
    <motion.aside
      key="inspector-pane"
      initial={reduced ? false : { opacity: 0, x: 14 }}
      animate={{ opacity: 1, x: 0 }}
      exit={reduced ? undefined : { opacity: 0, x: 14 }}
      transition={reduced ? INSTANT_TRANSITION : SPRING_SHEET}
      className="w-[280px] lg:w-[320px] xl:w-[350px] shrink-0 h-full bg-[var(--bg-card)] border-l border-[var(--border)] overflow-y-auto p-4.5"
    >
      {/* Header: 46x46 Squircle Icon + Name + Monospace Package ID + Close */}
      <div className="flex items-start gap-3">
        <AppIcon
          packageId={row.packageId}
          friendlyName={row.friendlyName}
          origin={row.origin}
          cacheKey={iconInfo?.status === 'ready' ? iconInfo.cacheKey : undefined}
          size={46}
        />
        <div className="min-w-0 flex-1">
          <h2 className="type-title-2 text-[var(--text-primary)] leading-snug break-words">
            {row.friendlyName}
          </h2>
          <button
            type="button"
            onClick={() => void handleCopyId()}
            title={t(lang, 'Click to copy app ID', 'Nhấn để sao chép mã ứng dụng')}
            className="mt-0.5 inline-flex items-center gap-1 max-w-full font-mono-code text-[11.5px] text-[var(--text-muted)] hover:text-[var(--accent)] transition-colors cursor-pointer text-left break-all"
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

      {/* Oversized APK manual icon loader */}
      {iconInfo?.status === 'tooLarge' && row.baseApkPath && (
        <div className="mt-3">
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

      {/* Safety Badges */}
      <div className="mt-3 flex flex-wrap items-center gap-1.5">
        <PillBadge
          label={tierLabel(row.tier, lang)}
          tone={row.safetyLocked ? 'danger' : tierTone(row.tier)}
        />
        <PillBadge label={originLabel(row.origin, lang)} tone="neutral" />
        {details?.risk?.popupAdCandidate && (
          <PillBadge label={t(lang, 'Ad Risk', 'Nghi quảng cáo')} tone="warning" />
        )}
      </div>

      {/* Compact 3-Tab Sub-Navigation (keeps Inspector serene & uncluttered) */}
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

      {subTab === 'privacy' && (
        <div className="mt-3.5 flex flex-col gap-3">
          {details?.risk && (
            <div className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] p-3">
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-1.5 text-[13px] font-semibold text-[var(--text-primary)]">
                  <ShieldAlert size={14} className={details.risk.level === 'low' ? 'text-[var(--success)]' : 'text-[var(--warning)]'} />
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
                <ul className="mt-2 flex flex-col gap-1.5 text-[12px]">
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
            </div>
          )}

          {/* Runtime Permissions (Grant / Revoke routed through Safety Engine!) */}
          <div className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] p-3">
            <div className="text-[13px] font-semibold text-[var(--text-primary)] mb-2">
              {t(lang, 'Runtime Permissions', 'Quyền có thể bật/tắt')} (
              {details?.runtimePermissions?.length ?? 0})
            </div>
            {!details ? (
              <p className="type-footnote text-[var(--text-muted)]">
                {t(lang, 'Loading permissions...', 'Đang tải danh sách quyền...')}
              </p>
            ) : (details.runtimePermissions?.length ?? 0) === 0 ? (
              <p className="type-footnote text-[var(--text-muted)]">
                {t(lang, 'No toggleable runtime permissions.', 'Không có quyền runtime để bật/tắt.')}
              </p>
            ) : (
              <div className="flex flex-col gap-2">
                {(details.runtimePermissions ?? []).map((rt) => {
                  const formatted = formatPermission(rt.name, lang);
                  const grp = PERMISSION_GROUPS[classifyPermissionGroup(rt.name)];
                  return (
                    <div
                      key={rt.name}
                      className="flex items-center justify-between gap-2 text-[12px]"
                      title={rt.name}
                    >
                      <div className="min-w-0">
                        <div className="text-[var(--text-primary)] truncate leading-snug">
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
          </div>

          <div className="text-[11.5px] text-[var(--text-muted)] tabular-nums">
            {t(lang, 'Declared', 'Khai báo')}: {details?.declaredPermissions?.length ?? 0} ·{' '}
            {t(lang, 'Granted', 'Đã cấp')}: {details?.grantedPermissions?.length ?? 0} ·{' '}
            {t(lang, 'Denied', 'Đã từ chối')}: {details?.deniedPermissions?.length ?? 0}
          </div>
        </div>
      )}

      {subTab === 'storage' && (
        <div className="mt-3.5 flex flex-col gap-3">
          {(() => {
            const st = details?.storageBytes ?? storageOverview?.packages[row.packageId];
            return (
              <div className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] p-3 flex flex-col gap-1.5 text-[13px]">
                <div className="font-semibold text-[var(--text-primary)] mb-0.5">
                  {t(lang, 'Storage Breakdown', 'Dung lượng chi tiết')}
                </div>
                <KvRow
                  label={t(lang, 'APK File Size', 'Tệp APK')}
                  value={details?.totalApkSizeBytes != null ? formatBytes(details.totalApkSizeBytes) : '—'}
                />
                <KvRow
                  label={t(lang, 'App Size', 'Dung lượng app')}
                  value={st?.appBytes != null ? formatBytes(st.appBytes) : t(lang, 'Load storage first', 'Chưa đo')}
                />
                <KvRow
                  label={t(lang, 'User Data', 'Dữ liệu người dùng')}
                  value={st?.dataBytes != null ? formatBytes(st.dataBytes) : t(lang, 'Load storage first', 'Chưa đo')}
                />
                <KvRow
                  label={t(lang, 'Cache', 'Bộ nhớ tạm')}
                  value={st?.cacheBytes != null ? formatBytes(st.cacheBytes) : t(lang, 'Load storage first', 'Chưa đo')}
                />
              </div>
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
          <div className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] p-3 flex flex-col gap-2">
            <div className="text-[13px] font-semibold text-[var(--text-primary)]">
              {t(lang, 'Background Standby Limit', 'Giới hạn chạy nền')}
            </div>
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
          </div>

          {/* Allowlisted Special Permissions (AppOps) */}
          <div className="rounded-[var(--radius-inner)] bg-[var(--bg-surface)] border border-[var(--border)] p-3 flex flex-col gap-2">
            <div className="text-[13px] font-semibold text-[var(--text-primary)]">
              {t(lang, 'Special Controls (AppOps)', 'Quyền đặc biệt')}
            </div>
            {(
              [
                ['systemAlertWindow', 'SYSTEM_ALERT_WINDOW', t(lang, 'Draw over apps', 'Hiển thị đè màn hình')],
                ['requestInstallPackages', 'REQUEST_INSTALL_PACKAGES', t(lang, 'Install other apps', 'Cài ứng dụng khác')],
                ['runInBackground', 'RUN_IN_BACKGROUND', t(lang, 'Run in background', 'Chạy nền')],
              ] as Array<[ManagedAppOp, string, string]>
            ).map(([opKey, rawOp, lbl]) => {
              const curMode =
                details?.appOps?.find((o) => o.op === rawOp)?.effectiveMode ?? 'default';
              return (
                <div key={opKey} className="flex items-center justify-between gap-2 text-[12px]">
                  <div className="min-w-0">
                    <div className="text-[var(--text-primary)] truncate">{lbl}</div>
                    <div className="text-[11px] text-[var(--text-muted)]">{curMode}</div>
                  </div>
                  <select
                    aria-label={lbl}
                    disabled={controlBusy || busy || row.safetyLocked}
                    value={['allow', 'ignore', 'deny', 'default', 'foreground'].includes(curMode) ? curMode : 'default'}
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
        </div>
      )}

      {subTab === 'overview' && (
      <>

      {/* Protected Banner */}
      {row.safetyLocked && (
        <div className="mt-3 rounded-[var(--radius-inner)] bg-[var(--danger-soft)] border border-[color-mix(in_srgb,var(--danger)_30%,transparent)] px-3 py-2.5 flex items-start gap-2">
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

      {/* Clean Description */}
      {summary && (
        <p className="mt-3 type-body text-[var(--text-primary)] whitespace-pre-line">{summary}</p>
      )}
      {impact && (
        <p className="mt-2 type-footnote text-[var(--text-muted)] leading-relaxed">{impact}</p>
      )}

      {/* Action Buttons */}
      <div className="mt-4 pt-4 border-t border-[var(--border)] flex flex-col gap-2">
        <div className="flex flex-wrap items-center gap-2">
          {row.state === 'enabled' && (
            <>
              <AppleButton
                variant="primary"
                disabled={lockedOrBusy}
                icon={<Ban size={14} />}
                onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'disable' }])}
              >
                {t(lang, 'Disable', 'Tắt')}
              </AppleButton>
              <AppleButton
                variant="danger"
                disabled={lockedOrBusy}
                icon={<Trash2 size={14} />}
                onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'remove' }])}
              >
                {t(lang, 'Remove', 'Gỡ bỏ')}
              </AppleButton>
            </>
          )}
          {row.state === 'disabled' && (
            <>
              <AppleButton
                variant="primary"
                disabled={busy}
                icon={<Play size={14} />}
                onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'enable' }])}
              >
                {t(lang, 'Enable', 'Bật lại')}
              </AppleButton>
              <AppleButton
                variant="danger"
                disabled={lockedOrBusy}
                icon={<Trash2 size={14} />}
                onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'remove' }])}
              >
                {t(lang, 'Remove', 'Gỡ bỏ')}
              </AppleButton>
            </>
          )}
          {row.state === 'uninstalledForUser' && row.origin !== 'user' && (
            <AppleButton
              variant="primary"
              disabled={busy}
              icon={<RotateCcw size={14} />}
              onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'restore' }])}
            >
              {t(lang, 'Restore App', 'Khôi phục ứng dụng')}
            </AppleButton>
          )}
          {row.origin === 'updatedSystem' && row.state !== 'uninstalledForUser' && (
            <AppleButton
              variant="secondary"
              disabled={lockedOrBusy}
              icon={<RotateCcw size={14} className="text-[var(--text-muted)]" />}
              title={t(
                lang,
                'Uninstall updates and revert this system app to its factory version (validated by Safety Engine).',
                'Gỡ bản cập nhật để đưa ứng dụng hệ thống về bản gốc (được kiểm tra bởi Safety Engine).',
              )}
              onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'resetUpdates' }])}
            >
              {t(lang, 'Reset Updates', 'Gỡ cập nhật')}
            </AppleButton>
          )}
        </div>

        {row.state !== 'uninstalledForUser' && (
          <div className="flex flex-wrap items-center gap-2">
            {row.state === 'enabled' && (
              <>
                <AppleButton
                  variant="secondary"
                  disabled={loadingPackages || batchRunning}
                  icon={<Play size={14} className="text-[var(--text-muted)]" />}
                  onClick={() => void desktopApi.launchPackage(row.packageId)}
                >
                  {t(lang, 'Open', 'Mở')}
                </AppleButton>
                <AppleButton
                  variant="secondary"
                  disabled={loadingPackages || batchRunning}
                  icon={<Square size={13} className="text-[var(--text-muted)]" />}
                  title={t(lang, 'Force stop app', 'Buộc dừng ứng dụng')}
                  onClick={() => void desktopApi.forceStopPackage(row.packageId)}
                >
                  {t(lang, 'Stop', 'Dừng')}
                </AppleButton>
              </>
            )}
            <AppleButton
              variant="secondary"
              disabled={loadingPackages || batchRunning}
              icon={<Download size={14} className="text-[var(--text-muted)]" />}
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
              disabled={loadingPackages || batchRunning}
              icon={<ExternalLink size={14} className="text-[var(--text-muted)]" />}
              title={t(
                lang,
                'Open Android App Info screen on the phone',
                'Mở trang Thông tin ứng dụng ngay trên điện thoại',
              )}
              onClick={() => void desktopApi.openAppInfo(row.packageId)}
            >
              {t(lang, 'Phone Settings', 'Mở cài đặt máy')}
            </AppleButton>
          </div>
        )}
      </div>

      {/* App Info */}
      <div className="mt-4 pt-4 border-t border-[var(--border)]">
        <h3 className="type-subheadline font-semibold text-[var(--text-primary)] mb-2.5">
          {t(lang, 'App Info', 'Thông tin ứng dụng')}
        </h3>
        <div className="flex flex-col gap-1.5 text-[13px]">
          <KvRow label={t(lang, 'Type', 'Loại')} value={originLabel(row.origin, lang)} />
          {details ? (
            <>
              <KvRow label={t(lang, 'Version', 'Phiên bản')} value={details.versionName ?? '—'} />
              <KvRow
                label={t(lang, 'Size', 'Dung lượng')}
                value={
                  details.totalApkSizeBytes != null
                    ? formatBytes(details.totalApkSizeBytes)
                    : '—'
                }
              />
              {details.installerPackage && (
                <KvRow
                  label={t(lang, 'Installer', 'Nguồn cài')}
                  value={details.installerPackage}
                  mono
                />
              )}
              {details.lastUpdateTime && (
                <KvRow label={t(lang, 'Updated', 'Cập nhật')} value={details.lastUpdateTime} />
              )}

              <AppleDisclosure
                className="mt-2"
                title={`${t(lang, 'Permissions', 'Quyền truy cập')} (${details.grantedPermissions.length})`}
                open={permsOpen}
                onToggle={() => setPermsOpen((v) => !v)}
              >
                <ul className="pl-3.5 flex flex-col gap-1.5 text-[12px] text-[var(--text-secondary)]">
                  {details.grantedPermissions.length === 0 ? (
                    <li className="text-[var(--text-muted)]">{t(lang, 'None', 'Không có')}</li>
                  ) : (
                    formatPermissionList(details.grantedPermissions, lang).map((perm) => (
                      <li
                        key={perm.raw}
                        title={perm.raw}
                        className="flex items-start gap-2 leading-snug"
                      >
                        <span
                          aria-hidden="true"
                          className={`w-1.5 h-1.5 rounded-full shrink-0 mt-[6px] ${
                            perm.sensitive
                              ? 'bg-[var(--warning)]'
                              : 'bg-[var(--text-muted)]/45'
                          }`}
                        />
                        <span className="min-w-0 break-words">{perm.label}</span>
                      </li>
                    ))
                  )}
                </ul>
              </AppleDisclosure>
            </>
          ) : isInspecting ? (
            <div className="mt-1 flex items-center gap-2 type-footnote text-[var(--text-muted)]">
              <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
              <span>{t(lang, 'Loading info...', 'Đang tải thông tin...')}</span>
            </div>
          ) : detailsError ? (
            <div className="mt-1.5 rounded-[var(--radius-inner)] bg-[var(--danger-soft)] border border-[color-mix(in_srgb,var(--danger)_30%,transparent)] px-2.5 py-2 flex flex-col gap-1.5">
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

        <AppleDisclosure
          className="mt-3"
          title={t(lang, 'Technical Details', 'Chi tiết kỹ thuật')}
          open={techOpen}
          onToggle={() => setTechOpen((v) => !v)}
        >
          <div className="pl-4 flex flex-col gap-1.5 text-[12px]">
            <KvRow
              label={t(lang, 'Source', 'Nguồn')}
              value={lang === 'vi' ? row.sourceLabelVi : row.sourceLabelEn}
            />
            <KvRow label={t(lang, 'APK Path', 'Đường dẫn')} value={row.baseApkPath} mono />
            {row.summaryUrls.map((u) => (
              <p key={u} className="type-footnote text-[var(--text-muted)] break-all">
                {u}
              </p>
            ))}
            {row.state !== 'uninstalledForUser' && (
              <div className="mt-1.5">
                <AppleButton
                  variant="secondary"
                  size="compact"
                  icon={<FolderOpen size={13} className="text-[var(--text-muted)]" />}
                  onClick={() => void handleExport(true)}
                >
                  {t(lang, 'Export Split Folder...', 'Xuất thư mục Split...')}
                </AppleButton>
              </div>
            )}
            {row.conflicts.map((c, idx) => (
              <p key={idx} className="type-footnote text-[var(--warning)]">
                {lang === 'vi' ? c.resolutionVi : c.resolutionEn}
              </p>
            ))}
          </div>
        </AppleDisclosure>
      </div>
      </>
      )}
    </motion.aside>
  );
}

function KvRow({ label, value, mono }: { label: string; value: string; mono?: boolean }) {
  return (
    <div className="flex flex-wrap items-baseline gap-1.5">
      <span className="font-semibold text-[var(--text-muted)] shrink-0">{label}:</span>
      <span
        className={`text-[var(--text-primary)] tabular-nums ${
          mono ? 'font-mono-code text-[11.5px] break-all' : 'break-words'
        }`}
      >
        {value}
      </span>
    </div>
  );
}
