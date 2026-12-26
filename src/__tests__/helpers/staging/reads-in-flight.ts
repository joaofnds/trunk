import type { StagingHost } from "./staging-host.js";
import { fileRow, pressOn } from "./staging-panel.js";

export async function stageDuringARead(host: StagingHost) {
	await host.open();
	const read = host.holdNextReply("get_status");
	const next = host.holdNextReply("get_status");
	await host.reportChange();
	await pressOn(fileRow("README.md"), "Stage file");

	return { read, next };
}
