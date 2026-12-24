import { useEffect, useMemo, useRef, useState } from "react";
import { ChevronDown } from "lucide-react";
import type { VersionInfo } from "./useVersions";
import "./Dropdown.css";

type Props = {
  versions: VersionInfo[];
  value: string;
  snapshots: boolean;
  onChange: (id: string) => void;
};

export default function VersionPicker({ versions, value, snapshots, onChange }: Props) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    return () => document.removeEventListener("mousedown", onDown);
  }, [open]);

  const shown = useMemo(() => {
    const q = query.trim();
    return versions
      .filter((v) => (v.type === "release" || (snapshots && v.type === "snapshot")) && v.id.includes(q))
      .slice(0, 300);
  }, [versions, snapshots, query]);

  return (
    <div className="dd" ref={ref}>
      <button type="button" className="dd-head" onClick={() => setOpen(!open)}>
        <span>{value || "Выбери версию"}</span>
        <ChevronDown size={16} className={open ? "chev open" : "chev"} />
      </button>

      {open && (
        <div className="dd-list">
          <input
            className="text-input dd-search"
            value={query}
            placeholder="Поиск версии"
            onChange={(e) => setQuery(e.target.value)}
          />
          {shown.map((v) => (
            <button
              key={v.id}
              type="button"
              className={"dd-item" + (v.id === value ? " active" : "")}
              onClick={() => {
                onChange(v.id);
                setOpen(false);
              }}
            >
              <span>{v.id}</span>
              {v.type === "snapshot" && <small>снапшот</small>}
            </button>
          ))}
          {shown.length === 0 && <p className="build-meta">Ничего не найдено</p>}
        </div>
      )}
    </div>
  );
}