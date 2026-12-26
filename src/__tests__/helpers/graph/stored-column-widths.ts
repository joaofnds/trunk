import type { CommandError } from "../../../lib/command-replies.js";
import type { RepositoryReadHost } from "../repository-read-host.js";

const DISK_FAILURE: CommandError = { code: "io_error", message: "disk full" };

export class StoredColumnWidths {
	constructor(private readonly host: RepositoryReadHost) {}

	set(widths: Record<string, number>, repoPath = "/test/repo"): void {
		this.host.preferences.set(keyOf(repoPath), widths);
	}

	get(repoPath = "/test/repo"): unknown {
		return this.host.preferences.get(keyOf(repoPath));
	}

	holdReads(): () => void {
		const { promise, resolve } = Promise.withResolvers<void>();
		this.host.answers("prefs_get", async ({ key }) => {
			if (isWidths(key)) await promise;

			return this.host.preferences.get(key) ?? null;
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

			return this.host.preferences.get(key) ?? null;
		});
	}

	refuseSaves(): void {
		this.host.answers("prefs_set", ({ key, value }) => {
			if (isWidths(key)) throw DISK_FAILURE;

			this.host.preferences.set(key, value);
		});
	}
}

function keyOf(repoPath: string): string {
	return `column_user_widths:${repoPath}`;
}

function isWidths(key: string): boolean {
	return key.startsWith(keyOf(""));
}
