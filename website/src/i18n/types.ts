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
    features: string;
    safety: string;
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
    slogan: string;
    headline: string;
    supporting: string;
    primaryCta: string;
    secondaryCta: string;
    metaLine: string;
    screenshotAlt: string;
    zoomHint: string;
    trust: Array<{
      label: string;
      detail: string;
    }>;
  };
  showcase: {
    eyebrow: string;
    heading: string;
    subheading: string;
    simulatedNote: string;
    zoomLabel: string;
    closeZoomLabel: string;
    tabs: Array<{
      id: 'system' | 'safety' | 'recovery' | 'settings';
      label: string;
      caption: string;
    }>;
  };
  features: {
    eyebrow: string;
    heading: string;
    items: Array<{
      tag: string;
      title: string;
      description: string;
    }>;
  };
  safetySection: {
    eyebrow: string;
    heading: string;
    subheading: string;
    pipeline: Array<{
      step: string;
      title: string;
      detail: string;
    }>;
    pillars: Array<{
      title: string;
      description: string;
    }>;
    honestyTitle: string;
    honestyItems: string[];
  };
  howItWorks: {
    eyebrow: string;
    heading: string;
    steps: Array<{
      number: string;
      title: string;
      description: string;
    }>;
    usbLinkLabel: string;
    wirelessLinkLabel: string;
  };
  techPrivacy: {
    eyebrow: string;
    heading: string;
    subheading: string;
    specs: Array<{
      value: string;
      label: string;
    }>;
    benchmarkNote: string;
    networkTitle: string;
    networkBadge: string;
    networkItems: Array<{
      title: string;
      detail: string;
    }>;
    links: {
      repo: string;
      contributing: string;
      security: string;
      license: string;
    };
  };
  download: {
    eyebrow: string;
    heading: string;
    subheading: string;
    portableTitle: string;
    portableDesc: string;
    installerTitle: string;
    installerDesc: string;
    comingSoonBadge: string;
    downloadZipCta: string;
    viewReleasesCta: string;
    buildSourceTitle: string;
    buildSourceDesc: string;
    versionLabel: string;
    releaseDateLabel: string;
    fileSizeLabel: string;
    checksumLabel: string;
    copyChecksum: string;
    copiedChecksum: string;
    releaseNotesTitle: string;
    releaseHighlights: string[];
    requirementsTitle: string;
    requirements: string[];
    preReleaseNotice: string;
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
