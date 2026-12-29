import {
  Cpu,
  ExternalLink,
  LayoutGrid,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
  Tag,
} from 'lucide-react';
import { motion } from 'motion/react';
import { desktopApi } from '../api/tauri';
import {
  APP_VERSION,
  APPDOCK_RELEASES_URL,
  APPDOCK_REPO_URL,
  t,
} from '../lib/i18n';
import { INSTANT_TRANSITION, SPRING_SNAPPY } from '../lib/motion';
import { useAppStore } from '../store/useAppStore';
import type { NavTab } from '../types/ipc';
import { AppleIconButton } from './AppleControls';

function GitHubMark({ size = 14, className = '' }: { size?: number; className?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="currentColor"
      aria-hidden="true"
      className={className}
    >
      <path d="M12 2C6.477 2 2 6.484 2 12.017c0 4.425 2.865 8.18 6.839 9.504.5.092.682-.217.682-.483 0-.237-.008-.868-.013-1.703-2.782.605-3.369-1.343-3.369-1.343-.454-1.158-1.11-1.466-1.11-1.466-.908-.62.069-.608.069-.608 1.003.07 1.53 1.032 1.53 1.032.892 1.53 2.341 1.088 2.91.832.092-.647.35-1.088.636-1.338-2.22-.253-4.555-1.113-4.555-4.951 0-1.093.39-1.988 1.029-2.688-.103-.253-.446-1.272.098-2.65 0 0 .84-.27 2.75 1.026A9.564 9.564 0 0 1 12 6.844a9.59 9.59 0 0 1 2.504.337c1.909-1.296 2.747-1.027 2.747-1.027.546 1.379.202 2.398.1 2.651.64.7 1.028 1.595 1.028 2.688 0 3.848-2.339 4.695-4.566 4.943.359.309.678.92.678 1.855 0 1.338-.012 2.419-.012 2.747 0 .268.18.58.688.482A10.02 10.02 0 0 0 22 12.017C22 6.484 17.522 2 12 2Z" />
    </svg>
  );
}

