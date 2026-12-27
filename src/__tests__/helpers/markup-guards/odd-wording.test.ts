import { describe, expect, it } from "vitest";
import { oddRustWordings, oddWordings } from "./odd-wording.js";

describe(oddWordings, () => {
	it.each([
		['toast("Failed to copy");', ['"Failed to copy" at line 1']],
		[
			`\ntoast(\`Couldn't save \${name}\`);`,
			['"Couldn\'t save {…}" at line 2'],
		],
		['say("git is unable to start");', ['"git is unable to start" at line 1']],
		['const fix = { label: "Try Again" };', ['"Try Again" at line 1']],
		[
			'const hint = "Click to try again.";',
			['"Click to try again." at line 1'],
		],
		[
			'ask("Drop it? This can’t be undone.");',
			['"Drop it? This can’t be undone." at line 1'],
		],
		['const e = { text: "Reset..." };', ['"Reset..." at line 1']],
		[
			`const e = { text: \`Rebase \${shown}...\` };`,
			['"Rebase {…}..." at line 1'],
		],
	])("finds the wording in the script %s", (source, offences) => {
		expect(oddWordings("a.ts", { source })).toEqual(offences);
	});

	it("finds the wording a component draws", () => {
		expect(
			oddWordings("A.svelte", { source: "<div>\n\t<p>Loading...</p>\n</div>" }),
		).toEqual(['"Loading..." at line 2']);
	});

	it.each([
		'toast("Could not copy");',
		'toast("Trunk is restarting. Try again when it has.");',
		`const range = \`\${from}...\${to}\`;`,
		'const e = { text: "Reset…" };',
		"// Failed to is what git says\nrun();",
	])("leaves %s", (source) => {
		expect(oddWordings("a.ts", { source })).toEqual([]);
	});
});

describe(oddRustWordings, () => {
	it("finds a message that opens a failure another way", () => {
		expect(
			oddRustWordings(
				'let ok = 1;\nformat!("Failed to delete {}: {e}", path);',
			),
		).toEqual(['"Failed to delete {}: {e}" at line 2']);
	});

	it.each([
		'format!("Could not delete {}: {e}", path);',
		'if line == "..." {}',
		"// git says it failed to push",
	])("leaves %s", (source) => {
		expect(oddRustWordings(source)).toEqual([]);
	});
});
