import type { OpenDialogOptions } from "@tauri-apps/plugin-dialog";
import { Signal } from "./drive-signal.js";
import type { WaitLimit } from "./drive-wait-limit.js";

export type OpenAnswer = string | readonly string[] | null;

interface Showing {
	readonly options: OpenDialogOptions;
	readonly settle: (answer: OpenAnswer) => void;
}

export class OpenPanel {
	#showing: Showing | null = null;
	readonly #asked: Signal;

	constructor(limit: WaitLimit) {
		this.#asked = new Signal(limit);
	}

	ask(options: OpenDialogOptions): Promise<OpenAnswer> {
		if (this.#showing) {
			return Promise.reject(new Error("a folder picker is already showing"));
		}

		return new Promise((settle) => {
			this.#showing = { options, settle };
			this.#asked.release();
		});
	}

	showing(): OpenDialogOptions | null {
		return this.#showing?.options ?? null;
	}

	async next(): Promise<OpenDialogOptions> {
		while (!this.#showing) {
			await this.#asked.next("folder picker");
		}
		return this.#showing.options;
	}

	answer(path: string): void {
		const { options, settle } = this.#close();
		settle(options.multiple ? [path] : path);
	}

	dismiss(): void {
		this.#close().settle(null);
	}

	#close(): Showing {
		const showing = this.#showing;
		if (!showing) throw new Error("no folder picker is showing");

		this.#showing = null;

		return showing;
	}
}
