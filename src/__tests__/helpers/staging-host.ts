import { render } from "@testing-library/svelte";
import { onTestFinished } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import type { SentCommand } from "../../../tests/app/harness/sent-command.js";
import { REPO_CHANGE_DELAY_MS } from "../../lib/coalesced-task.js";
import type {
	FileStatus,
	OperationInfo,
	WorkingTreeStatus,
} from "../../lib/command-replies.js";
import type { TrunkError } from "../../lib/invoke.js";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../../lib/machines/machine-connections.svelte.js";
import { MergePicksStore } from "../../lib/merge/merge-picks.js";
import { clockContext } from "./clock-context.js";
import { makeFile } from "./factories.js";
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

/** The revision of the conflicts a draft in this host was written against. */
export const REVISION = "snapshot";

/** A text conflict, which either side can settle whole. */
export function aConflict(path: string): FileStatus {
	return { ...makeFile(path, "Conflicted"), can_take_sides: true };
}

/** What marking `paths` resolved sends of them, each as it was last read. */
export function resolutionsOf(...paths: readonly string[]) {
	return paths.map((path) => ({ path, revision: `revision of ${path}` }));
}

/** The machine a staging panel runs on, and the working tree the panel reads
 *  there. */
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

	/** Puts these files in the working tree. */
	holds(files: Partial<WorkingTreeStatus>): void {
		this.seedResponse("get_status", {
			unstaged: [],
			staged: [],
			conflicted: [],
			...files,
		});
	}

	/** Has `command` succeed and leave these files in the working tree. */
	leavesAfter(command: SentCommand, files: Partial<WorkingTreeStatus>): void {
		this.answers(command, () => {
			this.holds(files);
			return null;
		});
	}

	/** Has `command` fail part way and leave these files in the working tree. */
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

	/** Leaves an operation of `feature` and `main` stopped in the repository. */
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

	/** Has the conflict markers still stand in `marked` and in no other file. */
	findsMarkersIn(...marked: readonly string[]): void {
		this.answers("prepare_mark_resolved", ({ filePaths }) => {
			return {
				files: resolutionsOf(...filePaths),
				marked: filePaths.filter((path) => marked.includes(path)),
			};
		});
	}

	/** Every change the panel asked for, oldest first. */
	get writes(): readonly (readonly [SentCommand, Record<string, unknown>])[] {
		return this.requests
			.filter(({ cmd }) => WRITES.includes(cmd))
			.map(({ cmd, args }) => [cmd, args] as const);
	}

	/** Leaves `text` typed and unsaved in the merge editor's Output for `path`. */
	drafts(path: string, text: string): void {
		this.mergePicks.set({ repo: "/repo", path }, REVISION, {
			taken: new Set(),
			typed: text,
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

	/** Tells the panel that something else changed the repository. */
	async reportChange(): Promise<void> {
		await this.changes.change("worktree");
		await repliesShown();
		this.scheduler.advanceBy(REPO_CHANGE_DELAY_MS);
		await repliesShown();
	}
}
