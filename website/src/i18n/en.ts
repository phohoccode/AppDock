import type { SiteCopy } from './types';

export const en: SiteCopy = {
  meta: {
    title: 'AppDock — Your Android. Your rules.',
    description:
      'Free, open-source Windows app to manage Android apps, remove unwanted preinstalled bloatware safely, catch pop-up ads, and install or export APKs without root.',
    ogTitle: 'AppDock — Manage smarter. Debloat safer.',
    ogDescription:
      'Free, open-source Android app manager and debloater for Windows. No root, no tracking, safety checks before every change.',
  },
  nav: {
    skipToContent: 'Skip to main content',
    features: 'Features',
    safety: 'Safety',
    docs: 'Docs',
    changelog: 'Changelog',
    github: 'GitHub',
    download: 'Download',
    themeLabel: 'Color theme',
    themeSystem: 'System',
    themeLight: 'Light',
    themeDark: 'Dark',
    languageLabel: 'Language',
    openMenu: 'Open navigation menu',
    closeMenu: 'Close navigation menu',
  },
  hero: {
    slogan: 'Manage smarter. Debloat safer.',
    headline: 'Your Android.\nYour rules.',
    supporting:
      'Manage Android apps, remove unwanted bloatware, and inspect your phone from Windows — without root.',
    primaryCta: 'Download for Windows',
    secondaryCta: 'View on GitHub',
    metaLine: 'Windows 10/11 (64-bit) · Open Source · No Tracking',
    screenshotAlt:
      'AppDock main Apps window showing installed Android apps, Safe to Clean labels, and app details',
    zoomHint: 'Click screenshot to enlarge',
    trust: [
      { label: 'Open Source', detail: 'MIT & Apache-2.0' },
      { label: 'No Root', detail: 'USB & Wi-Fi connection' },
      { label: 'Runs Locally', detail: 'Saved on your PC' },
      { label: 'Fast & Light', detail: 'Native Windows app' },
      { label: 'No Tracking', detail: 'Zero data collection' },
    ],
  },
  showcase: {
    eyebrow: 'Inside AppDock',
    heading: 'See what each screen does.',
    subheading:
      'Switch between the main tools beyond the Apps list. Click any screen to view it full size.',
    simulatedNote:
      'Preview using real AppDock v1.0.0 screenshots (no phone connected to your browser).',
    zoomLabel: 'Enlarge',
    closeZoomLabel: 'Close full-size preview',
    tabs: [
      {
        id: 'system',
        label: 'Ad Finder & Health',
        caption:
          'Catch the exact app behind full-screen pop-up ads, check battery, RAM, and running apps, or enable Private DNS ad blocking in one click.',
      },
      {
        id: 'safety',
        label: 'Review Changes',
        caption:
          'Every disable or uninstall opens a preview first. Important system apps are skipped automatically, and you can inspect or copy the exact commands.',
      },
      {
        id: 'recovery',
        label: 'Recovery & Undo',
        caption:
          'Disabled or removed system apps stay recorded in your local history so you can bring back one app or undo a batch anytime.',
      },
      {
        id: 'settings',
        label: 'Wi-Fi Connection',
        caption:
          'Pair Android 11+ phones over Wi-Fi with a 6-digit code. Shares your existing connection without disrupting Android Studio or other tools.',
      },
    ],
  },
  features: {
    eyebrow: 'Key Features',
    heading: 'What you can do with AppDock.',
    items: [
      {
        tag: 'Debloating',
        title: 'Strict Safe to Clean list',
        description:
          'Highlights 416 verified bloatware apps by default. Optional community suggestions (UAD-NG) stay separate until you choose to turn them on.',
      },
      {
        tag: 'Diagnostics',
        title: 'Pop-up Ad Finder & RAM monitor',
        description:
          'Find the app drawing pop-up ads over your screen, see which apps use the most RAM, and force-stop or restrict background apps.',
      },
      {
        tag: 'APK Files',
        title: 'Install & export .apk, .apks, .xapk, .apkm',
        description:
          'Checks APK files for tampering before installing, including multi-part bundles. Export app installers straight to your PC.',
      },
      {
        tag: 'Permissions',
        title: 'App permissions & cache cleanup',
        description:
          'Turn individual app permissions on or off, flag sideloaded apps that can draw over your screen, and clear cache on Android 13+ without losing data.',
      },
      {
        tag: 'Connectivity',
        title: 'USB & Android 11+ Wi-Fi connection',
        description:
          'Automatically finds phones on your Wi-Fi without showing duplicate devices when plugged in, and keeps Personal and Work Profiles separate.',
      },
      {
        tag: 'Command Line',
        title: 'Optional CLI for power users',
        description:
          'Run device scans, preview changes, clean apps, and export APKs from a command window with the exact same built-in safety checks.',
      },
    ],
  },
  safetySection: {
    eyebrow: 'Safety & Recovery',
    heading: 'Checked before anything changes.',
    subheading:
      'Every app change passes built-in safety checks before anything runs on your phone.',
    pipeline: [
      { step: '01', title: 'Scan', detail: 'Read apps, user profiles, and device info.' },
      { step: '02', title: 'Check', detail: 'Verify critical apps and active services.' },
      { step: '03', title: 'Review', detail: 'See every action and skipped system app.' },
      { step: '04', title: 'Apply', detail: 'Save your state first, then run changes.' },
      { step: '05', title: 'Verify', detail: 'Confirm results and show any ROM blocks.' },
      { step: '06', title: 'Recover', detail: 'Restore system apps or undo (Ctrl+H).' },
    ],
    pillars: [
      {
        title: 'Protected Core Apps',
        description:
          'Essential phone services — startup components, System UI, Settings, Phone calls, and core manufacturer apps — are always locked, even in Expert Mode.',
      },
      {
        title: 'Live Device Checks',
        description:
          'Before removing anything, AppDock checks your active home screen, keyboard, web viewer, and work management. If a check fails, removal locks automatically.',
      },
      {
        title: 'Crash-Safe Undo History',
        description:
          'Changes are saved locally before running. If your cable or Wi-Fi drops mid-way, AppDock stops cleanly and marks unfinished items to sync later.',
      },
    ],
    honestyTitle: 'What cannot be undone',
    honestyItems: [
      'Uninstalling an app you installed yourself permanently deletes its private app data.',
      'Exporting an APK saves the installer file only — it does not back up messages, photos, or logins.',
      'Some phone brands (such as OPPO) block removing or restricting certain built-in apps. AppDock explains the exact reason instead of failing silently.',
    ],
  },
  howItWorks: {
    eyebrow: 'Setup',
    heading: 'Get started in 3 steps.',
    steps: [
      {
        number: '01',
        title: 'Connect your phone',
        description:
          'Turn on USB Debugging and plug in via File Transfer mode, or pair over Wi-Fi on Android 11+.',
      },
      {
        number: '02',
        title: 'Check your apps',
        description:
          'Filter Safe to Clean items, read plain descriptions, check permissions, or scan pop-up ads and RAM.',
      },
      {
        number: '03',
        title: 'Review and apply',
        description:
          'Review every change before applying. Bring back disabled or removed system apps anytime in Recovery.',
      },
    ],
    usbLinkLabel: 'USB Debugging guide',
    wirelessLinkLabel: 'Wireless Debugging (Android 11+) guide',
  },
  techPrivacy: {
    eyebrow: 'Open Source & Privacy',
    heading: 'Open source. Runs on your PC.',
    subheading:
      'Dual-licensed under MIT & Apache-2.0. App lists, icons, and undo history stay on your computer.',
    specs: [
      { value: 'Fast & Light', label: 'Built with Rust and Tauri' },
      { value: '100% Local', label: 'No cloud or account needed' },
      { value: 'Open Source', label: 'Public MIT & Apache-2.0 code' },
      { value: 'No Root', label: 'Standard Android connection only' },
    ],
    benchmarkNote:
      'Built for speed: handles phones with hundreds or thousands of apps smoothly with instant search and local icon caching.',
    networkTitle: 'Internet connections (No tracking)',
    networkBadge: '100% Local',
    networkItems: [
      {
        title: 'No tracking, ads, or accounts',
        detail: 'AppDock never uploads your device ID, installed app list, or usage habits.',
      },
      {
        title: 'Optional update check on GitHub',
        detail: 'Checks if a newer release is available. Never downloads or installs files automatically.',
      },
      {
        title: 'Optional community list (UAD-NG)',
        detail: 'Only downloaded if you turn it on and confirm in Settings.',
      },
    ],
    links: {
      repo: 'Source on GitHub',
      contributing: 'Contributing',
      security: 'Security Policy',
      license: 'MIT / Apache-2.0 License',
    },
  },
  download: {
    eyebrow: 'Download',
    heading: 'Download AppDock for Windows.',
    subheading:
      'Loaded directly from official GitHub Releases. You can verify the SHA-256 checksum before running.',
    portableTitle: 'Windows Portable (ZIP)',
    portableDesc: 'Unzip and open AppDock right away — no installer or administrator rights needed.',
    installerTitle: 'Windows Installer (.msi / .exe)',
    installerDesc: 'Standard desktop installer planned for a future release.',
    comingSoonBadge: 'Coming Soon',
    downloadZipCta: 'Download Portable ZIP',
    viewReleasesCta: 'Open GitHub Releases',
    buildSourceTitle: 'Build from Source',
    buildSourceDesc: 'For developers compiling locally (requires Rust 1.89+ and Node.js 20+).',
    versionLabel: 'Version',
    releaseDateLabel: 'Released',
    fileSizeLabel: 'Size',
    checksumLabel: 'SHA-256 Verification Code',
    copyChecksum: 'Copy SHA-256',
    copiedChecksum: 'Copied',
    releaseNotesTitle: 'Highlights in this version',
    releaseHighlights: [
      'Clean desktop interface with Light, Dark, and System themes in English & Vietnamese.',
      'Strict Safe to Clean bloatware list with mandatory Review Changes preview and Recovery.',
      'Pop-up Ad Finder, RAM usage monitor, one-click Private DNS, and Android 11+ Wi-Fi pairing.',
      'Drag-and-drop APK & multi-part bundle installation with safety checks.',
    ],
    requirementsTitle: 'Requirements',
    requirements: [
      'Windows 10 or 11 (64-bit)',
      'WebView2 (already built into Windows 11)',
      'Android connection tools (ADB / Platform Tools)',
      'Android 8.0+ with USB Debugging (or Android 11+ for Wi-Fi)',
    ],
    preReleaseNotice:
      'No packaged download is published on GitHub Releases yet. Open GitHub Releases or build v1.0.0 from source below.',
    otherPlatformsNote:
      'Prebuilt macOS and Linux downloads are not available yet — developers can compile from source.',
  },
  faq: {
    eyebrow: 'FAQ',
    heading: 'Questions & answers.',
    items: [
      {
        q: 'What is AppDock?',
        a: 'A free, open-source Windows app for managing Android apps, removing preinstalled bloatware safely, finding pop-up ads, and installing or exporting APK files.',
      },
      {
        q: 'Does it require root?',
        a: 'No. AppDock uses Android’s built-in USB/Wi-Fi connection (ADB) and never roots your phone or unlocks your system.',
      },
      {
        q: 'Do I need USB Debugging enabled?',
        a: 'Yes. Turn on Developer Options and USB Debugging (or Wireless Debugging on Android 11+), then tap Allow when your phone asks to trust your PC.',
      },
      {
        q: 'Can I connect over Wi-Fi?',
        a: 'Yes. Phones on Android 11 or newer can pair with a 6-digit code and connect over your home Wi-Fi with no cable.',
      },
      {
        q: 'Can debloating break my phone?',
        a: 'Removing essential system apps can cause problems on Android. AppDock locks critical system components, protects your active home screen and keyboard, defaults to reversible Disable in Safe Mode, and lets you review every change first.',
      },
      {
        q: 'Can I restore removed apps?',
        a: 'Built-in system apps that you disable or remove can be restored anytime in Recovery & Undo (Ctrl+H). Uninstalling an app you installed yourself permanently deletes its private data.',
      },
      {
        q: 'Where is my data processed?',
        a: 'Everything runs on your own computer. Your app list, icons, and undo history stay on your PC with zero tracking.',
      },
      {
        q: 'Which Android versions work?',
        a: 'Core app management works on Android 8.0 and newer (tested across OPPO, Samsung, Xiaomi, and Pixel). Wi-Fi pairing requires Android 11+; clearing app cache separately requires Android 13+.',
      },
      {
        q: 'Is AppDock free?',
        a: 'Yes — completely free and open source under MIT & Apache-2.0, with no paid tiers, ads, or accounts.',
      },
    ],
  },
  footer: {
    tagline: 'Free, open-source Android app manager and debloater for Windows.',
    productHeading: 'Product',
    resourcesHeading: 'Resources',
    legalHeading: 'Legal',
    links: {
      features: 'Features',
      safety: 'Safety',
      download: 'Download',
      docs: 'Documentation',
      changelog: 'Changelog',
      releases: 'GitHub Releases',
      github: 'GitHub',
      license: 'MIT / Apache-2.0',
      privacy: 'Security Policy',
      contributing: 'Contributing',
    },
    copyright: '© phohoccode · MIT & Apache-2.0',
    footerBadge: 'Local-First · No Tracking · Open Source',
  },
  pwa: {
    installButton: 'Install Web App',
    installTitle: 'Install AppDock website for quick offline docs & changelog access',
    updateAvailable: 'A newer version of this site is ready.',
    updateReload: 'Reload',
    updateDismiss: 'Dismiss update notice',
    offlineBadge: 'Offline Mode',
    offlineHeading: 'You are currently offline.',
    offlineDescription:
      'This page was not cached yet, or requires an internet connection. You can still read AppDock documentation and release notes saved offline.',
    offlineRetry: 'Try again',
    offlineHome: 'Home',
    offlineCachedTitle: 'Available offline',
    offlineHomeDesc: 'Product overview & safety model',
    offlineDocsDesc: 'USB & Wi-Fi ADB guide and CLI commands',
    offlineChangelogDesc: 'Version history & release notes',
  },
};
