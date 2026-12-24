import type { Scheduler } from "../scheduler.js";

const MAX_TIMER_DELAY_MS = 2_147_483_647;

interface OpenRepositories {
	readonly paths: readonly string[];
	readonly activePath: string | null;
	readonly focused: boolean;
	readonly manualBusy: boolean;
}

/** One completion-based queue for every open repository. The backend additionally
 *  owns the execution permit; this queue controls cadence and tab fairness. */
export class AutofetchScheduler {
	private readonly dueAt = new Map<string, number>();
	private interval = 0;
	private timer: number | undefined;
	private running = false;
	/** The repository being fetched, until it closes: one opened again meanwhile
	 *  is due on its own. */
	private fetching: string | null = null;
	private disposed = false;
	private activePath: string | null = null;
	private focused = false;
	private manualBusy = false;

	constructor(
		private readonly scheduler: Scheduler,
		private readonly fetch: (path: string, intervalMs: number) => Promise<void>,
	) {}

	setInterval(interval: number): void {
		if (interval === this.interval) return;

		this.interval = interval;
		const started = this.scheduler.currentTimeMs();
		let index = 0;
		for (const path of this.dueAt.keys()) {
			index += 1;
			this.dueAt.set(path, started + (index * interval) / this.dueAt.size);
		}

		this.arm();
	}

	update(repositories: OpenRepositories): void {
		const paths = new Set(repositories.paths);
		for (const path of this.dueAt.keys()) {
			if (!paths.has(path)) this.close(path);
		}
		const added = Array.from(paths).filter((path) => !this.dueAt.has(path));
		const started = this.scheduler.currentTimeMs();
		for (const [index, path] of added.entries()) {
			this.dueAt.set(
				path,
				started + ((index + 1) * this.interval) / added.length,
			);
		}
		this.activePath = repositories.activePath;
		this.focused = repositories.focused;
		this.manualBusy = repositories.manualBusy;
		this.arm();
	}

	/** A successful manual all-remotes fetch already performed this check. */
	checked(path: string): void {
		if (this.dueAt.has(path)) this.waitAnInterval(path);
		this.arm();
	}

	dispose(): void {
		this.disposed = true;
		this.dueAt.clear();
		this.fetching = null;
		this.disarm();
	}

	private close(path: string): void {
		this.dueAt.delete(path);
		if (this.fetching === path) this.fetching = null;
	}

	private waitAnInterval(path: string): void {
		this.dueAt.set(path, this.scheduler.currentTimeMs() + this.interval);
	}

	private disarm(): void {
		if (this.timer !== undefined) this.scheduler.clearTimeout(this.timer);
		this.timer = undefined;
	}

	private arm(): void {
		this.disarm();
		if (
			this.disposed ||
			this.running ||
			!this.focused ||
			this.manualBusy ||
			this.interval <= 0 ||
			this.dueAt.size === 0
		) {
			return;
		}
		const due = Math.min(...this.dueAt.values());
		this.timer = this.scheduler.setTimeout(
			() => {
				this.timer = undefined;
				void this.run();
			},
			Math.min(
				MAX_TIMER_DELAY_MS,
				Math.max(0, due - this.scheduler.currentTimeMs()),
			),
		);
	}

	private async run(): Promise<void> {
		if (this.disposed || this.running || !this.focused || this.manualBusy) {
			return;
		}
		const now = this.scheduler.currentTimeMs();
		const overdue = Array.from(this.dueAt)
			.filter(([, due]) => due <= now)
			.sort(([, left], [, right]) => left - right);
		const oldest = overdue[0];
		if (!oldest) {
			this.arm();
			return;
		}
		// The active tab may go first for one interval. An older overdue tab then
		// wins, so repeated activation cannot indefinitely postpone its check.
		const preferred =
			now - oldest[1] < this.interval
				? overdue.find(([tab]) => tab === this.activePath)
				: undefined;
		const path = (preferred ?? oldest)[0];
		this.running = true;
		this.fetching = path;
		try {
			await this.fetch(path, this.interval);
		} catch {
			// The adapter records errors quietly. IPC failure still releases the queue.
		} finally {
			if (this.fetching === path) this.waitAnInterval(path);
			this.fetching = null;
			this.running = false;
			this.arm();
		}
	}
}
