import { render } from "@testing-library/svelte";
import FilePathLabel from "../../../components/files/FilePathLabel.svelte";
import { FILE_LABEL_STYLE } from "../../../lib/files/file-label-style.svelte.js";

export function showFullPath(props: {
	path: string;
	match?: { path: readonly number[]; oldPath: readonly number[] };
}) {
	return render(FilePathLabel, {
		context: new Map([[FILE_LABEL_STYLE, { current: "full-path" }]]),
		props,
	});
}
