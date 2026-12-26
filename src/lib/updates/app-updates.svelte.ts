import { openUrl } from "@tauri-apps/plugin-opener";
import { onDestroy, onMount, untrack } from "svelte";
import { onAppEvent } from "../app-event.js";
import type {
	UpdatePermit,
	UpdatePhase,
	UpdateStatus,
} from "../command-replies.js";
import { errorMessage } from "../error-report.js";
import { invokesSettled } from "../invoke.js";
import { createOwnedTimer } from "../owned-timer.js";
import { getScheduler } from "../scheduler.js";
import { setUpdateFrozen } from "../update-freeze.js";
import { releaseUrl, updates } from "./updates.js";
import { UpdatePreparation } from "./updates-lifecycle.js";
import { UpdateCheckScheduler } from "./updates-scheduler.js";

interface UpdatesView {
	readonly random: () => number;
	startupReady(): boolean;
}

type StartupStep = "status" | "readiness";

const STARTUP = {
	status: { run: updates.status, failure: "Could not read update status." },
	readiness: {
		run: updates.ready,
		failure: "Could not verify startup after the update.",
	},
};

const NEEDS_THE_USER: readonly UpdatePhase[] = [
	"available",
	"downloading",
	"ready",
	"recovery",
];
const HOLDS_CHECKS: readonly UpdatePhase[] = [
	"downloading",
	"ready",
	"preparing",
	"installing",
	"recovery",
];
const AT_REST: readonly UpdatePhase[] = [
	"manual",
	"idle",
	"available",
	"ready",
];
const INPUT_EVENTS = [
	"keydown",
	"beforeinput",
	"input",
	"click",
	"pointerdown",
];

export class AppUpdates {
	readonly preparation: UpdatePreparation;
	open = $state(false);
	readonly #checks: UpdateCheckScheduler;
	#status = $state.raw<UpdateStatus | null>(null);
	#busy = $state(false);
	#frozen = $state(false);
	#waiting = $state(false);
	#confirming = $state<string | null>(null);
	#error = $state<string | null>(null);
	#failedStep = $state<StartupStep | null>(null);

