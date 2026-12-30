import type { ReactNode } from 'react';

interface SimpleMarkdownProps {
  content: string;
  onOpenLink?: (url: string) => void;
  className?: string;
}

const SAFE_URL_RE = /^https?:\/\//i;

/**
 * Parses inline Markdown (`code`, **bold**, *italic*, [text](https://...))
 * into pure React nodes without `dangerouslySetInnerHTML`.
 */
function renderInline(text: string, onOpenLink?: (url: string) => void, keyPrefix = 'in'): ReactNode[] {
  const nodes: ReactNode[] = [];
  // Order matters: inline code first so markdown chars inside code stay literal,
  // then markdown links, bold, and italic.
  const tokenRe =
    /(`[^`]+`|\[([^\]]+)\]\((https?:\/\/[^\s)]+)\)|\*\*([^*]+)\*\*|__([^_]+)__|\*([^*\n]+)\*)/g;

  let lastIndex = 0;
  let match: RegExpExecArray | null;
  let part = 0;

  while ((match = tokenRe.exec(text)) !== null) {
    if (match.index > lastIndex) {
      nodes.push(text.slice(lastIndex, match.index));
    }

    const full = match[0];
    const key = `${keyPrefix}-${part++}`;

    if (full.startsWith('`') && full.endsWith('`')) {
      nodes.push(
        <code
          key={key}
          className="font-mono-code text-[12px] px-1.5 py-0.5 rounded-[5px] bg-[var(--bg-control)] text-[var(--text-primary)] border border-[var(--border)]"
        >
          {full.slice(1, -1)}
        </code>,
      );
    } else if (match[2] !== undefined && match[3] !== undefined && SAFE_URL_RE.test(match[3])) {
      const label = match[2];
      const href = match[3];
      nodes.push(
        onOpenLink ? (
          <button
            key={key}
            type="button"
            onClick={() => onOpenLink(href)}
            className="text-[var(--accent-text)] hover:underline cursor-pointer inline font-medium"
          >
            {label}
          </button>
        ) : (
          <a
            key={key}
            href={href}
            target="_blank"
            rel="noopener noreferrer"
            className="text-[var(--accent-text)] hover:underline font-medium"
          >
            {label}
          </a>
        ),
      );
    } else if (match[4] !== undefined || match[5] !== undefined) {
      const inner = match[4] ?? match[5] ?? '';
      nodes.push(
        <strong key={key} className="font-semibold text-[var(--text-primary)]">
          {renderInline(inner, onOpenLink, `${key}-b`)}
        </strong>,
      );
    } else if (match[6] !== undefined) {
      nodes.push(
        <em key={key} className="italic">
          {renderInline(match[6], onOpenLink, `${key}-i`)}
        </em>,
      );
    } else {
      nodes.push(full);
    }

    lastIndex = match.index + full.length;
  }

  if (lastIndex < text.length) {
    nodes.push(text.slice(lastIndex));
  }

  return nodes;
}

/**
 * Lightweight, XSS-safe Markdown renderer for release notes and changelog excerpts.
 * Supports headings, unordered/ordered lists, blockquotes, fenced code blocks,
 * inline code, bold, italic, and safe http(s) links.
 */
export function SimpleMarkdown({ content, onOpenLink, className = '' }: SimpleMarkdownProps) {
  const lines = content.replace(/\r\n/g, '\n').split('\n');
  const blocks: ReactNode[] = [];
  let i = 0;

  while (i < lines.length) {
    const rawLine = lines[i];
    const trimmed = rawLine.trim();

    if (!trimmed) {
      i++;
      continue;
    }

    // Fenced code block
    if (trimmed.startsWith('```')) {
      const codeLines: string[] = [];
      const startKey = i;
      i++;
      while (i < lines.length && !lines[i].trim().startsWith('```')) {
        codeLines.push(lines[i]);
        i++;
      }
      if (i < lines.length) i++;
      blocks.push(
        <pre
          key={`code-${startKey}`}
          className="font-mono-code text-[12px] leading-relaxed p-2.5 rounded-[var(--radius-input)] bg-[var(--bg-control)] border border-[var(--border)] text-[var(--text-primary)] overflow-x-auto"
        >
          <code>{codeLines.join('\n')}</code>
        </pre>,
      );
      continue;
    }

    // Horizontal rule
    if (/^(-{3,}|\*{3,}|_{3,})$/.test(trimmed)) {
      blocks.push(<hr key={`hr-${i}`} className="border-t border-[var(--border)] my-1" />);
      i++;
      continue;
    }

    // Heading (# .. ####)
    const headingMatch = /^(#{1,4})\s+(.+)$/.exec(trimmed);
    if (headingMatch) {
      const level = headingMatch[1].length;
      const text = headingMatch[2];
      const sizeClass =
        level <= 2
          ? 'text-[13.5px] font-semibold text-[var(--text-primary)] mt-1.5'
          : 'text-[12.5px] font-semibold uppercase tracking-[0.04em] text-[var(--text-primary)] mt-1.5';
      blocks.push(
        <h4 key={`h-${i}`} className={sizeClass}>
          {renderInline(text, onOpenLink, `h-${i}`)}
        </h4>,
      );
      i++;
      continue;
    }

    // Blockquote (> ...)
    if (trimmed.startsWith('>')) {
      const quoteLines: string[] = [];
      const startKey = i;
      while (i < lines.length && lines[i].trim().startsWith('>')) {
        quoteLines.push(lines[i].trim().replace(/^>\s?/, ''));
        i++;
      }
      blocks.push(
        <blockquote
          key={`q-${startKey}`}
          className="pl-3 border-l-2 border-[var(--border-strong)] text-[12.5px] text-[var(--text-muted)] space-y-1"
        >
          {quoteLines.map((ql, idx) => (
            <p key={idx} className="m-0 leading-relaxed">
              {renderInline(ql, onOpenLink, `q-${startKey}-${idx}`)}
            </p>
          ))}
        </blockquote>,
      );
      continue;
    }

    // Unordered list (- / * / •)
    if (/^[-*•]\s+/.test(trimmed)) {
      const items: string[] = [];
      const startKey = i;
      while (i < lines.length && /^[-*•]\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^[-*•]\s+/, ''));
        i++;
      }
      blocks.push(
        <ul key={`ul-${startKey}`} className="list-disc pl-5 space-y-1.5 text-[13px] text-[var(--text-muted)]">
          {items.map((item, idx) => (
            <li key={idx} className="leading-relaxed">
              {renderInline(item, onOpenLink, `ul-${startKey}-${idx}`)}
            </li>
          ))}
        </ul>,
      );
      continue;
    }

    // Ordered list (1. ...)
    if (/^\d+\.\s+/.test(trimmed)) {
      const items: string[] = [];
      const startKey = i;
      while (i < lines.length && /^\d+\.\s+/.test(lines[i].trim())) {
        items.push(lines[i].trim().replace(/^\d+\.\s+/, ''));
        i++;
      }
      blocks.push(
        <ol key={`ol-${startKey}`} className="list-decimal pl-5 space-y-1.5 text-[13px] text-[var(--text-muted)]">
          {items.map((item, idx) => (
            <li key={idx} className="leading-relaxed">
              {renderInline(item, onOpenLink, `ol-${startKey}-${idx}`)}
            </li>
          ))}
        </ol>,
      );
      continue;
    }

    // Regular paragraph (group contiguous plain lines)
    const paraLines: string[] = [];
    const startKey = i;
    while (
      i < lines.length &&
      lines[i].trim() !== '' &&
      !/^(#{1,4}\s+|[-*•]\s+|\d+\.\s+|>|```|(-{3,}|\*{3,}|_{3,})$)/.test(lines[i].trim())
    ) {
      paraLines.push(lines[i].trim());
      i++;
    }
    blocks.push(
      <p key={`p-${startKey}`} className="m-0 text-[13px] text-[var(--text-muted)] leading-relaxed">
        {renderInline(paraLines.join(' '), onOpenLink, `p-${startKey}`)}
      </p>,
    );
  }

  return <div className={`flex flex-col gap-2 ${className}`}>{blocks}</div>;
}
