import { render, screen } from "@testing-library/svelte";
import ImageDiff from "../../../components/diff/ImageDiff.svelte";
import type { FileDiff } from "../../../lib/command-replies.js";

const PARENT = { type: "commit", oid: "aaa" } as const;

const COMMIT = { type: "commit", oid: "bbb" } as const;

export function anImage(overrides: Partial<FileDiff> = {}): FileDiff {
	return {
		path: "assets/logo.png",
		old_path: null,
		status: "Modified",
		untracked: false,
		is_binary: true,
		old_mode: "Plain",
		new_mode: "Plain",
		old_size: 1200,
		new_size: 3400,
		old_id: null,
		new_id: null,
		hidden_whitespace_changes: 0,
		hunks: [],
		...overrides,
	};
}

export function showImageDiff(
	file: FileDiff,
	after = COMMIT as typeof COMMIT | { type: "workingTree" },
) {
	return render(ImageDiff, {
		props: { repoPath: "/r", file, before: PARENT, after, version: 4 },
	});
}

export function imageFigure(label: string): HTMLElement {
	return screen.getByRole("figure", { name: new RegExp(`^${label}`) });
}
