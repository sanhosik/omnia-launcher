export const LOADERS = [
  { id: "vanilla", label: "Vanilla", ready: true },
  { id: "fabric", label: "Fabric", ready: true },
  { id: "quilt", label: "Quilt", ready: true },
  { id: "forge", label: "Forge", ready: true },
  { id: "neoforge", label: "NeoForge", ready: true },
];

export function loaderName(id: string): string {
  return LOADERS.find((l) => l.id === id)?.label ?? id;
}

export function supportsMods(loader: string): boolean {
  return ["fabric", "quilt", "forge", "neoforge"].includes(loader);
}