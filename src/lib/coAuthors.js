export function parseCoAuthors(message) {
  const seen = new Set();
  const out = [];
  for (const line of String(message || "").split(/\r?\n/)) {
    const match = line.match(/^\s*co-authored-by\s*:\s*(.+?)\s*$/i);
    if (!match) continue;
    const value = match[1];
    const key = value.toLowerCase();
    if (value && !seen.has(key)) {
      seen.add(key);
      out.push(value);
    }
  }
  return out;
}
