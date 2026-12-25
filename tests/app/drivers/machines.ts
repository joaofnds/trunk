import type { HostClient } from "../harness/host-client.js";
import { waitFor } from "../harness/wait.js";
import type { AppClock } from "./app-clock.js";
import type { ConnectionBandDriver, NotConnected } from "./connection-band.js";

interface MachinesParts {
	readonly host: HostClient;
	readonly repoPath: string;
	readonly band: ConnectionBandDriver;
	readonly clock: AppClock;
}

export class MachinesDriver {
	private readonly host: HostClient;
	private readonly repoPath: string;
	private readonly band: ConnectionBandDriver;
	private readonly clock: AppClock;

	constructor({ host, repoPath, band, clock }: MachinesParts) {
		this.host = host;
		this.repoPath = repoPath;
		this.band = band;
		this.clock = clock;
	}

	listRecent(paths: readonly string[]): void {
		this.host.otherMachines.listRecent(paths);
	}

	addWorktree(below: string): void {
		this.host.otherMachines.addWorktree(this.repoPath, below);
	}

	servers(): number[] {
		return this.host.otherMachines.servers();
	}

	endServers(): Promise<void> {
		return this.host.otherMachines.endServers();
	}

	leftRunning(): Promise<string[]> {
		return this.host.otherMachines.leftRunning();
	}

	deltaStopsAnswering(): Promise<void> {
		return this.host.otherMachines.stopAnswering("delta");
	}

	deltaGoesSilent(): Promise<void> {
		return this.goesSilent("delta");
	}

	goesSilent(machine: string): Promise<void> {
		return this.host.otherMachines.hang(machine);
	}

	deltaGoesQuiet(): void {
		this.host.otherMachines.quiet("delta");
	}

	deltaNeverConnects(): Promise<void> {
		return this.host.otherMachines.neverConnect("delta");
	}

	async deltaFallsBehind(): Promise<void> {
		await this.host.otherMachines.holdUntilAnswering("delta");
		await waitFor("a try at connecting to delta held", () =>
			this.host.otherMachines.holding() > 0 ? true : null,
		);

		await this.graceRunsOut();
	}

	deltaAnswersAgain(): void {
		this.host.otherMachines.answerAgain("delta");
	}

	async loseDelta(): Promise<NotConnected> {
		await this.deltaStopsAnswering();

		return this.clock.elapseUntil("what the tab says of delta", () =>
			this.band.notConnected(),
		);
	}

	async loseDeltaToSilence(): Promise<NotConnected> {
		await this.deltaGoesSilent();
		await this.connectingTakesTooLong();

		return this.band.saysWhyNotConnected();
	}

	async linkSilenceRunsOut(): Promise<void> {
		const cut = await this.host.linkSilenceRunsOut();
		if (cut === 0) {
			throw new Error("the silence of a link passed and no link was made");
		}
	}

	async connectionWaits(): Promise<void> {
		await waitFor("a connection that never answers", () =>
			this.connectionsLeftWaiting().length > 0 ? true : null,
		);
	}

	/** Waits for a try at connecting that no machine answers and has it go on
	 *  for longer than goes unsaid, with every other try waiting then. Returns
	 *  once the window is settled. A try the app made by itself when a
	 *  connection ended is told to the window later, so wait for what the tab
	 *  says of it. */
	async connectingOutlastsItsGrace(): Promise<void> {
		await this.connectionWaits();

		await this.graceRunsOut();
	}

	/** Waits for a try at connecting that no machine answers and has it run out
	 *  of the time a try may take, with every other try waiting then. Returns
	 *  once the connections they waited on have closed, so the next one to wait is
	 *  a new try's, and the window is settled. It has then heard how a try it
	 *  asked for went. A try the app made by itself when a connection ended is told
	 *  to the window later, so wait for what the tab says of it. */
	async connectingTakesTooLong(): Promise<void> {
		await this.connectionWaits();

		const begun = await this.host.connectDeadlinePasses();
		if (begun === 0) {
			throw new Error(
				"the time for a try at connecting ran out and no try had begun",
			);
		}

		await this.connectionsStopWaiting();
		await this.clock.settled();
	}

	connectionsLeftWaiting(): number[] {
		return this.host.otherMachines.stillWaiting();
	}

	connectionsNeverAnswered(): number[] {
		return this.host.otherMachines.neverAnswered();
	}

	/** Waits until no connection that never answered is still open. The app
	 *  closes one it gave up on a moment after it says why, since the task that
	 *  holds it ends on its own turn. */
	private async connectionsStopWaiting(): Promise<void> {
		await waitFor("the connections that never answered to close", () =>
			this.connectionsLeftWaiting().length > 0 ? null : true,
		);
	}

	private async graceRunsOut(): Promise<void> {
		const told = await this.host.connectGracePasses();
		if (told === 0) {
			throw new Error(
				"the grace of a try at connecting ran out and no try had begun",
			);
		}

		await this.clock.settled();
	}
}
