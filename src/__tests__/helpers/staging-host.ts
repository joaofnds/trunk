import { render } from "@testing-library/svelte";
import { onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import type { SentCommand } from "../../../tests/app/harness/sent-command.js";
import { REPO_CHANGE_DELAY_MS } from "../../lib/coalesced-task.js";
import type {
	OperationInfo,
	WorkingTreeStatus,
} from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../../lib/machines/machine-connections.svelte.js";
import { MergePicksStore } from "../../lib/merge/merge-picks.js";
import { TakenLines } from "../../lib/merge/taken-lines.js";
import { clockContext } from "./clock-context.js";
import { FakeRepositoryChanges } from "./fake-repository-changes.svelte.js";
import { restoreLayout, stubLayout } from "./layout-stub.js";
import { repliesShown } from "./replies-shown.js";
import { RepositoryReadHost } from "./repository-read-host.js";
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
	"rebase_continue",
	"rebase_skip",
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

	static override untilTestEnds(): StagingHost {
		// The lists build only the rows in view, and jsdom lays nothing out.
		stubLayout({ width: 300, height: 4000 });
		onTestFinished(restoreLayout);
		const host = new StagingHost();
		host.install();
		onTestFinished(() => host.dispose());
		host.accepts(...WRITES);
		host.findsMarkersIn();

		return host;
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
		error: TrunkError,
		files: Partial<WorkingTreeStatus>,
	): void {
		this.answers(command, () => {
			this.holds(files);
			throw error;
		});
	}

	stops(
		operation: Partial<OperationInfo> & Pick<OperationInfo, "op_type">,
	): void {
		this.seedResponse("get_operation_state", {
			source_branch: "feature",
			target_branch: "main",
			onto_oid: null,
			progress: null,
			rebase_message: null,
			commit: null,
			...operation,
		} satisfies OperationInfo);
	}

	findsMarkersIn(...marked: readonly string[]): void {
		this.answers("prepare_mark_resolved", ({ filePaths }) => {
			return {
				files: resolutionsOf(...filePaths),
				marked: filePaths.filter((path) => marked.includes(path)),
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
		this.mergePicks.set({ repo: "/repo", path }, REVISION, {
			taken: TakenLines.NONE,
			draft: { text: text, typed: true },
		});
	}

	draftOf(path: string): string | undefined {
		return this.mergePicks.draftText({ repo: "/repo", path });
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
