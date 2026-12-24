import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { ChevronRight, Coffee, HardDrive, Palette, Sparkles, X } from "lucide-react";
import { getGlass, getTheme, setGlass, setTheme, type Theme } from "./ui";
import "./Modal.css";
import "./Mods.css";
import "./Content.css";
import "./Settings.css";

type JavaInfo = {
  kind: string;
  component: string;
  major: number;
  path: string;
  size_mb: number;
};
type JavaOption = { component: string; version: string };
type VersionDir = { id: string; size_mb: number };
type Storage = { versions: VersionDir[]; shared_mb: number };
type Progress = { done: number; total: number };

const ITEMS = [
  {
    id: "java",
    title: "Java",
    description: "Управление установленными версиями Java",
    modalTitle: "Управление установленными версиями Java",
    Icon: Coffee,
  },
  {
    id: "versions",
    title: "Версии игры",
    description: "Установленные версии и общие файлы",
    modalTitle: "Установленные версии игры",
    Icon: HardDrive,
  },
];

const THEMES: { id: Theme; label: string }[] = [
  { id: "violet", label: "Фиолетовая" },
  { id: "dark", label: "Тёмная" },
  { id: "light", label: "Светлая" },
];

function JavaTab() {
  const [list, setList] = useState<JavaInfo[]>([]);
  const [options, setOptions] = useState<JavaOption[]>([]);
  const [loading, setLoading] = useState(true);
  const [installing, setInstalling] = useState<string | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [confirm, setConfirm] = useState<string | null>(null);
  const [message, setMessage] = useState("");

  async function refresh() {
    setList(await invoke<JavaInfo[]>("list_java"));
  }

  useEffect(() => {
    refresh()
      .catch((e) => setMessage(String(e)))
      .finally(() => setLoading(false));
    invoke<JavaOption[]>("available_java")
      .then(setOptions)
      .catch(() => {});
  }, []);

  useEffect(() => {
    const unlisten = listen<Progress>("java-progress", (e) => setProgress(e.payload));
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  async function install(component: string) {
    setInstalling(component);
    setProgress(null);
    setMessage("");
    try {
      await invoke("install_java", { component });
      await refresh();
    } catch (e) {
      setMessage("Ошибка: " + e);
    }
    setInstalling(null);
  }

  async function remove(component: string) {
    setMessage("");
    try {
      await invoke("delete_java", { component });
      await refresh();
    } catch (e) {
      setMessage(String(e));
    }
    setConfirm(null);
  }

  const own = list.filter((j) => j.kind === "launcher");
  const system = list.filter((j) => j.kind === "system");
  const ownIds = own.map((j) => j.component);
  const available = options.filter((o) => !ownIds.includes(o.component));

  return (
    <>
      <div className="panel">
        <h3>Установлена через лаунчер</h3>
        {loading ? (
          <p className="info-line">Загрузка...</p>
        ) : own.length === 0 ? (
          <p className="info-line">
            Пока ничего. Лаунчер предложит установить нужную Java сам, когда она понадобится.
          </p>
        ) : (
          <div className="rows">
            {own.map((j) => (
              <div className="row" key={j.component}>
                <div>
                  <div className="build-name">
                    Java {j.major || "?"} · {j.component}
                  </div>
                  <div className="build-meta">{j.size_mb} МБ</div>
                </div>
                <div className="row-actions">
                  {confirm === j.component ? (
                    <>
                      <span className="build-meta">Удалить эту Java?</span>
                      <button className="btn-small danger" onClick={() => remove(j.component)}>
                        Удалить
                      </button>
                      <button className="btn-small" onClick={() => setConfirm(null)}>
                        Отмена
                      </button>
                    </>
                  ) : (
                    <button className="btn-small" onClick={() => setConfirm(j.component)}>
                      Удалить
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}
      </div>

      <div className="panel">
        <h3>Доступна для установки</h3>
        {available.length === 0 ? (
          <p className="info-line">Список недоступен или всё уже установлено.</p>
        ) : (
          <div className="rows">
            {available.map((o) => (
              <div className="row" key={o.component}>
                <div>
                  <div className="build-name">Java {o.version}</div>
                  <div className="build-meta">{o.component}</div>
                </div>
                <button
                  className="btn-small"
                  disabled={installing !== null}
                  onClick={() => install(o.component)}
                >
                  {installing === o.component ? "Скачиваю..." : "Установить"}
                </button>
              </div>
            ))}
          </div>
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
            <p className="status">
              {progress
                ? `Скачано файлов: ${progress.done} из ${progress.total}`
                : "Подготовка..."}
            </p>
          </>
        )}
      </div>

      <div className="panel">
        <h3>Найдена на компьютере</h3>
        {loading ? (
          <p className="info-line">Загрузка...</p>
        ) : system.length === 0 ? (
          <p className="info-line">Системная Java не найдена.</p>
        ) : (
          <div className="rows">
            {system.map((j) => (
              <div className="row" key={j.path}>
                <div>
                  <div className="build-name">Java {j.major}</div>
                  <div className="row-path">{j.path}</div>
                </div>
              </div>
            ))}
          </div>
        )}
        <p className="build-meta">Системные версии лаунчер не удаляет.</p>
      </div>

      {message && <p className="status error">{message}</p>}
    </>
  );
}

function VersionsTab() {
  const [storage, setStorage] = useState<Storage | null>(null);
  const [confirm, setConfirm] = useState<string | null>(null);
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);

  async function refresh() {
    setStorage(await invoke<Storage>("list_versions"));
  }

  useEffect(() => {
    refresh().catch((e) => setMessage(String(e)));
  }, []);

  async function removeVersion(id: string) {
    setBusy(true);
    setMessage("");
    try {
      await invoke("delete_version", { versionId: id });
      await refresh();
    } catch (e) {
      setMessage(String(e));
    }
    setConfirm(null);
    setBusy(false);
  }

  async function clearShared() {
    setBusy(true);
    setMessage("");
    try {
      await invoke("clear_shared");
      await refresh();
    } catch (e) {
      setMessage(String(e));
    }
    setConfirm(null);
    setBusy(false);
  }

  return (
    <>
      <div className="panel">
        <h3>Установленные версии</h3>
        {!storage ? (
          <p className="info-line">Загрузка...</p>
        ) : storage.versions.length === 0 ? (
          <p className="info-line">Пока ничего не установлено.</p>
        ) : (
          <div className="rows">
            {storage.versions.map((v) => (
              <div className="row" key={v.id}>
                <div>
                  <div className="build-name">{v.id}</div>
                  <div className="build-meta">{v.size_mb} МБ</div>
                </div>
                <div className="row-actions">
                  {confirm === v.id ? (
                    <>
                      <span className="build-meta">Удалить файлы версии?</span>
                      <button
                        className="btn-small danger"
                        disabled={busy}
                        onClick={() => removeVersion(v.id)}
                      >
                        Удалить
                      </button>
                      <button className="btn-small" onClick={() => setConfirm(null)}>
                        Отмена
                      </button>
                    </>
                  ) : (
                    <button className="btn-small" onClick={() => setConfirm(v.id)}>
                      Удалить
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}
        <p className="build-meta">
          Сборки и их миры при этом остаются. Версия скачается заново, когда понадобится.
        </p>
      </div>

      <div className="panel">
        <h3>Общие файлы</h3>
        <div className="row">
          <div>
            <div className="build-name">Ассеты и библиотеки</div>
            <div className="build-meta">{storage ? `${storage.shared_mb} МБ` : "..."}</div>
          </div>
          <div className="row-actions">
            {confirm === "shared" ? (
              <>
                <span className="build-meta">Все версии придётся поставить заново.</span>
                <button className="btn-small danger" disabled={busy} onClick={clearShared}>
                  Очистить
                </button>
                <button className="btn-small" onClick={() => setConfirm(null)}>
                  Отмена
                </button>
              </>
            ) : (
              <button className="btn-small" onClick={() => setConfirm("shared")}>
                Очистить
              </button>
            )}
          </div>
        </div>
        <p className="build-meta">Это самая тяжёлая часть. Миры и моды сборок не затрагиваются.</p>
      </div>

      {message && <p className="status error">{message}</p>}
    </>
  );
}

function SettingsModal({
  title,
  onClose,
  children,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
}) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div
      className="modal-backdrop"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="modal wide">
        <div className="modal-head">
          <h2>{title}</h2>
          <button className="icon-btn" onClick={onClose} aria-label="Закрыть">
            <X size={18} />
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}

export default function SettingsPage() {
  const [open, setOpen] = useState<string | null>(null);
  const [glass, setGlassState] = useState(getGlass);
  const [theme, setThemeState] = useState<Theme>(getTheme);

  function toggleGlass() {
    const next = !glass;
    setGlass(next);
    setGlassState(next);
  }

  function changeTheme(next: Theme) {
    setTheme(next);
    setThemeState(next);
  }

  const item = ITEMS.find((i) => i.id === open) ?? null;

  return (
    <div className="settings">
      <div className="setting-section">Данные</div>
      <div className="setting-list">
        {ITEMS.map((i) => (
          <button key={i.id} className="setting-row" onClick={() => setOpen(i.id)}>
            <span className="setting-icon">
              <i.Icon size={20} />
            </span>
            <span className="setting-text">
              <span className="setting-title">{i.title}</span>
              <span className="setting-desc">{i.description}</span>
            </span>
            <ChevronRight size={18} className="setting-chev" />
          </button>
        ))}
      </div>

      <div className="setting-section">Внешний вид</div>
      <div className="setting-list">
        <button
          className="setting-row"
          role="switch"
          aria-checked={glass}
          onClick={toggleGlass}
        >
          <span className="setting-icon">
            <Sparkles size={20} />
          </span>
          <span className="setting-text">
            <span className="setting-title">Стеклянный режим</span>
            <span className="setting-desc">Полупрозрачные панели с размытием фона</span>
          </span>
          <span className={"switch" + (glass ? " on" : "")}>
            <span className="knob" />
          </span>
        </button>

        <div className="setting-row static">
          <span className="setting-icon">
            <Palette size={20} />
          </span>
          <span className="setting-text">
            <span className="setting-title">Тема</span>
            <span className="setting-desc">Цвет оформления и обои</span>
          </span>
          <div className="seg">
            {THEMES.map((t) => (
              <button
                key={t.id}
                className={"seg-item" + (t.id === theme ? " active" : "")}
                onClick={() => changeTheme(t.id)}
              >
                {t.label}
              </button>
            ))}
          </div>
        </div>
      </div>

      {item && (
        <SettingsModal title={item.modalTitle} onClose={() => setOpen(null)}>
          {item.id === "java" ? <JavaTab /> : <VersionsTab />}
        </SettingsModal>
      )}
    </div>
  );
}