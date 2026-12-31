import assert from "node:assert/strict";
import test from "node:test";
import { RECENTS_PAGE, canForget, hasMore, isRepoOpen, nextShown, visibleRecents } from "./recents.js";

const repos = (count) =>
  Array.from({ length: count }, (_, i) => ({ path: `C:/repos/r${i}`, name: `r${i}`, branch: "main" }));

test("visibleRecents con 5 o menos devuelve toda la lista", () => {
  const list = repos(3);
  assert.deepEqual(visibleRecents(list, RECENTS_PAGE), list);
  assert.equal(visibleRecents(repos(5), RECENTS_PAGE).length, 5);
});

test("visibleRecents con 7 y shown=5 devuelve solo los primeros 5", () => {
  const list = repos(7);
  const visible = visibleRecents(list, RECENTS_PAGE);
  assert.equal(visible.length, 5);
  assert.equal(visible[4].path, "C:/repos/r4");
});

test("visibleRecents con 12 y shown=10 devuelve 10", () => {
  assert.equal(visibleRecents(repos(12), 10).length, 10);
});

test("visibleRecents no muta la lista original", () => {
  const list = repos(8);
  visibleRecents(list, 5);
  assert.equal(list.length, 8);
});

test("hasMore es true con 6 items y shown=5", () => {
  assert.equal(hasMore(repos(6), 5), true);
});

test("hasMore es false con 5 items o con shown mayor que la lista", () => {
  assert.equal(hasMore(repos(5), 5), false);
  assert.equal(hasMore(repos(3), 5), false);
  assert.equal(hasMore(repos(12), 12), false);
});

test("nextShown incrementa en bloques de 5", () => {
  assert.equal(nextShown(5), 10);
  assert.equal(nextShown(10), 15);
});

test("canForget es false solo para repos con pestaña abierta", () => {
  const repo = { path: "C:/repos/a" };
  assert.equal(canForget(repo, ["C:/repos/a"]), false);
  assert.equal(canForget(repo, ["C:/repos/b", "C:/repos/a"]), false);
  assert.equal(canForget(repo, ["C:/repos/b"]), true);
  assert.equal(canForget(repo, []), true);
  assert.equal(canForget(repo), true);
});

test("isRepoOpen detecta el repo aunque cambien las barras", () => {
  const repo = { path: "C:\\repos\\a" };
  assert.equal(isRepoOpen(repo, ["C:/repos/a"]), true);
  assert.equal(isRepoOpen(repo, ["C:/repos/b"]), false);
  assert.equal(isRepoOpen(repo, null), false);
});

test("isRepoOpen ignora el prefijo verbatim \\\\?\\ de Windows", () => {
  const repo = { path: "E:/StashMango" };
  assert.equal(isRepoOpen(repo, ["\\\\?\\E:\\StashMango"]), true);
  assert.equal(isRepoOpen({ path: "\\\\?\\E:\\StashMango" }, ["E:/StashMango"]), true);
});

test("quitar con bloques cargados no colapsa lo visible (RF-7)", () => {
  const list = repos(12).filter((repo) => repo.path !== "C:/repos/r7");
  const shown = 10;
  const visible = visibleRecents(list, shown);
  assert.equal(visible.length, 10);
  assert.ok(visible.every((repo) => repo.path !== "C:/repos/r7"));
  assert.ok(visible.some((repo) => repo.path === "C:/repos/r10"));
});
