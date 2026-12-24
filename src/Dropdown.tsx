import { useEffect, useRef, useState } from "react";
import { ChevronDown } from "lucide-react";
import "./Dropdown.css";

export type Option = { value: string; label: string; disabled?: boolean; hint?: string };

type Props = {
  value: string;
  options: Option[];
  onChange: (value: string) => void;
  compact?: boolean;
  prefix?: string;
};

export default function Dropdown({ value, options, onChange, compact, prefix }: Props) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [open]);

  const current = options.find((o) => o.value === value);

  return (
    <div className={"dd" + (compact ? " compact" : "")} ref={ref}>
      <button type="button" className="dd-head" onClick={() => setOpen(!open)}>
        <span>
          {prefix && <span className="dd-prefix">{prefix} </span>}
          {current?.label ?? value}
        </span>
        <ChevronDown size={16} className={open ? "chev open" : "chev"} />
      </button>

      {open && (
        <div className="dd-list">
          {options.map((o) => (
            <button
              key={o.value}
              type="button"
              className={"dd-item" + (o.value === value ? " active" : "")}
              disabled={o.disabled}
              onClick={() => {
                onChange(o.value);
                setOpen(false);
              }}
            >
              <span>{o.label}</span>
              {o.hint && <small>{o.hint}</small>}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}