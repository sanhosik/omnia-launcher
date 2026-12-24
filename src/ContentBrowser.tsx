import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ChevronLeft, ChevronRight, Download, Heart, Lock, Search, X } from "lucide-react";
import Dropdown from "./Dropdown";
import { categoryName, headerName } from "./categories";
import { supportsMods } from "./loaders";
import type { Build } from "./useBuilds";
import "./Modal.css";
import "./Content.css";

type Kind = "mod" | "resourcepack" | "shader" | "modpack";
type Hit = {
  project_id: string;
  title: string;
  author: string;
  description: string;
  icon_url: string | null;
  downloads: number;
  follows: number;
  display_categories?: string[];
  categories?: string[];
};
type SearchResult = { hits: Hit[]; total_hits: number };
type Category = { name: string; header: string };
type Progress = { done: number; total: number };

const KIND_LABELS: Record<string, string> = {
  mod: "Моды",
  resourcepack: "Наборы ресурсов",
  shader: "Шейдеры",
};

const SORTS = [
  { value: "relevance", label: "Релевантность" },
  { value: "downloads", label: "Загрузки" },
  { value: "follows", label: "Лайки" },
  { value: "newest", label: "Новизна" },
  { value: "updated", label: "Обновление" },
];

const VIEWS = ["5", "10", "15", "20", "50"].map((v) => ({ value: v, label: v }));

function compact(n: number): string {
  if (n >= 1_000_000) return (n / 1_000_000).toFixed(1) + "M";
  if (n >= 1000) return (n / 1000).toFixed(1) + "K";
  return String(n);
}

function pageList(current: number, count: number): (number | "…")[] {
  const set = new Set<number>([0, count - 1, current - 1, current, current + 1]);
  const nums = Array.from(set)
    .filter((n) => n >= 0 && n < count)
    .sort((a, b) => a - b);
  const out: (number | "…")[] = [];
  nums.forEach((n, i) => {
    if (i > 0 && n - nums[i - 1] > 1) out.push("…");
    out.push(n);
  });
  return out;
}

type Props = {
  build: Build | null;
  initialKind?: Kind;
  installedIds?: string[];
  onClose: () => void;
  onModpackCreated?: (build: Build) => void;
};

