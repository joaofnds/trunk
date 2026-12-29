import { render } from "@testing-library/svelte";
import { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import type { FileDiff, Thread } from "../../../lib/command-replies.js";
import { clockContext } from "../clock-context.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { aThreadId } from "../review-ids.js";
import { ThreadBuilder } from "../thread-builder.js";
import DiffPanel from "./controlled-diff-panel.svelte";
import { navDiff } from "./diff-panel-files.js";
import { diffProps, flushPrefs, showDiff } from "./shown-diff.js";

export function showNavigated(
	threads: readonly Thread[] = [],
	{ keysActive } = { keysActive: true },
) {
	const clock = new FakeScheduler();
	const result = render(DiffPanel, {
		props: diffProps({
			file: navDiff,
			kind: "unstaged",
			repoPath: "/repo",
			review: { threads },
			keysActive,
		}),
		context: clockContext(clock),
	});

	return { ...result, clock, ready: flushPrefs() };
}

export async function showWholeFile(
	host: RepositoryReadHost,
	layout: "inline" | "split",
	file: FileDiff = navDiff,
) {
	host.preferences.set("diff_layout_mode", layout);
	const clock = new FakeScheduler();
	const result = await showDiff(
		{
			file,
			kind: "unstaged",
			contentMode: "full",
			repoPath: "/repo",
			keysActive: true,
		},
		clock,
	);

	return { ...result, clock };
}

export const doneThread = new ThreadBuilder({
	id: aThreadId("t-done"),
	state: "done",
})
	.onLines({
		commit_oid: "abc123",
		file_path: "src/main.ts",
		start_line: 11,
	})
	.build();

export async function showJumpTarget(
	host: RepositoryReadHost,
	props: {
		layout: "inline" | "split";
		contentMode: "hunk" | "full";
		fileDiff: FileDiff;
	},
) {
	host.preferences.set("diff_layout_mode", props.layout);
	const result = await showDiff({
		file: props.fileDiff,
		kind: "unstaged",
		contentMode: props.contentMode,
		repoPath: "/repo",
		review: { threads: [doneThread] },
	});

	return result;
}
