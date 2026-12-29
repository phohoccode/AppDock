import { useEffect, useState, type KeyboardEvent } from 'react';
import { Expand, Info } from 'lucide-react';
import type { SiteCopy } from '@/i18n';

export type ShowcaseTabId = 'system' | 'safety' | 'recovery' | 'settings';

export interface ShowcaseSlideMedia {
  id: ShowcaseTabId;
  darkSrc: string;
  lightSrc?: string;
  width: number;
  height: number;
  alt: string;
}

interface ProductShowcaseProps {
  tabs: SiteCopy['showcase']['tabs'];
  simulatedNote: string;
  zoomLabel: string;
  media: Record<ShowcaseTabId, ShowcaseSlideMedia>;
}

declare global {
  interface Window {
    __openAppDockLightbox?: (index: number) => void;
  }
}

export function ProductShowcase({
  tabs,
  simulatedNote,
  zoomLabel,
  media,
}: ProductShowcaseProps) {
  const [activeIndex, setActiveIndex] = useState(0);
  const [isDark, setIsDark] = useState(true);

  useEffect(() => {
    const sync = () => {
      setIsDark(document.documentElement.classList.contains('dark'));
    };
    sync();
    const observer = new MutationObserver(sync);
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['class'],
    });
    return () => observer.disconnect();
  }, []);

  const currentTab = tabs[activeIndex] ?? tabs[0];
  const currentMedia = media[currentTab.id];
  const activeSrc =
    isDark || !currentMedia.lightSrc ? currentMedia.darkSrc : currentMedia.lightSrc;

  const openLightbox = () => {
    // Index 0 in the unified gallery is Hero's Apps screen; Showcase tabs map to 1..4
    window.__openAppDockLightbox?.(activeIndex + 1);
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    if (event.key === 'ArrowRight') {
      event.preventDefault();
      setActiveIndex((index + 1) % tabs.length);
    } else if (event.key === 'ArrowLeft') {
      event.preventDefault();
      setActiveIndex((index - 1 + tabs.length) % tabs.length);
    } else if (event.key === 'Home') {
      event.preventDefault();
      setActiveIndex(0);
    } else if (event.key === 'End') {
      event.preventDefault();
      setActiveIndex(tabs.length - 1);
    }
  };

  return (
    <div className="mt-8 sm:mt-10">
      {/* Tabs + Transparent Preview Note */}
      <div className="flex flex-col xl:flex-row xl:items-center xl:justify-between gap-4">
        <div
          role="tablist"
          aria-label="AppDock screens"
          className="grid grid-cols-2 sm:inline-flex items-center gap-1 p-1 rounded-[12px] border border-[var(--border)] bg-[var(--surface-subtle)] shrink-0"
        >
          {tabs.map((tab, index) => {
            const isActive = index === activeIndex;
            return (
              <button
                key={tab.id}
                id={`showcase-tab-${tab.id}`}
                type="button"
                role="tab"
                aria-selected={isActive}
                aria-controls={`showcase-panel-${tab.id}`}
                tabIndex={isActive ? 0 : -1}
                onClick={() => setActiveIndex(index)}
                onKeyDown={(e) => handleKeyDown(e, index)}
                className={`h-9 px-2.5 sm:px-4 rounded-[9px] text-[12.5px] sm:text-[13.5px] font-medium whitespace-nowrap transition-colors cursor-pointer ${
                  isActive
                    ? 'bg-[var(--surface)] text-[var(--text)] border border-[var(--border-strong)] shadow-xs'
                    : 'text-[var(--text-muted)] hover:text-[var(--text)] border border-transparent'
                }`}
              >
                {tab.label}
              </button>
            );
          })}
        </div>

        <p className="inline-flex items-start sm:items-center gap-2 text-[13px] text-[var(--text-muted)] leading-[1.45]">
          <Info size={15} className="shrink-0 mt-0.5 sm:mt-0 text-[var(--accent)]" aria-hidden="true" />
          <span>{simulatedNote}</span>
        </p>
      </div>

      {/* Product Screenshot Stage (Opens Unified Top-Layer Lightbox) */}
      <div
        id={`showcase-panel-${currentTab.id}`}
        role="tabpanel"
        aria-labelledby={`showcase-tab-${currentTab.id}`}
        className="mt-5"
      >
        <button
          type="button"
          onClick={openLightbox}
          aria-label={`${zoomLabel}: ${currentTab.label}`}
          className="group relative block w-full text-left product-frame aspect-[16/10] cursor-zoom-in focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-[var(--accent)]"
        >
          <img
            key={`${currentTab.id}-${isDark ? 'dark' : 'light'}`}
            src={activeSrc}
            width={currentMedia.width}
            height={currentMedia.height}
            alt={currentMedia.alt}
            loading="lazy"
            decoding="async"
            className="w-full h-full object-cover object-top animate-[fadeIn_200ms_cubic-bezier(0.22,1,0.36,1)] motion-reduce:animate-none"
          />
          <span className="pointer-events-none absolute bottom-3 right-3 px-2.5 py-1 rounded-[7px] border border-[var(--border-strong)] bg-[var(--bg)]/85 backdrop-blur-sm text-[12px] font-medium text-[var(--text-secondary)] inline-flex items-center gap-1.5 opacity-0 group-hover:opacity-100 group-focus-visible:opacity-100 transition-opacity">
            <Expand size={13} aria-hidden="true" />
            <span>{zoomLabel}</span>
          </span>
        </button>

        {/* Clean 1-Line Caption + Explicit Zoom Button */}
        <div className="mt-4 flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <p className="text-[15px] leading-[1.6] text-[var(--text-secondary)] max-w-3xl">
            {currentTab.caption}
          </p>
          <button
            type="button"
            onClick={openLightbox}
            className="h-9 px-3.5 rounded-[var(--radius-control)] border border-[var(--border)] bg-[var(--surface)] hover:border-[var(--border-strong)] text-[13px] font-medium text-[var(--text-secondary)] hover:text-[var(--text)] inline-flex items-center gap-2 shrink-0 self-start sm:self-auto cursor-pointer transition-colors"
          >
            <Expand size={14} aria-hidden="true" />
            <span>{zoomLabel}</span>
          </button>
        </div>
      </div>
    </div>
  );
}
