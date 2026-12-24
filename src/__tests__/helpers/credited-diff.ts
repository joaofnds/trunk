import { render } from "@testing-library/svelte";
import { type ComponentProps, mount, unmount } from "svelte";
import { onTestFinished } from "vitest";
import type { UncommittedChangeKind } from "../../lib/command-replies.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import { pathKey } from "../../lib/files/file-status.js";
import { clockContext } from "./clock-context.js";
import DiffPanel from "./controlled-diff-panel.svelte";
import { creditsReply } from "./credits-reply.js";
import { nonMergeCommit } from "./diff-panel-files.js";
import { reactiveProps } from "./reactive-props.svelte.js";
import type { RepositoryReadHost } from "./repository-read-host.js";
import { diffProps } from "./shown-diff.js";

type DiffPanelProps = ComponentProps<typeof DiffPanel>;

export const CREDIT = /^Show where this line last changed\. Ana Lima/;
export const RUN = /^Show where these lines last changed\. Ana Lima/;
/** The lines the inline layout shows, each with its cell in the column. */
export const SHOWN_LINES = 5;
export const BLAME = "Show who last changed each line";
export const HEAD = "1111111111111111111111111111111111111111";
export const NEXT_HEAD = "2222222222222222222222222222222222222222";

/** Has git answer every read of lines with one run over all of them, by a
 *  commit `author` wrote. */
export function answerBlame(host: RepositoryReadHost, author: string) {
	host.answers("line_credits", (args) => creditsReply(args, author));
}

/** Has the backend credit every line it reads to the uncommitted `change`. */
export function answerUncommitted(
	host: RepositoryReadHost,
	change?: UncommittedChangeKind,
) {
	host.answers("line_credits", (args) => creditsReply(args, null, change));
}

/** The `side` of each credit read asked so far, in order. */
export function sidesRead(host: RepositoryReadHost): unknown[] {
	return host.sent("line_credits").map(({ side }) => side);
}

export function creditedCommitProps(
	overrides: Partial<DiffPanelProps> = {},
): DiffPanelProps {
	return diffProps({
		diffPreferences: DiffPreferences.defaults(),
		commitDetail: nonMergeCommit,
		diffKind: "commit",
		repoPath: "/repo",
		selectedPath: pathKey("src/main.ts"),
		onopencredit: () => {},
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
	diffKind: "staged" | "unstaged",
): DiffPanelProps {
	return creditedCommitProps({ commitDetail: null, diffKind });
}

export function renderCreditedChanges(diffKind: "staged" | "unstaged") {
	return render(DiffPanel, {
		props: creditedChangeProps(diffKind),
		context: clockContext(),
	});
}

/** Mounts the panel with HEAD at `HEAD`, where setting `headCommit` on what it
 *  returns signals that prop alone, as a commit does in the app. */
export function mountAtHead(props: DiffPanelProps) {
	return mountReactive({ ...props, headCommit: HEAD });
}

/** Mounts the panel over props a test sets one at a time. A rerender signals
 *  every prop, which reloads the diff as well. */
export function mountReactive(props: DiffPanelProps) {
	const shown = reactiveProps(props);
	const target = document.body.appendChild(document.createElement("div"));
	const app = mount(DiffPanel, {
		target,
		props: shown,
		context: clockContext(),
	});
	onTestFinished(() => {
		unmount(app);
		target.remove();
	});

	return shown;
}
