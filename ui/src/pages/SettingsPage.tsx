import { Database, RefreshCw, Sliders, Wifi } from 'lucide-react';
import { motion } from 'motion/react';
import { t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_GENTLE } from '../lib/motion';
import { useAppStore, type SettingsSectionId } from '../store/useAppStore';
import { CatalogSettingsSection } from './settings/CatalogSettingsSection';
import { DiagnosticsSettingsSection } from './settings/DiagnosticsSettingsSection';
import { GeneralSettingsSection } from './settings/GeneralSettingsSection';
import { WirelessSettingsSection } from './settings/WirelessSettingsSection';

export function SettingsPage() {
  const lang = useAppStore((s) => s.lang);
  const reduced = useAppStore((s) => s.reducedEffects);
  const settingsSection = useAppStore((s) => s.settingsSection);
  const setSettingsSection = useAppStore((s) => s.setSettingsSection);

  const sections: Array<{
    id: SettingsSectionId;
    label: string;
    icon: typeof Sliders;
  }> = [
    { id: 'general', label: t(lang, 'General & Safety', 'Chung & An toàn'), icon: Sliders },
    { id: 'wireless', label: t(lang, 'Wireless & QR', 'Kết nối Wi-Fi & QR'), icon: Wifi },
    { id: 'catalog', label: t(lang, 'App Descriptions', 'Kho mô tả ứng dụng'), icon: Database },
    { id: 'diagnostics', label: t(lang, 'Software Updates', 'Cập nhật phần mềm'), icon: RefreshCw },
  ];

  return (
    <div className="flex-1 min-w-0 h-full flex overflow-hidden bg-[var(--bg-canvas)]">
      <aside
        aria-label={t(lang, 'Settings categories', 'Danh mục cài đặt')}
        className="w-[206px] shrink-0 h-full bg-[var(--bg-surface)] border-r border-[var(--border)] p-2.5 flex flex-col gap-0.5 select-none overflow-y-auto"
      >
        <div className="px-2 pb-1.5 text-[11px] font-semibold uppercase tracking-[0.05em] text-[var(--text-muted)]">
          {t(lang, 'Settings', 'Cài đặt')}
        </div>
        {sections.map((sec) => {
          const Icon = sec.icon;
          const active = settingsSection === sec.id;
          return (
            <button
              key={sec.id}
              type="button"
              aria-current={active ? 'page' : undefined}
              onClick={() => setSettingsSection(sec.id)}
              className={`h-[34px] px-3 rounded-full flex items-center gap-2 text-[13px] cursor-pointer transition-colors duration-100 ${
                active
                  ? 'bg-[var(--accent-soft)] text-[var(--accent-text)] font-semibold'
                  : 'text-[var(--text-secondary)] font-medium hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)]'
              }`}
            >
              <Icon size={14} className="shrink-0" />
              <span className="truncate">{sec.label}</span>
            </button>
          );
        })}
      </aside>

      <div className="flex-1 min-w-0 h-full overflow-hidden px-6 py-5 bg-[var(--bg-canvas)] flex flex-col">
        <div className="w-full max-w-[820px] mx-auto flex-1 min-h-0 flex flex-col gap-4 overflow-hidden">
          <div className="shrink-0 pb-3 border-b border-[var(--border)]">
            <h1 className="type-title-1 text-[var(--text-primary)]">
              {t(lang, 'Settings', 'Cài đặt')}
            </h1>
          </div>

          <div className="flex-1 min-h-0 overflow-y-auto pb-4">
            <motion.div
              key={settingsSection}
              initial={reduced ? false : { opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              transition={reduced ? INSTANT_TRANSITION : SPRING_GENTLE}
            >
              {settingsSection === 'general' && <GeneralSettingsSection />}
              {settingsSection === 'wireless' && <WirelessSettingsSection />}
              {settingsSection === 'catalog' && <CatalogSettingsSection />}
              {settingsSection === 'diagnostics' && <DiagnosticsSettingsSection />}
            </motion.div>
          </div>
        </div>
      </div>
    </div>
  );
}