	constructor(view: UpdatesView) {
		const clock = getScheduler();
		this.#checks = new UpdateCheckScheduler({
			timer: createOwnedTimer({ background: true }),
			clock,
			random: view.random,
			check: () => this.#checkQuietly(),
		});
		this.preparation = new UpdatePreparation({
			prepare: updates.prepare,
			drained: updates.drained,
			install: updates.install,
			abort: (permit) => this.#abort(permit),
			freeze: (frozen) => this.#freeze(frozen),
			settle: () => invokesSettled(clock),
			waiting: (waiting) => {
				this.#waiting = waiting;
			},
		});

		onAppEvent("updates-changed", (status) => this.#accept(status));
		onAppEvent("updates-open", () => this.#openFromMenu());
		onMount(() => void this.#start("status"));
		$effect(() => {
			this.#checks.update({
				enabled: this.#status !== null,
				paused: this.#frozen || this.#busy || this.#isIn(HOLDS_CHECKS),
			});
		});
		let verified = false;
		$effect(() => {
			if (verified || !this.#status || !view.startupReady()) return;

			verified = true;
			untrack(() => void this.#verifyStartup());
		});
		$effect(() => this.#refuseInputWhileFrozen());
		onDestroy(() => {
			this.#checks.update({ enabled: false, paused: false });
			setUpdateFrozen(false);
		});
	}

	get status(): UpdateStatus | null {
		return this.#status;
	}

	get busy(): boolean {
		return this.#busy;
	}

	get frozen(): boolean {
		return this.#frozen;
	}

	get waiting(): boolean {
		return this.#waiting;
	}

	get confirming(): string | null {
		return this.#confirming;
	}

	get error(): string | null {
		return this.#error;
	}

	get failedStep(): StartupStep | null {
		return this.#failedStep;
	}

	get shown(): boolean {
		return this.open || this.#frozen || this.#isIn(NEEDS_THE_USER);
	}

	check(): void {
		void this.#run(updates.check);
	}

	download(version: string): void {
		void this.#run(async () => {
			if (this.#status?.eligible) {
				return updates.download(version);
			}

			await openUrl(releaseUrl(version));

			return undefined;
		});
	}

	cancelDownload(): void {
		void updates
			.cancel()
			.then((status) => this.#accept(status))
			.catch((error) => {
				this.#error = errorMessage(error, "Download cancellation failed.");
			});
	}

	retryFailedStep(): void {
		const step = this.#failedStep;
		if (!step) return;

		void this.#run(async () => {
			const status = await STARTUP[step].run();
			this.#failedStep = null;
			return status;
		});
	}

	askToRestart(version: string): void {
		this.#confirming = version;
		this.open = true;
	}

	dismissRestart(): void {
		this.#confirming = null;
	}

	confirmRestart(version: string): void {
		if (
			version !== this.#confirming ||
			this.#status?.phase !== "ready" ||
			this.#status.version !== version
		) {
			return;
		}

		this.#confirming = null;
		this.open = true;
		void this.#run(async () => {
			await this.preparation.install(version);
			return undefined;
		});
	}

	report(error: string): void {
		this.#error = error;
		this.open = true;
	}

	#isIn(phases: readonly UpdatePhase[]): boolean {
		return this.#status !== null && phases.includes(this.#status.phase);
	}

	#accept(status: UpdateStatus): void {
		this.#status = status;
		if (status.phase !== "ready" || status.version !== this.#confirming) {
			this.#confirming = null;
		}
		if (status.phase === "recovery") this.open = true;
	}

	async #start(step: StartupStep): Promise<void> {
		try {
			const status = await STARTUP[step].run();
			this.#accept(status);
		} catch (error) {
			this.#failedStep = step;
			this.report(errorMessage(error, STARTUP[step].failure));
		}
	}

	async #verifyStartup(): Promise<void> {
		const before = this.#status?.message;
		await this.#start("readiness");

		const message = this.#status?.message;
		if (message && message !== before) this.open = true;
	}

	#openFromMenu(): void {
		this.open = true;
		void this.#run(async () => {
			const status = await updates.status();
			return AT_REST.includes(status.phase) ? updates.check() : status;
		});
	}

	async #run(action: () => Promise<UpdateStatus | undefined>): Promise<void> {
		if (this.#busy) return;

		this.#checks.reset();
		try {
			const status = await this.#hold(action);
			if (status?.message) this.open = true;
		} catch {
			this.open = true;
		}
	}

	async #checkQuietly(): Promise<void> {
		if (this.#busy) return;

		await this.#hold(updates.check);
	}

	async #hold(
		action: () => Promise<UpdateStatus | undefined>,
	): Promise<UpdateStatus | undefined> {
		this.#busy = true;
		this.#error = null;
		try {
			const status = await action();
			if (status) this.#accept(status);

			return status;
		} catch (error) {
			this.#error = errorMessage(
				error,
				"The update could not complete. Try again.",
			);
			throw error;
		} finally {
			this.#busy = false;
		}
	}

	#freeze(frozen: boolean): void {
		this.#frozen = frozen;
		setUpdateFrozen(frozen);
		if (frozen) {
			this.open = true;
			return;
		}

		void updates.resume().catch(() => {
			this.#error =
				"Could not refresh repositories after preparing the update. Refresh before continuing.";
		});
	}

	async #abort(permit: UpdatePermit): Promise<void> {
		try {
			this.#status = await updates.abort(permit);
		} catch (error) {
			this.#status = await updates.status();
			if (!this.#isIn(AT_REST)) throw error;
		}
	}

	#refuseInputWhileFrozen(): () => void {
		const refuse = (event: Event) => {
			const inPanel =
				event.target instanceof Element &&
				event.target.closest("[data-update-panel]");
			if (!this.#frozen || inPanel) return;

			event.preventDefault();
			event.stopImmediatePropagation();
		};
		for (const event of INPUT_EVENTS) {
			window.addEventListener(event, refuse, true);
		}

		return () => {
			for (const event of INPUT_EVENTS) {
				window.removeEventListener(event, refuse, true);
			}
		};
	}
}
