import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { onTestFinished } from "vitest";
import type { CommandArguments } from "../../lib/command-arguments.js";
import { PreferenceFile } from "./preference-file.js";

interface HeldWrite {
	/** Settles once the write reaches the file. */
	readonly entered: Promise<void>;
	release(): void;
}

/** The preferences file as the backend answers for it. */
export class FakePreferences {
	readonly saved = new PreferenceFile();
	readonly calls: { command: string; permit: unknown }[] = [];
	/** Every value the window asked the file to take, in order. */
	readonly written: unknown[] = [];
	#beforeWrite: ((key: string) => Promise<void>) | null = null;
	#beforeRead: Promise<void> | null = null;
	#nextReadFails = false;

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
				if (this.#nextReadFails) {
					this.#nextReadFails = false;
					throw JSON.stringify({ code: "io_error", message: "unreadable" });
				}
				return this.saved.get(key) ?? null;
			case "prefs_set":
				this.calls.push({ command, permit: args.__updatePermit });
				this.written.push(args.value);
				await this.#beforeWrite?.(key);
				this.saved.set(key, args.value);
				return null;
			case "prefs_open_tabs":
				return this.saved.tabSession;
			case "prefs_set_tabs":
				this.saved.saveTabs(args as CommandArguments["prefs_set_tabs"]);
				return null;
			default:
				throw new Error(`no preference command is called ${command}`);
		}
	}

	/** Keeps the next write from landing, and lets the ones after it land. */
	holdNextWrite(): HeldWrite {
		const entered = Promise.withResolvers<void>();
		const held = Promise.withResolvers<void>();
		this.#beforeWrite = async () => {
			this.#beforeWrite = null;
			entered.resolve();
			await held.promise;
		};

		return { entered: entered.promise, release: held.resolve };
	}

	/** Keeps every read from answering until the returned release is called. */
	holdReads(): () => void {
		const held = Promise.withResolvers<void>();
		this.#beforeRead = held.promise;

		return held.resolve;
	}

	/** Refuses the next read, whichever preference it is for. */
	failNextRead(): void {
		this.#nextReadFails = true;
	}

	/** Refuses the next write to `key`. */
	failNextWriteTo(key: string): void {
		this.#beforeWrite = async (written) => {
			if (written !== key) return;

			this.#beforeWrite = null;
			throw JSON.stringify({ code: "io_error", message: "disk full" });
		};
	}
}
