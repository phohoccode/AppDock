import fs from 'node:fs';
import path from 'node:path';

export interface ReleaseAssetInfo {
  name: string;
  downloadUrl: string;
  sizeBytes: number;
  sizeFormatted: string;
  sha256: string | null;
}

export interface ReleaseInfo {
  hasPublishedRelease: boolean;
  version: string;
  tagName: string;
  publishedAt: string | null;
  releaseUrl: string;
  portableZip: ReleaseAssetInfo | null;
  checksumsUrl: string | null;
  highlights: string[];
  source: 'github-releases' | 'repository-fallback';
}

const REPO_OWNER = 'phohoccode';
const REPO_NAME = 'AppDock';
const RELEASES_PAGE_URL = `https://github.com/${REPO_OWNER}/${REPO_NAME}/releases`;

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '—';
  const mb = bytes / (1024 * 1024);
  if (mb >= 1) return `${mb.toFixed(1)} MB`;
  return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}

function readRepoFallback(): ReleaseInfo {
  let version = '1.0.0';
  let publishedAt: string | null = null;
  const highlights: string[] = [];

  try {
    const pkgPath = path.resolve(process.cwd(), '../ui/package.json');
    if (fs.existsSync(pkgPath)) {
      const pkg = JSON.parse(fs.readFileSync(pkgPath, 'utf8')) as { version?: string };
      if (pkg.version) version = pkg.version;
    }
  } catch {
    // Keep verified fallback version
  }

  try {
    const changelogPath = path.resolve(process.cwd(), '../CHANGELOG.md');
    if (fs.existsSync(changelogPath)) {
      const raw = fs.readFileSync(changelogPath, 'utf8');
      const headerMatch = raw.match(/^## \[([^\]]+)\]\s*-\s*(\d{4}-\d{2}-\d{2})/m);
      if (headerMatch) {
        publishedAt = headerMatch[2];
      }
      const firstSection = raw.split(/^## \[/m)[1] || '';
      const bulletLines = firstSection
        .split(/\r?\n/)
        .filter((line) => line.trim().startsWith('- '))
        .slice(0, 5)
        .map((line) =>
          line
            .trim()
            .slice(2)
            .replace(/\*\*([^*]+)\*\*/g, '$1')
            .replace(/`([^`]+)`/g, '$1'),
        );
      highlights.push(...bulletLines);
    }
  } catch {
    // Keep empty highlights if unavailable
  }

  return {
    hasPublishedRelease: false,
    version,
    tagName: `v${version}`,
    publishedAt,
    releaseUrl: RELEASES_PAGE_URL,
    portableZip: null,
    checksumsUrl: null,
    highlights,
    source: 'repository-fallback',
  };
}

function parseSha256Sums(text: string, targetFileName: string): string | null {
  for (const rawLine of text.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line) continue;
    const match = line.match(/^([a-fA-F0-9]{64})\s+\*?(.+)$/);
    if (match && match[2].trim().toLowerCase() === targetFileName.toLowerCase()) {
      return match[1].toLowerCase();
    }
  }
  return null;
}

let cachedReleasePromise: Promise<ReleaseInfo> | null = null;

export function getLatestReleaseInfo(): Promise<ReleaseInfo> {
  if (cachedReleasePromise) return cachedReleasePromise;
  cachedReleasePromise = fetchLatestRelease();
  return cachedReleasePromise;
}

async function fetchLatestRelease(): Promise<ReleaseInfo> {
  const fallback = readRepoFallback();

  if (process.env.APPDOCK_OFFLINE_BUILD === '1') {
    return fallback;
  }

  try {
    const headers: Record<string, string> = {
      Accept: 'application/vnd.github+json',
      'User-Agent': 'AppDock-Website-Build/1.0',
    };
    if (process.env.GITHUB_TOKEN) {
      headers.Authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
    }

    const controller = new AbortController();
    const timer = setTimeout(() => controller.abort(), 5000);
    const res = await fetch(
      `https://api.github.com/repos/${REPO_OWNER}/${REPO_NAME}/releases/latest`,
      { headers, signal: controller.signal },
    );
    clearTimeout(timer);

    if (!res.ok) {
      return fallback;
    }

    const data = (await res.json()) as {
      tag_name?: string;
      published_at?: string;
      html_url?: string;
      body?: string;
      assets?: Array<{
        name: string;
        size: number;
        browser_download_url: string;
      }>;
    };

    const tagName = data.tag_name || fallback.tagName;
    const version = tagName.replace(/^v/i, '');
    const assets = data.assets || [];

    const zipAsset = assets.find(
      (a) =>
        /windows/i.test(a.name) &&
        /\.zip$/i.test(a.name),
    );
    const sumsAsset = assets.find((a) => /sha256sums/i.test(a.name));

    let sha256: string | null = null;
    if (zipAsset && sumsAsset) {
      try {
        const sumCtrl = new AbortController();
        const sumTimer = setTimeout(() => sumCtrl.abort(), 4000);
        const sumRes = await fetch(sumsAsset.browser_download_url, {
          signal: sumCtrl.signal,
        });
        clearTimeout(sumTimer);
        if (sumRes.ok) {
          sha256 = parseSha256Sums(await sumRes.text(), zipAsset.name);
        }
      } catch {
        sha256 = null;
      }
    }

    const bodyHighlights = (data.body || '')
      .split(/\r?\n/)
      .filter((line) => line.trim().startsWith('- '))
      .slice(0, 5)
      .map((line) =>
        line
          .trim()
          .slice(2)
          .replace(/\*\*([^*]+)\*\*/g, '$1')
          .replace(/`([^`]+)`/g, '$1'),
      );

    return {
      hasPublishedRelease: Boolean(zipAsset),
      version,
      tagName,
      publishedAt: data.published_at ? data.published_at.slice(0, 10) : fallback.publishedAt,
      releaseUrl: data.html_url || RELEASES_PAGE_URL,
      portableZip: zipAsset
        ? {
            name: zipAsset.name,
            downloadUrl: zipAsset.browser_download_url,
            sizeBytes: zipAsset.size,
            sizeFormatted: formatBytes(zipAsset.size),
            sha256,
          }
        : null,
      checksumsUrl: sumsAsset ? sumsAsset.browser_download_url : null,
      highlights: bodyHighlights.length > 0 ? bodyHighlights : fallback.highlights,
      source: 'github-releases',
    };
  } catch {
    return fallback;
  }
}
