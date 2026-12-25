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

/** What a diff panel takes to show `testDiff`. A test names only the props its
 *  behavior turns on. */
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

/** Shows a diff, and settles once its panel is on screen. */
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

/** Shows what a commit with one parent changed. */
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

/** Settles once the panel is on screen. The test host mounts it only after the
 *  saved settings are read, the way App waits for them. */
export async function flushPrefs() {
	await settled();
	await tick();
}
