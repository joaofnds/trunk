import type { Scheduler, TimerOptions } from "../../../src/lib/scheduler.js";

const FRAME_MS = 16;

interface Armed {
	readonly handle: number;
	readonly at: number;
	readonly callback: () => void;
	readonly background: boolean;
}

export class FakeScheduler implements Scheduler {
	#armed: Armed[] = [];
	#nextHandle = 1;
	#currentTime = 0;

	constructor(private startedAt = Date.UTC(2026, 6, 28, 10, 28)) {}

	get time(): number {
		return this.#currentTime;
	}

	currentTimeMs(): number {
		return this.#currentTime;
	}

	wallTimeMs(): number {
		return this.startedAt + this.#currentTime;
	}

	sleep(elapsedMs: number): void {
		this.startedAt += elapsedMs;
	}

	stall(elapsedMs: number): void {
		this.#currentTime += elapsedMs;
	}

	get pending(): number {
		return this.#armed.length;
	}

	get pendingForeground(): number {
		return this.#armed.filter((timer) => !timer.background).length;
	}

	describe(): string {
		const deadlines = this.#armed
			.filter((timer) => !timer.background)
			.map((timer) => timer.at)
			.sort((left, right) => left - right);

		return `application clock at ${this.#currentTime}ms, timers due at [${deadlines.join(", ")}]`;
	}

	setTimeout(
		callback: () => void,
		delayMs: number,
		options?: TimerOptions,
	): number {
		const handle = this.#nextHandle++;
		this.#armed.push({
			handle,
			at: this.#currentTime + delayMs,
			callback,
			background: options?.background ?? false,
		});

		return handle;
	}

	clearTimeout(handle: number): void {
		this.#armed = this.#armed.filter((timer) => timer.handle !== handle);
	}

	requestFrame(callback: (timeMs: number) => void): number {
		return this.setTimeout(() => callback(this.#currentTime), FRAME_MS);
	}

	cancelFrame(handle: number): void {
		this.clearTimeout(handle);
	}

	drawFrame(): void {
		this.advanceBy(FRAME_MS);
	}

	/** Fires everything armed right now in deadline order. A callback that arms
	 *  another timer leaves it for the next flush. */
	flush(): void {
		const firing = this.#armed;
		this.#armed = [];

		for (const timer of firing.sort((a, b) => a.at - b.at)) {
			this.#currentTime = Math.max(this.#currentTime, timer.at);
			timer.callback();
		}
	}

	flushForeground(): void {
		const deadlines = this.#armed
			.filter((timer) => !timer.background)
			.map((timer) => timer.at);
		const horizon = Math.max(this.#currentTime, ...deadlines);
		this.advanceForegroundBy(horizon - this.#currentTime);
	}

	advanceForegroundBy(elapsedMs: number): void {
		this.#fireUntil(
			this.#currentTime + elapsedMs,
			(timer) => !timer.background,
		);
	}

	advanceBy(elapsedMs: number): void {
		this.#fireUntil(this.#currentTime + elapsedMs, () => true);
	}

	#fireUntil(until: number, fires: (timer: Armed) => boolean): void {
		for (;;) {
			const next = this.#armed
				.filter((timer) => timer.at <= until && fires(timer))
				.sort((left, right) => left.at - right.at)[0];
			if (!next) break;

			this.#currentTime = Math.max(this.#currentTime, next.at);
			this.#armed = this.#armed.filter((timer) => timer.handle !== next.handle);
			next.callback();
		}
		this.#currentTime = until;
	}
}
