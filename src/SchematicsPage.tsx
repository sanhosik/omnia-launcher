import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Search, FileBox, Download, Blocks, X, Loader2 } from "lucide-react";
import "./Schematics.css";

export type SchematicMod = "create" | "worldedit" | "litematica";
export type SchematicFormat = ".nbt" | ".schem" | ".schematic" | ".litematic";

export interface SchematicItem {
  id: string;
  title: string;
  author: string;
  source: string;
  modId: SchematicMod | string;
  format: SchematicFormat | string;
  description: string;
  previewUrl?: string | null;
  isIconPreview?: boolean;
  downloadUrl?: string | null;
  projectUrl?: string | null;
  projectId?: string | null;
}

interface ProviderError {
  provider: string;
  message: string;
}

interface SchematicSearchResponse {
  items: SchematicItem[];
  errors: ProviderError[];
}

type ModTab = "all" | SchematicMod;

const MOD_TABS: { id: ModTab; label: string }[] = [
  { id: "all", label: "Все" },
  { id: "create", label: "Create" },
  { id: "worldedit", label: "WorldEdit" },
  { id: "litematica", label: "Litematica" },
];

const MOD_LABELS: Record<string, string> = {
  create: "Create",
  worldedit: "WorldEdit",
  litematica: "Litematica",
};

function SchematicCard({
  item,
  onDownload,
}: {
  item: SchematicItem;
  onDownload: (item: SchematicItem) => void;
}) {
  const [imgFailed, setImgFailed] = useState(false);
  const modLabel = MOD_LABELS[item.modId] ?? item.modId;
  const hasImage = Boolean(item.previewUrl) && !imgFailed;

  return (
    <article className="schematic-card">
      <div className={`schematic-thumb mod-${item.modId}`}>
        {hasImage && !item.isIconPreview ? (
          <img
            className="schematic-cover-img"
            src={item.previewUrl!}
            alt={item.title}
            loading="lazy"
            onError={() => setImgFailed(true)}
          />
        ) : hasImage && item.isIconPreview ? (
          <div className="schematic-icon-stage">
            <img
              className="schematic-icon-img"
              src={item.previewUrl!}
              alt={item.title}
              loading="lazy"
              onError={() => setImgFailed(true)}
            />
          </div>
        ) : (
          <div className="schematic-thumb-placeholder">
            <FileBox size={32} strokeWidth={1.5} />
            <span>{modLabel}</span>
          </div>
        )}
        <span className="schematic-format-badge">{item.format}</span>
      </div>

      <div className="schematic-body">
        <div className="schematic-top-row">
          <span className="schematic-mod-pill">{modLabel}</span>
          <span className="schematic-source">{item.source}</span>
        </div>

        <h3 className="schematic-title" title={item.title}>
          {item.title}
        </h3>

        <div className="schematic-author">Автор: {item.author}</div>

        <p className="schematic-desc">{item.description}</p>

        <button
          type="button"
          className="schematic-download-btn"
          onClick={() => onDownload(item)}
        >
          <Download size={16} />
          <span>Скачать</span>
        </button>
      </div>
    </article>
  );
}

export default function SchematicsPage() {
  const [query, setQuery] = useState("");
  const [modTab, setModTab] = useState<ModTab>("all");
  const [items, setItems] = useState<SchematicItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [providerErrors, setProviderErrors] = useState<ProviderError[]>([]);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    const timer = setTimeout(async () => {
      setLoading(true);
      try {
        const res = await invoke<SchematicSearchResponse>("search_schematics", {
          query: query.trim(),
          modFilter: modTab,
          limit: 24,
        });
        if (cancelled) return;
        setItems(res.items ?? []);
        setProviderErrors(res.errors ?? []);
      } catch (err) {
        if (cancelled) return;
        setItems([]);
        setProviderErrors([
          {
            provider: "Поиск",
            message: String(err),
          },
        ]);
      } finally {
        if (!cancelled) setLoading(false);
      }
    }, 250);

    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [query, modTab]);

  const handleDownload = (item: SchematicItem) => {
    const modLabel = MOD_LABELS[item.modId] ?? item.modId;
    setStatusMessage(
      `Выбрана схема «${item.title}» (${item.format}, ${modLabel}, источник: ${item.source}). Скачивание и установка в сборку появятся на этапах 4–7.`
    );
  };

  return (
    <div className="schematics-page">
      <div className="schematics-header">
        <div>
          <h2>Каталог схематик</h2>
          <p>
            Поиск и установка построек для Create, WorldEdit и Litematica из
            единого каталога.
          </p>
        </div>

        <div className="schematics-icon">
          <Blocks size={28} />
        </div>
      </div>

      <div className="schematics-search">
        <Search size={20} />
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="Поиск по названию, автору, формату (.nbt, .schem, .litematic)..."
        />
        {loading && <Loader2 size={18} className="schematics-spinner" />}
        {query && (
          <button
            type="button"
            className="schematics-clear-btn"
            title="Очистить поиск"
            onClick={() => setQuery("")}
          >
            <X size={16} />
          </button>
        )}
      </div>

      <div className="schematics-filters" role="tablist" aria-label="Мод схемы">
        {MOD_TABS.map((tab) => (
          <button
            key={tab.id}
            type="button"
            role="tab"
            aria-selected={modTab === tab.id}
            className={
              "schematics-filter" + (modTab === tab.id ? " active" : "")
            }
            onClick={() => setModTab(tab.id)}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {providerErrors.length > 0 && (
        <div className="schematics-notice" role="status">
          <span>
            Ошибка источника:{" "}
            {providerErrors.map((e) => `${e.provider} (${e.message})`).join("; ")}
          </span>
          <button
            type="button"
            className="schematics-notice-close"
            onClick={() => setProviderErrors([])}
            aria-label="Закрыть предупреждение"
          >
            <X size={15} />
          </button>
        </div>
      )}

      {statusMessage && (
        <div className="schematics-notice" role="status">
          <span>{statusMessage}</span>
          <button
            type="button"
            className="schematics-notice-close"
            onClick={() => setStatusMessage(null)}
            aria-label="Закрыть уведомление"
          >
            <X size={15} />
          </button>
        </div>
      )}

      {loading && items.length === 0 ? (
        <div className="schematics-empty">
          <FileBox size={52} strokeWidth={1.3} />
          <h3>Ищем схемы...</h3>
          <p>Опрашиваем подключённые источники.</p>
        </div>
      ) : items.length > 0 ? (
        <div className="schematics-grid">
          {items.map((item) => (
            <SchematicCard
              key={item.id}
              item={item}
              onDownload={handleDownload}
            />
          ))}
        </div>
      ) : (
        <div className="schematics-empty">
          <FileBox size={52} strokeWidth={1.3} />
          <h3>Схемы не найдены</h3>
          <p>
            Попробуй изменить поисковый запрос или переключить вкладку мода.
          </p>
          <span>
            Вкладка: {MOD_TABS.find((t) => t.id === modTab)?.label} · Поиск:{" "}
            {query.trim() || "не задан"}
          </span>
        </div>
      )}
    </div>
  );
}