interface Scheduler {
	setTimeout(callback: () => void, delayMs: number): number;
	clearTimeout(handle: number): void;
	wallTimeMs(): number;
}

export class Reminder {
	private timer: number | null = null;

	constructor(private readonly scheduler: Scheduler) {}

	arm(remind: () => void): void {
		this.timer = this.scheduler.setTimeout(remind, 100);
	}

	disarm(): void {
		if (this.timer !== null) this.scheduler.clearTimeout(this.timer);
	}

	today(): Date {
		return new Date(this.scheduler.wallTimeMs());
	}

	setInterval(timer: number): void {
		this.timer = timer;
	}
}
