import { sameWorktreePath } from "./worktreeCard.js";

export const RECENTS_PAGE = 5;

export function visibleRecents(recents, shown) {
  return recents.slice(0, shown);
}

export function hasMore(recents, shown) {
  return recents.length > shown;
}

export function nextShown(shown) {
  return shown + RECENTS_PAGE;
}

export function isRepoOpen(repo, openPaths) {
  return (openPaths || []).some((path) => sameWorktreePath(path, repo.path));
}

export function canForget(repo, openPaths) {
  return !isRepoOpen(repo, openPaths);
}
