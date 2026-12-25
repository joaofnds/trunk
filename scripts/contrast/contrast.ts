/** Measures the colors in src/tokens.css as the app stacks them, against the
 *  contrast WCAG asks of text and of marks. `--all` lists every pair. */
import { readFileSync } from "node:fs";
import { audit } from "./audit.js";
import { CONTROLS } from "./pairs/controls.js";
import { DIFF } from "./pairs/diff.js";
import { MERGE } from "./pairs/merge.js";
import { REVIEW } from "./pairs/review.js";
import { LISTS } from "./pairs/rows.js";
import { SELECTION } from "./pairs/selections.js";
import { TABS } from "./pairs/tabs.js";
import { Palette } from "./palette.js";

const { missed, report } = audit(
	[...DIFF, SELECTION, ...MERGE, ...REVIEW, ...LISTS, ...TABS, ...CONTROLS],
	new Palette(readFileSync("src/tokens.css", "utf8")),
);

console.log(report(process.argv.includes("--all") ? "all" : "missed"));
process.exit(missed === 0 ? 0 : 1);