export function Sidebar() {
  const lang = useAppStore((s) => s.lang);
  const activeTab = useAppStore((s) => s.activeTab);
  const setActiveTab = useAppStore((s) => s.setActiveTab);
  const updateResult = useAppStore((s) => s.updateCheckResult);
  const reduced = useAppStore((s) => s.reducedEffects);
  const collapsed = useAppStore((s) => s.sidebarCollapsed);
  const setCollapsed = useAppStore((s) => s.setSidebarCollapsed);
  const pushToast = useAppStore((s) => s.pushToast);

  const items: Array<{ id: NavTab; icon: typeof LayoutGrid; label: string; shortcut: string }> = [
    { id: 'apps', icon: LayoutGrid, label: t(lang, 'Apps', 'Ứng dụng'), shortcut: 'Ctrl+1' },
    { id: 'system', icon: Cpu, label: t(lang, 'System', 'Hệ thống'), shortcut: 'Ctrl+2' },
    { id: 'settings', icon: Settings, label: t(lang, 'Settings', 'Cài đặt'), shortcut: 'Ctrl+3' },
  ];

  const localVersionTag = `v${updateResult?.currentVersion?.replace(/^v/i, '') || APP_VERSION}`;
  const latestTag = updateResult?.latestVersion
    ? updateResult.latestVersion.startsWith('v') || updateResult.latestVersion.startsWith('V')
      ? updateResult.latestVersion
      : `v${updateResult.latestVersion}`
    : null;
  const hasUpdate = Boolean(updateResult?.updateAvailable && latestTag);
  const releasesTargetUrl = updateResult?.releaseUrl || APPDOCK_RELEASES_URL;

  const openGitHub = async (url: string) => {
    try {
      await desktopApi.openExternalUrl(url);
    } catch (e) {
      pushToast({ level: 'error', en: String(e), vi: String(e) });
    }
  };

  return (
    <aside
      data-collapsed={collapsed ? 'true' : 'false'}
      aria-label={t(lang, 'Sidebar', 'Thanh điều hướng')}
      className={`${
        collapsed ? 'w-[52px] px-1.5' : 'w-[200px] px-2.5'
      } shrink-0 h-full flex flex-col justify-between pt-2 pb-3 bg-[var(--bg-shell)] select-none transition-[width] duration-150 ease-out`}
    >
      <div>
        {/* Brand + Collapse Toggle */}
        <div
          className={`mb-3 flex items-center ${
            collapsed ? 'flex-col gap-2 justify-center' : 'justify-between px-1.5'
          }`}
        >
          <div className="flex items-center gap-2 min-w-0">
            <div className="w-[22px] h-[22px] rounded-[6px] bg-[var(--accent)] inline-flex items-center justify-center shrink-0 shadow-[inset_0_1px_0_rgba(255,255,255,0.2)]">
              <svg
                width="13.5"
                height="13.5"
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
              <span className="text-[14.5px] font-semibold tracking-[-0.02em] text-[var(--text-primary)] truncate">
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
                className={`group relative h-[var(--control-h-md)] w-full ${
                  collapsed ? 'px-0 justify-center' : 'px-2.5 gap-2.5'
                } rounded-[var(--radius-control)] flex items-center text-[13.5px] font-medium cursor-pointer transition-colors duration-100 ${
                  selected
                    ? 'text-[var(--text-primary)] font-semibold'
                    : 'text-[var(--text-secondary)] hover:bg-[var(--bg-control)] hover:text-[var(--text-primary)]'
                }`}
              >
                {selected && (
                  <motion.span
                    layoutId={reduced ? undefined : 'sidebar-active-pill'}
                    transition={reduced ? INSTANT_TRANSITION : SPRING_SNAPPY}
                    className="absolute inset-0 rounded-[var(--radius-control)] bg-[var(--bg-elevated)] border border-[var(--border)] shadow-[var(--shadow-control)]"
                  />
                )}
                {selected && !collapsed && (
                  <span
                    aria-hidden="true"
                    className="relative z-10 -ml-1 w-[2.5px] h-[14px] rounded-full bg-[var(--accent-bright)] shrink-0"
                  />
                )}
                <Icon
                  size={15.5}
                  strokeWidth={selected ? 2 : 1.75}
                  className={`relative z-10 shrink-0 ${
                    selected ? 'text-[var(--accent-text)]' : 'text-[var(--text-muted)]'
                  }`}
                />
                {!collapsed && (
                  <span className="relative z-10 flex-1 text-left leading-[1.3] truncate">
                    {item.label}
                  </span>
                )}
                {!collapsed && (
                  <span className="relative z-10 font-mono-code text-[10.5px] text-[var(--text-tertiary)] opacity-0 group-hover:opacity-100 transition-opacity">
                    {item.shortcut.replace('Ctrl+', '^')}
                  </span>
                )}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Copyright & GitHub Version Footer */}
      <div
        className={`pt-2.5 border-t border-[var(--border)] flex flex-col gap-1 ${
          collapsed ? 'items-center px-0' : 'px-0.5'
        }`}
      >
        {collapsed ? (
          <AppleIconButton
            size="sm"
            aria-label={t(
              lang,
              `© phohoccode · GitHub (${hasUpdate ? `${localVersionTag} -> ${latestTag}` : localVersionTag})`,
              `© phohoccode · GitHub (${hasUpdate ? `${localVersionTag} -> ${latestTag}` : localVersionTag})`,
            )}
            title={
              hasUpdate
                ? t(
                    lang,
                    `© phohoccode · GitHub · Update available: ${latestTag}`,
                    `© phohoccode · GitHub · Có bản mới: ${latestTag}`,
                  )
                : `© phohoccode · GitHub (${localVersionTag})`
            }
            onClick={() => void openGitHub(hasUpdate ? releasesTargetUrl : APPDOCK_REPO_URL)}
            className="relative"
          >
            <GitHubMark size={16} />
            {hasUpdate && (
              <span
                aria-hidden="true"
                className="absolute top-1.5 right-1.5 w-[6px] h-[6px] rounded-full bg-[var(--accent)]"
              />
            )}
          </AppleIconButton>
        ) : (
          <>
            <button
              type="button"
              title={t(
                lang,
                'Open phohoccode/AppDock on GitHub',
                'Mở kho mã nguồn phohoccode/AppDock trên GitHub',
              )}
              onClick={() => void openGitHub(APPDOCK_REPO_URL)}
              className="group w-full h-[30px] px-2 rounded-[var(--radius-control)] flex items-center justify-between gap-2 text-left text-[13px] font-medium text-[var(--text-muted)] hover:bg-[var(--bg-control)]/70 hover:text-[var(--text-primary)] transition-colors cursor-pointer"
            >
              <span className="flex items-center gap-2 min-w-0">
                <GitHubMark size={14} className="shrink-0" />
                <span className="truncate leading-none">© phohoccode</span>
              </span>
              <ExternalLink
                size={12}
                className="shrink-0 opacity-0 group-hover:opacity-75 transition-opacity"
              />
            </button>

            <button
              type="button"
              title={
                hasUpdate
                  ? t(
                      lang,
                      `New release ${latestTag} available on GitHub Releases`,
                      `Có bản phát hành mới ${latestTag} trên GitHub Releases`,
                    )
                  : latestTag
                    ? t(
                        lang,
                        `Latest on GitHub: ${latestTag} (click to open Releases)`,
                        `Bản mới nhất trên GitHub: ${latestTag} (nhấn để mở Releases)`,
                      )
                    : t(
                        lang,
                        'Open AppDock Releases on GitHub',
                        'Mở trang phát hành AppDock trên GitHub',
                      )
              }
              onClick={() => void openGitHub(releasesTargetUrl)}
              className="group w-full h-[30px] px-2 rounded-[var(--radius-control)] flex items-center justify-between gap-2 text-left text-[12.5px] font-medium text-[var(--text-muted)] hover:bg-[var(--bg-control)]/70 hover:text-[var(--text-primary)] transition-colors cursor-pointer tabular-nums"
            >
              <span className="flex items-center gap-2 min-w-0">
                <Tag
                  size={13.5}
                  strokeWidth={2}
                  className={hasUpdate ? 'text-[var(--accent)] shrink-0' : 'shrink-0'}
                />
                <span className="truncate leading-none font-mono-code">
                  {hasUpdate ? `${localVersionTag} → ${latestTag}` : latestTag ?? localVersionTag}
                </span>
              </span>
              {hasUpdate && (
                <span
                  aria-label={t(lang, 'Update available', 'Có bản mới')}
                  className="w-[7px] h-[7px] rounded-full bg-[var(--accent)] shrink-0"
                />
              )}
            </button>
          </>
        )}
      </div>
    </aside>
  );
}
