import type { CommandError } from "../../../lib/command-replies.js";
import { machineOf } from "../../../lib/path.js";
import { TrunkError } from "../../../lib/trunk-error.js";
import { repliesShown } from "../replies-shown.js";
import { StartupHarness } from "./startup-harness.js";

const ON_SCREEN = "tailnet://delta/atlas";
const BEHIND = "tailnet://delta/borges";

export class StartupWithDeltaAway extends StartupHarness {
	readonly onScreen = ON_SCREEN;
	readonly behind = BEHIND;
	readonly refusal: CommandError = {
		code: "machine_unreachable",
		message: "Could not connect to delta: it could not be reached",
	};

	constructor() {
		super(
			[
				{ id: "atlas", repoPath: ON_SCREEN, repoName: "atlas" },
				{ id: "borges", repoPath: BEHIND, repoName: "borges" },
				{ id: "here", repoPath: "/here", repoName: "here" },
			],
			"atlas",
		);
		this.host.accepts("reconnect_machine");
		this.host.answers("open_repo", ({ path }) => {
			if (machineOf(path) !== null) throw new TrunkError(this.refusal);
		});
	}

	async launchAway(): Promise<void> {
		this.start();
		await repliesShown();
		await this.host.emit("machine-connection-changed", {
			machine: "delta",
			connected: false,
			reason: "it could not be reached",
			needs_a_change: false,
		});
		await repliesShown();
	}

	deltaComesBack(): void {
		this.host.accepts("open_repo");
	}

	async connected(): Promise<void> {
		await this.host.emit("machine-connection-changed", {
			machine: "delta",
			connected: true,
			reason: null,
			needs_a_change: false,
		});
		await repliesShown();
	}

	async waitForTheNextTry(): Promise<void> {
		this.clock.advanceBy(1000);
		await repliesShown();
		if (this.host.count("reconnect_machine") === 0) {
			throw new Error("The window made no try at reaching delta.");
		}
	}
}
