import {
  Cpu,
  LayoutGrid,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
  ShieldAlert,
  ShieldCheck,
  Smartphone,
} from 'lucide-react';
import { motion } from 'motion/react';
import { t } from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import type { NavTab } from '../types/ipc';
import { AppleIconButton } from './AppleControls';

export function Sidebar() {
  const lang = useAppStore((s) => s.lang);
  const activeTab = useAppStore((s) => s.activeTab);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const activeDevice = useAppStore((s) => s.activeDevice);
  const totalApps = useAppStore((s) => s.counts.total);
  const dynamic = useAppStore((s) => s.dynamicProtections);
  const reduced = useAppStore((s) => s.reducedEffects);
  const collapsed = useAppStore((s) => s.sidebarCollapsed);
  const setCollapsed = useAppStore((s) => s.setSidebarCollapsed);

  const items: Array<{ id: NavTab; icon: typeof LayoutGrid; label: string; shortcut: string }> = [
    { id: 'apps', icon: LayoutGrid, label: t(lang, 'Apps', 'Ứng dụng'), shortcut: 'Ctrl+1' },
    { id: 'system', icon: Cpu, label: t(lang, 'System', 'Hệ thống'), shortcut: 'Ctrl+2' },
    { id: 'settings', icon: Settings, label: t(lang, 'Settings', 'Cài đặt'), shortcut: 'Ctrl+3' },
  ];

  const deviceStatusTitle = activeDevice
    ? `${totalApps} ${t(lang, 'apps ready', 'ứng dụng')}`
    : t(lang, 'Waiting for device', 'Chờ thiết bị');

  const safetyTitle = dynamic?.allMandatoryVerified
    ? t(
        lang,
        'Protection Active — Home screen, keyboard, and essential system apps are locked.',
        'Đang bảo vệ — Màn hình chính, bàn phím và các ứng dụng quan trọng luôn được khóa.',
      )
    : t(
        lang,
        'Strict protection is active until device checks complete.',
        'Đang bật bảo vệ nghiêm ngặt cho tới khi kiểm tra máy xong.',
      );

  return (
    <aside
      data-collapsed={collapsed ? 'true' : 'false'}
      aria-label={t(lang, 'Sidebar', 'Thanh điều hướng')}
      className={`${
        collapsed ? 'w-[54px] px-1.5' : 'w-[184px] px-2.5'
      } shrink-0 h-full flex flex-col justify-between py-3 bg-[var(--bg-sidebar)] border-r border-[var(--border)] select-none transition-[width] duration-150 ease-out`}
    >
      <div>
        {/* Brand + Collapse Toggle */}
        <div
          className={`mb-3.5 flex items-center ${
            collapsed ? 'flex-col gap-2 justify-center' : 'justify-between px-1.5'
          }`}
        >
          <div className="flex items-center gap-2 min-w-0">
            <div className="w-[24px] h-[24px] rounded-[6px] bg-[var(--accent)] inline-flex items-center justify-center shrink-0">
              <svg
                width="15"
                height="15"
                viewBox="0 0 24 24"
                fill="none"
                aria-hidden="true"
              >
                <rect x="3" y="3" width="7.5" height="7.5" rx="2" fill="white" />
                <path
                  d="M17.25 3L21 4.4V8.2C21 10.6 19.35 12.2 17.25 13C15.15 12.2 13.5 10.6 13.5 8.2V4.4L17.25 3Z"
                  fill="white"
                />
                <path
                  d="M15.7 7.9L16.85 9.05L19.05 6.85"
                  stroke="var(--accent)"
                  strokeWidth="1.7"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                />
                <rect x="3" y="12.5" width="7.5" height="7.5" rx="2" fill="white" />
                <rect x="13.5" y="12.5" width="7.5" height="7.5" rx="2" fill="white" />
                <rect x="3.5" y="21.2" width="17" height="2" rx="1" fill="white" />
              </svg>
            </div>
            {!collapsed && (
              <span className="text-[15px] font-semibold tracking-[-0.015em] text-[var(--text-primary)] truncate">
                AppDock
              </span>
            )}
          </div>

          <AppleIconButton
            size="sm"
            aria-label={
              collapsed
                ? t(lang, 'Expand sidebar', 'Mở rộng thanh bên')
                : t(lang, 'Collapse sidebar', 'Thu gọn thanh bên')
            }
            aria-expanded={!collapsed}
            aria-keyshortcuts="Control+\\"
            title={
              collapsed
                ? t(lang, 'Expand sidebar (Ctrl+\\)', 'Mở rộng thanh bên (Ctrl+\\)')
                : t(lang, 'Collapse sidebar (Ctrl+\\)', 'Thu gọn thanh bên (Ctrl+\\)')
            }
            onClick={() => setCollapsed(!collapsed)}
          >
            {collapsed ? <PanelLeftOpen size={14} /> : <PanelLeftClose size={14} />}
          </AppleIconButton>
        </div>

        <nav aria-label="Main navigation" className="flex flex-col gap-0.5">
          {items.map((item) => {
            const Icon = item.icon;
            const selected = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                aria-current={selected ? 'page' : undefined}
                aria-label={item.label}
                aria-keyshortcuts={item.shortcut.replace('Ctrl', 'Control')}
                title={`${item.label} (${item.shortcut})`}
                onClick={() => setActiveTab(item.id)}
                className={`relative h-[32px] w-full ${
                  collapsed ? 'px-0 justify-center' : 'px-2.5 gap-2.5'
                } rounded-[var(--radius-control)] flex items-center text-[13px] font-medium cursor-pointer transition-colors ${
                  selected
                    ? 'text-[var(--accent)] font-semibold'
                    : 'text-[var(--text-primary)] hover:bg-[var(--bg-control)]/70'
                }`}
              >
                {selected && (
                  <motion.span
                    layoutId={reduced ? undefined : 'sidebar-active-pill'}
                    transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
                    className="absolute inset-0 rounded-[var(--radius-control)] bg-[var(--accent-soft)]"
                  />
                )}
                <Icon
                  size={15}
                  strokeWidth={1.9}
                  className={`relative z-10 shrink-0 ${
                    selected ? 'text-[var(--accent)]' : 'text-[var(--text-muted)]'
                  }`}
                />
                {!collapsed && (
                  <span className="relative z-10 leading-[1.3] truncate">{item.label}</span>
                )}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Calm Footer Status */}
      <div
        className={`pt-2.5 border-t border-[var(--border)] flex flex-col gap-1.5 ${
          collapsed ? 'items-center px-0' : 'px-1.5'
        }`}
      >
        <div
          title={deviceStatusTitle}
          className="flex items-center gap-2 type-footnote font-medium text-[var(--text-muted)] tabular-nums"
        >
          <Smartphone
            size={14}
            strokeWidth={1.9}
            className={
              activeDevice ? 'text-[var(--accent)] shrink-0' : 'text-[var(--text-muted)] shrink-0'
            }
          />
          {!collapsed && <span className="truncate leading-[1.35]">{deviceStatusTitle}</span>}
        </div>

        <div className="flex items-center gap-2 type-footnote font-medium" title={safetyTitle}>
          {dynamic?.allMandatoryVerified ? (
            <>
              <ShieldCheck size={14} strokeWidth={2} className="text-[var(--success)] shrink-0" />
              {!collapsed && (
                <span className="text-[var(--success)] leading-[1.35] truncate">
                  {t(lang, 'Protection Active', 'Đang bảo vệ')}
                </span>
              )}
            </>
          ) : (
            <>
              <ShieldAlert size={14} strokeWidth={2} className="text-[var(--warning)] shrink-0" />
              {!collapsed && (
                <span className="text-[var(--warning)] leading-[1.35] truncate">
                  {t(lang, 'Strict Safety', 'Bảo vệ nghiêm ngặt')}
                </span>
              )}
            </>
          )}
        </div>
      </div>
    </aside>
  );
}
