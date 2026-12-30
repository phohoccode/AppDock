import { useMemo, useRef, useState } from 'react';
import { Ban, Download, Loader2, MoreHorizontal, Play, Trash2 } from 'lucide-react';
import { desktopApi } from '../../api/tauri';
import { t, UAD_NG_NOTICE_EN, UAD_NG_NOTICE_VI } from '../../lib/i18n';
import { useAppStore } from '../../store/useAppStore';
import {
  AppleButton,
  AppleCard,
  AppleCheckbox,
  AppleIconButton,
  AppleProgressBar,
  AppleSwitch,
  PillBadge,
} from '../../components/AppleControls';
import { ContextMenu, type ContextMenuItem } from '../../components/ContextMenu';

export function CatalogSettingsSection() {
  const lang = useAppStore((s) => s.lang);
  const coverage = useAppStore((s) => s.coverage);
  const catalogs = useAppStore((s) => s.installedCatalogs);
  const catalogUpdating = useAppStore((s) => s.catalogUpdating);
  const includeCommunitySafeToClean = useAppStore((s) => s.includeCommunitySafeToClean);
  const setIncludeCommunitySafeToClean = useAppStore((s) => s.setIncludeCommunitySafeToClean);

  const [gplAck, setGplAck] = useState(false);
  const [catalogMenuPos, setCatalogMenuPos] = useState<{ x: number; y: number } | null>(null);
  const catalogMoreBtnRef = useRef<HTMLButtonElement>(null);

  const externalCatalog = catalogs.find((c) => c.kind === 'externalUadNg') ?? null;
  const hasExternal = Boolean(externalCatalog);

  const externalCatalogMenuItems: ContextMenuItem[] = useMemo(() => {
    if (!externalCatalog) return [];
    return [
      externalCatalog.enabled
        ? {
            id: 'cat-disable',
            label: t(lang, 'Disable Temporarily', 'Tạm tắt từ điển này'),
            icon: <Ban size={14} className="text-[var(--text-muted)]" />,
            onSelect: () => void desktopApi.setExternalCatalogEnabled(false),
          }
        : {
            id: 'cat-enable',
            label: t(lang, 'Enable Dictionary', 'Bật lại từ điển này'),
            icon: <Play size={14} className="text-[var(--text-muted)]" />,
            onSelect: () => void desktopApi.setExternalCatalogEnabled(true),
          },
      {
        id: 'cat-remove',
        label: t(lang, 'Remove Community Dictionary', 'Xóa từ điển cộng đồng'),
        icon: <Trash2 size={14} />,
        danger: true,
        dividerBefore: true,
        onSelect: () => void desktopApi.removeExternalCatalog(),
      },
    ];
  }, [externalCatalog, lang]);

  const openCatalogMoreMenu = () => {
    const r = catalogMoreBtnRef.current?.getBoundingClientRect();
    if (!r) return;
    setCatalogMenuPos({ x: r.right - 238, y: r.bottom + 6 });
  };

  return (
    <>
        <div>
          <div className="flex items-center justify-between px-1 mb-1.5">
            <h2 className="type-section-label">
              {t(lang, 'App Descriptions & Safety Guide', 'Thông tin & mô tả ứng dụng')}
            </h2>
            {catalogUpdating && (
              <span className="inline-flex items-center gap-1.5 text-[13px] font-semibold text-[var(--accent)]">
                <Loader2 size={13} className="animate-spin" />
                {t(lang, 'Updating', 'Đang cập nhật')}
              </span>
            )}
          </div>

          <AppleCard padded={false} className="divide-y divide-[var(--border)]">
            <div className="px-4 py-3 flex flex-col gap-2.5">
              <p className="type-footnote text-[var(--text-muted)] leading-relaxed">
                {t(
                  lang,
                  'Explains what each app does and marks which ones are safe to disable or protected. Reference only — never disables or removes apps automatically.',
                  'Giải thích từng ứng dụng làm gì và gắn nhãn an toàn (Nên dọn, Cẩn thận, Được bảo vệ) trong danh sách Ứng dụng. Chỉ để tra cứu — không bao giờ tự tắt hay gỡ app.',
                )}
              </p>

              {coverage.totalPackages > 0 && (
                <div>
                  <div className="flex items-center justify-between gap-2 text-[13.5px] font-medium text-[var(--text-primary)] tabular-nums">
                    <span>
                      {t(lang, 'Apps described on this phone', 'Ứng dụng đã có mô tả trên máy này')}
                    </span>
                    <span className="text-[var(--text-muted)]">
                      {coverage.classifiedPackages} / {coverage.totalPackages} (
                      {coverage.classifiedPercent.toFixed(1)}%)
                    </span>
                  </div>
                  <AppleProgressBar percent={coverage.classifiedPercent} height={4} className="mt-1.5" />
                </div>
              )}
            </div>

            {catalogs.map((cat) => {
              const isCleanRoom = cat.kind === 'cleanRoom';
              const title = isCleanRoom
                ? t(lang, 'AppDock Built-in Guide', 'Mô tả tích hợp sẵn (AppDock)')
                : t(lang, 'Community Guide (UAD-NG)', 'Mô tả từ cộng đồng (UAD-NG)');
              const subtitle = isCleanRoom
                ? `${t(lang, 'Built-in', 'Tích hợp sẵn')} · ${cat.license} · ${cat.entryCount.toLocaleString()} ${t(lang, 'apps', 'ứng dụng')}`
                : `${t(lang, 'Community pack', 'Gói cộng đồng')} · ${cat.license} · ${cat.entryCount.toLocaleString()} ${t(lang, 'apps', 'ứng dụng')}`;

              return (
                <div
                  key={cat.kind}
                  className="px-4 py-3 flex flex-wrap items-center justify-between gap-3"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="type-body font-medium text-[var(--text-primary)]">
                        {title}
                      </span>
                      {!cat.enabled && (
                        <PillBadge label={t(lang, 'Off', 'Đang tắt')} tone="neutral" />
                      )}
                    </div>
                    <div className="type-footnote text-[var(--text-muted)] tabular-nums mt-0.5">
                      {subtitle}
                    </div>
                  </div>

                  {isCleanRoom ? (
                    <span className="type-footnote font-medium text-[var(--text-muted)] shrink-0">
                      {t(lang, 'Always On', 'Luôn bật')}
                    </span>
                  ) : (
                    <div className="flex items-center gap-1.5 shrink-0">
                      <AppleButton
                        variant="secondary"
                        loading={catalogUpdating}
                        icon={<Download size={15} className="text-[var(--text-muted)]" />}
                        onClick={() => void desktopApi.downloadUadCatalog(true)}
                      >
                        {catalogUpdating
                          ? t(lang, 'Updating', 'Đang cập nhật')
                          : t(lang, 'Update', 'Cập nhật')}
                      </AppleButton>
                      <AppleIconButton
                        ref={catalogMoreBtnRef}
                        active={Boolean(catalogMenuPos)}
                        aria-haspopup="menu"
                        aria-expanded={Boolean(catalogMenuPos)}
                        aria-label={t(
                          lang,
                          'Community dictionary options',
                          'Tùy chọn từ điển cộng đồng',
                        )}
                        title={t(lang, 'Disable or Remove', 'Tạm tắt hoặc Xóa')}
                        onClick={openCatalogMoreMenu}
                      >
                        <MoreHorizontal size={16} />
                      </AppleIconButton>
                    </div>
                  )}
                </div>
              );
            })}

            {hasExternal && (
              <div className="px-4 py-3">
                <AppleSwitch
                  checked={includeCommunitySafeToClean}
                  onChange={setIncludeCommunitySafeToClean}
                  label={t(
                    lang,
                    'Include Community Tips in Safe to Clean',
                    'Gộp gợi ý cộng đồng vào mục Nên dọn',
                  )}
                  description={t(
                    lang,
                    'By default, Safe to Clean only lists verified preinstalled clutter checked by AppDock. Community suggestions stay labeled Community Tip until you turn this on.',
                    'Mặc định mục Nên dọn chỉ hiện ứng dụng cài sẵn ít dùng đã được AppDock kiểm chứng. Gợi ý thêm từ cộng đồng UAD-NG sẽ hiển thị riêng trừ khi bạn bật tùy chọn này.',
                  )}
                />
              </div>
            )}

            {!hasExternal && (
              <div className="px-4 py-3 flex flex-col gap-2">
                <div className="type-body font-medium text-[var(--text-primary)]">
                  {t(
                    lang,
                    'Add Community Dictionary (UAD-NG)',
                    'Tải thêm Từ điển cộng đồng (UAD-NG)',
                  )}
                </div>
                <p className="type-footnote text-[var(--text-muted)] leading-relaxed">
                  {lang === 'vi' ? UAD_NG_NOTICE_VI : UAD_NG_NOTICE_EN}
                </p>
                <AppleCheckbox
                  align="start"
                  checked={gplAck}
                  onChange={setGplAck}
                  className="text-[13.5px] text-[var(--text-primary)]"
                  label={t(
                    lang,
                    'I accept the GPL-3.0 license and consent to load UAD-NG data locally',
                    'Tôi đồng ý giấy phép GPL-3.0 để tải từ điển UAD-NG về máy',
                  )}
                />
                <div className="pt-0.5">
                  <AppleButton
                    variant="primary"
                    disabled={!gplAck || catalogUpdating}
                    icon={<Download size={15} />}
                    onClick={() => void desktopApi.downloadUadCatalog(true)}
                  >
                    {t(lang, 'Download Latest', 'Tải bản mới nhất')}
                  </AppleButton>
                </div>
              </div>
            )}
          </AppleCard>
        </div>

      <ContextMenu
        open={Boolean(catalogMenuPos && externalCatalog)}
        x={catalogMenuPos?.x ?? 0}
        y={catalogMenuPos?.y ?? 0}
        ariaLabel={t(lang, 'Community dictionary options', 'Tùy chọn từ điển cộng đồng')}
        items={externalCatalogMenuItems}
        onClose={() => setCatalogMenuPos(null)}
      />
    </>
  );
}
