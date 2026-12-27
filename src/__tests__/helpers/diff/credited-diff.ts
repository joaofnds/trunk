import { render } from "@testing-library/svelte";
import { type ComponentProps, mount, unmount } from "svelte";
import { onTestFinished } from "vitest";
import type {
	BlameSettingsVersion,
	UncommittedChangeKind,
} from "../../../lib/command-replies.js";
import { DiffPreferences } from "../../../lib/diff/diff-preferences.svelte.js";
import { clockContext } from "../clock-context.js";
import { creditsReply } from "../credits-reply.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import DiffPanel from "./controlled-diff-panel.svelte";
import { diffHistory } from "./diff-history.js";
import { nonMergeCommit } from "./diff-panel-files.js";
import { FakeWorkingTree } from "./fake-working-tree.svelte.js";
import { diffProps } from "./shown-diff.js";

type DiffPanelProps = ComponentProps<typeof DiffPanel>;

export const CREDIT = /^Show where this line last changed\. Ana Lima/;
export const RUN = /^Show where these lines last changed\. Ana Lima/;
export const SHOWN_LINES = 5;
export const BLAME = "Show who last changed each line";

export function answerBlame(host: RepositoryReadHost, author: string) {
	host.answers("line_credits", (args) => creditsReply(args, author));
}

export function answerBlameSettings(host: RepositoryReadHost, version: string) {
	host.seedResponse("blame_settings", version as BlameSettingsVersion);
}

export function answerUncommitted(
	host: RepositoryReadHost,
	change?: UncommittedChangeKind,
) {
	host.answers("line_credits", (args) => creditsReply(args, null, change));
}

export function sidesRead(host: RepositoryReadHost): unknown[] {
	return host.sent("line_credits").map(({ side }) => side);
}

export function creditedCommitProps(
	overrides: Partial<DiffPanelProps> = {},
): DiffPanelProps {
	return diffProps({
		diffPreferences: new DiffPreferences(),
		commitDetail: nonMergeCommit,
		kind: "commit",
		repoPath: "/repo",
		history: diffHistory(),
		...overrides,
	});
}

export function renderCreditedCommit(overrides: Partial<DiffPanelProps> = {}) {
	return render(DiffPanel, {
		props: creditedCommitProps(overrides),
		context: clockContext(),
	});
}

export function creditedChangeProps(
	kind: "staged" | "unstaged",
): DiffPanelProps {
	return creditedCommitProps({ commitDetail: null, kind });
}

export function renderCreditedChanges(kind: "staged" | "unstaged") {
	return render(DiffPanel, {
		props: creditedChangeProps(kind),
		context: clockContext(),
	});
}

/** A rerender would signal every prop, which reloads the diff as well. */
export function mountOverTree(props: DiffPanelProps): FakeWorkingTree {
	const workingTree = new FakeWorkingTree();
	const target = document.body.appendChild(document.createElement("div"));
	const app = mount(DiffPanel, {
		target,
		props: { ...props, workingTree },
		context: clockContext(),
	});
	onTestFinished(() => {
		unmount(app);
		target.remove();
	});

	return workingTree;
}
