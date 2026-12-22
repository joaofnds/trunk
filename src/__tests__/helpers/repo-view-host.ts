import { setImmediate } from "node:timers/promises";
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
import RepoView from "../../components/RepoView.svelte";
import { repoPanels } from "../../components/repo-panels.js";
import type {
	CommitDetail,
	FileDiff,
	GraphCommit,
} from "../../lib/command-replies.js";
import { DiffPreferences } from "../../lib/diff-preferences.svelte.js";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../../lib/machine-connections.svelte.js";
import { createRemoteState } from "../../lib/remote-state.svelte.js";
import { SCHEDULER } from "../../lib/scheduler.js";
import { _resetToasts } from "../../lib/toast.svelte.js";
import type { ContentMode } from "../../lib/types.js";
import { makeCommit } from "./factories.js";
import { listedFile } from "./listed-file.js";
import { RepositoryReadHost } from "./repository-read-host.js";

/** Drives the mounted repository view through the same reads as the desktop app. */
export class RepoViewHost extends RepositoryReadHost {
	/** The diff settings every view this host mounts reads and changes. */
	readonly diffPreferences = DiffPreferences.defaults();
	override install(): void {
		_resetToasts();
		super.install();
		installDomPolyfills({ viewportHeight: 200 });
	}

	override dispose(): void {
		vi.useRealTimers();
		_resetToasts();
		cleanup();
		super.dispose();
		restoreDomPolyfills();
	}

	async openRepository(
		options: {
			panels?: typeof repoPanels;
			rightPaneCollapsed?: boolean;
			reviewActive?: boolean;
			contentMode?: ContentMode;
			repoPath?: string;
			commits?: GraphCommit[];
		} = {},
	) {
		const rightPaneChanges: boolean[] = [];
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
			checked: true,
			revision: 1,
		});
		if (options.panels === undefined) await loadPanels();
		const view = render(RepoView, {
			props: {
				panels: options.panels,
				repoPath: options.repoPath ?? "/repo",
				diffPreferences: this.diffPreferences,
				remoteState: createRemoteState(),
				leftPaneWidth: 200,
				leftPaneCollapsed: false,
				rightPaneWidth: 300,
				rightPaneCollapsed: options.rightPaneCollapsed ?? false,
				tabActive: true,
				windowFocused: false,
				reviewActive: options.reviewActive ?? false,
				contentMode: options.contentMode ?? "hunk",
				oncontentmodechange: () => {},
				onreviewpanelshowingchange: () => {},
				onleftpanecollapsedchange: () => {},
				onrightpanecollapsedchange: (collapsed) => {
					rightPaneChanges.push(collapsed);
					void view.rerender({ rightPaneCollapsed: collapsed });
				},
				onleftpanewidthchange: () => {},
				onrightpanewidthchange: () => {},
				onleavereview: () => {},
			},
			context: new Map<symbol, unknown>([
				[SCHEDULER, scheduler],
				[MACHINE_CONNECTIONS, connections],
			]),
		});

		await screen.findAllByTestId("commit-row");
		return { ...view, rightPaneChanges, scheduler, connections };
	}

	seedBranch(): void {
		this.seedResponse("list_refs", {
			local: [
				{
					name: "topic",
					is_head: false,
					upstream: null,
					ahead: 0,
					behind: 0,
					last_commit_timestamp: 0,
					remote: null,
				},
			],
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
		this.seedResponse("list_commit_files", [hunkless(oid)]);
		this.seedResponse("diff_commit_file", [fileDiff(oid)]);
		this.seedResponse("commit_stat", {
			files_changed: 1,
			insertions: oid === "first" ? 17 : 23,
			deletions: 2,
		});
	}

	seedCommitDetails(...oids: string[]): void {
		for (const oid of oids) {
			this.holdNextReply(
				"get_commit_detail",
				(args) => args.oid === oid,
			).release(detailFor(oid));
		}
	}

	seedComparison(files: FileDiff[] = []): void {
		this.seedResponse("list_compare_files", files);
		this.seedResponse("compare_stat", {
			files_changed: 0,
			insertions: 0,
			deletions: 0,
		});
	}

	async openComparisonFile(name: string, content: string): Promise<void> {
		this.seedResponse("diff_compare_file", [loadedFile(name, content)]);
		await fireEvent.click(screen.getByText(`${name}.txt`));
		await screen.findByText(content);
	}

	async compareCommit(
		baseOid: string,
		targetOid: string,
		files: FileDiff[] = [],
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
	return {
		...hunkless(name),
		hunks: [
			{
				header: "@@ -0,0 +1,1 @@",
				fingerprint: "edit",
				old_start: 0,
				old_lines: 0,
				new_start: 1,
				new_lines: 1,
				lines: [
					{
						origin: "Add",
						content,
						old_lineno: null,
						new_lineno: 1,
						spans: [],
						pairing: { kind: "unknown" },
					},
				],
			},
		],
	};
}

export function hunkless(name: string): FileDiff {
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

export async function drainReplies(): Promise<void> {
	await setImmediate();
	await tick();
}

/** Loads the panels the view opens lazily, so a test that waits on a panel
 *  waits on what the view does with it and never on how long its modules take
 *  to compile on a busy machine. A test that holds a panel's load passes its
 *  own `panels`. */
async function loadPanels(): Promise<void> {
	await Promise.all(Object.values(repoPanels).map((load) => load()));
}
