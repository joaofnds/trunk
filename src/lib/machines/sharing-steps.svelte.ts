import type { SharingState } from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import { type SharingStep, sharing, type Trouble } from "./sharing.js";

interface StepOutcome {
	readonly state: SharingState;
	readonly left: readonly string[];
}

const NO_CAUSE = "No reason was given.";

/** How sharing stands on this Mac, and the one step at a time that changes it. */
export class SharingSteps {
	#current: SharingState | null = $state.raw(null);
	#underway: SharingStep | null = $state(null);
	#trouble: Trouble | null = $state.raw(null);
	#started = 0;

	get current(): SharingState | null {
		return this.#current;
	}

	get underway(): SharingStep | null {
		return this.#underway;
	}

	get trouble(): Trouble | null {
		return this.#trouble;
	}

	async take(step: SharingStep): Promise<void> {
		this.#started += 1;
		this.#underway = step;
		this.#trouble = null;

		try {
			const done = await outcomeOf(step);
			this.#current = done.state;
			this.#trouble = done.left.length > 0 ? { step, causes: done.left } : null;
		} catch (error) {
			this.#trouble = troubleWith(step, error);
			if (step !== "read") {
				this.#current = await sharing.state().catch(() => this.#current);
			}
		} finally {
			this.#underway = null;
		}
	}

	/** Read how sharing stands again, unless a step runs or starts meanwhile, whose
	 *  own answer is the newer. A read that succeeds says how sharing stands now, so
	 *  it replaces any failure shown; one that fails says the read failed. */
	async reread(): Promise<void> {
		if (this.#underway !== null) return;

		const before = this.#started;
		try {
			const latest = await sharing.state();
			if (before !== this.#started) return;

			this.#current = latest;
			this.#trouble = null;
		} catch (error) {
			if (before === this.#started) this.#trouble = troubleWith("read", error);
		}
	}
}

async function outcomeOf(step: SharingStep): Promise<StepOutcome> {
	switch (step) {
		case "read":
			return { state: await sharing.state(), left: [] };
		case "turn-on":
			return { state: await sharing.turnOn(), left: [] };
		case "turn-off":
			return sharing.turnOff();
		case "open-login-items":
			await sharing.openLoginItems();

			return { state: await sharing.state(), left: [] };
	}
}

function troubleWith(step: SharingStep, error: unknown): Trouble {
	return { step, causes: [errorMessage(error, NO_CAUSE)] };
}
