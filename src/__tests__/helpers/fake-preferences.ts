import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { onTestFinished } from "vitest";

interface HeldWrite {
	/** Settles once the write reaches the file. */
	readonly entered: Promise<void>;
	release(): void;
}

function barrier() {
	let release = () => {};
	const opened = new Promise<void>((resolve) => {
		release = resolve;
	});

	return { opened, release };
}

/** The preferences file as the backend answers for it. */
export class FakePreferences {
	readonly saved = new Map<string, unknown>();
	readonly calls: { command: string; permit: unknown }[] = [];
	#beforeWrite: ((key: string) => Promise<void>) | null = null;
	#beforeRead: Promise<void> | null = null;

	/** Answers every command the window sends until the test ends. */
	static install(): FakePreferences {
		const preferences = new FakePreferences();
		mockIPC((command, args) =>
			preferences.answer(command, args as Record<string, unknown>),
		);
		onTestFinished(clearMocks);

		return preferences;
	}

	async answer(
		command: string,
		args: Record<string, unknown>,
	): Promise<unknown> {
		const key = String(args.key);
		switch (command) {
			case "prefs_get":
				this.calls.push({ command, permit: args.__updatePermit });
				await this.#beforeRead;
				return this.saved.get(key) ?? null;
			case "prefs_set":
				this.calls.push({ command, permit: args.__updatePermit });
				await this.#beforeWrite?.(key);
				this.saved.set(key, args.value);
				return null;
			case "prefs_open_tabs":
				return {
					writer: 1,
					tabs: this.saved.get("open_tabs") ?? null,
					tabGroups: this.saved.get("tab_groups") ?? null,
					activeTabId: this.saved.get("active_tab_id") ?? null,
				};
			case "prefs_set_tabs":
				this.saved.set("open_tabs", args.tabs);
				this.saved.set("tab_groups", args.tabGroups);
				this.saved.set("active_tab_id", args.activeTabId);
				return null;
			default:
				throw new Error(`no preference command is called ${command}`);
		}
	}

	/** Keeps the next write from landing, and lets the ones after it land. */
	holdNextWrite(): HeldWrite {
		const entered = barrier();
		const held = barrier();
		this.#beforeWrite = async () => {
			this.#beforeWrite = null;
			entered.release();
			await held.opened;
		};

		return { entered: entered.opened, release: held.release };
	}

	/** Keeps every read from answering until the returned release is called. */
	holdReads(): () => void {
		const held = barrier();
		this.#beforeRead = held.opened;

		return held.release;
	}

	/** Refuses the next write to `key`. */
	failNextWriteTo(key: string): void {
		this.#beforeWrite = async (written) => {
			if (written !== key) return;

			this.#beforeWrite = null;
			throw JSON.stringify({ code: "io", message: "disk full" });
		};
	}
}
