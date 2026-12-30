import type { SiteCopy } from './types';

export const en: SiteCopy = {
  meta: {
    title: 'AppDock — Experience Android. Your way.',
    description:
      'Free Windows app to disable unwanted preinstalled Android apps, limit background activity, catch pop-up ad culprits, and install APKs safely on phones, tablets, and Android TV — without root.',
    ogTitle: 'AppDock — Experience Android. Your way.',
    ogDescription:
      'Clean preinstalled bloatware, limit background activity, stop pop-up ads, and manage Android phones, tablets & TVs safely from Windows. Free, private, no root.',
  },
  nav: {
    skipToContent: 'Skip to main content',
    problems: 'Why It Helps',
    showcase: 'Preview',
    why: 'Safety',
    start: 'Get Started',
    docs: 'Guide',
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
    headline: 'Experience Android.\nYour way.',
    supporting:
      'A free Windows app to disable unused preinstalled apps, limit heavy background activity, catch pop-up ads, and manage Android phones, tablets, and TVs safely — no root required.',
    primaryCta: 'Download Free for Windows',
    secondaryCta: 'See How It Works',
    metaLine: 'Windows 10 / 11 (64-bit) · Phones, Tablets & Android TV · USB or Wi-Fi',
    screenshotAlt:
      'AppDock main Apps window showing installed Android apps, Safe to Clean labels, and app details',
    zoomHint: 'Click screenshot to enlarge',
    trust: [
      { label: '100% Free', detail: 'No ads, no sign-up' },
      { label: 'No Root Needed', detail: 'Keeps your warranty intact' },
      { label: 'Easy to Undo', detail: 'Restore system apps anytime' },
      { label: 'Completely Private', detail: 'Everything stays on your PC' },
    ],
  },
  problems: {
    eyebrow: 'What AppDock Solves',
    heading: 'Fix everyday Android annoyances in minutes.',
    subheading:
      'You should not have to live with unremovable bloatware, mystery pop-up ads, or a sluggish phone.',
    items: [
      {
        pain: 'Preinstalled apps you cannot uninstall',
        title: 'Clean bloatware or set Activity Limits',
        description:
          'Disable safe-to-remove preinstalled apps in a few clicks, or apply Gentle / Balanced / Aggressive Activity Limits without uninstalling — and restore the exact original state anytime.',
      },
      {
        pain: 'Random full-screen ads interrupting your phone',
        title: 'Catch pop-up culprits & block ads system-wide',
        description:
          'Pinpoint the exact app throwing pop-up ads over your screen in seconds, then turn on system-wide Private DNS ad blocking in one click — no VPN app needed.',
      },
      {
        pain: 'Phone feeling slow or draining battery in the background',
        title: 'Unified Speed & RAM check with Health Check',
        description:
          'Scan RAM hogs and preinstalled services in one Speed & RAM view, measure real Before → After impact, and verify essential phone services stay healthy after cleanup.',
      },
      {
        pain: 'Managing APK / XAPK files from your computer',
        title: 'Smart APK install with version check & backup',
        description:
          'Drag and drop .apk, .xapk, .apks, or .apkm files — AppDock checks if the app is already installed, compares versions, warns on downgrades before transferring, and exports installers anytime.',
      },
    ],
  },
  showcase: {
    eyebrow: 'See It In Action',
    heading: 'Clear screens designed for everyday use.',
    subheading:
      'Explore the main tools inside AppDock. Click any screenshot to inspect it full size.',
    zoomLabel: 'Enlarge',
    closeZoomLabel: 'Close full-size preview',
    tabs: [
      {
        id: 'system',
        label: 'Speed, RAM & Ad Finder',
        eyebrow: 'System Diagnostics',
        title: 'Spot RAM hogs, pop-up ads & check phone health.',
        caption:
          'Stop guessing what slows down your device or throws full-screen ads over your screen.',
        bullets: [
          'Unified Speed & RAM panel highlights heavy background apps, Top RAM processes, and OEM tips.',
          'Click "Watch for Ads" or "Scan Now" to pinpoint overlay culprits and jump right into the app.',
          'Run Post-Debloat Health Check anytime — plus a guided Launcher Wizard for Android TV.',
        ],
      },
      {
        id: 'safety',
        label: 'Review Changes',
        eyebrow: 'Review Changes',
        title: 'Review every change before anything runs.',
        caption:
          'Nothing touches your device until you inspect this summary and click Apply.',
        bullets: [
          'Lists each queued app with clear reversibility badges and dependency checks.',
          'Automatically locks critical phone & Android TV components like WebView, Keyboard, and Home.',
          'Supports Pre-OTA Checkpoint backups before system updates and re-validated Post-OTA Re-apply.',
        ],
      },
      {
        id: 'recovery',
        label: 'Recovery & Culprit Finder',
        eyebrow: 'Recovery & Undo',
        title: 'Restore apps or isolate glitches step by step.',
        caption:
          'Removed system apps, undo history, and guided culprit troubleshooting stay neatly in one place.',
        bullets: [
          'Restore individual system apps or click "Restore All" in one step anytime you change your mind.',
          'Built-in binary-search Culprit Finder helps pinpoint which change caused an issue (with pause/resume).',
          'Clearly detects Samsung Deep Sleep apps and separates removed user-app data limitations.',
        ],
      },
      {
        id: 'settings',
        label: 'Wireless, QR & Display',
        eyebrow: 'Wireless & Comfort',
        title: 'Connect over Wi-Fi or QR — tailored to read easily.',
        caption:
          'Pair Android 11+ phones over Wi-Fi or connect Android TV boxes directly, with clean offline typography.',
        bullets: [
          'Pair instantly with "Connect with QR Code", find paired phones on Wi-Fi, or enter custom IP:Port for TV.',
          'Choose Light/Dark/System themes, English/Tiếng Việt, and 3 comfortable Text Size levels.',
          'Self-hosted offline IBM Plex fonts keep the entire desktop crisp with zero external requests.',
        ],
      },
    ],
  },
  whyAppDock: {
    eyebrow: 'Why Choose AppDock',
    heading: 'Safe for your phone. Private for you.',
    subheading:
      'Built so anyone can clean up an Android phone confidently — without worrying about breaking it or giving away personal data.',
    reasons: [
      {
        title: 'Will not break your phone',
        description:
          'Essential phone components are automatically locked so you can never disable something critical by mistake.',
        chips: ['Home Screen', 'Keyboard', 'Calls & Settings'],
        badge: 'Locked',
      },
      {
        title: 'Always preview & easy to undo',
        description:
          'Nothing changes until you review and confirm. Any disabled built-in app can be restored in one click.',
        chips: ['Preview', 'Apply', 'Restore (Ctrl+H)'],
      },
      {
        title: '100% private on your computer',
        description:
          'Your app list and recovery history stay strictly on your PC with zero cloud uploads or tracking.',
        chips: ['No account', 'No ads', '0 data uploaded'],
      },
      {
        title: 'Works over USB or Wi-Fi without root',
        description:
          'Uses Android’s built-in connection options — no rooting, no bootloader unlock, and warranty stays intact.',
        chips: ['USB Cable', 'Wi-Fi / QR', 'Warranty safe'],
      },
    ],
    honestyTitle: 'Good to know before you start',
    honestyItems: [
      'Uninstalling an app you installed yourself permanently deletes its personal data (disabling built-in apps can be reversed anytime).',
      'Exporting an APK saves the app installer file only — it does not back up messages, photos, or logins.',
      'Samsung Deep Sleep apps and brand-locked components are identified clearly with plain-language guidance instead of misleading errors.',
    ],
  },
  startDownload: {
    eyebrow: 'Get Started',
    heading: 'Up and running in 3 simple steps.',
    subheading:
      'Download once, connect your phone, and clean up what you do not need.',
    steps: [
      {
        number: '01',
        title: 'Download & open AppDock',
        description:
          'Unzip the Windows package and double-click appdock-desktop.exe — no installation wizard or admin rights required.',
      },
      {
        number: '02',
        title: 'Connect your Android phone',
        description:
          'Plug in a USB cable (with USB Debugging turned on), or pair wirelessly over Wi-Fi on Android 11+.',
      },
      {
        number: '03',
        title: 'Pick apps & review safely',
        description:
          'Filter Safe to Clean items or run a speed check, review your summary, and click Apply.',
      },
    ],
    usbLinkLabel: 'Step-by-step USB guide',
    wirelessLinkLabel: 'Wi-Fi pairing guide (Android 11+)',
    downloadEyebrow: 'Free Download',
    downloadHeading: 'Download AppDock for Windows',
    downloadSubtitle: 'If this is your first time using AppDock, choose the recommended option below.',
    requirementsLink: 'See what you need before downloading',
    recommendedBadge: 'Recommended',
    downloadPrefix: 'Download',
    comingSoonBadge: 'Coming soon',
    comingSoonCta: 'Coming soon',
    cards: {
      installer: {
        title: 'Installer',
        subtitle: 'Best for most people',
        bullets: [
          'Open the downloaded file and follow the steps.',
          'Open AppDock from the Windows Start menu after installation.',
        ],
      },
      portable: {
        title: 'Portable folder',
        subtitle: 'Extract the folder and open the app',
        bullets: [
          'Right-click the downloaded file and choose Extract All.',
          'Open the extracted folder and launch appdock-desktop.exe.',
        ],
      },
      singleFile: {
        title: 'Single file',
        subtitle: 'Download and open directly',
        bullets: [
          'Open the AppDock file you downloaded.',
          'No installation or extraction needed.',
        ],
      },
    },
    betaBadge: 'Beta',
    betaTitle: 'Try the latest Beta preview',
    betaDesc: 'Try upcoming features ahead of the next stable release. This preview build is still being tested and may have minor bugs.',
    betaCta: 'Download Beta',
    stableBadge: 'Stable',
    stableTitle: 'Official GitHub Release',
    stableDesc: 'Built automatically from public open-source code with a verifiable SHA-256 checksum.',
    releaseNotesLink: 'Release notes',
    requirementsTitle: 'What you need before downloading',
    requirements: [
      'Windows 10 or Windows 11 (64-bit)',
      'Android 8.0+ phone, tablet, Android TV, or Google TV (Android 11+ for QR/Wi-Fi)',
      'A USB cable or shared Wi-Fi network',
    ],
    preReleaseNotice:
      'The packaged ZIP is currently building on GitHub Releases. Open GitHub Releases below to check download availability.',
    devSummary: 'For developers & verification (SHA-256 checksum, CLI & build from source)',
    checksumLabel: 'SHA-256 Verification Code',
    copyChecksum: 'Copy SHA-256',
    copiedChecksum: 'Copied',
    buildSourceTitle: 'Build from source (MIT / Apache-2.0)',
    buildSourceDesc: 'Requires Rust 1.89+ and Node.js 20+. Includes both appdock-desktop and appdock-cli.',
    otherPlatformsNote:
      'Prebuilt macOS and Linux downloads are not available yet — developers can compile from source on GitHub.',
  },
  faq: {
    eyebrow: 'FAQ',
    heading: 'Quick answers before you download.',
    items: [
      {
        q: 'Is AppDock completely free?',
        a: 'Yes — 100% free and open source, with no paid plans, no ads, and no account required.',
      },
      {
        q: 'Does it require root or void my warranty?',
        a: 'No. AppDock only uses Android’s standard built-in USB/Wi-Fi connection. It never roots your phone or modifies system partitions.',
      },
      {
        q: 'What if I accidentally disable the wrong app?',
        a: 'Critical phone apps are locked automatically so you cannot break core features. Any preinstalled app you disable or remove can be turned back on anytime in Recovery (Ctrl+H).',
      },
      {
        q: 'Can I connect without a USB cable?',
        a: 'Yes. On Android 11 or newer, you can pair your phone over your home Wi-Fi using a 6-digit pairing code or QR code right inside Settings.',
      },
      {
        q: 'Does AppDock collect any of my phone data?',
        a: 'Never. Everything runs locally on your Windows PC — your app list, icons, and undo history are never uploaded anywhere.',
      },
      {
        q: 'What if an app cannot be re-enabled or is in Samsung Deep Sleep?',
        a: 'AppDock automatically detects Samsung Deep Sleep (enabled=4) and explains how to wake it directly on your phone — with a 1-click button to open App Settings — instead of misreporting it as a locked system app.',
      },
      {
        q: 'Does AppDock warn me if an APK is already installed?',
        a: 'Yes. Before transferring any file, AppDock reads the APK/XAPK/APKS version locally and opens a comparison dialog offering Update, Reinstall, or a warning before trying a Downgrade.',
      },
      {
        q: 'Which Android devices are supported?',
        a: 'Android 8.0+ phones and tablets (Samsung, OPPO, Xiaomi, Vivo, Realme, OnePlus, Pixel) plus Android TV, Google TV, and TV Boxes. Core phone flows are hardware-tested on OPPO & Samsung; TV/Tablet flows currently pass automated mock suites.',
      },
    ],
  },
  footer: {
    tagline: 'Free Windows app to clean Android bloatware, catch pop-up ads, and manage apps safely.',
    productHeading: 'Product',
    resourcesHeading: 'Resources',
    legalHeading: 'Open Source',
    links: {
      features: 'Why It Helps',
      safety: 'Safety',
      download: 'Download',
      docs: 'Setup Guide',
      changelog: 'Changelog',
      releases: 'GitHub Releases',
      github: 'GitHub',
      license: 'MIT / Apache-2.0',
      privacy: 'Security Policy',
      contributing: 'Contributing',
    },
    moreProjectsHeading: 'More Projects',
    moreProjects: [
      {
        name: 'iDock',
        tag: 'iOS · Windows',
        description:
          'High-performance iOS screen mirroring, audio streaming, and remote control for iPhone & iPad on Windows.',
        url: 'https://github.com/phohoccode/iDock',
      },
      {
        name: 'gravity-quota',
        tag: 'TUI & CLI · Windows',
        description:
          'Terminal UI & CLI tool to monitor usage quotas and manage isolated multi-profile workflows on Windows.',
        url: 'https://github.com/phohoccode/gravity-quota',
      },
    ],
    copyright: '© phohoccode · MIT & Apache-2.0',
    footerBadge: 'Free · Private · Open Source',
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
    offlineDocsDesc: 'USB & Wi-Fi setup guide',
    offlineChangelogDesc: 'Version history & release notes',
  },
};
