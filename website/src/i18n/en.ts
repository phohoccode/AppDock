import type { SiteCopy } from './types';

export const en: SiteCopy = {
  meta: {
    title: 'AppDock — Experience Android. Your way.',
    description:
      'Free Windows app to disable unwanted preinstalled Android apps, catch pop-up ad culprits, speed up your phone, and manage APKs safely — without root.',
    ogTitle: 'AppDock — Experience Android. Your way.',
    ogDescription:
      'Clean preinstalled bloatware, stop full-screen pop-up ads, and manage Android apps safely from Windows. Free, private, no root.',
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
      'A free Windows app that helps you disable unused preinstalled apps, catch apps causing pop-up ads, and manage your Android phone safely — no root required.',
    primaryCta: 'Download Free for Windows',
    secondaryCta: 'See How It Works',
    metaLine: 'Windows 10 / 11 (64-bit) · Free Forever · Works via USB or Wi-Fi',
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
        title: 'Clean safe-to-remove bloatware in bulk',
        description:
          'AppDock highlights unwanted preinstalled apps that are safe to turn off, so you can declutter your phone in a few clicks without guessing.',
      },
      {
        pain: 'Random full-screen ads interrupting your phone',
        title: 'Catch pop-up culprits & block ads system-wide',
        description:
          'Pinpoint the exact app throwing pop-up ads over your screen in seconds, then turn on system-wide Private DNS ad blocking in one click — no VPN app needed.',
      },
      {
        pain: 'Phone feeling slow or draining battery in the background',
        title: 'Find RAM hogs & see real Before → After impact',
        description:
          'Run a quick phone speed check to spot heavy background apps and preinstalled services using memory, then measure how much RAM you reclaimed.',
      },
      {
        pain: 'Managing APK files from your computer',
        title: 'Drag-and-drop APK install & quick backup',
        description:
          'Install single or multi-part APK bundles straight from Windows, or save an app installer from your phone to your PC whenever you need it.',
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
        label: 'Pop-up Ad Finder',
        eyebrow: 'Pop-up Ad Finder',
        title: 'Catch the exact app throwing pop-up ads.',
        caption:
          'Stop guessing which app just pushed a full-screen ad over your phone.',
        bullets: [
          'Click "Watch for Ads (30s)" to monitor live, or "Scan Now" the moment an ad appears.',
          'Pinpoints both the currently open app and any apps drawing over your screen.',
          'Click "Inspect App" to jump straight to disabling or uninstalling the culprit.',
        ],
      },
      {
        id: 'safety',
        label: 'Review Changes',
        eyebrow: 'Review Changes',
        title: 'Review every change before anything runs.',
        caption:
          'Nothing touches your phone until you inspect this summary and click Apply.',
        bullets: [
          'Lists each queued app with clear reversibility badges ("Easily reversible").',
          'Automatically skips critical components like Android System WebView under Protected (Skipped).',
          'Defaults to reversible Disable in Safe Mode, with expandable technical commands if needed.',
        ],
      },
      {
        id: 'recovery',
        label: 'Recovery & Undo',
        eyebrow: 'Recovery & Undo',
        title: 'Bring back removed system apps in one click.',
        caption:
          'Removed system apps and recent actions stay organized in one place whenever you change your mind.',
        bullets: [
          'Separates "Removed System Apps" from "Recent Undo" history cleanly.',
          'Click "Restore" on an individual app or "Restore All" to bring everything back at once.',
          'Clearly notes that removed user-app data cannot be recovered.',
        ],
      },
      {
        id: 'settings',
        label: 'Wireless & QR',
        eyebrow: 'Wireless & QR',
        title: 'Connect over Wi-Fi without a USB cable.',
        caption:
          'Pair and manage Android 11+ phones over your local Wi-Fi network in seconds.',
        bullets: [
          'Click "Scan Wi-Fi Devices" to find paired phones automatically, or enter IP:Port directly.',
          'Pair for the first time with "Pair with QR Code" or a 6-digit pairing code.',
          'Includes a built-in 3-step guide right on screen so setup is effortless.',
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
      'Some phone brands lock certain built-in apps from being changed; AppDock tells you clearly instead of pretending it worked.',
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
      'Android 8.0 or newer (Android 11+ for wireless Wi-Fi)',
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
        q: 'Which Android phones are supported?',
        a: 'AppDock works with Android 8.0 and newer across popular brands like Samsung, OPPO, Xiaomi, Vivo, Realme, OnePlus, and Google Pixel.',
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
