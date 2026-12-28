import { useState } from 'react';
import { Bookmark, Check, FolderOpen, Save } from 'lucide-react';
import { desktopApi } from '../api/tauri';
import { t } from '../lib/i18n';
import { useAppStore } from '../store/useAppStore';
import type { ActionItemInput } from '../types/ipc';
import { AppleButton, AppleCard, FormRow } from '../components/AppleControls';

export function ProfilesPage({
  onRequestDryRun,
}: {
  onRequestDryRun: (items: ActionItemInput[]) => void;
}) {
  const lang = useAppStore((s) => s.lang);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const selectedPackages = useAppStore((s) => s.selectedPackages);
  const activeEval = useAppStore((s) => s.activeProfileEval);
  const setActiveEval = useAppStore((s) => s.setActiveProfileEval);
  const batchRunning = useAppStore((s) => s.batchProgress.running);
  const dryRunLoading = useAppStore((s) => s.dryRunLoading);
  const pushToast = useAppStore((s) => s.pushToast);

  const [name, setName] = useState('My App Cleanup');
  const [description, setDescription] = useState('');

  const hasDev = Boolean(activeDevice);
  const selectedIds = Object.keys(selectedPackages);

  const handleSave = async (onlySelected: boolean) => {
    try {
      const destPath = await desktopApi.saveProfileFile(
        onlySelected ? 'selected.appdock-profile.json' : 'device-cleanup.appdock-profile.json',
      );
      if (destPath) {
        await desktopApi.exportProfile({
          name: name.trim() || 'My App Cleanup',
          description: description.trim(),
          destPath,
          selectedOnly: onlySelected ? selectedIds : null,
        });
      }
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  const handleLoad = async () => {
    try {
      const path = await desktopApi.pickJsonFile('AppDock Profile');
      if (!path) return;
      const evaluation = await desktopApi.loadProfile(path);
      setActiveEval(evaluation);
      pushToast({
        level: 'info',
        en: `Profile '${evaluation.profileName}' ready: ${evaluation.readyCount} app(s) can be applied.`,
        vi: `Cấu hình '${evaluation.profileName}' sẵn sàng: ${evaluation.readyCount} ứng dụng có thể áp dụng.`,
      });
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  return (
    <div className="flex-1 min-w-0 h-full overflow-y-auto px-5 py-5">
      <div className="max-w-[840px] mx-auto flex flex-col gap-3.5 pb-6">
        <h1 className="text-[22px] font-semibold tracking-[-0.02em] text-[var(--text-primary)]">
          {t(lang, 'Profiles', 'Cấu hình')}
        </h1>
        <p className="text-[13.5px] text-[var(--text-muted)] -mt-2">
          {t(
            lang,
            'Save your disabled apps as a reusable profile. Every profile is checked for safety before applying to another phone.',
            'Lưu danh sách ứng dụng đã dọn thành cấu hình dùng lại. Mọi cấu hình đều được kiểm tra an toàn trước khi áp dụng sang máy khác.',
          )}
        </p>

        {!hasDev && (
          <div className="rounded-[10px] bg-[var(--bg-card)] border border-[var(--border)] px-3.5 py-2.5 text-[13.5px] text-[var(--text-muted)]">
            {t(
              lang,
              'Connect an Android phone to save or apply cleanup profiles.',
              'Hãy kết nối điện thoại Android để lưu hoặc áp dụng cấu hình dọn ứng dụng.',
            )}
          </div>
        )}

        {/* Save Profile Card */}
        <AppleCard>
          <h2 className="text-[15.5px] font-semibold text-[var(--text-primary)] mb-3">
            {t(lang, 'Save Profile', 'Lưu cấu hình')}
          </h2>

          <div className="flex flex-col gap-2.5">
            <FormRow label={t(lang, 'Name', 'Tên')} labelWidth={96}>
              <input
                type="text"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder={t(lang, 'Profile name', 'Tên cấu hình')}
                className="h-[34px] w-full max-w-[320px] px-3 rounded-[8px] bg-[var(--bg-card)] border border-[var(--border)] focus:border-[var(--accent)] text-[13.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
              />
            </FormRow>
            <FormRow label={t(lang, 'Note', 'Ghi chú')} labelWidth={96}>
              <input
                type="text"
                value={description}
                onChange={(e) => setDescription(e.target.value)}
                placeholder={t(lang, 'Optional description...', 'Mô tả ngắn (tùy chọn)...')}
                className="h-[34px] w-full max-w-[400px] px-3 rounded-[8px] bg-[var(--bg-card)] border border-[var(--border)] focus:border-[var(--accent)] text-[13.5px] text-[var(--text-primary)] placeholder:text-[var(--text-muted)] focus:outline-none"
              />
            </FormRow>
          </div>

          <div className="mt-4 flex flex-wrap items-center gap-2">
            <AppleButton
              variant="primary"
              disabled={!hasDev}
              icon={<Save size={14} />}
              onClick={() => void handleSave(false)}
            >
              {t(lang, 'Save Current Setup...', 'Lưu trạng thái hiện tại...')}
            </AppleButton>
            {selectedIds.length > 0 && (
              <AppleButton
                variant="secondary"
                disabled={!hasDev}
                icon={<Bookmark size={14} className="text-[var(--text-muted)]" />}
                onClick={() => void handleSave(true)}
              >
                {t(lang, 'Save Selected Apps', 'Lưu app đã chọn')} ({selectedIds.length})...
              </AppleButton>
            )}
          </div>
        </AppleCard>

        {/* Apply Saved Profile Card */}
        <AppleCard>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 className="text-[15.5px] font-semibold text-[var(--text-primary)]">
              {t(lang, 'Apply Saved Profile', 'Áp dụng cấu hình đã lưu')}
            </h2>
            <AppleButton
              variant="secondary"
              disabled={!hasDev}
              icon={<FolderOpen size={14} className="text-[var(--text-muted)]" />}
              onClick={() => void handleLoad()}
            >
              {t(lang, 'Choose File...', 'Chọn tệp...')}
            </AppleButton>
          </div>

          {activeEval ? (
            <div className="mt-3">
              <div className="text-[14.5px] font-semibold text-[var(--accent)]">
                {activeEval.profileName}
              </div>

              {activeEval.portabilityWarnings.length > 0 && (
                <div className="mt-2 rounded-[9px] bg-[var(--warning-soft)] border border-[color-mix(in_srgb,var(--warning)_40%,transparent)] p-3">
                  <div className="text-[13px] font-semibold text-[var(--warning)]">
                    {t(lang, 'Device Compatibility Notice', 'Lưu ý tương thích thiết bị')}
                  </div>
                  <ul className="mt-1 flex flex-col gap-0.5 text-[12.5px] text-[var(--text-primary)]">
                    {activeEval.portabilityWarnings.map((w, idx) => (
                      <li key={idx}>• {lang === 'vi' ? w.vi : w.en}</li>
                    ))}
                  </ul>
                </div>
              )}

              <div className="mt-2.5 text-[13.5px] text-[var(--text-muted)] tabular-nums">
                {t(lang, 'Ready to apply', 'Có thể áp dụng')}: {activeEval.readyCount} ·{' '}
                {t(lang, 'Already done', 'Đã khớp')}: {activeEval.alreadySatisfiedCount} ·{' '}
                {t(lang, 'Not on this device', 'Không có trên máy')}:{' '}
                {activeEval.notInstalledCount}
              </div>

              <div className="mt-3">
                <AppleButton
                  variant="primary"
                  disabled={activeEval.planItems.length === 0 || batchRunning || dryRunLoading}
                  icon={<Check size={14} />}
                  onClick={() => onRequestDryRun(activeEval.planItems)}
                >
                  {t(lang, 'Review Changes', 'Xem lại thay đổi')}
                </AppleButton>
              </div>
            </div>
          ) : (
            <p className="mt-2 text-[13.5px] text-[var(--text-muted)]">
              {t(
                lang,
                'Choose an .appdock-profile.json file to preview which apps match this phone.',
                'Chọn tệp .appdock-profile.json để xem trước các ứng dụng tương thích trên máy này.',
              )}
            </p>
          )}
        </AppleCard>
      </div>
    </div>
  );
}
