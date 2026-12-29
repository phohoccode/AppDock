import { useState } from 'react';
import { Check, Copy } from 'lucide-react';

export function CopyChecksum({
  value,
  copyLabel,
  copiedLabel,
}: {
  value: string;
  copyLabel: string;
  copiedLabel: string;
}) {
  const [copied, setCopied] = useState(false);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(value);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // Clipboard blocked in insecure context
    }
  };

  return (
    <button
      type="button"
      onClick={handleCopy}
      className="h-8 px-3 rounded-[7px] border border-[var(--border)] bg-[var(--surface-subtle)] hover:border-[var(--border-strong)] text-[12.5px] font-medium text-[var(--text-secondary)] hover:text-[var(--text)] inline-flex items-center gap-1.5 transition-colors cursor-pointer shrink-0"
    >
      {copied ? <Check size={13} className="text-[var(--success)]" /> : <Copy size={13} />}
      <span>{copied ? copiedLabel : copyLabel}</span>
    </button>
  );
}
