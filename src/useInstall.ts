import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Progress = { done: number; total: number };
export type JavaNeed = { component: string; major: number };

function parseJavaMissing(message: string): JavaNeed | null {
  const i = message.indexOf("JAVA_MISSING|");
  if (i < 0) return null;
  const [, component, major] = message.slice(i).split("|");
  return { component, major: Number(major) };
}

export function useInstall(onDone: () => void) {
  const [installing, setInstalling] = useState<string | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [phase, setPhase] = useState("");
  const [error, setError] = useState("");
  const [javaNeed, setJavaNeed] = useState<JavaNeed | null>(null);
  const [javaBusy, setJavaBusy] = useState(false);
  const [javaProgress, setJavaProgress] = useState<Progress | null>(null);
  const [javaError, setJavaError] = useState("");
  const pending = useRef("");

  useEffect(() => {
    const unlisten = listen<Progress>("install-progress", (e) => setProgress(e.payload));
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  useEffect(() => {
    const unlisten = listen<string>("install-phase", (e) => setPhase(e.payload));
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  useEffect(() => {
    const unlisten = listen<Progress>("java-progress", (e) => setJavaProgress(e.payload));
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  async function install(buildId: string) {
    pending.current = buildId;
    setInstalling(buildId);
    setProgress(null);
    setPhase("");
    setError("");
    try {
      await invoke("install_build", { buildId });
      onDone();
    } catch (e) {
      const need = parseJavaMissing(String(e));
      if (need) {
        setJavaError("");
        setJavaProgress(null);
        setJavaNeed(need);
      } else {
        setError(String(e));
      }
    }
    setInstalling(null);
    setPhase("");
  }

  async function confirmJava() {
    if (!javaNeed) return;
    setJavaBusy(true);
    setJavaProgress(null);
    setJavaError("");
    try {
      await invoke("install_java", { component: javaNeed.component });
      setJavaNeed(null);
      setJavaBusy(false);
      await install(pending.current);
      return;
    } catch (e) {
      setJavaError("Ошибка: " + e);
    }
    setJavaBusy(false);
  }

  function cancelJava() {
    setJavaNeed(null);
  }

  return {
    installing,
    progress,
    phase,
    error,
    install,
    javaNeed,
    javaBusy,
    javaProgress,
    javaError,
    confirmJava,
    cancelJava,
  };
}