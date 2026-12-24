import type { Instance } from "../client.js";
import { check } from "../scenario.js";

/** A commit row's context menu is read with the submenu under Reset. */
export async function readTheResetSubmenu(app: Instance): Promise<void> {
	await app.hook("context", { role: "option", name: "base ", starting: true });
	const shown = (await app.hook("menu")) as {
		label: string;
		submenu?: readonly { label: string }[];
	}[];
	const reset = shown.find((item) => item.label === "Reset...");
	const modes = reset?.submenu?.map((item) => item.label);
	check(JSON.stringify(modes) === '["Soft","Mixed","Hard"]', {
		ok: "a commit row's menu is read with its Reset... submenu of Soft, Mixed and Hard",
		failure: `the commit row's menu read ${JSON.stringify(shown)}`,
	});
	await app.key("Escape");
}