export default function ContentBrowser({
  build,
  initialKind,
  installedIds = [],
  onClose,
  onModpackCreated,
}: Props) {
  const kinds: Kind[] = build
    ? supportsMods(build.loader)
      ? ["mod", "resourcepack", "shader"]
      : ["resourcepack", "shader"]
    : ["modpack"];

  const [kind, setKind] = useState<Kind>(
    initialKind && kinds.includes(initialKind) ? initialKind : kinds[0]
  );
  const [cats, setCats] = useState<Category[]>([]);
  const [selectedCats, setSelectedCats] = useState<string[]>([]);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState("relevance");
  const [limit, setLimit] = useState(10);
  const [page, setPage] = useState(0);
  const [hits, setHits] = useState<Hit[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [installing, setInstalling] = useState<string | null>(null);
  const [done, setDone] = useState<string[]>(installedIds);
  const [message, setMessage] = useState("");
  const [progress, setProgress] = useState<Progress | null>(null);
  const request = useRef(0);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  useEffect(() => {
    const unlisten = listen<Progress>("modpack-progress", (e) => setProgress(e.payload));
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  useEffect(() => {
    setSelectedCats([]);
    setPage(0);
    invoke<Category[]>("list_categories", { projectType: kind })
      .then(setCats)
      .catch(() => setCats([]));
  }, [kind]);

  async function runSearch() {
    const id = ++request.current;
    setLoading(true);
    setError("");
    try {
      const res = await invoke<SearchResult>("search_content", {
        projectType: kind,
        query,
        gameVersion: build && kind !== "modpack" ? build.version : "",
        loader: build && kind === "mod" ? build.loader : "",
        categories: selectedCats,
        sort,
        limit,
        offset: page * limit,
      });
      if (id !== request.current) return;
      setHits(res.hits);
      setTotal(res.total_hits);
    } catch (e) {
      if (id === request.current) setError(String(e));
    }
    if (id === request.current) setLoading(false);
  }

  useEffect(() => {
    const timer = setTimeout(runSearch, 300);
    return () => clearTimeout(timer);
  }, [kind, query, selectedCats, sort, limit, page]);

  function toggleCat(name: string) {
    setPage(0);
    setSelectedCats((c) => (c.includes(name) ? c.filter((x) => x !== name) : [...c, name]));
  }

  async function install(hit: Hit) {
    setInstalling(hit.project_id);
    setMessage("");
    setProgress(null);
    try {
      if (kind === "modpack") {
        const created = await invoke<Build>("install_modpack", {
          projectId: hit.project_id,
          name: hit.title,
          iconUrl: hit.icon_url ?? "",
        });
        onModpackCreated?.(created);
        onClose();
        return;
      }
      if (!build) return;
      const files =
        kind === "mod"
          ? await invoke<string[]>("install_mod", {
              buildId: build.id,
              projectId: hit.project_id,
            })
          : await invoke<string[]>("install_pack", {
              buildId: build.id,
              projectId: hit.project_id,
              kind,
            });
      setDone((d) => [...d, hit.project_id]);
      setMessage("Установлено: " + files.join(", "));
    } catch (e) {
      setMessage("Ошибка: " + e);
    }
    setInstalling(null);
  }

  const groups: Record<string, string[]> = {};
  for (const c of cats) {
    if (!groups[c.header]) groups[c.header] = [];
    groups[c.header].push(c.name);
  }
  const pages = Math.max(1, Math.ceil(total / limit));

  return (
    <div
      className="modal-backdrop"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="modal huge">
        <div className="browser-top">
          <h2 className="browser-title">
            {build ? "Контент Modrinth" : "Готовые сборки Modrinth"}
          </h2>
          <button className="icon-btn" onClick={onClose} aria-label="Закрыть">
            <X size={18} />
          </button>
        </div>

        {build && (
          <div className="seg wide-seg">
            {kinds.map((k) => (
              <button
                key={k}
                className={"seg-item" + (k === kind ? " active" : "")}
                onClick={() => setKind(k)}
              >
                {KIND_LABELS[k]}
              </button>
            ))}
          </div>
        )}

        <div className="browser-body">
          <aside className="filters">
            <h3>Фильтры</h3>
            {Object.keys(groups).map((header) => (
              <div key={header} className="filter-group">
                <div className="filter-title">{headerName(header)}</div>
                {groups[header].map((name) => (
                  <label key={name} className="check">
                    <input
                      type="checkbox"
                      checked={selectedCats.includes(name)}
                      onChange={() => toggleCat(name)}
                    />
                    <span>{categoryName(name)}</span>
                  </label>
                ))}
              </div>
            ))}
          </aside>

          <section className="results-col">
            <div className="search-box">
              <Search size={18} />
              <input
                value={query}
                placeholder="Искать..."
                onChange={(e) => {
                  setQuery(e.target.value);
                  setPage(0);
                }}
              />
            </div>

            <div className="controls">
              <Dropdown
                compact
                prefix="Сортировка:"
                value={sort}
                options={SORTS}
                onChange={(v) => {
                  setSort(v);
                  setPage(0);
                }}
              />
              <Dropdown
                compact
                prefix="Вид:"
                value={String(limit)}
                options={VIEWS}
                onChange={(v) => {
                  setLimit(Number(v));
                  setPage(0);
                }}
              />
              <div className="pager">
                <button
                  className="page-btn"
                  disabled={page === 0}
                  onClick={() => setPage(page - 1)}
                  aria-label="Назад"
                >
                  <ChevronLeft size={16} />
                </button>
                {pageList(page, pages).map((p, i) =>
                  p === "…" ? (
                    <span key={"gap" + i} className="page-gap">
                      …
                    </span>
                  ) : (
                    <button
                      key={p}
                      className={"page-btn" + (p === page ? " active" : "")}
                      onClick={() => setPage(p)}
                    >
                      {p + 1}
                    </button>
                  )
                )}
                <button
                  className="page-btn"
                  disabled={page >= pages - 1}
                  onClick={() => setPage(page + 1)}
                  aria-label="Вперёд"
                >
                  <ChevronRight size={16} />
                </button>
              </div>
            </div>

            {build && kind !== "modpack" && (
              <div className="lock-row">
                <span className="lock-chip">
                  <Lock size={13} /> {build.version}
                </span>
                {kind === "mod" && (
                  <span className="lock-chip">{categoryName(build.loader)}</span>
                )}
              </div>
            )}

            <div className="results">
              {hits.map((h) => {
                const isDone = done.includes(h.project_id);
                const tags = (h.display_categories ?? h.categories ?? []).slice(0, 4);
                return (
                  <div className="hit" key={h.project_id}>
                    {h.icon_url ? (
                      <img className="hit-icon" src={h.icon_url} alt="" />
                    ) : (
                      <div className="hit-icon" />
                    )}
                    <div className="hit-main">
                      <div>
                        <strong>{h.title}</strong>{" "}
                        <span className="build-meta">от {h.author}</span>
                      </div>
                      <div className="hit-desc">{h.description}</div>
                      <div className="tags">
                        {tags.map((t) => (
                          <span className="tag" key={t}>
                            {categoryName(t)}
                          </span>
                        ))}
                      </div>
                    </div>
                    <div className="hit-side">
                      <button
                        className="btn-install"
                        disabled={isDone || installing !== null}
                        onClick={() => install(h)}
                      >
                        {isDone
                          ? "Установлено"
                          : installing === h.project_id
                          ? "Скачиваю..."
                          : kind === "modpack"
                          ? "Скачать"
                          : "Установить"}
                      </button>
                      <div className="stats">
                        <span>
                          <Download size={13} /> {compact(h.downloads)}
                        </span>
                        <span>
                          <Heart size={13} /> {compact(h.follows)}
                        </span>
                      </div>
                    </div>
                  </div>
                );
              })}
              {!loading && hits.length === 0 && !error && (
                <p className="build-meta pad">Ничего не найдено</p>
              )}
              {loading && <p className="build-meta pad">Загрузка...</p>}
              {error && <p className="status error pad">{error}</p>}
            </div>
          </section>
        </div>

        {installing && kind === "modpack" && (
          <>
            <div className="bar">
              <div
                style={{
                  width: progress ? `${(progress.done / progress.total) * 100}%` : "0%",
                }}
              />
            </div>
            <p className="status">
              {progress
                ? `Скачано файлов: ${progress.done} из ${progress.total}`
                : "Подготовка сборки..."}
            </p>
          </>
        )}
        {message && <p className="status">{message}</p>}
      </div>
    </div>
  );
}