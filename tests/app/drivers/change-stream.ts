import { tick } from "svelte";
import { REPO_CHANGE_DELAY_MS } from "../../../src/lib/coalesced-task.js";
import type { AppDriver } from "./index.js";

/** Has the repository change `times` times, each change followed by the whole
 *  delay between two refreshes. */
export async function keepChanging(app: AppDriver, times: number) {
	for (let change = 0; change < times; change += 1) {
		await app.events.externalChange(app.repo.path);
		app.advanceBy(REPO_CHANGE_DELAY_MS);
		await tick();
	}
}
