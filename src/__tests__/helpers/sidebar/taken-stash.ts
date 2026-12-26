import type { RepositoryReadHost } from "../repository-read-host.js";
import type { Sidebar } from "./sidebar.js";

/** The backend announces what a command changed before it answers. */
export async function takeTheStash(
	host: RepositoryReadHost,
	sidebar: Sidebar,
): Promise<void> {
	host.seedResponse("list_refs", {
		local: [],
		remote: [],
		tags: [],
		stashes: [],
	});
	await sidebar.changes.complete("refs");
}
