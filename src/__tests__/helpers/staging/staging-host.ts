import { render } from "@testing-library/svelte";
import { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import type { SentCommand } from "../../../../tests/app/harness/sent-command.js";
import { REPO_CHANGE_DELAY_MS } from "../../../lib/coalesced-task.js";
import type {
	CommandError,
	Operation,
	WorkingTreeStatus,
} from "../../../lib/command-replies.js";
import { pathKey } from "../../../lib/files/file-status.js";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../../../lib/machines/machine-connections.svelte.js";
import { MergePicksStore } from "../../../lib/merge/merge-picks.js";
import { TakenLines } from "../../../lib/merge/taken-lines.js";
import { clockContext } from "../clock-context.js";
import { FakeRepositoryChanges } from "../fake-repository-changes.svelte.js";
import { stubLayout } from "../layout-stub.js";
import { LANDED } from "../outcomes.js";
import { repliesShown } from "../replies-shown.js";
import { RepositoryReadHost } from "../repository-read-host.js";
import StagingOnTree from "./staging-on-tree.svelte";
import { type StagingPanelProps, stagingPanelProps } from "./staging-props.js";

const WRITES: readonly SentCommand[] = [
	"discard_all",
	"discard_file",
	"discard_files",
	"mark_conflicts_resolved",
	"merge_abort",
	"merge_continue",
	"rebase_abort",
	"save_merge_result",
	"stage_all",
	"stage_file",
	"stage_files",
	"unstage_all",
	"unstage_file",
	"unstage_files",
];

export const REVISION = "snapshot";

export function resolutionsOf(...paths: readonly string[]) {
	return paths.map((path) => ({ path, revision: `revision of ${path}` }));
}

export class StagingHost extends RepositoryReadHost {
	readonly scheduler = new FakeScheduler();
	readonly changes = new FakeRepositoryChanges();
	readonly mergePicks = new MergePicksStore();
	readonly connections = new MachineConnections(
		new FakeScheduler(),
		() => new Promise(() => {}),
	);

	protected override install(): void {
		super.install();
		// The lists build only the rows in view, and jsdom lays nothing out.
		stubLayout({ width: 300, height: 4000 });
		this.accepts(...WRITES);
		this.seedResponse("rebase_continue", LANDED);
		this.seedResponse("rebase_skip", LANDED);
		this.findsMarkersIn();
	}

	holds(files: Partial<WorkingTreeStatus>): void {
		this.seedResponse("get_status", {
			unstaged: [],
			staged: [],
			conflicted: [],
			...files,
		});
	}

	leavesAfter(command: SentCommand, files: Partial<WorkingTreeStatus>): void {
		this.answers(command, () => {
			this.holds(files);
			return null;
		});
	}

	failsLeaving(
		command: SentCommand,
		error: CommandError,
		files: Partial<WorkingTreeStatus>,
	): void {
		this.answers(command, () => {
			this.holds(files);
			throw error;
		});
	}

	stops(operation: Operation): void {
		this.seedResponse("get_operation_state", operation);
	}

	findsMarkersIn(...marked: readonly string[]): void {
		this.answers("prepare_mark_resolved", ({ filePaths }) => {
			const paths = filePaths.map(String);

			return {
				files: resolutionsOf(...paths),
				marked: paths
					.filter((path) => marked.includes(path))
					.map((path) => ({ path })),
			};
		});
	}

	sidesOffered() {
		return this.contextMenu
			.items()
			.filter(({ label }) => label.startsWith("Take"));
	}

	get writes(): readonly (readonly [SentCommand, Record<string, unknown>])[] {
		return this.requests
			.filter(({ cmd }) => WRITES.includes(cmd))
			.map(({ cmd, args }) => [cmd, args] as const);
	}

	drafts(path: string, text: string): void {
		const place = { repo: "/repo", path: pathKey(path) };
		this.mergePicks.set(place, REVISION, {
			taken: TakenLines.NONE,
			draft: { text, typed: true },
		});
	}

	draftOf(path: string): string | undefined {
		return this.mergePicks.draftText({
			repo: "/repo",
			path: pathKey(path),
		});
	}

	async open(props: Partial<StagingPanelProps> = {}) {
		const { changes, mergePicks } = this;
		const view = render(StagingOnTree, {
			props: stagingPanelProps({ changes, mergePicks, ...props }),
			context: new Map<symbol, unknown>([
				...clockContext(this.scheduler),
				[MACHINE_CONNECTIONS, this.connections],
			]),
		});
		await repliesShown();

		return view;
	}

	async reportChange(): Promise<void> {
		await this.changes.change("worktree");
		await repliesShown();
		this.scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
		await repliesShown();
	}
}

export function resolvedCall(...paths: readonly string[]) {
	return [
		"mark_conflicts_resolved",
		{ path: "/repo", files: resolutionsOf(...paths) },
	];
}
