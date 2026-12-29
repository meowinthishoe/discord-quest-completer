#!/usr/bin/env node
// Refreshes the bundled fallback game list from Discord's detectable applications endpoint.
// Only the fields the app reads are kept, one game per line, so the file stays small and diffable.
import { writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const url =
  process.env.GAME_LIST_URL ||
  "https://discord.com/api/v10/applications/detectable";
const output = fileURLToPath(
  new URL("../src/assets/gamelist.json", import.meta.url),
);

const response = await fetch(url);
if (!response.ok) {
  throw new Error(`Failed to fetch game list: HTTP ${response.status}`);
}

const games = await response.json();
if (!Array.isArray(games) || games.length === 0) {
  throw new Error("Game list is empty or not an array");
}

const lines = games.map(({ id, name, aliases, executables }) => {
  if (!id || !name || !Array.isArray(executables)) {
    throw new Error(`Unexpected game entry: ${JSON.stringify({ id, name })}`);
  }
  return JSON.stringify({
    id,
    name,
    aliases: aliases ?? [],
    executables: executables.map(({ is_launcher, name, os }) => ({
      is_launcher,
      name,
      os,
    })),
  });
});

await writeFile(output, `[\n${lines.join(",\n")}\n]\n`);
console.log(`Wrote ${games.length} games to ${output}`);
