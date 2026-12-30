export function InspectorKvRow({
  label,
  value,
  mono,
  title,
  wrapValue,
}: {
  label: string;
  value: string;
  mono?: boolean;
  title?: string;
  wrapValue?: boolean;
}) {
  return (
    <div className="inspector-kv-row">
      <span className="text-[var(--text-muted)] font-medium shrink-0">{label}</span>
      <span
        title={title ?? value}
        className={`text-[var(--text-primary)] tabular-nums text-right min-w-0 ${
          mono ? 'font-mono-code text-[12.5px]' : ''
        } ${wrapValue ? 'break-words' : 'truncate'}`}
      >
        {value}
      </span>
    </div>
  );
}
