import { type CouldNot, failureReport, showFailure } from "../error-report.js";
import { showToast } from "../toast.svelte.js";
import { finishBeforeUpdate, type Preference } from "./preferences.js";

type Edit<T> = (current: T) => T;

/** A change the user makes first is replayed over the saved value once it
 *  arrives, since a late read would otherwise undo it, and a read that fails
 *  leaves the value as it was. */
export class LoadedPreference<T> {
	#value: T;
	/** Null once the saved value was read. */
	#unreadEdits: Edit<T>[] | null = [];
	#reading: Promise<boolean> | null = null;
	#settled = $state(false);

	constructor(
		private readonly preference: Preference<T>,
		private readonly nameInMessages: string,
	) {
		this.#value = $state.raw(preference.defaultValue);
	}

	get value(): T {
		return this.#value;
	}

	/** True as well when the first read ended without the saved value. */
	get settled(): boolean {
		return this.#settled;
	}

	/** Answers whether the saved value has been read. */
	load(): Promise<boolean> {
		this.#reading = this.#reading
			? this.#reading.then((read) => read || this.#take())
			: this.#take();

		return this.#reading;
	}

	changeWithoutSaving(edit: Edit<T>): void {
		this.#value = edit(this.#value);
		this.#unreadEdits?.push(edit);
	}

	takeBack(previous: T): void {
		this.#value = previous;
		if (this.#unreadEdits) this.#unreadEdits = [];
	}

	choose(next: T): void {
		this.changeWithoutSaving(() => next);
		void this.save();
	}

	/** Waits for the saved value, reading it again when the last read failed,
	 *  because the value is saved whole and a save made without it would erase
	 *  the parts the user did not change. */
	save(): Promise<void> {
		return finishBeforeUpdate(this.#write());
	}

	async #write(): Promise<void> {
		const read = await this.load();
		if (!read) {
			showToast(this.#unsaved, "error");
			return;
		}

		await this.preference
			.save(this.#value)
			.catch((error) =>
				showFailure(failureReport(this.#unsaved, error), error),
			);
	}

	async #take(): Promise<boolean> {
		const read = await this.#readSaved();
		this.#settled = true;

		return read;
	}

	async #readSaved(): Promise<boolean> {
		let saved: T;
		try {
			saved = await this.preference.read();
		} catch (error) {
			showFailure(
				failureReport(`Could not load ${this.nameInMessages}`, error),
				error,
			);
			return false;
		}

		if (this.#unreadEdits) {
			this.#value = this.#unreadEdits.reduce(
				(value, edit) => edit(value),
				saved,
			);
			this.#unreadEdits = null;
		}

		return true;
	}

	get #unsaved(): CouldNot {
		return `Could not save ${this.nameInMessages}`;
	}
}
