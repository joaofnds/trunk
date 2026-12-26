import { render } from "@testing-library/svelte";
import ThreadExcerpt from "../../../components/review/ThreadExcerpt.svelte";
import type {
	Anchor,
	MergedSpan,
	Thread,
} from "../../../lib/command-replies.js";
import { threadExcerpt } from "../../../lib/review/thread-excerpt.js";
import { ThreadBuilder } from "../thread-builder.js";

export const anchor: Anchor = {
	commit_oid: "abc123",
	file_path: "src/foo.ts",
	source: "Diff",
	side: "New",
	start_line: 10,
	end_line: 11,
};

export const comment: Thread = new ThreadBuilder({
	cached_excerpt: "+const x = 2;\n const y = 3;",
})
	.onLines(anchor)
	.build();

export function showExcerpt({ thread = comment, dimmed = false } = {}) {
	return render(ThreadExcerpt, { props: { thread, dimmed, open: false } });
}

export function numberedLines(count: number): string[] {
	return Array.from({ length: count }, (_, at) => `line ${at + 1}`);
}

export function showLongExcerpt(excerpt: readonly string[]) {
	return showExcerpt({
		thread: {
			...comment,
			anchor: { ...anchor, start_line: 1, end_line: excerpt.length },
			cached_excerpt: excerpt.map((line) => `+${line}`).join("\n"),
		},
	});
}

export function threadWithExcerpt(
	excerpt: string,
	{
		spans = [],
		...anchor
	}: Partial<Anchor> & { spans?: readonly (readonly MergedSpan[])[] } = {},
) {
	return new ThreadBuilder({ cached_excerpt: excerpt, excerpt_spans: spans })
		.onLines({ start_line: 10, end_line: 11, ...anchor })
		.build();
}

export function excerptNumbers(...props: Parameters<typeof threadWithExcerpt>) {
	return threadExcerpt(threadWithExcerpt(...props)).map((line) => line.number);
}
