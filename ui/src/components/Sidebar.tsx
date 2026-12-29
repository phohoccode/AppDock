import {
  Activity,
  History,
  LayoutGrid,
  Moon,
  Settings,
  Sun,
} from 'lucide-react';
import { desktopApi } from '../api/tauri';
import { t } from '../lib/i18n';
import { useAppStore } from '../store/useAppStore';
import type { NavTab } from '../types/ipc';

/**
 * Concept C — Ultra-Compact Far-Left Native Icon Rail (52px fixed).
 * Maximizes horizontal screen space while keeping primary destinations,
 * Recovery & Undo, and Light/Dark switch 1 click away.
 */
export function Sidebar() {
  const lang = useAppStore((s) => s.lang);
  const theme = useAppStore((s) => s.theme);
  const setTheme = useAppStore((s) => s.setTheme);
  const activeTab = useAppStore((s) => s.activeTab);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const activeUtilitySheet = useAppStore((s) => s.activeUtilitySheet);
  const setActiveUtilitySheet = useAppStore((s) => s.setActiveUtilitySheet);
  const unresolvedJournalCount = useAppStore((s) => s.unresolvedJournalCount);
  const collapsed = useAppStore((s) => s.sidebarCollapsed);

  const navItems: Array<{ id: NavTab; icon: typeof LayoutGrid; label: string; shortcut: string }> = [
    { id: 'apps', icon: LayoutGrid, label: t(lang, 'Apps', 'Ứng dụng'), shortcut: 'Ctrl+1' },
    { id: 'system', icon: Activity, label: t(lang, 'System', 'Hệ thống'), shortcut: 'Ctrl+2' },
    { id: 'settings', icon: Settings, label: t(lang, 'Settings', 'Cài đặt'), shortcut: 'Ctrl+3' },
  ];

  const isDarkNow =
    theme === 'dark' ||
    (theme === 'system' &&
      typeof document !== 'undefined' &&
      document.documentElement.classList.contains('dark'));

  const recoveryActive = activeUtilitySheet === 'recovery';

  return (
    <aside
      data-collapsed={collapsed ? 'true' : 'false'}
      aria-label={t(lang, 'Sidebar', 'Thanh điều hướng')}
      className="w-[52px] shrink-0 h-full bg-[var(--bg-shell)] border-r border-[var(--border)] py-2.5 flex flex-col items-center justify-between select-none"
    >
      <div className="flex flex-col items-center gap-1.5">
        <nav aria-label="Main navigation" className="flex flex-col items-center gap-1.5">
          {navItems.map((item) => {
            const Icon = item.icon;
            const selected = activeTab === item.id && !recoveryActive;
            return (
              <button
                key={item.id}
                type="button"
                aria-current={selected ? 'page' : undefined}
                aria-label={item.label}
                aria-keyshortcuts={item.shortcut.replace('Ctrl', 'Control')}
                title={`${item.label} (${item.shortcut})`}
                onClick={() => {
                  setActiveUtilitySheet(null);
                  setActiveTab(item.id);
                }}
                className={`relative w-[38px] h-[38px] rounded-full flex items-center justify-center cursor-pointer transition-colors duration-100 ${
                  selected
                    ? 'bg-[var(--accent-soft)] text-[var(--accent-text)]'
                    : 'text-[var(--text-secondary)] hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)]'
                }`}
              >
                <Icon size={18} strokeWidth={selected ? 2 : 1.75} />
              </button>
            );
          })}
        </nav>

        <div className="w-6 border-t border-[var(--hairline)] my-1" />

        {/* Recovery & Undo Quick Utility Trigger */}
        <button
          type="button"
          aria-label={t(lang, 'Recovery & Undo', 'Khôi phục & Hoàn tác')}
          aria-keyshortcuts="Control+H"
          title={t(lang, 'Recovery & Undo (Ctrl+H)', 'Khôi phục & Hoàn tác (Ctrl+H)')}
          onClick={() => {
            setActiveUtilitySheet(recoveryActive ? null : 'recovery');
            if (!recoveryActive) void desktopApi.refreshHistory();
          }}
          className={`relative w-[38px] h-[38px] rounded-full flex items-center justify-center cursor-pointer transition-colors duration-100 ${
            recoveryActive
              ? 'bg-[var(--accent-soft)] text-[var(--accent-text)]'
              : 'text-[var(--text-secondary)] hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)]'
          }`}
        >
          <History size={17.5} strokeWidth={recoveryActive ? 2 : 1.75} />
          {unresolvedJournalCount > 0 && (
            <span
              aria-hidden="true"
              className="absolute top-1.5 right-1.5 w-[7px] h-[7px] rounded-full bg-[var(--warning)]"
            />
          )}
        </button>
      </div>

      {/* Bottom: Theme Quick Switch */}
      <div className="flex flex-col items-center gap-1.5">
        <button
          type="button"
          aria-label={
            isDarkNow
              ? t(lang, 'Switch to Light Mode', 'Chuyển sang giao diện Sáng')
              : t(lang, 'Switch to Dark Mode', 'Chuyển sang giao diện Tối')
          }
          title={
            isDarkNow
              ? t(lang, 'Switch to Light Mode', 'Chuyển sang giao diện Sáng')
              : t(lang, 'Switch to Dark Mode', 'Chuyển sang giao diện Tối')
          }
          onClick={() => setTheme(isDarkNow ? 'light' : 'dark')}
          className="w-[36px] h-[36px] rounded-full text-[var(--text-secondary)] hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)] flex items-center justify-center cursor-pointer transition-colors"
        >
          {isDarkNow ? <Sun size={16} /> : <Moon size={16} />}
        </button>
      </div>
    </aside>
  );
}
