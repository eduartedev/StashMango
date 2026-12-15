export const defaultPreferences = {
  // UI General
  showToolbarLabels: true,
  showAuthorInitials: false,
  showGhostBranch: true,
  highlightBranchRows: true,
  autoGroupWorktrees: true,
  showSpellCheck: true,

  // Grafo
  graphBranchVisibility: "all", // all, local, remote, none
  showBranchesInGraph: true,
  showTagsInGraph: true,
  showAuthorInGraph: true,
  showDateInGraph: true,
  showMessageInGraph: true,
  showDescriptionInGraph: "always", // always, hover, never
  showShaInGraph: false,
  showTreeInGraph: false,

  // Colores
  graphColorIndex: 0,
  defaultGroupColor: "gray",
};

export function normalizePreferences(prefs = {}) {
  return { ...defaultPreferences, ...prefs };
}

export const branchVisibilityOptions = [
  { id: "all", label: "Todas" },
  { id: "local", label: "Solo locales" },
  { id: "remote", label: "Solo remotas" },
  { id: "none", label: "Ninguna" },
];

export const descriptionVisibilityOptions = [
  { id: "always", label: "Siempre" },
  { id: "hover", label: "Al hover" },
  { id: "never", label: "Nunca" },
];

export const groupColorOptions = [
  { id: "gray", label: "Gris" },
  { id: "mango", label: "Mango" },
  { id: "teal", label: "Teal" },
  { id: "rose", label: "Rosa" },
];

export const graphColorPalettes = [
  { id: 0, label: "Mango", colors: ["#f5b942", "#e8941a", "#2ec8c0", "#e14b8c", "#8fd14f"] },
  { id: 1, label: "Alt", colors: ["#4fc3f7", "#81c784", "#ffb74d", "#ce93d8", "#a1887f"] },
  { id: 2, label: "Vibrant", colors: ["#ff6b6b", "#4ecdc4", "#45b7d1", "#96ceb4", "#ffeaa7"] },
  { id: 3, label: "Pastel", colors: ["#fab1a0", "#74b9ff", "#55efc4", "#ffeaa7", "#a29bfe"] },
  { id: 4, label: "Dark", colors: ["#2d3436", "#636e72", "#b2bec3", "#dfe6e9", "#74b9ff"] },
  { id: 5, label: "Neon", colors: ["#00ff9f", "#00e5ff", "#ff00ff", "#ffff00", "#ff0099"] },
];
