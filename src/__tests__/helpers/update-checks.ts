import { setImmediate } from "node:timers/promises";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import type { OwnedTimer } from "../../lib/owned-timer.js";
import { UpdateCheckScheduler } from "../../lib/updates/updates-scheduler.js";

interface Setup {
	readonly random?: number;
	/** What a check does in place of failing until `succeed`. */
	readonly check?: () => Promise<void>;
}

/** The checks for an update a window starts on its own, on a clock the test
 *  moves. Each one fails until `succeed`. */
export class UpdateChecks {
	readonly clock = new FakeScheduler();
	/** When each check started. */
	readonly startedAt: number[] = [];
	private readonly scheduler: UpdateCheckScheduler;
	private failing = true;

	constructor({ random = 0.5, check = () => this.answer() }: Setup = {}) {
		this.scheduler = new UpdateCheckScheduler({
			timer: this.timer(),
			clock: this.clock,
			random: () => random,
			check: () => {
				this.startedAt.push(this.clock.time);
				return check();
			},
		});
	}

	start(): void {
		this.scheduler.update({ enabled: true, paused: false });
	}

	pause(): void {
		this.scheduler.update({ enabled: true, paused: true });
	}

	stop(): void {
		this.scheduler.update({ enabled: false, paused: false });
	}

	reset(): void {
		this.scheduler.reset();
	}

	succeed(): void {
		this.failing = false;
	}

	async advance(ms: number): Promise<void> {
		this.clock.advanceBy(ms);
		await setImmediate();
	}

	private async answer(): Promise<void> {
		if (this.failing) throw new Error("offline");
	}

	private timer(): OwnedTimer {
		const { clock } = this;
		let handle: number | undefined;

		return {
			arm(callback, delayMs) {
				this.cancel();
				handle = clock.setTimeout(callback, delayMs);
			},
			cancel() {
				if (handle !== undefined) clock.clearTimeout(handle);
				handle = undefined;
			},
		};
	}
}
