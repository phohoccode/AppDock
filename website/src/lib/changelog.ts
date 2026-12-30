import fs from 'node:fs';
import path from 'node:path';

export interface ChangelogGroup {
  heading: string;
  items: Array<{
    lead: string | null;
    text: string;
    nested?: boolean;
  }>;
}

export interface ChangelogRelease {
  version: string;
  date: string;
  groups: ChangelogGroup[];
}

export function getChangelogReleases(): ChangelogRelease[] {
  const changelogPath = path.resolve(process.cwd(), '../CHANGELOG.md');
  if (!fs.existsSync(changelogPath)) return [];

  const raw = fs.readFileSync(changelogPath, 'utf8');
  const releases: ChangelogRelease[] = [];
  let currentRelease: ChangelogRelease | null = null;
  let currentGroup: ChangelogGroup | null = null;

  for (const line of raw.split(/\r?\n/)) {
    const trimmed = line.trim();
    const isNested = /^\s{2,}-\s+/.test(line);
    const relMatch = trimmed.match(/^## \[([^\]]+)\]\s*-\s*(.+)$/);
    if (relMatch) {
      currentRelease = {
        version: relMatch[1].trim(),
        date: relMatch[2].trim(),
        groups: [],
      };
      releases.push(currentRelease);
      currentGroup = null;
      continue;
    }

    const groupMatch = trimmed.match(/^### (.+)$/);
    if (groupMatch && currentRelease) {
      currentGroup = {
        heading: groupMatch[1].trim(),
        items: [],
      };
      currentRelease.groups.push(currentGroup);
      continue;
    }

    if (trimmed.startsWith('- ') && currentRelease) {
      if (!currentGroup) {
        currentGroup = { heading: 'Changes', items: [] };
        currentRelease.groups.push(currentGroup);
      }
      const body = trimmed.slice(2);
      const boldLead = body.match(/^\*\*([^*]+?)(?::)?\*\*:?\s*(.*)$/);
      if (boldLead) {
        currentGroup.items.push({
          lead: boldLead[1].replace(/:$/, '').replace(/`([^`]+)`/g, '$1'),
          text: boldLead[2].replace(/`([^`]+)`/g, '$1').replace(/\*\*([^*]+)\*\*/g, '$1'),
          nested: isNested,
        });
      } else {
        currentGroup.items.push({
          lead: null,
          text: body.replace(/`([^`]+)`/g, '$1').replace(/\*\*([^*]+)\*\*/g, '$1'),
          nested: isNested,
        });
      }
    }
  }

  return releases;
}
