export type SendAction = "submit" | "hold";

export class DraftText {
	#editing = $state(false);
	#text = $state("");
	#revision = $state(0);
	#sending = $state<SendAction | null>(null);

	get editing(): boolean {
		return this.#editing;
	}

	get revision(): number {
		return this.#revision;
	}

	get text(): string {
		return this.#text;
	}

	set text(value: string) {
		this.#text = value;
		this.#revision += 1;
	}

	get valid(): boolean {
		return this.#text.trim().length > 0;
	}

	get sending(): SendAction | null {
		return this.#sending;
	}

	open(text = ""): void {
		this.#editing = true;
		this.text = text;
	}

	close(): void {
		this.#editing = false;
		this.text = "";
	}

	/**
	 * Writes the text as it stands, and closes the draft once it is saved unless
	 * the user has changed it since. Resolves to whether the draft closed.
	 */
	async send(
		action: SendAction,
		write: (text: string) => Promise<boolean>,
	): Promise<boolean> {
		if (!this.valid || this.#sending !== null) return false;

		const revision = this.#revision;
		this.#sending = action;
		try {
			const saved = await write(this.#text);
			if (!saved || this.#revision !== revision) return false;

			this.close();
			return true;
		} finally {
			this.#sending = null;
		}
	}
}
