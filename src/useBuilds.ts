import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export type Build = {
  id: string;
  name: string;
  version: string;
  loader: string;
  profile?: string;
  icon?: string;
};

export function useBuilds() {
  const [builds, setBuilds] = useState<Build[]>([]);
  const [selectedId, setSelectedId] = useState(
    () => localStorage.getItem("omnia.build") ?? ""
  );

  const refresh = useCallback(async () => {
    const list = await invoke<Build[]>("list_builds");
    setBuilds(list);
  }, []);

  useEffect(() => {
    refresh().catch(console.error);
  }, [refresh]);

  useEffect(() => {
    if (builds.length > 0 && !builds.some((b) => b.id === selectedId)) {
      setSelectedId(builds[0].id);
    }
  }, [builds, selectedId]);

  useEffect(() => {
    localStorage.setItem("omnia.build", selectedId);
  }, [selectedId]);

  async function create(
    name: string,
    version: string,
    loader: string,
    icon: string
  ): Promise<Build> {
    const build = await invoke<Build>("create_build", { name, version, loader, icon });
    await refresh();
    setSelectedId(build.id);
    return build;
  }

  async function remove(id: string) {
    await invoke("delete_build", { id });
    await refresh();
  }

  const selected = builds.find((b) => b.id === selectedId) ?? null;

  return { builds, selected, select: setSelectedId, create, remove, reload: refresh };
}