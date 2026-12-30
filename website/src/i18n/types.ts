export type Locale = 'en' | 'vi';

export interface SiteCopy {
  meta: {
    title: string;
    description: string;
    ogTitle: string;
    ogDescription: string;
  };
  nav: {
    skipToContent: string;
    problems: string;
    showcase: string;
    why: string;
    start: string;
    docs: string;
    changelog: string;
    github: string;
    download: string;
    themeLabel: string;
    themeSystem: string;
    themeLight: string;
    themeDark: string;
    languageLabel: string;
    openMenu: string;
    closeMenu: string;
  };
  hero: {
    headline: string;
    supporting: string;
    primaryCta: string;
    secondaryCta: string;
    metaLine: string;
    screenshotAlt: string;
    zoomHint: string;
    videoPlayLabel: string;
    videoPauseLabel: string;
    trust: Array<{
      label: string;
      detail: string;
    }>;
  };
  problems: {
    eyebrow: string;
    heading: string;
    subheading: string;
    items: Array<{
      pain: string;
      title: string;
      description: string;
    }>;
  };
  showcase: {
    eyebrow: string;
    heading: string;
    subheading: string;
    zoomLabel: string;
    closeZoomLabel: string;
    tabs: Array<{
      id: 'speed' | 'controls' | 'system' | 'safety' | 'recovery' | 'settings';
      label: string;
      eyebrow: string;
      title: string;
      caption: string;
      bullets: string[];
    }>;
  };
  whyAppDock: {
    eyebrow: string;
    heading: string;
    subheading: string;
    reasons: Array<{
      title: string;
      description: string;
      chips: string[];
      badge?: string;
    }>;
    honestyTitle: string;
    honestyItems: string[];
  };
  startDownload: {
    eyebrow: string;
    heading: string;
    subheading: string;
    steps: Array<{
      number: string;
      title: string;
      description: string;
    }>;
    usbLinkLabel: string;
    wirelessLinkLabel: string;
    downloadEyebrow: string;
    downloadHeading: string;
    downloadSubtitle: string;
    requirementsLink: string;
    recommendedBadge: string;
    downloadPrefix: string;
    comingSoonBadge: string;
    comingSoonCta: string;
    cards: {
      installer: {
        title: string;
        subtitle: string;
        bullets: string[];
      };
      portable: {
        title: string;
        subtitle: string;
        bullets: string[];
      };
      singleFile: {
        title: string;
        subtitle: string;
        bullets: string[];
      };
    };
    betaBadge: string;
    betaTitle: string;
    betaDesc: string;
    betaCta: string;
    stableBadge: string;
    stableTitle: string;
    stableDesc: string;
    releaseNotesLink: string;
    requirementsTitle: string;
    requirements: string[];
    preReleaseNotice: string;
    devSummary: string;
    checksumLabel: string;
    copyChecksum: string;
    copiedChecksum: string;
    buildSourceTitle: string;
    buildSourceDesc: string;
    otherPlatformsNote: string;
  };
  faq: {
    eyebrow: string;
    heading: string;
    items: Array<{
      q: string;
      a: string;
    }>;
  };
  footer: {
    tagline: string;
    productHeading: string;
    resourcesHeading: string;
    legalHeading: string;
    links: {
      features: string;
      safety: string;
      download: string;
      docs: string;
      changelog: string;
      releases: string;
      github: string;
      license: string;
      privacy: string;
      contributing: string;
    };
    moreProjectsHeading: string;
    moreProjects: Array<{
      name: string;
      tag: string;
      description: string;
      url: string;
    }>;
    copyright: string;
    footerBadge: string;
  };
  pwa: {
    installButton: string;
    installTitle: string;
    updateAvailable: string;
    updateReload: string;
    updateDismiss: string;
    offlineBadge: string;
    offlineHeading: string;
    offlineDescription: string;
    offlineRetry: string;
    offlineHome: string;
    offlineCachedTitle: string;
    offlineHomeDesc: string;
    offlineDocsDesc: string;
    offlineChangelogDesc: string;
  };
}
