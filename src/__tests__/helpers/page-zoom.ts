import { tick } from "svelte";
import { onTestFinished } from "vitest";
import { setPageZoom } from "../../lib/page-zoom.svelte.js";
import { RepositoryReadHost } from "./repository-read-host.js";

export async function zoomPageTo(level: number): Promise<void> {
	RepositoryReadHost.untilTestEnds();
	onTestFinished(() => setPageZoom(1));

	await setPageZoom(level);
	await tick();
}
