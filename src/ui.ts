export type Theme = "violet" | "dark" | "light";

const GLASS_KEY = "omnia.glass";
const THEME_KEY = "omnia.theme";
const THEMES: Theme[] = ["violet", "dark", "light"];

export function getGlass(): boolean {
  return localStorage.getItem(GLASS_KEY) === "1";
}

export function getTheme(): Theme {
  const value = localStorage.getItem(THEME_KEY);
  return THEMES.includes(value as Theme) ? (value as Theme) : "violet";
}

export function applyUi() {
  const root = document.documentElement;
  root.dataset.glass = getGlass() ? "on" : "off";
  root.dataset.theme = getTheme();
}

export function setGlass(on: boolean) {
  localStorage.setItem(GLASS_KEY, on ? "1" : "0");
  applyUi();
}

export function setTheme(theme: Theme) {
  localStorage.setItem(THEME_KEY, theme);
  applyUi();
}