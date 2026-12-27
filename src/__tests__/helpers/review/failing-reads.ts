import type { ReviewPanelHost } from "../review-panel-host.js";

export async function failToRead(host: ReviewPanelHost): Promise<void> {
	host.store.refuseToRead({
		code: "store",
		message: "Repository not open: trunk",
	});
	await host.refresh();
}

export async function readAgain(host: ReviewPanelHost): Promise<void> {
	host.store.readAgain();
	await host.refresh();
}
