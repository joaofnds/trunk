import { render } from "@testing-library/svelte";
import { type ComponentProps, flushSync, mount, unmount } from "svelte";
import { onTestFinished } from "vitest";
import RenderedDiff from "../../../components/diff/RenderedDiff.svelte";
import type {
	MarkdownDiff,
	MarkdownRow,
} from "../../../lib/command-replies.js";
import type { DiffSides } from "../../../lib/files/diff-sides.js";
import type { Scheduler } from "../../../lib/scheduler.js";
import { clockContext } from "../clock-context.js";
import { reactiveProps } from "../reactive-props.svelte.js";
import { repliesShown } from "../replies-shown.js";
import type { RepositoryReadHost } from "../repository-read-host.js";
import { aParagraph } from "./markdown-rows.js";

type RenderedDiffProps = ComponentProps<typeof RenderedDiff>;

export function renderedDiffProps(
	overrides: Partial<RenderedDiffProps> = {},
): RenderedDiffProps {
	return {
		layoutMode: "inline",
		selectedPath: "README.md",
		oldPath: null,
		sides: { before: { type: "index" }, after: { type: "workingTree" } },
		repoPath: "/repo",
		contentMode: "full",
		contextLines: 3,
		ignoreWhitespace: false,
		wordWrap: false,
		startAt: null,
		refreshToken: 0,
		composer: null,
		onblockcontextmenu: () => {},
		...overrides,
	};
}

export function betweenCommits(before: string, after: string): DiffSides {
	return {
		before: { type: "commit", oid: before },
		after: { type: "commit", oid: after },
	};
}

export function aDocument(...rows: readonly MarkdownRow[]): MarkdownDiff {
	return { rows, whitespaceOnly: false, changedLines: [] };
}

export async function showRendered(
	host: RepositoryReadHost,
	document: MarkdownDiff,
	overrides: Partial<RenderedDiffProps> = {},
) {
	host.seedResponse("render_markdown_diff", document);
	const shown = render(RenderedDiff, {
		props: renderedDiffProps(overrides),
		context: clockContext(),
	});
	await repliesShown();

	return shown;
}

/** Mounts the view on props a test changes one at a time. Testing-library's
 *  `rerender` runs every effect again, so it cannot show which prop a read
 *  depends on. */
export function mountRendered(
	overrides: Partial<RenderedDiffProps> = {},
	scheduler?: Scheduler,
): RenderedDiffProps {
	const props = reactiveProps(renderedDiffProps(overrides));
	const target = document.body.appendChild(document.createElement("div"));
	const view = mount(RenderedDiff, {
		target,
		props,
		context: clockContext(scheduler),
	});
	onTestFinished(async () => {
		await unmount(view);
		target.remove();
	});
	flushSync();

	return props;
}

export function showRenderedHunks(
	host: RepositoryReadHost,
	document: MarkdownDiff,
	layoutMode: "inline" | "split" = "inline",
) {
	return showRendered(host, document, { contentMode: "hunk", layoutMode });
}

export function documentReading(text: string) {
	return aDocument(aParagraph(text, 1));
}

export function showRenderedSideBySide(
	host: RepositoryReadHost,
	document: MarkdownDiff,
) {
	return showRendered(host, document, { layoutMode: "split" });
}
