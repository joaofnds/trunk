import { openUrl } from "@tauri-apps/plugin-opener";
import { onDestroy, onMount, untrack } from "svelte";
import { onAppEvent } from "../app-event.js";
import type {
	UpdatePermit,
	UpdatePhase,
	UpdateStatus,
} from "../command-replies.js";
import { type CouldNot, errorMessage, failureReport } from "../error-report.js";
import { invokesSettled } from "../invoke.js";
import { createOwnedTimer } from "../owned-timer.js";
import { getScheduler } from "../scheduler.js";
import { setUpdateFrozen } from "../update-freeze.js";
import { refuseInputWhile } from "./refused-input.js";
import { releaseUrl, updates } from "./updates.js";
import { UpdatePreparation } from "./updates-lifecycle.js";
import { UpdateCheckScheduler } from "./updates-scheduler.js";

interface UpdatesView {
	readonly random: () => number;
	startupReady(): boolean;
}

type StartupStep = "status" | "readiness";

interface StartupRead {
	readonly run: () => Promise<UpdateStatus>;
	readonly failure: CouldNot;
}

const STARTUP: Record<StartupStep, StartupRead> = {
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

export class AppUpdates {
	readonly preparation: UpdatePreparation;
	open = $state(false);
	readonly #checks: UpdateCheckScheduler;
	#status = $state.raw<UpdateStatus | null>(null);
	#busy = $state(false);
	#frozen = $state(false);
	#waiting = $state(false);
	#versionToConfirm = $state<string | null>(null);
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
			freeze: () => this.#freeze(),
			unfreeze: () => this.#unfreeze(),
			settle: () => invokesSettled(clock),
			setWaiting: (waiting) => {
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
		$effect(() => refuseInputWhile(() => this.#frozen));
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
		return this.#versionToConfirm;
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
				this.#error = errorMessage(error, "Could not cancel the download.");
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
		this.#versionToConfirm = version;
		this.open = true;
	}

	dismissRestart(): void {
		this.#versionToConfirm = null;
	}

	confirmRestart(version: string): void {
		if (
			version !== this.#versionToConfirm ||
			this.#status?.phase !== "ready" ||
			this.#status.version !== version
		) {
			return;
		}

		this.#versionToConfirm = null;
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
		if (status.phase !== "ready" || status.version !== this.#versionToConfirm) {
			this.#versionToConfirm = null;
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
				"Could not finish the update. Try again.",
			);
			throw error;
		} finally {
			this.#busy = false;
		}
	}

	#freeze(): void {
		this.#frozen = true;
		setUpdateFrozen(true);
		this.open = true;
	}

	#unfreeze(): void {
		this.#frozen = false;
		setUpdateFrozen(false);

		void updates.resume().catch((error) => {
			this.#error = failureReport(
				"Could not refresh repositories after preparing the update, so refresh before continuing",
				error,
			);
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
}
