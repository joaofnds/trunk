import { getContext, setContext } from "svelte";
import { createSubscriber } from "svelte/reactivity";
import { getScheduler, type Scheduler } from "./scheduler.js";

const MS_PER_MINUTE = 60_000;
const EARLY_FIRE_MARGIN_MS = 20;

export const MINUTE_CLOCK = Symbol("minute-clock");

/** The minute it is now, counted from 1970. One timer serves every label that
 *  reads it, and none runs while no label does. */
export class MinuteClock {
	#minute = $state(0);
	#timer: number | undefined;
	readonly #follow = createSubscriber(() => {
		this.#tick();
		return () => this.#stop();
	});

	constructor(private readonly scheduler: Scheduler) {
		this.#minute = minuteAt(scheduler.wallTimeMs());
	}

	/** Reactive only when read from markup or a `$derived`. Elsewhere it silently
	 *  returns a frozen value. */
	get minute(): number {
		this.#follow();
		return this.#minute;
	}

	#tick(): void {
		const now = this.scheduler.wallTimeMs();
		this.#minute = minuteAt(now);
		this.#timer = this.scheduler.setTimeout(
			() => this.#tick(),
			MS_PER_MINUTE - (now % MS_PER_MINUTE) + EARLY_FIRE_MARGIN_MS,
			{ background: true },
		);
	}

	#stop(): void {
		if (this.#timer !== undefined) this.scheduler.clearTimeout(this.#timer);
		this.#timer = undefined;
	}
}

export function provideMinuteClock(): void {
	setContext(MINUTE_CLOCK, new MinuteClock(getScheduler()));
}

export function getMinuteClock(): MinuteClock {
	const clock = getContext<MinuteClock | undefined>(MINUTE_CLOCK);
	if (!clock) throw new Error("Nothing handed this component a minute clock.");

	return clock;
}

function minuteAt(timeMs: number): number {
	return Math.floor(timeMs / MS_PER_MINUTE);
}
