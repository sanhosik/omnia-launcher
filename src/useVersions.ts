import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

export type VersionInfo = { id: string; type: string };

type Manifest = {
  latest: { release: string; snapshot: string };
  versions: VersionInfo[];
};

export function useVersions() {
  const [versions, setVersions] = useState<VersionInfo[]>([]);
  const [latest, setLatest] = useState({ release: "", snapshot: "" });
  const [error, setError] = useState("");

  useEffect(() => {
    invoke<Manifest>("get_versions")
      .then((m) => {
        setVersions(m.versions);
        setLatest(m.latest);
      })
      .catch((e) => setError(String(e)));
  }, []);

  return { versions, latest, error };
}