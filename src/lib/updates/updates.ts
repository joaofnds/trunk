import type { UpdatePermit, UpdateStatus } from "../command-replies.js";
import { safeInvoke } from "../invoke.js";

export const RELEASES = "https://github.com/joaofnds/trunk/releases";

export function releaseUrl(version: string | null): string {
	return version
		? `${RELEASES}/tag/v${encodeURIComponent(version)}`
		: `${RELEASES}/latest`;
}

/** `null` where the size of the download is not known. */
export function downloadedPercent(status: UpdateStatus | null): number | null {
	if (!status?.total) return null;

	return Math.min(100, Math.round((status.downloaded / status.total) * 100));
}

export const updates = {
	status: () => safeInvoke("updates_status"),
	ready: () => safeInvoke("updates_ready"),
	resume: () => safeInvoke("updates_resume"),
	check: () => safeInvoke("updates_check"),
	download: (version: string) => safeInvoke("updates_download", { version }),
	cancel: () => safeInvoke("updates_cancel"),
	prepare: (version: string) => safeInvoke("updates_prepare", { version }),
	drained: (permit: UpdatePermit) =>
		safeInvoke("updates_drained", { token: permit }),
	abort: (permit: UpdatePermit) =>
		safeInvoke("updates_abort", { token: permit }),
	install: (version: string, permit: UpdatePermit) =>
		safeInvoke("updates_install", { version, token: permit }),
};
