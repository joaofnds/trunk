import type { RepoChanged } from "../../lib/event-payloads.js";

export type RepoChange = Pick<RepoChanged, "repo"> & Partial<RepoChanged>;

export function aRepoChange(change: RepoChange): RepoChanged {
	return {
		paths: [],
		graph_revision: null,
		refs_only: false,
		command_completed: false,
		server_replaced: false,
		...change,
	};
}
