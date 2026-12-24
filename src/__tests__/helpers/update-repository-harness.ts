import { setImmediate } from "node:timers/promises";
import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import type { FileDiff } from "../../lib/command-replies.js";
import { createRemoteState } from "../../lib/remote/remote-state.svelte.js";
import { SCHEDULER } from "../../lib/scheduler.js";
import { setUpdateFrozen } from "../../lib/update-freeze.js";
import { UpdatePreparation } from "../../lib/updates/updates-lifecycle.js";
import { added, changedFile, hunkWith } from "./changed-file.js";
import { anUpdatePermit } from "./update-permit.js";
import RepoView from "./update-repo-view-harness.svelte";
import { UpdateRepositoryHost } from "./update-repository-host.js";

/** One repository on screen, with the restart into an update it prepares for. */
export class UpdateRepositoryHarness {
	readonly host = new UpdateRepositoryHost();
	readonly clock = new FakeScheduler();
	readonly installed: string[] = [];
	readonly aborted: string[] = [];
	readonly recovered: Array<string | null> = [];
	recovery: Promise<string | null> = Promise.resolve(null);
	readonly preparation = new UpdatePreparation({
		prepare: async () => anUpdatePermit("restart-permit"),
		drained: async () => {},
		install: async (version) => {
			this.installed.push(version);
		},
		abort: async (token) => {
			this.aborted.push(token);
		},
		freeze: setUpdateFrozen,
		settle: async () => {
			await tick();
		},
		waiting: () => {},
	});
	mount() {
		let recovered!: (error: string | null) => void;
		this.recovery = new Promise((resolve) => {
			recovered = resolve;
		});
		return render(RepoView, {
			props: {
				preparation: this.preparation,
				repoPath: "/repo",
				remoteState: createRemoteState(),
				leftPaneWidth: 200,
				leftPaneCollapsed: false,
				rightPaneWidth: 300,
				rightPaneCollapsed: false,
				tabActive: true,
				windowFocused: false,
				reviewActive: false,
				onreviewpanelshowingchange: () => {},
				onleftpanecollapsedchange: () => {},
				onrightpanecollapsedchange: () => {},
				onleftpanewidthchange: () => {},
				onrightpanewidthchange: () => {},
				onenterreview: () => {},
				onleavereview: () => {},
				onrecoveryready: (error: string | null) => {
					this.recovered.push(error);
					recovered(error);
				},
			},
			context: new Map([[SCHEDULER, this.clock]]),
		});
	}

	async open() {
		this.host.install();
		const file: FileDiff = changedFile(
			[hunkWith("@@ -0,0 +1,1 @@", [added("review this line", 1)])],
			"draft.txt",
		);
		this.host.seedResponse("get_status", {
			unstaged: [{ path: "draft.txt", status: "Modified", is_binary: false }],
			staged: [],
			conflicted: [],
		});
		this.host.seedResponse("diff_unstaged", [file]);
		const view = this.mount();
		await screen.findByTestId("commit-form-subject");
		await setImmediate();
		await tick();
		return view;
	}

	async writeDrafts() {
		await fireEvent.input(screen.getByTestId("commit-form-subject"), {
			target: { value: "latest commit summary" },
		});
		await fireEvent.input(
			screen.getByPlaceholderText("Description (optional)"),
			{ target: { value: "latest commit body" } },
		);
		await fireEvent.click(await screen.findByText("draft.txt"));
		await screen.findByText("review this line");
		await fireEvent.click(screen.getByRole("button", { name: "Comment File" }));
		const composer = await screen.findByPlaceholderText(
			"Leave a comment… Markdown supported",
		);
		await setImmediate();
		await tick();
		await fireEvent.input(composer, {
			target: { value: "latest review comment" },
		});
	}

	dispose() {
		cleanup();
		setUpdateFrozen(false);
		this.host.dispose();
	}
}
