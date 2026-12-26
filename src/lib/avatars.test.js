import assert from "node:assert/strict";
import test from "node:test";
import { createHash } from "node:crypto";
import { authorInitials, avatarUrl } from "./avatars.js";

test("el noreply de GitHub usa el usuario y localhost no pide avatar", () => {
  assert.equal(avatarUrl({ email: "123+octocat@users.noreply.github.com" }), "https://github.com/octocat.png?size=64");
  assert.equal(avatarUrl({ email: "octocat@users.noreply.github.com" }), "https://github.com/octocat.png?size=64");
  assert.equal(avatarUrl({ email: "a@localhost" }), null);
  assert.equal(avatarUrl({ email: "noreply@localhost" }), null);
  assert.equal(avatarUrl({}), null);
  assert.equal(avatarUrl({ email: "  " }), null);
});

test("el resto cae a Gravatar con el email en minúsculas", () => {
  const hash = createHash("md5").update("foo@example.com").digest("hex");
  assert.equal(
    avatarUrl({ email: " Foo@Example.COM " }),
    `https://gravatar.com/avatar/${hash}?s=64&d=identicon`,
  );
});

test("las iniciales toman como máximo dos letras", () => {
  assert.equal(authorInitials("Ana Maria Lopez"), "AM");
  assert.equal(authorInitials(""), "?");
  assert.equal(authorInitials(null), "?");
});
