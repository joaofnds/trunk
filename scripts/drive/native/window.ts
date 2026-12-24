import type { Instance } from "../client.js";
import { check, gitLog } from "../scenario.js";
import { refusalOf } from "./refusal.js";
import type { Repositories } from "./repositories.js";

/** The window takes a size a user could drag it to and no smaller, and the page
 *  knows when the user has left it for another app. */
export async function resizeAndLeave(app: Instance): Promise<void> {
	const asked = { width: 900, height: 620 };
	await app.request({ op: "resize", ...asked });
	const size = await app.until(
		`innerWidth === ${asked.width} && [innerWidth, innerHeight].join(" by ")`,
	);
	check(size === "900 by 620", {
		ok: "the page is as large as the window was made",
		failure: `the page is ${size}`,
	});
	const tooSmall = await refusalOf(
		app.request({ op: "resize", width: 100, height: 100 }),
	);
	check(/^the window is never smaller than/.test(tooSmall), {
		ok: "a size below the window's least is refused",
		failure: `a size of 100 by 100 answered: ${tooSmall}`,
	});

	await app.request({ op: "active", active: false });
	const left = await app.evaluate("document.hasFocus()");
	await app.request({ op: "active", active: true });
	const back = await app.evaluate("document.hasFocus()");
	check(left === false && back === true, {
		ok: "the page loses the focus while another app has it, and gets it back",
		failure: `the page's focus was ${left} while away and ${back} once back`,
	});
}

/** Quit and started again, the app comes back to the repository it was on. */
export async function comeBackAfterARestart(
	{ other }: Repositories,
	restart: () => Promise<Instance>,
): Promise<void> {
	const app = await restart();

	const shown = await app.commitRows();
	check(
		gitLog(other).every((summary) => shown.includes(summary)),
		{
			ok: "the app started again shows the repository it was last on",
			failure: `the app started again shows ${JSON.stringify(shown)}`,
		},
	);
}
