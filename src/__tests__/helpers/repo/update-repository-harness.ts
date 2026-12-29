import { fireEvent, render, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { onTestFinished } from "vitest";
import { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import type { FileDiff } from "../../../lib/command-replies.js";
import { setUpdateFrozen } from "../../../lib/update-freeze.js";
import { UpdatePreparation } from "../../../lib/updates/updates-lifecycle.js";
import { added, changedFile, hunkWith } from "../changed-file.js";
import { clockContext } from "../clock-context.js";
import { makeFile } from "../factories.js";
import { repliesShown } from "../replies-shown.js";
import { aTabState } from "../tab-state.js";
import { anUpdatePermit } from "../update-permit.js";
import RepoView from "./update-repo-view-harness.svelte";
import { UpdateRepositoryHost } from "./update-repository-host.js";

export class UpdateRepositoryHarness {
	readonly host = UpdateRepositoryHost.untilTestEnds();
	readonly clock = new FakeScheduler();
	readonly installed: string[] = [];
	readonly aborted: string[] = [];
	readonly tab = aTabState();
	readonly preparation = new UpdatePreparation({
		prepare: async () => anUpdatePermit("restart-permit"),
		drained: async () => {},
		install: async (version) => {
			this.installed.push(version);
		},
		abort: async (token) => {
			this.aborted.push(token);
		},
		freeze: () => setUpdateFrozen(true),
		unfreeze: () => setUpdateFrozen(false),
		settle: async () => {
			await tick();
		},
		setWaiting: () => {},
	});

	constructor() {
		onTestFinished(() => setUpdateFrozen(false));
	}

	mount() {
		return render(RepoView, {
			props: {
				preparation: this.preparation,
				repoPath: "/repo",
				tab: this.tab,
				tabActive: true,
				windowFocused: false,
			},
			context: clockContext(this.clock),
		});
	}

	async open() {
		const file: FileDiff = changedFile(
			[hunkWith("@@ -0,0 +1,1 @@", [added("review this line", 1)])],
			"draft.txt",
		);
		this.host.seedResponse("get_status", {
			unstaged: [makeFile("draft.txt")],
			staged: [],
			conflicted: [],
		});
		this.host.seedResponse("diff_unstaged", file);
		const view = this.mount();
		await screen.findByTestId("commit-form-subject");
		await repliesShown();

		return view;
	}

	async writeDrafts() {
		await fireEvent.input(screen.getByTestId("commit-form-subject"), {
			target: { value: "latest commit summary" },
		});
		await fireEvent.input(
			screen.getByRole("textbox", { name: "Description" }),
			{ target: { value: "latest commit body" } },
		);

		await fireEvent.click(await screen.findByText("draft.txt"));
		await screen.findByText("review this line");
		await fireEvent.click(screen.getByRole("button", { name: "Comment file" }));

		const composer = await screen.findByRole("textbox", {
			name: "Comment",
		});
		await repliesShown();
		await fireEvent.input(composer, {
			target: { value: "latest review comment" },
		});
	}
}
