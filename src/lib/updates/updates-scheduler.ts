import type { OwnedTimer } from "../owned-timer.js";
import type { Scheduler } from "../scheduler.js";

const MINUTE = 60_000;
const FIRST_CHECK_DELAY = MINUTE / 4;
const REGULAR_INTERVAL = 4 * 60 * MINUTE;
const RETRY_BUDGET = 3;
const FIRST_RETRY_DELAY = MINUTE;
const LONGEST_RETRY_DELAY = 15 * MINUTE;
const RETRY_JITTER = 0.2;

interface UpdateChecks {
	readonly timer: OwnedTimer;
	readonly clock: Pick<Scheduler, "currentTimeMs">;
	readonly random: () => number;
	readonly check: () => Promise<void>;
}

export class UpdateCheckScheduler {
	#enabled = false;
	#pausedAt: number | null = null;
	#regularAt = 0;
	#retryAt: number | null = null;
	#retries = 0;
	#running = false;
	#epoch = 0;

	constructor(private readonly checks: UpdateChecks) {}

	update({
		enabled,
		paused,
	}: {
		readonly enabled: boolean;
		readonly paused: boolean;
	}): void {
		if (enabled !== this.#enabled) this.#startOver({ enabled });

		if (paused) this.#pausedAt ??= this.#now();
		else this.#resume();

		this.#arm();
	}

	reset(): void {
		this.#epoch += 1;
		this.#retries = 0;
		this.#retryAt = null;
		this.#regularAt = (this.#pausedAt ?? this.#now()) + REGULAR_INTERVAL;
		this.#arm();
	}

	#startOver({ enabled }: { readonly enabled: boolean }): void {
		this.#enabled = enabled;
		this.#epoch += 1;
		this.#retries = 0;
		this.#retryAt = null;
		this.#regularAt = this.#now() + FIRST_CHECK_DELAY;
		this.#pausedAt = null;
	}

	#resume(): void {
		if (this.#pausedAt === null) return;

		const elapsed = this.#now() - this.#pausedAt;
		this.#regularAt += elapsed;
		if (this.#retryAt !== null) this.#retryAt += elapsed;
		this.#pausedAt = null;
	}

	#now(): number {
		return this.checks.clock.currentTimeMs();
	}

	#arm(): void {
		this.checks.timer.cancel();
		if (!this.#enabled || this.#pausedAt !== null || this.#running) return;

		const next = Math.min(
			this.#regularAt,
			this.#retryAt ?? Number.POSITIVE_INFINITY,
		);
		this.checks.timer.arm(
			() => void this.#run(),
			Math.max(0, next - this.#now()),
		);
	}

	async #run(): Promise<void> {
		const epoch = this.#epoch;
		if (this.#regularAt <= this.#now()) {
			this.#regularAt = this.#now() + REGULAR_INTERVAL;
		}

		this.#retryAt = null;
		this.#running = true;

		try {
			await this.checks.check();
			if (epoch === this.#epoch) this.#retries = 0;
		} catch {
			if (epoch === this.#epoch && this.#retries < RETRY_BUDGET) {
				this.#retryAt = (this.#pausedAt ?? this.#now()) + this.#retryDelay();
				this.#retries += 1;
			}
		} finally {
			this.#running = false;
			this.#arm();
		}
	}

	#retryDelay(): number {
		const delay = Math.min(
			LONGEST_RETRY_DELAY,
			FIRST_RETRY_DELAY * 2 ** this.#retries,
		);
		const jitter = (2 * this.checks.random() - 1) * RETRY_JITTER;

		return Math.round(delay * (1 + jitter));
	}
}
