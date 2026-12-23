import type { Instance } from "../client.js";
import { check } from "../scenario.js";

/** A commit row's context menu is read with the submenu under Reset. */
export async function readTheResetSubmenu(app: Instance): Promise<void> {
	const rows = (await app.hook("list", "option")) as string[];
	const base = rows.find((name) => name.startsWith("base "));
	if (!base) throw new Error(`no commit row named base: ${rows.join("; ")}`);

	await app.hook("context", "option", base);
	const shown = (await app.hook("menu")) as {
		label: string;
		submenu?: { label: string }[];
	}[];
	const reset = shown.find((item) => item.label === "Reset...");
	const modes = reset?.submenu?.map((item) => item.label);
	check(
		JSON.stringify(modes) === '["Soft","Mixed","Hard"]',
		"a commit row's menu is read with its Reset... submenu of Soft, Mixed and Hard",
		`the commit row's menu read ${JSON.stringify(shown)}`,
	);
	await app.hook("key", "Escape");
}
