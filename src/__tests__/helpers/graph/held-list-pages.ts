import { tick } from "svelte";

export class HeldListPages {
	asked = 0;
	#arrive: () => void = () => {};

	readonly load = (): Promise<void> => {
		this.asked += 1;
		return new Promise((resolve) => {
			this.#arrive = resolve;
		});
	};

	async arrive(): Promise<void> {
		this.#arrive();
		await tick();
	}
}
