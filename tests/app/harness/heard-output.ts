export class HeardOutput {
	#text = "";

	get text(): string {
		return this.#text;
	}

	hear = (chunk: string): void => {
		this.#text += chunk;
	};
}
