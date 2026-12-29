import { useEffect, useState, type KeyboardEvent } from 'react';
import { Expand, Info, X } from 'lucide-react';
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
  closeZoomLabel: string;
  media: Record<ShowcaseTabId, ShowcaseSlideMedia>;
}

export function ProductShowcase({
  tabs,
  simulatedNote,
  zoomLabel,
  closeZoomLabel,
  media,
}: ProductShowcaseProps) {
  const [activeIndex, setActiveIndex] = useState(0);
  const [isDark, setIsDark] = useState(true);
  const [zoomed, setZoomed] = useState(false);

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

  useEffect(() => {
    if (!zoomed) return;
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.key === 'Escape') setZoomed(false);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [zoomed]);

  const currentTab = tabs[activeIndex] ?? tabs[0];
  const currentMedia = media[currentTab.id];
  const activeSrc =
    isDark || !currentMedia.lightSrc ? currentMedia.darkSrc : currentMedia.lightSrc;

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

      {/* Product Screenshot Stage (Click to Zoom, Single Active Theme Image) */}
      <div
        id={`showcase-panel-${currentTab.id}`}
        role="tabpanel"
        aria-labelledby={`showcase-tab-${currentTab.id}`}
        className="mt-5"
      >
        <button
          type="button"
          onClick={() => setZoomed(true)}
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
            onClick={() => setZoomed(true)}
            className="h-9 px-3.5 rounded-[var(--radius-control)] border border-[var(--border)] bg-[var(--surface)] hover:border-[var(--border-strong)] text-[13px] font-medium text-[var(--text-secondary)] hover:text-[var(--text)] inline-flex items-center gap-2 shrink-0 self-start sm:self-auto cursor-pointer transition-colors"
          >
            <Expand size={14} aria-hidden="true" />
            <span>{zoomLabel}</span>
          </button>
        </div>
      </div>

      {/* Accessible Fullscreen Lightbox */}
      {zoomed && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label={currentMedia.alt}
          onClick={() => setZoomed(false)}
          className="fixed inset-0 z-50 bg-black/82 backdrop-blur-xs p-4 sm:p-8 flex items-center justify-center"
        >
          <div
            className="relative max-w-[95vw] max-h-[90vh]"
            onClick={(e) => e.stopPropagation()}
          >
            <button
              type="button"
              onClick={() => setZoomed(false)}
              aria-label={closeZoomLabel}
              className="absolute -top-11 right-0 h-9 px-3 rounded-[8px] border border-white/20 bg-black/75 text-white text-[13px] font-medium hover:bg-black inline-flex items-center gap-1.5 cursor-pointer"
            >
              <X size={15} aria-hidden="true" />
              <span>Esc</span>
            </button>
            <img
              src={activeSrc}
              width={currentMedia.width}
              height={currentMedia.height}
              alt={currentMedia.alt}
              className="max-w-[95vw] max-h-[85vh] w-auto h-auto rounded-[12px] border border-white/15 shadow-2xl"
            />
          </div>
        </div>
      )}
    </div>
  );
}
