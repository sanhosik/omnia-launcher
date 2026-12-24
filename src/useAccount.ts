import { useSyncExternalStore } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";

export type Account = { name: string; uuid: string; skin: string | null };
export type LoginCode = { code: string; url: string };

type State = {
  account: Account | null;
  loginCode: LoginCode | null;
  signing: boolean;
  error: string;
  ready: boolean;
};

let state: State = {
  account: null,
  loginCode: null,
  signing: false,
  error: "",
  ready: false,
};

const listeners = new Set<() => void>();

function set(patch: Partial<State>) {
  state = { ...state, ...patch };
  listeners.forEach((l) => l());
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

function getSnapshot() {
  return state;
}

let started = false;

function start() {
  if (started) return;
  started = true;
  invoke<Account | null>("get_account")
    .then((account) => set({ account, ready: true }))
    .catch(() => set({ ready: true }));
  listen<LoginCode>("login-code", (e) => {
    set({ loginCode: e.payload });
    openUrl(e.payload.url).catch(() => {});
  }).catch(() => {});
}

async function signIn() {
  set({ signing: true, error: "", loginCode: null });
  try {
    const account = await invoke<Account>("sign_in");
    set({ account });
  } catch (e) {
    set({ error: String(e) });
  }
  set({ loginCode: null, signing: false });
}

async function signOut() {
  await invoke("sign_out");
  set({ account: null });
}

start();

export function useAccount() {
  const snapshot = useSyncExternalStore(subscribe, getSnapshot);
  return { ...snapshot, signIn, signOut };
}