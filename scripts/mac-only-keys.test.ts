import { expect, it } from "vitest";
import { sourcesUnder } from "./frontend-sources.js";

const PRINTERS = new Set(["lib/keyboard.ts", "lib/ui/Catalog.svelte"]);

it("only shortcutKeys prints ⌘, a key no other system's keyboard has", () => {
	const printing = Array.from(sourcesUnder("src"))
		.filter(([path, source]) => !PRINTERS.has(path) && source.includes("⌘"))
		.map(([path]) => path);

	expect(printing).toEqual([]);
});
