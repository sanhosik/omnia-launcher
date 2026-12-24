import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import SkinPreview from "./SkinPreview";
import AccountPanel from "./AccountPanel";
import JavaPrompt from "./JavaPrompt";
import { useAccount } from "./useAccount";
import { loaderName } from "./loaders";
import type { Build } from "./useBuilds";
import "./PlayCard.css";
import "./Java.css";

type Progress = { done: number; total: number };
type LastLaunch = { buildId: string; name: string; version: string; at: number };
type GameState = { state: string; code: number | null; tail: string };
type JavaNeed = { component: string; major: number };

type Props = {
  builds: Build[];
  selected: Build | null;
  onSelect: (id: string) => void;
  onOpenBuilds: () => void;
};

function loadLast(): LastLaunch | null {
  try {
    const raw = localStorage.getItem("omnia.last");
    const data = raw ? JSON.parse(raw) : null;
    return data && data.buildId ? (data as LastLaunch) : null;
  } catch {
    return null;
  }
}

function parseJavaMissing(message: string): JavaNeed | null {
  const i = message.indexOf("JAVA_MISSING|");
  if (i < 0) return null;
  const [, component, major] = message.slice(i).split("|");
  return { component, major: Number(major) };
}

export default function PlayCard({ builds, selected, onSelect, onOpenBuilds }: Props) {
  const { account, loginCode, signing, error, signIn, signOut } = useAccount();
  const [installed, setInstalled] = useState<boolean | null>(null);
  const [last, setLast] = useState<LastLaunch | null>(loadLast);
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [gameTail, setGameTail] = useState("");
  const [javaNeed, setJavaNeed] = useState<JavaNeed | null>(null);
  const [javaBusy, setJavaBusy] = useState(false);
  const [javaProgress, setJavaProgress] = useState<Progress | null>(null);
  const [javaError, setJavaError] = useState("");

  const version = selected?.version ?? "";
  const canPlay = !!account;

  useEffect(() => {
    const unlisten = listen<Progress>("java-progress", (e) =>
      setJavaProgress(e.payload)
    );
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  useEffect(() => {
    const unlisten = listen<GameState>("game-state", (e) => {
      const { state, code, tail } = e.payload;
      if (state === "started") {
        setStatus("Игра запущена. Приятной игры!");
        setGameTail("");
      } else if (code === 0) {
        setStatus("Игра закрыта.");
        setGameTail("");
      } else {
        setStatus(
          `Игра завершилась с ошибкой (код ${code ?? "?"}). Подробности в логе сборки.`
        );
        setGameTail(tail);
      }
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  useEffect(() => {
    setStatus("");
    setGameTail("");
    setInstalled(null);
    if (!selected) return;
    invoke<boolean>("is_build_installed", { buildId: selected.id }).then(setInstalled);
  }, [selected?.id, version]);

  async function play() {
    if (!selected) return;
    setBusy(true);
    setGameTail("");
    setStatus("Запускаю...");
    try {
      setStatus(
        await invoke<string>("launch_build", { buildId: selected.id, username: "" })
      );
      const entry: LastLaunch = {
        buildId: selected.id,
        name: selected.name,
        version,
        at: Date.now(),
      };
      localStorage.setItem("omnia.last", JSON.stringify(entry));
      setLast(entry);
    } catch (e) {
      const need = parseJavaMissing(String(e));
      if (need) {
        setStatus("");
        setJavaError("");
        setJavaProgress(null);
        setJavaNeed(need);
      } else {
        setStatus("Ошибка: " + e);
      }
    }
    setBusy(false);
  }

  async function installJava() {
    if (!javaNeed) return;
    setJavaBusy(true);
    setJavaProgress(null);
    setJavaError("");
    try {
      await invoke("install_java", { component: javaNeed.component });
      setJavaNeed(null);
      setJavaBusy(false);
      await play();
      return;
    } catch (e) {
      setJavaError("Ошибка: " + e);
    }
    setJavaBusy(false);
  }

  return (
    <div className="home">
      <div className="home-top">
        <div className="greeting">
          <span className="greeting-hint">Добро пожаловать,</span>
          {account ? (
  <span className="name-static">{account.name}</span>
) : (
  <span className="name-guest">Не выполнен вход</span>
)}


        </div>

        <div className="launch-bar">
          <div className="current-build">
            <strong>{selected ? selected.name : "Нет сборки"}</strong>
            <span>
              {selected
                ? `Minecraft ${selected.version} · ${loaderName(selected.loader)}`
                : "создай её во вкладке «Сборки»"}
            </span>
          </div>
          <button
            className="btn"
            disabled={busy || !selected || installed !== true || !canPlay}
            onClick={play}
          >
            {busy ? "Запуск..." : "Играть"}
          </button>
        </div>
      </div>

      <div className="home-body">
        <div className="home-side">
          <AccountPanel
            account={account}
            loginCode={loginCode}
            signing={signing}
            error={error}
            onSignIn={signIn}
            onSignOut={signOut}
          />

          <div className="panel">
            <h3>Выбранная сборка</h3>
            {selected ? (
              <p className="info-line">
                {selected.name} · {version} · {loaderName(selected.loader)}
                {installed !== null && (installed ? " · установлена" : " · не установлена")}
              </p>
            ) : (
              <p className="info-line">Сборок пока нет</p>
            )}

            {selected && installed === false && (
              <>
                <p className="status">
                  Сборка не установлена. Установи её во вкладке «Сборки».
                </p>
                <button className="btn-link" onClick={onOpenBuilds}>
                  Открыть сборки
                </button>
              </>
            )}

            {selected && installed === true && !canPlay && (
              <p className="status">Чтобы играть, войди в аккаунт Microsoft.</p>
            )}

            {status && <p className="status">{status}</p>}
            {gameTail && <pre className="status error log-tail">{gameTail}</pre>}
          </div>

          <div className="panel">
            <h3>Сборки</h3>
            {builds.length === 0 ? (
              <p className="info-line">Сборок пока нет</p>
            ) : (
              <div className="chips">
                {builds.map((b) => (
                  <button
                    key={b.id}
                    className={"chip" + (b.id === selected?.id ? " active" : "")}
                    onClick={() => onSelect(b.id)}
                  >
                    {b.name}
                  </button>
                ))}
              </div>
            )}
            <button className="btn-link" onClick={onOpenBuilds}>
              {builds.length === 0 ? "Создать сборку" : "Управлять сборками"}
            </button>
          </div>

          {last && builds.some((b) => b.id === last.buildId) && (
            <div className="panel">
              <h3>Последний запуск</h3>
              <p className="info-line">
                {last.name} · {last.version}, {new Date(last.at).toLocaleString("ru-RU")}
              </p>
              <button className="btn-link" onClick={() => onSelect(last.buildId)}>
                Выбрать эту сборку
              </button>
            </div>
          )}
        </div>

        <div className="home-model">
          <SkinPreview skin={account?.skin ?? "/skin.png"} />
        </div>
      </div>

      {javaNeed && (
        <JavaPrompt
          major={javaNeed.major}
          busy={javaBusy}
          progress={javaProgress}
          error={javaError}
          onYes={installJava}
          onNo={() => setJavaNeed(null)}
        />
      )}
    </div>
  );
}