import type { StagingHost } from "./staging-host.js";
import { fileRow, folderRow } from "./staging-panel.js";

export function discardSource(host: StagingHost) {
	return host.chooseOn(folderRow("src (2)"), "Discard All (2)");
}

export function discardA(host: StagingHost) {
	return host.chooseOn(fileRow("src/a.ts"), "Discard Changes");
}
