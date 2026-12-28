import { useEffect, useState } from 'react';
import {
  Ban,
  ChevronDown,
  ChevronRight,
  Download,
  FolderOpen,
  LayoutGrid,
  Loader2,
  Lock,
  Play,
  RotateCcw,
  Square,
  Trash2,
  X,
} from 'lucide-react';
import { desktopApi } from '../api/tauri';
import { formatBytes, originLabel, t, tierLabel } from '../lib/i18n';
import { useAppStore } from '../store/useAppStore';
import type { ActionItemInput, ClassificationTier } from '../types/ipc';
import { AppIcon } from './AppIcon';
import { AppleButton, PillBadge } from './AppleControls';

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
  const inspectingPackages = useAppStore((s) => s.inspectingPackages);
  const markInspecting = useAppStore((s) => s.markInspecting);
  const iconStates = useAppStore((s) => s.iconStates);
  const clearIconStateFor = useAppStore((s) => s.clearIconStateFor);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const loadingPackages = useAppStore((s) => s.loadingPackages);
  const dryRunLoading = useAppStore((s) => s.dryRunLoading);
  const pushToast = useAppStore((s) => s.pushToast);

  const [permsOpen, setPermsOpen] = useState(false);
  const [techOpen, setTechOpen] = useState(false);

  const row = rows.find((r) => r.packageId === focusedPackage) ?? null;

  // Auto-inspect any focused package (zero redundant manual button!)
  useEffect(() => {
    if (!activeDevice || !focusedPackage) return;
    if (detailsCache[focusedPackage] || inspectingPackages[focusedPackage]) return;
    markInspecting(focusedPackage);
    void desktopApi.inspectPackage(focusedPackage);
  }, [activeDevice, focusedPackage, detailsCache, inspectingPackages, markInspecting]);

  useEffect(() => {
    setPermsOpen(false);
    setTechOpen(false);
  }, [focusedPackage]);

  if (!row) {
    return (
      <aside className="w-[330px] shrink-0 h-full bg-[var(--bg-card)] border-l border-[var(--border)] flex flex-col items-center justify-center text-center p-6">
        <LayoutGrid size={28} strokeWidth={1.6} className="text-[var(--text-muted)] mb-2" />
        <p className="text-[13.5px] text-[var(--text-muted)]">
          {t(lang, 'Select an app to view details', 'Chọn một ứng dụng để xem chi tiết')}
        </p>
      </aside>
    );
  }

  const iconInfo = iconStates[row.packageId];
  const details = detailsCache[row.packageId];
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

  return (
    <aside className="w-[280px] lg:w-[320px] xl:w-[350px] shrink-0 h-full bg-[var(--bg-card)] border-l border-[var(--border)] overflow-y-auto p-4.5">
      {/* Header: 44x44 Icon + Name + Package ID + Close */}
      <div className="flex items-start gap-3">
        <AppIcon
          packageId={row.packageId}
          friendlyName={row.friendlyName}
          origin={row.origin}
          cacheKey={iconInfo?.status === 'ready' ? iconInfo.cacheKey : undefined}
          size={44}
        />
        <div className="min-w-0 flex-1">
          <h2 className="text-[16px] font-semibold text-[var(--text-primary)] truncate leading-snug">
            {row.friendlyName}
          </h2>
          <p className="text-[12px] text-[var(--text-muted)] truncate leading-snug">
            {row.packageId}
          </p>
        </div>
        <button
          type="button"
          aria-label={t(lang, 'Close Inspector', 'Đóng chi tiết')}
          onClick={() => setInspectorOpen(false)}
          className="h-7 w-7 rounded-[7px] inline-flex items-center justify-center text-[var(--text-muted)] hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)] cursor-pointer shrink-0"
        >
          <X size={15} />
        </button>
      </div>

      {/* Optional manual real-icon load for oversized APKs */}
      {iconInfo?.status === 'tooLarge' && iconInfo.sizeBytes && (
        <div className="mt-2.5">
          <AppleButton
            variant="secondary"
            icon={<Download size={14} className="text-[var(--text-muted)]" />}
            onClick={() => {
              clearIconStateFor(row.packageId);
              void desktopApi.requestPackageIcon(row.packageId, row.baseApkPath, true);
            }}
          >
            {t(lang, 'Load Real Icon', 'Tải icon thật')} ({formatBytes(iconInfo.sizeBytes)})
          </AppleButton>
        </div>
      )}

      {/* Safety & Classification Summary */}
      <div className="mt-3.5">
        {row.safetyLocked ? (
          <div className="rounded-[10px] bg-[var(--danger-soft)] border border-[color-mix(in_srgb,var(--danger)_35%,transparent)] p-3">
            <div className="flex items-center gap-1.5 text-[13.5px] font-semibold text-[var(--danger)]">
              <Lock size={14} strokeWidth={2} />
              <span>{t(lang, 'Protected System App', 'Ứng dụng hệ thống được bảo vệ')}</span>
            </div>
            {summary && (
              <p className="mt-1.5 text-[13px] text-[var(--text-primary)] leading-relaxed">
                {summary}
              </p>
            )}
          </div>
        ) : (
          <>
            <div className="flex flex-wrap items-center gap-1.5">
              <PillBadge label={tierLabel(row.tier, lang)} tone={tierTone(row.tier)} />
              <PillBadge label={originLabel(row.origin, lang)} tone="neutral" />
            </div>
            {summary && (
              <p className="mt-2.5 text-[13px] text-[var(--text-primary)] leading-relaxed whitespace-pre-line">
                {summary}
              </p>
            )}
            {impact && impact !== summary && (
              <p className="mt-1.5 text-[12.5px] text-[var(--text-muted)] leading-relaxed">
                {impact}
              </p>
            )}
          </>
        )}

        {row.neededBy.length > 0 && (
          <p className="mt-2 text-[12.5px] text-[var(--warning)] leading-relaxed">
            {t(lang, 'Used by', 'Được dùng bởi')}: {row.neededBy.join(', ')}
          </p>
        )}
      </div>

      {/* Primary & Secondary Actions */}
      <div className="mt-4 pt-4 border-t border-[var(--border)] flex flex-col gap-2">
        <div className="flex flex-wrap items-center gap-2">
          {row.state === 'enabled' && (
            <AppleButton
              variant="primary"
              disabled={lockedOrBusy}
              icon={<Ban size={14} />}
              onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'disable' }])}
            >
              {t(lang, 'Disable', 'Tắt')}
            </AppleButton>
          )}
          {row.state !== 'uninstalledForUser' && (
            <AppleButton
              variant="danger"
              disabled={lockedOrBusy}
              icon={<Trash2 size={14} />}
              onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'remove' }])}
            >
              {t(lang, 'Remove', 'Gỡ bỏ')}
            </AppleButton>
          )}
          {row.state === 'disabled' && (
            <AppleButton
              variant="primary"
              disabled={busy}
              icon={<Play size={14} />}
              onClick={() => onRequestDryRun([{ packageId: row.packageId, action: 'enable' }])}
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
            >
              {t(lang, 'Restore', 'Khôi phục')}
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
          </div>
        )}
      </div>

      {/* App Info */}
      <div className="mt-4 pt-4 border-t border-[var(--border)]">
        <h3 className="text-[13.5px] font-semibold text-[var(--text-primary)] mb-2">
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
                <KvRow label={t(lang, 'Installer', 'Nguồn cài')} value={details.installerPackage} />
              )}
              {details.lastUpdateTime && (
                <KvRow label={t(lang, 'Updated', 'Cập nhật')} value={details.lastUpdateTime} />
              )}

              {/* Permissions disclosure */}
              <div className="mt-2">
                <button
                  type="button"
                  onClick={() => setPermsOpen((v) => !v)}
                  className="inline-flex items-center gap-1 text-[13px] font-semibold text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
                >
                  {permsOpen ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
                  <span>
                    {t(lang, 'Permissions', 'Quyền truy cập')} ({details.grantedPermissions.length})
                  </span>
                </button>
                {permsOpen && (
                  <ul className="mt-1.5 pl-4 flex flex-col gap-1 text-[12px] text-[var(--text-muted)] break-all">
                    {details.grantedPermissions.length === 0 ? (
                      <li>{t(lang, 'None', 'Không có')}</li>
                    ) : (
                      details.grantedPermissions.map((p) => (
                        <li key={p}>{p.replace(/^android\.permission\./, '')}</li>
                      ))
                    )}
                  </ul>
                )}
              </div>
            </>
          ) : isInspecting ? (
            <div className="mt-1 flex items-center gap-2 text-[12.5px] text-[var(--text-muted)]">
              <Loader2 size={14} className="animate-spin text-[var(--accent)]" />
              <span>{t(lang, 'Loading info...', 'Đang tải thông tin...')}</span>
            </div>
          ) : null}
        </div>

        {/* Technical Details Disclosure */}
        <div className="mt-3">
          <button
            type="button"
            onClick={() => setTechOpen((v) => !v)}
            className="inline-flex items-center gap-1 text-[13px] font-semibold text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            {techOpen ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
            <span>{t(lang, 'Technical Details', 'Chi tiết kỹ thuật')}</span>
          </button>
          {techOpen && (
            <div className="mt-2 pl-4 flex flex-col gap-1.5 text-[12px]">
              <KvRow
                label={t(lang, 'Source', 'Nguồn')}
                value={lang === 'vi' ? row.sourceLabelVi : row.sourceLabelEn}
              />
              <KvRow label={t(lang, 'APK Path', 'Đường dẫn')} value={row.baseApkPath} mono />
              {row.summaryUrls.map((u) => (
                <p key={u} className="text-[11.5px] text-[var(--text-muted)] break-all">
                  {u}
                </p>
              ))}
              {row.state !== 'uninstalledForUser' && (
                <div className="mt-1.5">
                  <AppleButton
                    variant="secondary"
                    icon={<FolderOpen size={14} className="text-[var(--text-muted)]" />}
                    onClick={() => void handleExport(true)}
                  >
                    {t(lang, 'Export Split Folder...', 'Xuất thư mục Split...')}
                  </AppleButton>
                </div>
              )}
              {row.conflicts.map((c, idx) => (
                <p key={idx} className="text-[12px] text-[var(--warning)]">
                  {lang === 'vi' ? c.resolutionVi : c.resolutionEn}
                </p>
              ))}
            </div>
          )}
        </div>
      </div>
    </aside>
  );
}

function KvRow({ label, value, mono }: { label: string; value: string; mono?: boolean }) {
  return (
    <div className="flex flex-wrap items-baseline gap-1.5">
      <span className="font-semibold text-[var(--text-muted)] shrink-0">{label}:</span>
      <span
        className={`text-[var(--text-primary)] break-all ${mono ? 'font-mono text-[11.5px]' : ''}`}
      >
        {value}
      </span>
    </div>
  );
}
