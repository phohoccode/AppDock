import {
  Layers,
  LayoutGrid,
  RotateCcw,
  Settings,
  ShieldAlert,
  ShieldCheck,
  Smartphone,
} from 'lucide-react';
import { motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import { t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import type { NavTab } from '../types/ipc';

export function Sidebar() {
  const lang = useAppStore((s) => s.lang);
  const activeTab = useAppStore((s) => s.activeTab);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const totalApps = useAppStore((s) => s.counts.total);
  const dynamic = useAppStore((s) => s.dynamicProtections);
  const reduced = useAppStore((s) => s.reducedEffects);

  const items: Array<{ id: NavTab; icon: typeof LayoutGrid; label: string; shortcut: string }> = [
    { id: 'apps', icon: LayoutGrid, label: t(lang, 'Apps', 'Ứng dụng'), shortcut: 'Ctrl+1' },
    { id: 'recovery', icon: RotateCcw, label: t(lang, 'Recovery', 'Khôi phục'), shortcut: 'Ctrl+2' },
    { id: 'profiles', icon: Layers, label: t(lang, 'Profiles', 'Cấu hình'), shortcut: 'Ctrl+3' },
    { id: 'settings', icon: Settings, label: t(lang, 'Settings', 'Cài đặt'), shortcut: 'Ctrl+4' },
  ];

  const handleNav = (id: NavTab) => {
    setActiveTab(id);
    if (id === 'recovery') {
      void desktopApi.refreshHistory();
    }
  };

  return (
    <aside className="w-[184px] lg:w-[208px] shrink-0 h-full flex flex-col justify-between px-3 py-4 bg-[var(--bg-sidebar)] border-r border-[var(--border)] select-none">
      <div>
        <div className="px-2.5 mb-4 flex items-center gap-2.5">
          <div className="w-6 h-6 rounded-[6px] bg-gradient-to-b from-[#1e90ff] to-[#0066d6] inline-flex items-center justify-center shadow-[0_1px_3px_rgba(0,113,227,0.35),inset_0_1px_0_rgba(255,255,255,0.35)]">
            <LayoutGrid size={13} strokeWidth={2.2} className="text-white" />
          </div>
          <span className="type-title-2 text-[var(--text-primary)]">AppDock</span>
        </div>

        <nav aria-label="Main navigation" className="flex flex-col gap-1">
          {items.map((item) => {
            const Icon = item.icon;
            const selected = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                aria-current={selected ? 'page' : undefined}
                aria-keyshortcuts={item.shortcut.replace('Ctrl', 'Control')}
                title={`${item.label} (${item.shortcut})`}
                onClick={() => handleNav(item.id)}
                className={`relative h-[38px] w-full px-3 rounded-[var(--radius-inner)] flex items-center gap-2.5 text-[14px] font-semibold cursor-pointer transition-colors ${
                  selected
                    ? 'text-[var(--accent)]'
                    : 'text-[var(--text-primary)] hover:bg-[var(--bg-control)]/70'
                }`}
              >
                {selected && (
                  <motion.span
                    layoutId={reduced ? undefined : 'sidebar-active-pill'}
                    transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
                    className="absolute inset-0 rounded-[var(--radius-inner)] bg-[var(--accent-soft)] shadow-[inset_0_0_0_0.5px_color-mix(in_srgb,var(--accent)_22%,transparent)]"
                  />
                )}
                <Icon
                  size={15}
                  strokeWidth={1.9}
                  className={`relative z-10 shrink-0 ${
                    selected ? 'text-[var(--accent)]' : 'text-[var(--text-muted)]'
                  }`}
                />
                <span className="relative z-10 leading-none">{item.label}</span>
              </button>
            );
          })}
        </nav>
      </div>

      {/* Calm Footer Status */}
      <div className="pt-3 border-t border-[var(--border)] px-2 flex flex-col gap-2">
        <div className="flex items-center gap-2 type-footnote font-semibold text-[var(--text-muted)] tabular-nums">
          <Smartphone
            size={14}
            strokeWidth={1.9}
            className={activeDevice ? 'text-[var(--accent)] shrink-0' : 'text-[var(--text-muted)] shrink-0'}
          />
          <span className="truncate leading-none">
            {activeDevice
              ? `${totalApps} ${t(lang, 'apps ready', 'ứng dụng')}`
              : t(lang, 'Waiting for device', 'Chờ thiết bị')}
          </span>
        </div>

        <div
          className="flex items-center gap-2 type-footnote font-semibold"
          title={
            dynamic?.allMandatoryVerified
              ? t(
                  lang,
                  'System Safety Engine is actively protecting critical launcher, keyboard, and WebView components.',
                  'Lớp bảo vệ lõi đang tự động khóa trình khởi chạy, bàn phím và WebView quan trọng.',
                )
              : t(
                  lang,
                  'Protection is in strict mode until device checks complete.',
                  'Đang bật chế độ bảo vệ nghiêm ngặt cho tới khi kiểm tra xong.',
                )
          }
        >
          {dynamic?.allMandatoryVerified ? (
            <>
              <ShieldCheck size={14} strokeWidth={2} className="text-[var(--success)] shrink-0" />
              <span className="text-[var(--success)] leading-none truncate">
                {t(lang, 'Protection Active', 'Đang bảo vệ')}
              </span>
            </>
          ) : (
            <>
              <ShieldAlert size={14} strokeWidth={2} className="text-[var(--warning)] shrink-0" />
              <span className="text-[var(--warning)] leading-none truncate">
                {t(lang, 'Strict Safety', 'Bảo vệ nghiêm ngặt')}
              </span>
            </>
          )}
        </div>
      </div>
    </aside>
  );
}
