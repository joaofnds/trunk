import { flushSync } from "svelte";
import { onTestFinished } from "vitest";
import type { MinuteClock } from "../../lib/minute-clock.svelte.js";

/** A label that draws the minute a clock says, until the test takes it away. */
export class MinuteLabel {
	#text = 0;
	readonly takeAway: () => void;

	constructor(clock: MinuteClock) {
		this.takeAway = $effect.root(() => {
			$effect(() => {
				this.#text = clock.minute;
			});
		});
		onTestFinished(this.takeAway);
		flushSync();
	}

	get text(): number {
		flushSync();
		return this.#text;
	}
}
