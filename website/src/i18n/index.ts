import { en } from './en';
import { vi } from './vi';
import type { Locale, SiteCopy } from './types';

export type { Locale, SiteCopy };

export function getCopy(locale: Locale): SiteCopy {
  return locale === 'vi' ? vi : en;
}

export function localizedPath(locale: Locale, path = '/'): string {
  const clean = path.startsWith('/') ? path : `/${path}`;
  if (locale === 'vi') {
    return clean === '/' ? '/vi/' : `/vi${clean}`;
  }
  return clean;
}
