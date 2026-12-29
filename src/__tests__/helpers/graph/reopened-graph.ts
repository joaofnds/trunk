import { openReadGraph } from "../open-graph.js";

export async function reopened(
	graph: { unmount: () => void },
	repoPath = "/test/repo",
): Promise<HTMLElement> {
	graph.unmount();

	const again = await openReadGraph({ repoPath });

	return again.container;
}
