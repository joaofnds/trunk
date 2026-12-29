import { render } from "@testing-library/svelte";
import CommitAuthor from "../../../components/commit/CommitAuthor.svelte";

export function showAuthor(lineage: {
	parentOids: readonly string[];
	childOids: readonly string[];
}) {
	const visited: string[] = [];
	render(CommitAuthor, {
		props: {
			authorName: "Ada",
			authorEmail: "ada@example.com",
			authorTimestamp: 1_700_000_000,
			onjump: (oid) => visited.push(oid),
			...lineage,
		},
	});

	return visited;
}
