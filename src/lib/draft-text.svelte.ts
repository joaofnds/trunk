/** How the text leaves its editor: written at once, or added to a batch. */
export type SendAction = "submit" | "hold";

/**
 * Text the user is writing in the review, kept until it is saved or abandoned.
 *
 * An editor that is always on screen ignores `editing` and `open`, and calls
 * `close` to clear its field.
 */
export class DraftText {
	#editing = $state(false);
	#text = $state("");
	#revision = $state(0);
	#sending = $state<SendAction | null>(null);

	get editing(): boolean {
		return this.#editing;
	}

	/** Changes whenever the draft is opened, edited or closed. */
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

	/** What the user pressed to send the text, until its write settles. */
	get sending(): SendAction | null {
		return this.#sending;
	}

	open(text = ""): void {
		this.#editing = true;
		this.text = text;
	}

	/** Ends the editing and clears the text. */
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
