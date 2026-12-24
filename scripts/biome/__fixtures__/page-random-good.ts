export class Retries {
	constructor(
		private readonly random: () => number,
		private readonly newId: () => string,
	) {}

	next(): { readonly id: string; readonly delayMs: number } {
		return { id: this.newId(), delayMs: Math.round(this.random() * 100) };
	}
}
