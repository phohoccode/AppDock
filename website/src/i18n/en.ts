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
    zoomHint: 'Click to view full-size gallery',
    videoPlayLabel: 'Play walkthrough',
    videoPauseLabel: 'Pause walkthrough',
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
        title: 'Clean bloatware or limit background activity',
        description:
          'Turn off unwanted preinstalled apps in a few clicks, or apply Gentle, Balanced, or Max activity limits to save battery without removing the app — and restore defaults anytime.',
      },
      {
        pain: 'Random full-screen ads interrupting your phone',
        title: 'Catch pop-up culprits & block ads system-wide',
        description:
          'Pinpoint the exact app throwing pop-up ads over your screen in seconds, then enable system-wide Private DNS ad blocking in one click — no VPN app needed.',
      },
      {
        pain: 'Phone feeling slow or running out of memory',
        title: 'Speed up your phone & reclaim RAM',
        description:
          'Spot heavy preinstalled services and top memory-hungry apps at a glance, see real Before → After free RAM gains, and verify core system components stay healthy.',
      },
      {
        pain: 'Installing or saving APK / XAPK files from Windows',
        title: 'Drag-and-drop APK install & instant backup',
        description:
          'Drop .apk, .xapk, .apks, or .apkm packages straight onto AppDock. If an app is already installed, AppDock compares versions first so you can update, reinstall, or cancel safely.',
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
        id: 'speed',
        label: 'Speed & RAM',
        eyebrow: 'Speed & RAM',
        title: 'Find what slows your phone down in seconds.',
        caption:
          'See which preinstalled apps and background services are consuming memory, then clean them up safely.',
        bullets: [
          'Highlights preinstalled RAM hogs and heavy background drainers with clear reclaimable memory totals.',
          'Measures real Before → After free RAM and active background tasks right after you clean up.',
          'Inspect live running processes and force-stop or restrict background activity in one click.',
        ],
      },
      {
        id: 'controls',
        label: 'Activity Limits & Permissions',
        eyebrow: 'Permissions & Data',
        title: 'Quiet battery-draining apps without uninstalling.',
        caption:
          'Fine-tune background activity, storage, and individual permissions from a single side panel.',
        bullets: [
          'Choose Gentle, Balanced, or Max Activity Limits — or restore the app’s original settings anytime.',
          'Clear app cache or wipe app data with a clear confirmation step before anything is erased.',
          'Review privacy risks and toggle individual runtime permissions like Notifications or Location.',
        ],
      },
      {
        id: 'system',
        label: 'Pop-up Ad Finder',
        eyebrow: 'Pop-up Ad Finder',
        title: 'Catch the exact app throwing pop-up ads.',
        caption:
          'Stop guessing which app just pushed a full-screen ad over your phone.',
        bullets: [
          'Click "Watch for Ads (30s)" to monitor live, or "Scan Now" the moment an ad appears.',
          'Pinpoints both the currently open app and any hidden apps drawing overlays over your screen.',
          'Jump straight to the culprit with "Inspect App" to disable, restrict, or uninstall it.',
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
          'Lists every queued app with clear reversibility badges so you know what can be undone.',
          'Automatically locks critical components like Android System WebView, Home Screen, and Keyboard.',
          'Defaults to reversible Disable in Safe Mode, with optional technical commands when you want full transparency.',
        ],
      },
      {
        id: 'recovery',
        label: 'Recovery & OTA Prep',
        eyebrow: 'Recovery & Undo',
        title: 'Bring apps back or prepare safely for updates.',
        caption:
          'Removed system apps, recent undo history, and Android update checkpoints stay neatly organized in one place.',
        bullets: [
          'Restore an individual system app or click "Restore All" to bring everything back in one step.',
          'Save a Pre-OTA checkpoint before updating Android so system updates finish smoothly.',
          'Use guided troubleshooting in Recent Undo to isolate any change that caused an issue.',
        ],
      },
      {
        id: 'settings',
        label: 'Wireless & QR',
        eyebrow: 'Wireless & QR',
        title: 'Connect over Wi-Fi without a USB cable.',
        caption:
          'Pair Android 11+ phones by scanning a QR code, or connect Android TV boxes directly on your home Wi-Fi.',
        bullets: [
          'Scan once with "Connect with QR Code", then reconnect anytime using "Find Phone on Wi-Fi".',
          'Supports 6-digit pairing codes and direct IP:Port connections for Android TV and TV Boxes.',
          'Customize Light/Dark themes, English/Tiếng Việt, and 3 Text Size levels for comfortable reading.',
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
      'Some manufacturers restrict changes to select built-in apps or put unused apps into Deep Sleep — AppDock clearly explains the status and guides you when an action must be done on the phone.',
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
        q: 'Can I limit battery-draining apps without uninstalling them?',
        a: 'Yes. Open any app’s Permissions & Data tab and pick an Activity Limit (Gentle, Balanced, or Max) to curb background drain while keeping the app installed — and restore its original settings anytime.',
      },
      {
        q: 'Can I install APK or XAPK files from my computer?',
        a: 'Yes. Drag and drop .apk, .xapk, .apks, or .apkm files straight onto AppDock. If the app is already on your device, AppDock compares versions first so you can update, reinstall, or cancel safely.',
      },
      {
        q: 'Which Android devices are supported?',
        a: 'AppDock works with Android 8.0 and newer across popular phone and tablet brands — including Samsung, OPPO, Xiaomi, Vivo, Realme, OnePlus, and Google Pixel — as well as Android TV, Google TV, and TV Boxes.',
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
