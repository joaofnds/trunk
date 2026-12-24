import type { Scheduler } from "../scheduler.js";

const FIRST_WAIT_MS = 1000;
export const LONGEST_WAIT_MS = 5000;
const STAYED_CONNECTED_MS = 30_000;

/** The wait before each next try at a lost machine. It starts at a second again
 *  only once the machine has stayed connected for thirty seconds, so one whose
 *  server ends as soon as it is reached is not tried every second for as long as
 *  the window is open. */
export class ReconnectWait {
	#waitMs = FIRST_WAIT_MS;
	#timer: number | null = null;
	#connectedAtMs: number | null = null;

	constructor(
		private readonly scheduler: Scheduler,
		private readonly onover: () => void,
	) {}

	/** Leaves a wait already under way as it is. */
	start(): void {
		if (this.#stayedConnected()) this.#waitMs = FIRST_WAIT_MS;
		this.#connectedAtMs = null;
		if (this.#timer !== null) return;

		this.#timer = this.scheduler.setTimeout(
			() => {
				this.#timer = null;
				this.onover();
			},
			this.#waitMs,
			{ background: true },
		);
		this.#waitMs = Math.min(this.#waitMs * 2, LONGEST_WAIT_MS);
	}

	cancel(): void {
		if (this.#timer === null) return;

		this.scheduler.clearTimeout(this.#timer);
		this.#timer = null;
	}

	connected(): void {
		this.cancel();
		this.#connectedAtMs = this.scheduler.currentTimeMs();
	}

	#stayedConnected(): boolean {
		if (this.#connectedAtMs === null) return false;

		const connectedForMs = this.scheduler.currentTimeMs() - this.#connectedAtMs;

		return connectedForMs >= STAYED_CONNECTED_MS;
	}
}
