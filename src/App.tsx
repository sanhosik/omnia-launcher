
import { useEffect, useState } from "react";
import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import {
  Play,
  Boxes,
  Shirt,
  Users,
  Server,
  Settings,
  User,
  FileBox,
  PanelLeftClose,
  PanelLeftOpen,
} from "lucide-react";

import PlayCard from "./PlayCard";
import BuildsPage from "./BuildsPage";
import SettingsPage from "./SettingsPage";
import AccountPage from "./AccountPage";
import SchematicsPage from "./SchematicsPage";
import SkinAvatar from "./SkinAvatar";
import OmniaAuthPage from "./OmniaAuthPage";

import { useBuilds } from "./useBuilds";
import { useVersions } from "./useVersions";
import { useAccount } from "./useAccount";
import { applyUi } from "./ui";

import type { OmniaUser } from "./account/omniaApi";
import { getCurrentUser } from "./account/omniaAuth";

import "./App.css";
import "./Scroll.css";
import "./Lock.css";
import "./Page.css";
import "./Sidebar.css";
import "./Layout.css";
import "./Anim.css";
import "./Themes.css";
import "./Glass.css";

applyUi();

const PAGES = [
  { id: "play", label: "Играть", Icon: Play },
  { id: "builds", label: "Сборки", Icon: Boxes },
  { id: "skins", label: "Скины", Icon: Shirt },
  { id: "friends", label: "Друзья", Icon: Users },
  { id: "servers", label: "Серверы", Icon: Server },
  { id: "schematics", label: "Schematics", Icon: FileBox },
  { id: "settings", label: "Настройки", Icon: Settings },
  { id: "account", label: "Аккаунт", Icon: User },
];

const MAIN_PAGES = PAGES.filter(
  (p) => p.id !== "account" && p.id !== "schematics"
);

function App() {
  const [omniaUser, setOmniaUser] = useState<OmniaUser | null>(
    () => getCurrentUser()
  );

  const [page, setPage] = useState("play");
  const [collapsed, setCollapsed] = useState(
    () => localStorage.getItem("omnia.sidebar") === "1"
  );
  const [logoOpacity, setLogoOpacity] = useState(1);

  const { builds, selected, select, create, remove, reload } = useBuilds();
  const { versions, latest } = useVersions();
  const { account } = useAccount();

  const current = PAGES.find((p) => p.id === page)!;

  useEffect(() => {
    const initUpdater = async () => {
      if (import.meta.env.DEV) return;

      try {
        const update = await check();

        if (update) {
          await update.downloadAndInstall();
          await relaunch();
        }
      } catch (error) {
        console.error(error);
      }
    };

    initUpdater();
  }, []);

  useEffect(() => {
    localStorage.setItem("omnia.sidebar", collapsed ? "1" : "0");
  }, [collapsed]);

  useEffect(() => {
    setLogoOpacity(1);
  }, [page]);

  useEffect(() => {
    const onNavigate = (e: Event) =>
      setPage((e as CustomEvent<string>).detail);

    window.addEventListener("omnia:navigate", onNavigate);

    return () => window.removeEventListener("omnia:navigate", onNavigate);
  }, []);

  useEffect(() => {
    const onContextMenu = (e: Event) => {
      const target = e.target as HTMLElement;
      if (target.closest("input, textarea")) return;
      e.preventDefault();
    };

    const onDragStart = (e: Event) => e.preventDefault();

    document.addEventListener("contextmenu", onContextMenu);
    document.addEventListener("dragstart", onDragStart);

    return () => {
      document.removeEventListener("contextmenu", onContextMenu);
      document.removeEventListener("dragstart", onDragStart);
    };
  }, []);

  const handleContentScroll = (e: React.UIEvent<HTMLElement>) => {
    const scrollTop = e.currentTarget.scrollTop;
    const next = Math.max(0, Math.min(1, 1 - scrollTop / 72));
    setLogoOpacity(next);
  };

  if (!omniaUser) {
    return <OmniaAuthPage onLogin={setOmniaUser} />;
  }

  return (
    <div className={"app" + (collapsed ? " collapsed" : "")}>
      <header
        className="topbar"
        style={{
          opacity: logoOpacity,
          transform: `translateY(${(1 - logoOpacity) * -14}px)`,
          transition: "opacity 0.16s ease-out, transform 0.16s ease-out",
          pointerEvents: logoOpacity < 0.05 ? "none" : "auto",
        }}
      >
        <img className="top-logo" src="/logo.png" alt="Omnia Launcher" />
      </header>

      <div className="app-body">
        <aside className="sidebar">
          <button
            className="nav-item collapse-btn"
            title={collapsed ? "Показать панель" : "Скрыть панель"}
            onClick={() => setCollapsed(!collapsed)}
          >
            {collapsed ? (
              <PanelLeftOpen size={18} />
            ) : (
              <PanelLeftClose size={18} />
            )}
            <span className="nav-label">Скрыть панель</span>
          </button>

          {MAIN_PAGES.map((p) => (
            <button
              key={p.id}
              className={"nav-item" + (p.id === page ? " active" : "")}
              title={collapsed ? p.label : undefined}
              onClick={() => setPage(p.id)}
            >
              <p.Icon size={18} />
              <span className="nav-label">{p.label}</span>
            </button>
          ))}

          <button
            className={
              "nav-item account-btn" +
              (page === "account" ? " active" : "")
            }
            title={collapsed ? (account ? account.name : "Аккаунт") : undefined}
            onClick={() => setPage("account")}
          >
            {account?.skin ? (
              <SkinAvatar skin={account.skin} size="1.5rem" />
            ) : (
              <User size={18} />
            )}
            <span className="nav-label">
              {account ? account.name : "Аккаунт"}
            </span>
          </button>
        </aside>

        <main className="content" onScroll={handleContentScroll}>
          <div className="page" key={page}>
            {page === "play" ? (
              <PlayCard
                builds={builds}
                selected={selected}
                onSelect={select}
                onOpenBuilds={() => setPage("builds")}
              />
            ) : (
              <>
                <h1>{current.label}</h1>

                {page === "builds" ? (
                  <BuildsPage
                    builds={builds}
                    selectedId={selected?.id ?? ""}
                    versions={versions}
                    latestRelease={latest.release}
                    onSelect={select}
                    onCreate={create}
                    onRemove={remove}
                    onReload={reload}
                  />
                ) : page === "settings" ? (
                  <SettingsPage />
                ) : page === "account" ? (
                  <AccountPage />
                ) : page === "schematics" ? (
                  <SchematicsPage />
                ) : (
                  <p className="placeholder">
                    Этот раздел скоро появится.
                  </p>
                )}
              </>
            )}
          </div>
        </main>
      </div>
    </div>
  );
}

export default App;
