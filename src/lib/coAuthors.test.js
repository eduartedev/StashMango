import assert from "node:assert/strict";
import test from "node:test";
import { parseCoAuthors } from "./coAuthors.js";

test("parsea líneas Co-authored-by", () => {
  const message = [
    "feat: algo",
    "",
    "Cuerpo del commit.",
    "Co-authored-by: Ana <ana@example.com>",
    "Co-Authored-By: Luis <luis@example.com>",
    "  co-authored-by:   Ana <ana@example.com>  ",
    "Signed-off-by: Bob <bob@example.com>",
  ].join("\n");
  assert.deepEqual(parseCoAuthors(message), ["Ana <ana@example.com>", "Luis <luis@example.com>"]);
});

test("sin coautores devuelve lista vacía", () => {
  assert.deepEqual(parseCoAuthors("solo asunto\n\ntexto"), []);
  assert.deepEqual(parseCoAuthors(""), []);
  assert.deepEqual(parseCoAuthors(null), []);
});
