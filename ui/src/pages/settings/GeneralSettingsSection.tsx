import { ChevronRight, History } from 'lucide-react';
import { desktopApi } from '../../api/tauri';
import { t } from '../../lib/i18n';
import { useAppStore } from '../../store/useAppStore';
import { AppleCard, FormRow, SegmentedControl } from '../../components/AppleControls';

export function GeneralSettingsSection() {
  const lang = useAppStore((s) => s.lang);
  const setLang = useAppStore((s) => s.setLang);
  const theme = useAppStore((s) => s.theme);
  const setTheme = useAppStore((s) => s.setTheme);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const setSafetyMode = useAppStore((s) => s.setSafetyMode);
  const setActiveUtilitySheet = useAppStore((s) => s.setActiveUtilitySheet);

  return (
        <div>
          <h2 className="type-section-label px-1 mb-1.5">
            {t(lang, 'General & Safety', 'Chung & An toàn')}
          </h2>
          <AppleCard padded={false} className="divide-y divide-[var(--hairline)]">
            <div className="px-4 py-3">
              <FormRow label={t(lang, 'Appearance', 'Chủ đề')}>
                <SegmentedControl
                  layoutId="settings-theme-pill"
                  ariaLabel={t(lang, 'Appearance', 'Chủ đề')}
                  value={theme}
                  onChange={setTheme}
                  options={[
                    { value: 'system', label: t(lang, 'System', 'Hệ thống') },
                    { value: 'light', label: t(lang, 'Light', 'Sáng') },
                    { value: 'dark', label: t(lang, 'Dark', 'Tối') },
                  ]}
                />
              </FormRow>
            </div>
            <div className="px-4 py-3">
              <FormRow label={t(lang, 'Language', 'Ngôn ngữ')}>
                <SegmentedControl
                  layoutId="settings-lang-pill"
                  ariaLabel={t(lang, 'Language', 'Ngôn ngữ')}
                  value={lang}
                  onChange={setLang}
                  options={[
                    { value: 'en', label: 'English' },
                    { value: 'vi', label: 'Tiếng Việt' },
                  ]}
                />
              </FormRow>
            </div>
            <div className="px-4 py-3 flex flex-col gap-1.5">
              <FormRow label={t(lang, 'Protection Mode', 'Chế độ bảo vệ')}>
                <SegmentedControl
                  layoutId="settings-safety-pill"
                  value={safetyMode}
                  onChange={setSafetyMode}
                  options={[
                    { value: 'safe', label: t(lang, 'Safe Mode', 'An toàn') },
                    { value: 'expert', label: t(lang, 'Expert Mode', 'Chuyên gia') },
                  ]}
                />
              </FormRow>
              <p className="type-footnote text-[var(--text-muted)] leading-relaxed">
                {t(
                  lang,
                  'Safe Mode disables system apps so they can be re-enabled anytime. Expert Mode allows uninstalling non-essential system apps. Critical components always stay locked.',
                  'Chế độ An toàn chỉ tắt ứng dụng hệ thống để dễ bật lại. Chế độ Chuyên gia cho phép gỡ app hệ thống không thiết yếu. Thành phần lõi luôn bị khóa.',
                )}
              </p>
            </div>
            <button
              type="button"
              onClick={() => {
                setActiveUtilitySheet('recovery');
                void desktopApi.refreshHistory();
              }}
              className="w-full px-4 py-3 flex items-center justify-between gap-3 text-left hover:bg-[var(--bg-row-hover)] transition-colors cursor-pointer"
            >
              <div className="flex items-center gap-2.5 min-w-0">
                <History size={15} className="text-[var(--text-muted)] shrink-0" />
                <div className="min-w-0">
                  <div className="type-body font-medium text-[var(--text-primary)]">
                    {t(lang, 'Recovery & Undo', 'Khôi phục & Hoàn tác')}
                  </div>
                  <div className="type-footnote text-[var(--text-muted)] truncate">
                    {t(
                      lang,
                      'Restore removed system apps or undo recent operations.',
                      'Khôi phục ứng dụng hệ thống đã gỡ hoặc hoàn tác các thao tác gần đây.',
                    )}
                  </div>
                </div>
              </div>
              <ChevronRight size={15} className="text-[var(--text-muted)] shrink-0" />
            </button>
          </AppleCard>
        </div>
  );
}
