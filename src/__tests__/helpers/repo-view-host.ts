import {
	cleanup,
	fireEvent,
	render,
	screen,
	within,
} from "@testing-library/svelte";
import { tick } from "svelte";
import { vi } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import {
	installDomPolyfills,
	restoreDomPolyfills,
} from "../../../tests/app/harness/dom.js";
import RepoView from "../../components/repo/RepoView.svelte";
import { repoPanels } from "../../components/repo/repo-panels.js";
import type {
	CommitDetail,
	FileDiff,
	FileStatus,
	GraphCommit,
	WorkingTreeStatus,
} from "../../lib/command-replies.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import type { ContentMode } from "../../lib/files/diff-modes.js";
import type { ComparedCommits } from "../../lib/graph/compare-select.js";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../../lib/machines/machine-connections.svelte.js";
import { WindowReview } from "../../lib/review/window-review.svelte.js";
import { added, changedFile, hunkWith } from "./changed-file.js";
import { clockContext } from "./clock-context.js";
import { makeBranch, makeCommit } from "./factories.js";
import { FakePanes } from "./fake-panes.svelte.js";
import { listedFile } from "./listed-file.js";
import { repoViewProps } from "./repo-view-props.js";
import { RepositoryReadHost } from "./repository-read-host.js";
import { aTabState } from "./tab-state.js";

/** Drives the mounted repository view through the same reads as the desktop app. */
export class RepoViewHost extends RepositoryReadHost {
	/** The diff settings every view this host mounts reads and changes. */
	readonly diffPreferences = DiffPreferences.defaults();
	override install(): void {
		super.install();
		installDomPolyfills({ viewportHeight: 200 });
	}

	override dispose(): void {
		vi.useRealTimers();
		cleanup();
		super.dispose();
		restoreDomPolyfills();
	}

	async openRepository(
		options: {
			panels?: typeof repoPanels;
			detailPaneCollapsed?: boolean;
			reviewActive?: boolean;
			contentMode?: ContentMode;
			repoPath?: string;
			commits?: readonly GraphCommit[];
			/** Whether no change was reported since the first graph was built. */
			graphChecked?: boolean;
		} = {},
	) {
		const panes = new FakePanes({
			detailPane: { collapsed: options.detailPaneCollapsed ?? false },
		});
		const windowReview = new WindowReview();
		windowReview.open = options.reviewActive ?? false;
		const tab = aTabState();
		const scheduler = new FakeScheduler();
		const connections = new MachineConnections(scheduler, async () => {});
		this.seedGraph({
			commits: options.commits ?? [
				makeCommit({ oid: "first", summary: "first change" }),
				makeCommit({ oid: "second", summary: "second change" }),
				makeCommit({ oid: "third", summary: "third change" }),
				makeCommit({ oid: "fourth", summary: "fourth change" }),
			],
			max_columns: 1,
			has_more: false,
			checked: options.graphChecked ?? true,
			revision: 1,
		});
		if (options.panels === undefined) await loadPanels();
		const view = render(RepoView, {
			props: repoViewProps({
				panels: options.panels ?? repoPanels,
				repoPath: options.repoPath ?? "/repo",
				diffPreferences: this.diffPreferences,
				tab,
				panes,
				windowReview,
				contentMode: options.contentMode ?? "hunk",
				oncontentmodechange: (mode) =>
					void view.rerender({ contentMode: mode }),
			}),
			context: new Map<symbol, unknown>([
				...clockContext(scheduler),
				[MACHINE_CONNECTIONS, connections],
			]),
		});

		await screen.findAllByTestId("commit-row");
		return {
			...view,
			tab,
			panes,
			windowReview,
			scheduler,
			connections,
			/** Enters or leaves review mode, as the toolbar does. */
			reviewing: async (open: boolean) => {
				windowReview.open = open;
				await tick();
			},
			/** Presses the toolbar's Review button. */
			pressReview: async () => {
				windowReview.press();
				await tick();
			},
		};
	}

