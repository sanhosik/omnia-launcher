import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ArrowLeft } from "lucide-react";
import type { Build } from "./useBuilds";
import type { Progress } from "./useInstall";
import { loaderName, supportsMods } from "./loaders";
import BuildIcon from "./BuildIcon";
import ContentBrowser from "./ContentBrowser";
import "./Mods.css";
import "./Install.css";
import "./Java.css";

export type ModEntry = {
  project_id: string;
  title: string;
  filename: string;
  version: string;
};

type Tab = "mod" | "resourcepack" | "shader";

const TABS: { id: Tab; label: string }[] = [
  { id: "mod", label: "Моды" },
  { id: "resourcepack", label: "Наборы ресурсов" },
  { id: "shader", label: "Шейдеры" },
];

type Props = {
  build: Build;
  installed: boolean;
  installing: boolean;
  progress: Progress | null;
  phase: string;
  installError: string;
  onInstall: () => void;
  onBack: () => void;
};

export default function BuildDetail({
  build,
  installed,
  installing,
  progress,
  phase,
  installError,
  onInstall,
  onBack,
}: Props) {
  const modsOk = supportsMods(build.loader);
  const isFabricLike = build.loader === "fabric" || build.loader === "quilt";
  const [tab, setTab] = useState<Tab>(modsOk ? "mod" : "resourcepack");
  const [mods, setMods] = useState<ModEntry[]>([]);
  const [files, setFiles] = useState<string[]>([]);
  const [browsing, setBrowsing] = useState(false);
  const [error, setError] = useState("");

  async function refresh() {
    setError("");
    try {
      if (tab === "mod") {
        if (modsOk) {
          setMods(await invoke<ModEntry[]>("list_mods", { buildId: build.id }));
        }
      } else {
        setFiles(await invoke<string[]>("list_files", { buildId: build.id, kind: tab }));
      }
    } catch (e) {
      setError(String(e));
    }
  }

  useEffect(() => {
    refresh();
  }, [build.id, tab]);

  async function remove(filename: string) {
    setError("");
    try {
      if (tab === "mod") {
        await invoke("remove_mod", { buildId: build.id, filename });
      } else {
        await invoke("remove_file", { buildId: build.id, kind: tab, filename });
      }
      await refresh();
    } catch (e) {
      setError(String(e));
    }
  }

  const canAdd = tab !== "mod" || modsOk;

  return (
    <div className="detail">
      <button className="back" onClick={onBack}>
        <ArrowLeft size={18} /> К списку сборок
      </button>

      <div className="detail-head">
        <BuildIcon icon={build.icon ?? ""} size="3.6rem" />
        <div>
          <h2 className="detail-title">{build.name}</h2>
          <p className="build-meta">
            Minecraft {build.version} · {loaderName(build.loader)}
          </p>
        </div>

        <div className="detail-install">
          {installed ? (
            <span className="badge ok">Установлена</span>
          ) : (
            <button className="btn-small primary" disabled={installing} onClick={onInstall}>
              {installing ? "Установка..." : "Установить"}
            </button>
          )}
          {installing && (
            <>
              <div className="bar">
                <div
                  style={{
                    width: progress ? `${(progress.done / progress.total) * 100}%` : "0%",
                  }}
                />
              </div>
              <span className="build-meta">
                {phase ||
                  (progress ? `${progress.done} из ${progress.total}` : "Подготовка...")}
              </span>
            </>
          )}
        </div>
      </div>
      {installError && <p className="status error log-tail">{installError}</p>}

      <div className="chips tabs-row">
        {TABS.map((t) => (
          <button
            key={t.id}
            className={"chip" + (t.id === tab ? " active" : "")}
            onClick={() => setTab(t.id)}
          >
            {t.label}
          </button>
        ))}
      </div>

      <div className="panel">
        <div className="mods-head">
          <h3>{TABS.find((t) => t.id === tab)?.label}</h3>
          {canAdd && (
            <button className="btn-small" onClick={() => setBrowsing(true)}>
              Добавить контент
            </button>
          )}
        </div>

        {tab === "mod" && !modsOk ? (
          <p className="info-line">
            Моды работают в сборках с Fabric, Quilt, Forge или NeoForge. Создай такую сборку.
          </p>
        ) : tab === "mod" ? (
          mods.length === 0 ? (
            <p className="info-line">
              Модов пока нет.
              {isFabricLike
                ? " Большинству модов Fabric нужен Fabric API, найди его в поиске."
                : " Нажми «Добавить контент», чтобы найти их на Modrinth."}
            </p>
          ) : (
            <div className="mod-list">
              {mods.map((m) => (
                <div className="mod-row" key={m.filename}>
                  <div>
                    <div className="build-name">{m.title}</div>
                    <div className="build-meta">
                      {m.version ? m.version + " · " : ""}
                      {m.filename}
                    </div>
                  </div>
                  <button className="btn-small" onClick={() => remove(m.filename)}>
                    Удалить
                  </button>
                </div>
              ))}
            </div>
          )
        ) : files.length === 0 ? (
          <p className="info-line">
            Пока пусто.
            {tab === "shader" &&
              " Шейдеры работают с модом Iris (Fabric, Quilt, Forge, NeoForge) или OptiFine."}
          </p>
        ) : (
          <div className="mod-list">
            {files.map((f) => (
              <div className="mod-row" key={f}>
                <div className="build-name">{f}</div>
                <button className="btn-small" onClick={() => remove(f)}>
                  Удалить
                </button>
              </div>
            ))}
          </div>
        )}

        {error && <p className="status error">{error}</p>}
      </div>

      {browsing && (
        <ContentBrowser
          build={build}
          initialKind={tab}
          installedIds={mods.map((m) => m.project_id)}
          onClose={() => {
            setBrowsing(false);
            refresh();
          }}
        />
      )}
    </div>
  );
}