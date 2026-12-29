import type { CommandName } from "../../../lib/invoke.js";
import { RepositoryReadHost } from "../repository-read-host.js";

export class PreferencesHost extends RepositoryReadHost {
	private readonly releases = new Set<() => void>();
	private heldPreference:
		| {
				command: "prefs_get" | "prefs_set";
				key: string;
				pause(): Promise<void>;
		  }
		| undefined;

	holdPreference(command: "prefs_get" | "prefs_set", key: string) {
		const entered = Promise.withResolvers<void>();
		const released = Promise.withResolvers<void>();
		const release = () => {
			this.releases.delete(release);
			released.resolve();
		};
		this.releases.add(release);
		this.heldPreference = {
			command,
			key,
			pause: () => {
				entered.resolve();
				return released.promise;
			},
		};

		return {
			entered: entered.promise,
			release,
			reject: (error: { code: string; message: string }) => {
				this.releases.delete(release);
				released.reject(error);
			},
		};
	}

	releaseHeldPreferences(): void {
		this.heldPreference = undefined;
		for (const release of this.releases) release();
	}

	override async invoke<T>(
		command: CommandName,
		args: unknown = {},
		onReply?: (value: T) => void,
	): Promise<T> {
		const held = this.heldPreference;
		if (
			held?.command === command &&
			held.key === (args as { key?: string }).key
		) {
			this.heldPreference = undefined;
			await held.pause();
		}

		return super.invoke<T>(command, args, onReply);
	}
}