	seedStatus({
		staged = [],
		unstaged = [],
		conflicted = [],
	}: Partial<WorkingTreeStatus>): void {
		this.seedResponse("get_status", { staged, unstaged, conflicted });
	}

	seedBranch(): void {
		this.seedResponse("list_refs", {
			local: [makeBranch("topic")],
			remote: [],
			tags: [],
			stashes: [],
		});
		this.seedResponse("resolve_ref", "first");
	}

	async openFileOf(oid: string): Promise<void> {
		await this.selectCommit(oid);
		await fireEvent.click(await screen.findByText(`${oid}.txt`));
		await screen.findByText(`${oid} file content`);
	}

	async selectCommit(oid: string): Promise<void> {
		this.seedCommit(oid);
		await clickCommit(oid);
	}

	seedCommit(oid: string): void {
		this.seedResponse("get_commit_detail", detailFor(oid));
		this.seedResponse("list_commit_files", [listed(oid)]);
		this.seedResponse("diff_commit_file", fileDiff(oid));
		this.seedResponse("commit_stat", {
			files_changed: 1,
			insertions: oid === "first" ? 17 : 23,
			deletions: 2,
		});
	}

	seedCommitDetails(...oids: readonly string[]): void {
		for (const oid of oids) {
			this.holdNextReply(
				"get_commit_detail",
				(args) => args.oid === oid,
			).release(detailFor(oid));
		}
	}

	seedComparison(files: readonly FileStatus[] = []): void {
		this.seedResponse("list_compare_files", files);
		this.seedResponse("compare_stat", {
			files_changed: 0,
			insertions: 0,
			deletions: 0,
		});
	}

	async openComparisonFile(name: string, content: string): Promise<void> {
		this.seedResponse("diff_compare_file", loadedFile(name, content));
		await fireEvent.click(screen.getByText(`${name}.txt`));
		await screen.findByText(content);
	}

	async compareCommit(
		{ baseOid, targetOid }: ComparedCommits,
		files: readonly FileStatus[] = [],
	): Promise<void> {
		this.seedComparison(files);
		this.seedCommitDetails(baseOid, targetOid);
		await fireEvent.click(commitRow(targetOid), { metaKey: true });
		await within(await screen.findByTestId("compare-header")).findByText(
			`${targetOid} change`,
		);
	}
}

export function detailFor(oid: string): CommitDetail {
	return {
		...makeCommit({ oid, summary: `${oid} change` }),
		message: `${oid} change`,
		committer_name: "Test",
		committer_email: "test@example.invalid",
		committer_timestamp: 0,
	};
}

export function fileDiff(oid: string): FileDiff {
	return loadedFile(oid, `${oid} file content`);
}

export function loadedFile(name: string, content: string): FileDiff {
	const hunk = {
		...hunkWith("@@ -0,0 +1,1 @@", [added(content, 1)]),
		fingerprint: "edit",
	};

	return changedFile([hunk], `${name}.txt`);
}

/** The row of `<name>.txt` in the list of files a commit changed. */
export function listed(name: string): FileStatus {
	return listedFile(`${name}.txt`);
}

export async function clickCommit(oid: string): Promise<void> {
	await fireEvent.click(commitRow(oid));
}

export function commitRow(oid: string): HTMLElement {
	const row = screen
		.getAllByTestId("commit-row")
		.find((candidate) => candidate.textContent?.includes(`${oid} change`));
	if (!row) throw new Error(`commit row ${oid} is not shown`);

	return row;
}

export async function selectChangedLine(content: string) {
	const line = await screen.findByText(content);
	const grip = line.closest(".diff-line")?.querySelector("[data-gutter-grip]");
	if (!grip) throw new Error("diff line has no gutter grip");

	await fireEvent.mouseDown(grip);
	await fireEvent.mouseUp(window);
}

/** Loads the panels the view opens lazily, so a test that waits on a panel
 *  waits on what the view does with it and never on how long its modules take
 *  to compile on a busy machine. A test that holds a panel's load passes its
 *  own `panels`. */
async function loadPanels(): Promise<void> {
	await Promise.all(Object.values(repoPanels).map((load) => load()));
}
