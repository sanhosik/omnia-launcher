import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Build } from "./useBuilds";
import type { VersionInfo } from "./useVersions";
import CreateBuildModal from "./CreateBuildModal";
import ContentBrowser from "./ContentBrowser";
import BuildDetail from "./BuildDetail";
import BuildIcon from "./BuildIcon";
import JavaPrompt from "./JavaPrompt";
import { useInstall } from "./useInstall";
import { loaderName } from "./loaders";
import "./Builds.css";
import "./Install.css";

type Props = {
  builds: Build[];
  selectedId: string;
  versions: VersionInfo[];
  latestRelease: string;
  onSelect: (id: string) => void;
  onCreate: (name: string, version: string, loader: string, icon: string) => Promise<Build>;
  onRemove: (id: string) => Promise<void>;
  onReload: () => Promise<void>;
};

export default function BuildsPage({
  builds,
  selectedId,
  versions,
  latestRelease,
  onSelect,
  onCreate,
  onRemove,
  onReload,
}: Props) {
  const [creating, setCreating] = useState(false);
  const [modpacks, setModpacks] = useState(false);
  const [openId, setOpenId] = useState<string | null>(null);
  const [error, setError] = useState("");
  const [confirmId, setConfirmId] = useState<string | null>(null);
  const [installedMap, setInstalledMap] = useState<Record<string, boolean>>({});

  async function refreshInstalled() {
    const entries = await Promise.all(
      builds.map(
        async (b) =>
          [b.id, await invoke<boolean>("is_build_installed", { buildId: b.id })] as const
      )
    );
    setInstalledMap(Object.fromEntries(entries));
  }

  useEffect(() => {
    refreshInstalled().catch(() => {});
  }, [builds]);

  const {
    installing,
    progress,
    phase,
    error: installError,
    install,
    javaNeed,
    javaBusy,
    javaProgress,
    javaError,
    confirmJava,
    cancelJava,
  } = useInstall(() => {
    refreshInstalled().catch(() => {});
  });

  const opened = builds.find((b) => b.id === openId) ?? null;

  const javaPrompt = javaNeed ? (
    <JavaPrompt
      major={javaNeed.major}
      busy={javaBusy}
      progress={javaProgress}
      error={javaError}
      onYes={confirmJava}
      onNo={cancelJava}
    />
  ) : null;

  async function remove(id: string) {
    setError("");
    try {
      await onRemove(id);
    } catch (e) {
      setError(String(e));
    }
    setConfirmId(null);
  }

  async function handleCreate(name: string, version: string, loader: string, icon: string) {
    const build = await onCreate(name, version, loader, icon);
    setOpenId(build.id);
  }

  async function handleModpack(build: Build) {
    await onReload();
    onSelect(build.id);
    setOpenId(build.id);
  }

  if (opened) {
    return (
      <>
        <BuildDetail
          build={opened}
          installed={installedMap[opened.id] === true}
          installing={installing === opened.id}
          progress={installing === opened.id ? progress : null}
          phase={installing === opened.id ? phase : ""}
          installError={installError}
          onInstall={() => install(opened.id)}
          onBack={() => setOpenId(null)}
        />
        {javaPrompt}
      </>
    );
  }

  return (
    <div className="builds">
      <div className="builds-head">
        <span className="info-line">Сборок: {builds.length}</span>
        <div className="head-actions">
          <button className="btn-small" onClick={() => setModpacks(true)}>
            Готовые сборки
          </button>
          <button className="btn" onClick={() => setCreating(true)}>
            Создать сборку
          </button>
        </div>
      </div>

      <div className="panel">
        {builds.length === 0 ? (
          <p className="info-line">Сборок пока нет. Создай свою или скачай готовую.</p>
        ) : (
          <div className="build-list">
            {builds.map((b) => {
              const known = b.id in installedMap;
              const isInstalled = installedMap[b.id] === true;
              return (
                <div
                  key={b.id}
                  className={"build-card" + (b.id === selectedId ? " active" : "")}
                >
                  <div className="build-main">
                    <BuildIcon icon={b.icon ?? ""} size="2.8rem" />
                    <div>
                      <div className="build-name">{b.name}</div>
                      <div className="build-meta">
                        Minecraft {b.version} · {loaderName(b.loader)}
                        {known && (
                          <span className={"badge" + (isInstalled ? " ok" : "")}>
                            {isInstalled ? "Установлена" : "Не установлена"}
                          </span>
                        )}
                      </div>
                    </div>
                  </div>

                  <div className="build-actions">
                    {confirmId === b.id ? (
                      <>
                        <span className="build-meta">
                          Удалить сборку со всеми файлами: моды, миры, настройки? Отменить нельзя.
                        </span>
                        <button className="btn-small danger" onClick={() => remove(b.id)}>
                          Удалить
                        </button>
                        <button className="btn-small" onClick={() => setConfirmId(null)}>
                          Отмена
                        </button>
                      </>
                    ) : (
                      <>
                        {known && !isInstalled && (
                          <button
                            className="btn-small primary"
                            disabled={installing !== null}
                            onClick={() => install(b.id)}
                          >
                            {installing === b.id ? "Установка..." : "Установить"}
                          </button>
                        )}
                        <button className="btn-small" onClick={() => setOpenId(b.id)}>
                          Открыть
                        </button>
                        <button
                          className="btn-small"
                          disabled={b.id === selectedId}
                          onClick={() => onSelect(b.id)}
                        >
                          {b.id === selectedId ? "Выбрана" : "Выбрать"}
                        </button>
                        <button className="btn-small" onClick={() => setConfirmId(b.id)}>
                          Удалить
                        </button>
                      </>
                    )}
                  </div>

                  {installing === b.id && (
                    <div className="build-progress">
                      <div className="bar">
                        <div
                          style={{
                            width: progress ? `${(progress.done / progress.total) * 100}%` : "0%",
                          }}
                        />
                      </div>
                      <p className="status">
                        {phase ||
                          (progress
                            ? `Скачано файлов: ${progress.done} из ${progress.total}`
                            : "Подготовка...")}
                      </p>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
        {error && <p className="status error">{error}</p>}
        {installError && <p className="status error log-tail">{installError}</p>}
      </div>

      {creating && (
        <CreateBuildModal
          versions={versions}
          defaultVersion={latestRelease}
          onCreate={handleCreate}
          onClose={() => setCreating(false)}
        />
      )}

      {modpacks && (
        <ContentBrowser
          build={null}
          onClose={() => setModpacks(false)}
          onModpackCreated={handleModpack}
        />
      )}

      {javaPrompt}
    </div>
  );
}