import { openPullOptions } from "../pull-options.js";
import type { StartupHarness } from "./startup-harness.js";

export async function fetchManually(app: StartupHarness): Promise<void> {
	await openPullOptions();
	await app.host.choose("Fetch");
}
