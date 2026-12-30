import { t } from '../../lib/i18n';
import { useAppStore } from '../../store/useAppStore';
import { AppleCard, AppleSwitch, FormRow, SegmentedControl } from '../../components/AppleControls';

export function GeneralSettingsSection() {
  const lang = useAppStore((s) => s.lang);
  const setLang = useAppStore((s) => s.setLang);
  const theme = useAppStore((s) => s.theme);
  const setTheme = useAppStore((s) => s.setTheme);
  const fontScale = useAppStore((s) => s.fontScale);
  const setFontScale = useAppStore((s) => s.setFontScale);
  const soundEnabled = useAppStore((s) => s.soundEnabled);
  const setSoundEnabled = useAppStore((s) => s.setSoundEnabled);
  const safetyMode = useAppStore((s) => s.safetyMode);
  const setSafetyMode = useAppStore((s) => s.setSafetyMode);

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
              <FormRow label={t(lang, 'Text Size', 'Cỡ chữ')}>
                <SegmentedControl
                  layoutId="settings-font-scale-pill"
                  ariaLabel={t(lang, 'Text Size', 'Cỡ chữ')}
                  value={fontScale}
                  onChange={setFontScale}
                  options={[
                    { value: 'normal', label: t(lang, 'Standard', 'Chuẩn') },
                    { value: 'comfortable', label: t(lang, 'Medium', 'Vừa lớn') },
                    { value: 'large', label: t(lang, 'Large', 'Lớn') },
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
            <div className="px-4 py-3">
              <AppleSwitch
                checked={soundEnabled}
                onChange={setSoundEnabled}
                label={t(lang, 'Feedback Sounds', 'Âm thanh phản hồi')}
                description={t(
                  lang,
                  'Play a subtle chime when a task completes or encounters an error (never on ordinary clicks).',
                  'Phát âm báo nhẹ khi tác vụ hoàn thành hoặc gặp lỗi (không phát tiếng khi bấm nút thường).',
                )}
              />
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
          </AppleCard>
        </div>
  );
}
