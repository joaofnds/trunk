import type { Delivery } from "../command-arguments.js";

export class DraftText {
	#editing = $state(false);
	#text = $state("");
	#revision = $state(0);
	#busy = $state<Delivery | null>(null);

	/** `showSaved` resolves once the app shows what was last saved. */
	constructor(private readonly showSaved: () => Promise<void>) {}

	get editing(): boolean {
		return this.#editing;
	}

	get revision(): number {
		return this.#revision;
	}

	get text(): string {
		return this.#text;
	}

	get valid(): boolean {
		return this.#text.trim().length > 0;
	}

	get busy(): Delivery | null {
		return this.#busy;
	}

	get savable(): boolean {
		return this.valid && this.#busy === null;
	}

	open(text = ""): void {
		this.#editing = true;
		this.write(text);
	}

	close(): void {
		this.#editing = false;
		this.write("");
	}

	write(text: string): void {
		this.#text = text;
		this.#revision += 1;
	}

	/** Closes the draft once the saved text shows, unless the user has changed it
	 *  since, so what is written never leaves the screen in between. Resolves to
	 *  whether the draft closed. */
	async save(
		delivery: Delivery,
		write: (text: string) => Promise<boolean>,
	): Promise<boolean> {
		if (!this.savable) return false;

		const revision = this.#revision;
		this.#busy = delivery;
		try {
			const saved = await write(this.#text);
			if (!saved) return false;

			await this.showSaved();
			if (this.#revision !== revision) return false;

			this.close();
			return true;
		} finally {
			this.#busy = null;
		}
	}
}
