import { setImmediate as settled } from "node:timers/promises";
import { render } from "@testing-library/svelte";
import { type ComponentProps, tick } from "svelte";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { fileKey } from "../../lib/files/file-status.js";
import { clockContext } from "./clock-context.js";
import DiffPanel from "./controlled-diff-panel.svelte";
import { nonMergeCommit, testDiff } from "./diff-panel-files.js";
import { commentingDiff } from "./review-props.js";

type DiffPanelProps = ComponentProps<typeof DiffPanel>;

export function diffProps(
	overrides: Partial<DiffPanelProps> = {},
): DiffPanelProps {
	const file = overrides.file === undefined ? testDiff : overrides.file;

	return {
		...commentingDiff,
		file,
		commitDetail: null,
		selectedPath: file && fileKey(file),
		diffKind: "commit",
		repoPath: "/repo",
		keysActive: true,
		onclose: () => {},
		...overrides,
	};
}

export async function showDiff(
	overrides: Partial<DiffPanelProps> = {},
	clock = new FakeScheduler(),
) {
	const shown = render(DiffPanel, {
		props: diffProps(overrides),
		context: clockContext(clock),
	});
	await flushPrefs();

	return shown;
}

export function showCommitDiff(
	overrides: Partial<DiffPanelProps> = {},
	clock?: FakeScheduler,
) {
	return showDiff(
		{
			commitDetail: nonMergeCommit,
			diffKind: "commit",
			repoPath: "/repo",
			...overrides,
		},
		clock,
	);
}

export async function flushPrefs() {
	await settled();
	await tick();
}
