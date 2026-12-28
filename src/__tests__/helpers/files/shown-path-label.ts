import { render, screen } from "@testing-library/svelte";
import { flushSync } from "svelte";
import FilePathLabel from "../../../components/files/FilePathLabel.svelte";
import type { FileLabelStyle } from "../../../lib/command-replies.js";
import { FILE_LABEL_STYLE } from "../../../lib/files/file-label-style.svelte.js";
import type { PathMatch } from "../../../lib/files/path-filter.js";
import { reportSizes } from "../fake-resize-observer.js";

interface LabelProps {
	readonly path: string;
	readonly oldPath?: string;
	readonly tree?: boolean;
	readonly match?: PathMatch;
}

export function showFullPath(props: LabelProps) {
	return showLabel(props, "full-path");
}

/** Shows a label whose folders, or whose whole path in Full Path, have `room` pixels. */
export function showLabelWithRoom(
	room: number,
	props: LabelProps,
	style: FileLabelStyle = "filename-first",
): void {
	const sizes = reportSizes(() => ({ width: room, height: 0 }));
	showLabel(props, style);

	sizes.report();
	flushSync();
}

/** The folders the shown label has left out, one entry for each path that lost some. */
export function droppedFolders(): readonly string[] {
	return screen
		.queryAllByTestId("path-dropped")
		.map((dropped) => dropped.textContent);
}

function showLabel(props: LabelProps, style: FileLabelStyle) {
	return render(FilePathLabel, {
		context: new Map([[FILE_LABEL_STYLE, { current: style }]]),
		props,
	});
}
