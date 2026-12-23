import type { TrunkError } from "../../lib/invoke.js";
import type { RepositoryReadHost } from "./repository-read-host.js";

const DISK_FAILURE: TrunkError = { code: "io_error", message: "disk full" };

/** The column widths the user set, as the preferences file on `host` holds them. */
export class StoredColumnWidths {
	constructor(private readonly host: RepositoryReadHost) {}

	set(widths: Record<string, number>, repoPath = "/test/repo"): void {
		this.host.preferences.set(keyOf(repoPath), widths);
	}

	get(repoPath = "/test/repo"): unknown {
		return this.host.preferences.get(keyOf(repoPath));
	}

	/** Keeps every read of them from answering until the returned release is called. */
	holdReads(): () => void {
		const { promise, resolve } = Promise.withResolvers<void>();
		this.host.answers("prefs_get", async ({ key }) => {
			if (isWidths(key)) await promise;

			return this.host.preferences.get(String(key)) ?? null;
		});

		return resolve;
	}

	refuseNextRead(): void {
		const read = this.host.holdNextReply("prefs_get", ({ key }) =>
			isWidths(key),
		);
		read.reject(DISK_FAILURE);
	}

	refuseReads(): void {
		this.host.answers("prefs_get", ({ key }) => {
			if (isWidths(key)) throw DISK_FAILURE;

			return this.host.preferences.get(String(key)) ?? null;
		});
	}

	refuseSaves(): void {
		this.host.answers("prefs_set", ({ key, value }) => {
			if (isWidths(key)) throw DISK_FAILURE;

			this.host.preferences.set(String(key), value);
			return null;
		});
	}
}

function keyOf(repoPath: string): string {
	return `column_user_widths:${repoPath}`;
}

function isWidths(key: unknown): boolean {
	return String(key).startsWith(keyOf(""));
}
