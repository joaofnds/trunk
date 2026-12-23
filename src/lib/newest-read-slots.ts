const SLOTS = 2;

/** Lets a new read overtake a slow one. Once both slots are busy only the newest
 *  arrival waits, since only the last answer is shown. */
export class NewestReadSlots {
	#busy = 0;
	#admitWaiting: ((admitted: boolean) => void) | null = null;

	tryEnter(): boolean {
		if (this.#busy === SLOTS) return false;

		this.#busy += 1;
		return true;
	}

	/** Settles false when a newer arrival takes the place in line. */
	waitForTurn(): Promise<boolean> {
		this.turnAwayWaiting();

		return new Promise((resolve) => {
			this.#admitWaiting = resolve;
		});
	}

	turnAwayWaiting(): void {
		this.#admitWaiting?.(false);
		this.#admitWaiting = null;
	}

	/** Hands the slot straight to whoever waits for one. */
	leave(): void {
		if (this.#admitWaiting === null) {
			this.#busy -= 1;
			return;
		}

		this.#admitWaiting(true);
		this.#admitWaiting = null;
	}
}
