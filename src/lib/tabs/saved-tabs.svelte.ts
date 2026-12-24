import { errorMessage } from "../error-report.js";
import {
	flushPreferencesForUpdate,
	preferenceGeneration,
} from "../settings/preferences.js";
import { savedMachineGrouping } from "../settings/shared-settings.js";
import { showToast } from "../toast.svelte.js";
import type { UpdateCapture } from "../updates/updates-lifecycle.js";
import { type RestoredTabs, restoredTabs } from "./restored-tabs.js";
import {
	openTabSession,
	type TabSession,
	type TabSnapshot,
} from "./tab-session.js";

/** The window's tabs as they are kept between runs. Nothing is saved until the
 *  tabs of the last run are back, so that a save never replaces them unread. */
export class SavedTabs {
	#session: TabSession | undefined;
	#restored = $state(false);
	#restoreError = $state<string | null>(null);
	#disposed = false;

	constructor(
		private readonly snapshot: () => TabSnapshot,
		private readonly newGroupId: () => string,
	) {}

	/** Whether the tabs of the last run are back. */
	get restored(): boolean {
		return this.#restored;
	}

	get restoreError(): string | null {
		return this.#restoreError;
	}

	/** Reads the tabs of the last run and hands them to `putBack`. Returns whether
	 *  they are back. */
	async restore(putBack: (saved: RestoredTabs) => void): Promise<boolean> {
		this.#restoreError = null;
		try {
			const [session, grouping] = await Promise.all([
				openTabSession(),
				savedMachineGrouping.read(),
			]);
			if (this.#disposed) return false;

			this.#session = session;
			putBack(restoredTabs(session, grouping, this.newGroupId));
			this.#restored = true;

			return true;
		} catch (error) {
			if (!this.#disposed) {
				this.#restoreError = errorMessage(error, "Unknown error");
			}

			return false;
		}
	}

	/** Sends the tabs to be saved at once, so that a choice made just before the
	 *  app quits is already on its way. */
	save(): void {
		const saving = this.#session?.save(this.snapshot());
		void saving?.catch((error) => {
			if (this.#disposed) return;

			showToast(
				`Could not save tabs: ${errorMessage(error, "unknown error")}`,
				"error",
			);
		});
	}

	/** What a restart into an update has to save of the tabs. */
	captureForUpdate(): UpdateCapture {
		const snapshot = this.snapshot();
		const session = this.#session;

		return {
			generation: JSON.stringify([snapshot, preferenceGeneration()]),
			blocker:
				session && this.#restored
					? null
					: "Wait for your tabs to finish opening before restarting.",
			flush: async (permit) => {
				await flushPreferencesForUpdate(permit);
				await session?.saveForUpdate(snapshot, permit);
			},
		};
	}

	dispose(): void {
		this.#disposed = true;
	}
}
