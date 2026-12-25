import type { HostClient } from "../harness/host-client.js";
import { waitFor } from "../harness/wait.js";
import type { AppClock } from "./app-clock.js";
import type { ConnectionBandDriver, NotConnected } from "./connection-band.js";

interface MachinesParts {
	readonly host: HostClient;
	/** Where the seeded repository sits, on every machine. */
	readonly repoPath: string;
	readonly band: ConnectionBandDriver;
	readonly clock: AppClock;
}

/** The other machines the application reaches, and the network between. */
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

	/** Has the Trunk on the other machines list `paths` as its recent
	 *  repositories. */
	listRecent(paths: readonly string[]): void {
		this.host.otherMachines.listRecent(paths);
	}

	/** Adds a linked worktree of the seeded repository at `below` the other
	 *  machines' home, where the Trunk there never opened it. */
	addWorktree(below: string): void {
		this.host.otherMachines.addWorktree(this.repoPath, below);
	}

	/** The process of each session a server on another machine began for the
	 *  application, running or ended. */
	servers(): number[] {
		return this.host.otherMachines.servers();
	}

	/** Ends every server on another machine from outside the application, the
	 *  way a crash or a dropped link does. */
	endServers(): Promise<void> {
		return this.host.otherMachines.endServers();
	}

	/** The sessions on other machines that the application began and that still
	 *  run, and the connections it made that are still open, once each has had
	 *  the time to end. */
	leftRunning(): Promise<string[]> {
		return this.host.otherMachines.leftRunning();
	}

	/** Takes delta off the network: the link to it dies and it refuses every
	 *  connection until it answers again. */
	deltaStopsAnswering(): Promise<void> {
		return this.host.otherMachines.stopAnswering("delta");
	}

	deltaGoesSilent(): Promise<void> {
		return this.goesSilent("delta");
	}

	/** Takes `machine` off the network the way that says nothing: the link to
	 *  it dies, and every connection to it from then on is taken and never
	 *  answered. */
	goesSilent(machine: string): Promise<void> {
		return this.host.otherMachines.hang(machine);
	}

	/** Takes delta off the network the way a closed lid does: the link to it
	 *  stays open and carries nothing, and every connection to it from then on
	 *  is taken and never answered. */
	deltaGoesQuiet(): void {
		this.host.otherMachines.quiet("delta");
	}

	/** Takes delta off the network the way that leaves each try waiting to
	 *  connect: the link to it dies, and no connection to it is made from then
	 *  on, so a try ends only when the application gives it up or quits. */
	deltaNeverConnects(): Promise<void> {
		return this.host.otherMachines.neverConnect("delta");
	}

	/** Takes delta off the network the way that delivers late: the link to it
	 *  dies, and what a connection sends it from then on is held until it
	 *  answers again, then delivered. Returns once a try at connecting again is
	 *  held and has gone on for longer than goes unsaid, with the window
	 *  settled. */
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

	/** Takes delta off the network and returns once the tab says so. */
	async loseDelta(): Promise<NotConnected> {
		await this.deltaStopsAnswering();

		return this.clock.elapseUntil("what the tab says of delta", () =>
			this.band.notConnected(),
		);
	}

	/** Takes delta off the network the way that says nothing, and returns what
	 *  the tab says once the try at connecting again has had its time, which is
	 *  when it says why. */
	async loseDeltaToSilence(): Promise<NotConnected> {
		await this.deltaGoesSilent();
		await this.connectingTakesTooLong();

		return this.band.saysWhyNotConnected();
	}

	/** Has the link to delta carry nothing for as long as a link may, which
	 *  cuts it. The try at connecting again that follows is left to the test. */
	async linkSilenceRunsOut(): Promise<void> {
		const cut = await this.host.linkSilenceRunsOut();
		if (cut === 0) {
			throw new Error("the silence of a link passed and no link was made");
		}
	}

	/** Waits for a try at connecting that no machine answers. */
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

	/** The connections that never answered and are still waiting. */
	connectionsLeftWaiting(): number[] {
		return this.host.otherMachines.stillWaiting();
	}

	/** Every connection that never answered, waiting or closed. */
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

	/** Has every try at connecting go on for longer than goes unsaid. */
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
