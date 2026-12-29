import { expect, it } from "vitest";
import { sourcesUnder } from "./frontend-sources.js";

const SHORTCUT_KEYS = "lib/keyboard.ts";
const CATALOG = "lib/ui/catalog/";

it("only shortcutKeys prints ⌘, a key no other system's keyboard has", () => {
	const printing = Array.from(sourcesUnder("src"))
		.filter(([path]) => path !== SHORTCUT_KEYS && !path.startsWith(CATALOG))
		.filter(([, source]) => source.includes("⌘"))
		.map(([path]) => path);

	expect(printing).toEqual([]);
});
