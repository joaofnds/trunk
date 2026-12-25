export class ScrollPlaces {
	readonly #tops = new Map<string, number>();

	topOf(shown: string): number {
		return this.#tops.get(shown) ?? 0;
	}

	leave(shown: string, top: number): void {
		this.#tops.set(shown, top);
	}
}
